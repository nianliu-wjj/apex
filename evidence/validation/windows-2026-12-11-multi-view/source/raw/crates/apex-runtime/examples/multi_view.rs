//! Two real native ViewHosts: dynamic open, worker wake, idle local close and continued rendering.
//! Run each backend in its own process because Winit permits one event loop per process.

use std::cell::{Cell, RefCell};
use std::io::Write;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use apex_runtime::{
    Backend, Color, Element, FrameRequester, FrameStats, MultiWindowControl, Reactive, Signal, Ui,
    ViewHost, ViewObserver, WindowOptions, run_views_with_observer,
};

enum Notice {
    SecondReady,
    BothChanged,
    FirstClosed,
    LastClosed,
    Abort,
}

#[derive(Default)]
struct Shared {
    stage: AtomicU8,
    changed: AtomicU8,
    close_first: AtomicBool,
    requesters: Mutex<Vec<(u64, FrameRequester)>>,
}

impl Shared {
    fn requester(&self, id: u64) -> Result<FrameRequester, String> {
        self.requesters
            .lock()
            .map_err(|_| "requester lock poisoned".to_owned())?
            .iter()
            .find_map(|(window_id, requester)| (*window_id == id).then(|| requester.clone()))
            .ok_or_else(|| format!("missing requester for window {id}"))
    }
}

#[derive(Default)]
struct Outcome {
    id: u64,
    stage: u8,
    frames: u64,
    label: String,
    failed: bool,
}

struct Probe {
    id: u64,
    value: Signal<u8>,
    control: MultiWindowControl,
    shared: Arc<Shared>,
    notices: mpsc::Sender<Notice>,
    outcomes: Rc<RefCell<Vec<Outcome>>>,
    deadline: Option<Instant>,
    stage: u8,
    label: String,
    frames: u64,
    started: bool,
    close: Cell<bool>,
    failed: bool,
}

impl Probe {
    fn notify(&mut self, notice: Notice) {
        if self.notices.send(notice).is_err() {
            self.failed = true;
            self.close.set(true);
        }
    }
}

impl ViewObserver for Probe {
    fn on_frame_requester(&mut self, requester: FrameRequester) {
        match self.shared.requesters.lock() {
            Ok(mut requesters) => requesters.push((self.id, requester)),
            Err(_) => {
                self.failed = true;
                self.close.set(true);
            }
        }
        self.deadline = Some(Instant::now() + Duration::from_secs(10));
    }

    fn on_frame(&mut self, now: Instant) -> bool {
        if self.deadline.is_some_and(|at| at <= now) {
            self.failed = true;
            self.close.set(true);
        }
        // First closure is intentionally requested with no changed visual content. The software
        // renderer may return Draw::Idle, so runtime closure must not depend on another Presented.
        if self.id == 1 && self.shared.close_first.load(Ordering::Acquire) {
            self.close.set(true);
        }
        let stage = self.shared.stage.load(Ordering::Acquire);
        if self.stage == stage {
            return false;
        }
        self.stage = stage;
        self.value.set(stage);
        true
    }

    fn on_view_layout(&mut self, _window: &apex_runtime::Window, ui: &Ui) {
        if let Some(label) = ui.find_by_key("title").and_then(|id| ui.label(id)) {
            self.label = label.to_owned();
        } else {
            self.failed = true;
            self.close.set(true);
        }
    }

    fn on_presented(&mut self, backend: Backend, stats: FrameStats, _now: Instant) {
        self.frames = stats.frames();
        if self.label != format!("window {} stage {}", self.id, self.stage) {
            self.failed = true;
            self.close.set(true);
        }
        if writeln!(
            std::io::stdout().lock(),
            "present window={} label={:?} backend={backend:?} frames={} gpu={} sync_ns={}",
            self.id,
            self.label,
            stats.frames(),
            stats.gpu_submissions(),
            stats.view_sync().total().as_nanos(),
        )
        .is_err()
        {
            self.failed = true;
            self.close.set(true);
        }
        if !self.started {
            self.started = true;
            if self.id == 1 {
                if self
                    .control
                    .open_with_id(
                        2,
                        WindowOptions::new("Apex multi-view second", 320, 160)
                            .with_position(440.0, 100.0)
                            .with_vsync(false),
                    )
                    .is_err()
                {
                    self.failed = true;
                    self.close.set(true);
                }
            } else {
                self.notify(Notice::SecondReady);
            }
        }
        if self.stage == 1 {
            let bit = if self.id == 1 { 1 } else { 2 };
            let before = self.shared.changed.fetch_or(bit, Ordering::AcqRel);
            if before != 3 && (before | bit) == 3 {
                self.notify(Notice::BothChanged);
            }
        }
        if self.id == 2 && self.stage == 2 {
            self.deadline = None;
            self.close.set(true);
        }
    }

    fn next_frame_deadline(&mut self, _now: Instant) -> Option<Instant> {
        // One watchdog per window; there is no recurring UI timer or idle polling.
        self.deadline
    }

    fn should_close(&self) -> bool {
        self.close.get()
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        // Runtime invalidates the weak requester before dropping this observer.
        if self
            .shared
            .requester(self.id)
            .is_ok_and(|requester| requester.request_frame())
        {
            self.failed = true;
        }
        self.outcomes.borrow_mut().push(Outcome {
            id: self.id,
            stage: self.stage,
            frames: self.frames,
            label: self.label.clone(),
            failed: self.failed,
        });
        let _ = self.notices.send(if self.id == 1 {
            Notice::FirstClosed
        } else {
            Notice::LastClosed
        });
    }
}

fn worker(shared: Arc<Shared>, notices: mpsc::Receiver<Notice>) -> Result<(), String> {
    let mut opened = false;
    let mut both_changed = false;
    let mut first_closed = false;
    loop {
        let notice = notices
            .recv_timeout(Duration::from_secs(12))
            .map_err(|error| format!("native progress timeout: {error}"))?;
        match notice {
            Notice::SecondReady if !opened => {
                opened = true;
                thread::sleep(Duration::from_millis(100));
                shared.stage.store(1, Ordering::Release);
                for id in [1, 2] {
                    if !shared.requester(id)?.request_frame() {
                        return Err(format!("window {id} lost its worker wake"));
                    }
                }
            }
            Notice::BothChanged if opened && !both_changed => {
                both_changed = true;
                shared.close_first.store(true, Ordering::Release);
                if !shared.requester(1)?.request_frame() {
                    return Err("first window closed before its idle-close request".to_owned());
                }
            }
            Notice::FirstClosed if both_changed && !first_closed => {
                first_closed = true;
                if shared.requester(1)?.request_frame() {
                    return Err("closed first window still accepts requests".to_owned());
                }
                shared.stage.store(2, Ordering::Release);
                if !shared.requester(2)?.request_frame() {
                    return Err("local first closure also closed the second window".to_owned());
                }
            }
            Notice::LastClosed if first_closed => return Ok(()),
            Notice::Abort => return Err("native event loop returned an error".to_owned()),
            _ => return Err("unexpected native lifecycle order".to_owned()),
        }
    }
}

fn main() -> anyhow::Result<()> {
    let arguments = std::env::args().skip(1).collect::<Vec<_>>();
    let backend = match arguments.as_slice() {
        [argument] if argument == "--gpu" => Backend::Gpu,
        [argument] if argument == "--software" => Backend::Software,
        _ => anyhow::bail!("usage: multi_view --gpu|--software"),
    };
    let shared = Arc::new(Shared::default());
    let outcomes = Rc::new(RefCell::new(Vec::<Outcome>::new()));
    let (notices, receiver) = mpsc::channel();
    let worker_shared = Arc::clone(&shared);
    let worker = thread::spawn(move || worker(worker_shared, receiver));
    let view_shared = Arc::clone(&shared);
    let view_outcomes = Rc::clone(&outcomes);
    let view_notices = notices.clone();
    let result = run_views_with_observer(
        vec![(
            1,
            WindowOptions::new("Apex multi-view first", 320, 160)
                .with_position(100.0, 100.0)
                .with_vsync(true),
        )],
        backend,
        Color::rgb(245, 248, 252),
        move |id, control| {
            let graph = Reactive::default();
            let value = graph.signal(0_u8);
            let tracked = value.clone();
            let host = ViewHost::new(graph, move || {
                Element::text(format!("window {id} stage {}", tracked.get()))
                    .key("title")
                    .padding(16.0)
            });
            (
                host,
                Probe {
                    id,
                    value,
                    control,
                    shared: Arc::clone(&view_shared),
                    notices: view_notices.clone(),
                    outcomes: Rc::clone(&view_outcomes),
                    deadline: None,
                    stage: 0,
                    label: String::new(),
                    frames: 0,
                    started: false,
                    close: Cell::new(false),
                    failed: false,
                },
            )
        },
    );
    if result.is_err() {
        let _ = notices.send(Notice::Abort);
    }
    let worker_result = worker
        .join()
        .map_err(|_| anyhow::anyhow!("native worker panicked"))?;
    worker_result.map_err(|error| anyhow::anyhow!(error))?;
    let stats = result.map_err(|error| anyhow::anyhow!("{error:#}"))?;
    anyhow::ensure!(stats.len() == 2, "both actual windows must return counters");
    let outcomes = outcomes.borrow();
    for (id, stats) in &stats {
        let outcome = outcomes
            .iter()
            .find(|outcome| outcome.id == *id)
            .ok_or_else(|| anyhow::anyhow!("missing dropped window {id}"))?;
        let stage = if *id == 1 { 1 } else { 2 };
        anyhow::ensure!(
            !outcome.failed && outcome.stage == stage,
            "window {id} lifecycle failed"
        );
        anyhow::ensure!(
            outcome.label == format!("window {id} stage {stage}"),
            "window {id} actual mounted label was not updated"
        );
        anyhow::ensure!(
            stats.frames() == outcome.frames && stats.frames() > u64::from(stage),
            "window {id} lost its complete final presentation counters"
        );
        anyhow::ensure!(
            (backend == Backend::Gpu) == (stats.gpu_submissions() > 0),
            "window {id} did not present using the requested renderer"
        );
        anyhow::ensure!(
            !shared
                .requester(*id)
                .map_err(|error| anyhow::anyhow!(error))?
                .request_frame(),
            "window {id} requester kept its closed slot alive"
        );
        writeln!(
            std::io::stdout().lock(),
            "final window={id} frames={} gpu={} total_ns={} prepare_ns={} present_ns={} sync_ns={}",
            stats.frames(),
            stats.gpu_submissions(),
            stats.last_frame_time().as_nanos(),
            stats.prepare().as_nanos(),
            stats.present().as_nanos(),
            stats.view_sync().total().as_nanos(),
        )?;
    }
    writeln!(
        std::io::stdout().lock(),
        "PASS actual-two-windows dynamic-open worker-wake idle-local-close second-continues closed-weak backend={backend:?}"
    )?;
    Ok(())
}

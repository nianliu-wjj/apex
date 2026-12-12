//! Shared Fluent core, two native graphs, registration compensation and local weak closure.

use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use apex_app::{FluentBinding, FluentCatalog, FluentI18n, FluentObserver, Translations};
use apex_runtime::{
    Backend, Color, Element, FrameRequester, FrameStats, Reactive, Ui, ViewHost, ViewObserver,
    Window, WindowOptions, run_views_with_observer,
};

fn catalog(version: u8, registration: u64) -> Result<FluentCatalog, String> {
    let english = if version == 2 {
        "After-close English"
    } else {
        "English"
    };
    let french = match version {
        0 => "Français",
        1 => "Updated Français",
        _ => "After-close Français",
    };
    let mut inputs = Translations::new();
    inputs
        .add(
            "en",
            format!("title = {english}\nrace = marker-{registration}\n"),
        )
        .map_err(|error| format!("{error:?}"))?;
    inputs
        .add(
            "fr",
            format!("title = {french}\nrace = marker-{registration}\n"),
        )
        .map_err(|error| format!("{error:?}"))?;
    inputs.build().map_err(|errors| format!("{errors:?}"))
}

enum Notice {
    Presented { id: u64, label: String },
    Compensated(u64),
    Closed(u64),
    Abort,
}

#[derive(Default)]
struct Shared {
    requesters: Mutex<Vec<(u64, FrameRequester)>>,
    callbacks: [AtomicU64; 2],
    frames: [AtomicU64; 2],
    close_first: AtomicBool,
    close_last: AtomicBool,
    abort: AtomicBool,
}

impl Shared {
    fn requester(&self, id: u64) -> Result<FrameRequester, String> {
        self.requesters
            .lock()
            .map_err(|_| "requester lock poisoned".to_owned())?
            .iter()
            .find_map(|(found, requester)| (*found == id).then(|| requester.clone()))
            .ok_or_else(|| format!("missing requester {id}"))
    }

    fn wake(&self, id: u64) -> Result<(), String> {
        if self.requester(id)?.request_frame() {
            Ok(())
        } else {
            Err(format!("window {id} no longer accepts requests"))
        }
    }

    fn counts(&self) -> [u64; 2] {
        self.callbacks
            .each_ref()
            .map(|count| count.load(Ordering::Acquire))
    }
}

struct Outcome {
    id: u64,
    labels: Vec<String>,
    stats: FrameStats,
    compensated: bool,
    coalesced_transfers: u64,
    failed: bool,
}

struct Probe {
    id: u64,
    binding: Option<FluentObserver>,
    i18n: FluentI18n,
    shared: Arc<Shared>,
    notices: mpsc::Sender<Notice>,
    outcomes: Rc<RefCell<Vec<Outcome>>>,
    deadline: Option<Instant>,
    registration_revision: u64,
    compensated: bool,
    coalesced_transfers: u64,
    label: String,
    labels: Vec<String>,
    stats: FrameStats,
    close: bool,
    failed: bool,
}

impl Probe {
    fn notify(&mut self, notice: Notice) {
        if self.notices.send(notice).is_err() {
            self.failed = true;
            self.close = true;
        }
    }
}

impl ViewObserver for Probe {
    fn on_frame_requester(&mut self, requester: FrameRequester) {
        match self.shared.requesters.lock() {
            Ok(mut requesters) => requesters.push((self.id, requester.clone())),
            Err(_) => {
                self.failed = true;
                self.close = true;
            }
        }
        self.deadline = Some(Instant::now() + Duration::from_secs(10));
        // The observer is subscribed but has no native requester yet. A distinct unused marker
        // changes the core revision without skipping either window's initial English title.
        match catalog(0, self.id) {
            Ok(catalog) => {
                if self.i18n.replace_catalog(catalog) {
                    self.registration_revision = self.i18n.revision();
                } else {
                    self.failed = true;
                    self.close = true;
                }
            }
            _ => {
                self.failed = true;
                self.close = true;
            }
        }
        if let Some(binding) = self.binding.as_mut() {
            binding.on_frame_requester(requester.clone());
        }
    }

    fn on_frame(&mut self, now: Instant) -> bool {
        self.shared.callbacks[usize::from(self.id == 2)].fetch_add(1, Ordering::AcqRel);
        if self.deadline.is_some_and(|at| at <= now) {
            self.failed = true;
            self.close = true;
        }
        self.close |= self.shared.abort.load(Ordering::Acquire)
            || (self.id == 1 && self.shared.close_first.load(Ordering::Acquire))
            || (self.id == 2 && self.shared.close_last.load(Ordering::Acquire));
        let before = self.i18n.revision();
        let Some(binding) = self.binding.as_mut() else {
            self.failed = true;
            return false;
        };
        let changed = binding.on_frame(now);
        let repeated = binding.on_frame(now);
        let after = self.i18n.revision();
        // A concurrent later mutation may legitimately cause the second read to transfer a newer
        // revision. Only a fixed-revision sample asserts one transfer and an idempotent reread.
        if before == after {
            if repeated {
                self.failed = true;
                self.close = true;
            }
            if changed && !repeated {
                self.coalesced_transfers += 1;
                if !self.compensated && after >= self.registration_revision {
                    self.compensated = true;
                    self.notify(Notice::Compensated(self.id));
                }
            }
        }
        changed || repeated
    }

    fn on_view_layout(&mut self, _window: &Window, ui: &Ui) {
        if let Some(label) = ui.find_by_key("title").and_then(|id| ui.label(id)) {
            self.label = label.to_owned();
        } else {
            self.failed = true;
            self.close = true;
        }
    }

    fn on_presented(&mut self, backend: Backend, stats: FrameStats, _now: Instant) {
        self.stats = stats;
        self.shared.frames[usize::from(self.id == 2)].store(stats.frames(), Ordering::Release);
        if self.labels.last() != Some(&self.label) {
            self.labels.push(self.label.clone());
        }
        if writeln!(
            std::io::stdout().lock(),
            "present window={} label={:?} revision={} frames={} gpu={} backend={backend:?}",
            self.id,
            self.label,
            self.i18n.revision(),
            stats.frames(),
            stats.gpu_submissions()
        )
        .is_err()
        {
            self.failed = true;
            self.close = true;
        }
        self.notify(Notice::Presented {
            id: self.id,
            label: self.label.clone(),
        });
    }

    fn next_frame_deadline(&mut self, _now: Instant) -> Option<Instant> {
        // A finite watchdog only; locale wake and idle completion use channels/weak requests.
        self.deadline
    }

    fn should_close(&self) -> bool {
        self.close || self.failed
    }

    fn accepts_input(&self) -> bool {
        // Unrelated pointer/input deadlines must not provide the missing registration wake.
        false
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        // Unsubscribe before notifying the worker, while retained bindings still exist.
        drop(self.binding.take());
        if !self
            .shared
            .requester(self.id)
            .is_ok_and(|requester| !requester.request_frame())
        {
            self.failed = true;
        }
        self.outcomes.borrow_mut().push(Outcome {
            id: self.id,
            labels: std::mem::take(&mut self.labels),
            stats: self.stats,
            compensated: self.compensated,
            coalesced_transfers: self.coalesced_transfers,
            failed: self.failed,
        });
        let _ = self.notices.send(Notice::Closed(self.id));
    }
}

fn wait_presented(
    receiver: &mpsc::Receiver<Notice>,
    label: &str,
    required: u8,
    compensation: &mut u8,
    require_compensation: bool,
) -> Result<(), String> {
    let mut seen = 0;
    while seen != required || (require_compensation && *compensation != 3) {
        match receiver
            .recv_timeout(Duration::from_secs(12))
            .map_err(|error| format!("presentation timeout for {label:?}: {error}"))?
        {
            Notice::Presented {
                id,
                label: observed,
            } if observed == label => {
                let bit = if id == 1 { 1 } else { 2 };
                seen |= bit & required;
            }
            Notice::Compensated(id) => *compensation |= if id == 1 { 1 } else { 2 },
            Notice::Closed(id) => return Err(format!("window {id} closed before {label:?}")),
            Notice::Abort => return Err("native loop failed".to_owned()),
            _ => {}
        }
    }
    Ok(())
}

fn wait_closed(receiver: &mpsc::Receiver<Notice>, expected: u64) -> Result<(), String> {
    loop {
        match receiver
            .recv_timeout(Duration::from_secs(12))
            .map_err(|error| format!("close timeout: {error}"))?
        {
            Notice::Closed(id) if id == expected => return Ok(()),
            Notice::Closed(id) => return Err(format!("window {id} closed before {expected}")),
            Notice::Abort => return Err("native loop failed".to_owned()),
            _ => {}
        }
    }
}

fn worker(
    shared: &Shared,
    i18n: &FluentI18n,
    receiver: mpsc::Receiver<Notice>,
) -> Result<(), String> {
    let mut compensation = 0;
    wait_presented(&receiver, "English", 3, &mut compensation, true)?;
    // Only after registration is proven may explicit requests exercise a native burst.
    // The worker and UI may interleave, so no fixed callback/presentation count is required.
    let registered_revision = i18n.revision();
    for id in [1, 2] {
        for _ in 0..8 {
            shared.wake(id)?;
        }
    }
    if i18n.revision() != registered_revision {
        return Err("requester burst changed the Fluent revision".to_owned());
    }
    thread::sleep(Duration::from_millis(100));
    if !i18n.set_locale(&["fr"]) {
        return Err("French locale was rejected".to_owned());
    }
    wait_presented(&receiver, "Français", 3, &mut compensation, false)?;
    if !i18n.replace_catalog(catalog(1, 2)?) {
        return Err("replacement was ignored".to_owned());
    }
    wait_presented(&receiver, "Updated Français", 3, &mut compensation, false)?;

    let revision = i18n.revision();
    let callbacks = shared.counts();
    let frames = shared
        .frames
        .each_ref()
        .map(|count| count.load(Ordering::Acquire));
    if !i18n.set_locale(&["FR"])
        || i18n.set_locale(&["invalid!", "de"])
        || i18n.replace_catalog(catalog(1, 2)?)
        || i18n.revision() != revision
    {
        return Err("same-revision requests changed the core".to_owned());
    }
    // Exactly one finite quiet window. No recurring UI timer or worker polling occurs.
    thread::sleep(Duration::from_millis(200));
    let after = shared.counts();
    let frames_after = shared
        .frames
        .each_ref()
        .map(|count| count.load(Ordering::Acquire));
    writeln!(std::io::stdout().lock(),
        "idle200 revision={revision} callbacks_before={callbacks:?} callbacks_after={after:?} frames_before={frames:?} frames_after={frames_after:?}")
        .map_err(|error| error.to_string())?;
    if callbacks != after {
        return Err("quiet windows received unexpected frame callbacks".to_owned());
    }

    shared.close_first.store(true, Ordering::Release);
    shared.wake(1)?;
    wait_closed(&receiver, 1)?;
    if shared.requester(1)?.request_frame() {
        return Err("closed first requester survived".to_owned());
    }
    thread::sleep(Duration::from_millis(100));
    if !i18n.set_locale(&["en"]) {
        return Err("remaining window locale failed".to_owned());
    }
    wait_presented(&receiver, "English", 2, &mut compensation, false)?;
    if !i18n.replace_catalog(catalog(2, 2)?) {
        return Err("remaining window replacement failed".to_owned());
    }
    wait_presented(
        &receiver,
        "After-close English",
        2,
        &mut compensation,
        false,
    )?;
    if !i18n.set_locale(&["fr"]) {
        return Err("remaining French locale failed".to_owned());
    }
    wait_presented(
        &receiver,
        "After-close Français",
        2,
        &mut compensation,
        false,
    )?;
    thread::sleep(Duration::from_millis(100));
    shared.close_last.store(true, Ordering::Release);
    shared.wake(2)?;
    wait_closed(&receiver, 2)?;
    if shared.requester(2)?.request_frame() {
        return Err("closed second requester survived".to_owned());
    }
    Ok(())
}

fn main() -> anyhow::Result<()> {
    let arguments = std::env::args().skip(1).collect::<Vec<_>>();
    let backend = match arguments.as_slice() {
        [argument] if argument == "--gpu" => Backend::Gpu,
        [argument] if argument == "--software" => Backend::Software,
        _ => anyhow::bail!("usage: fluent_multi_view --gpu|--software"),
    };
    let i18n = FluentI18n::new(catalog(0, 0).map_err(anyhow::Error::msg)?, &["en"]);
    let shared = Arc::new(Shared::default());
    let outcomes = Rc::new(RefCell::new(Vec::<Outcome>::new()));
    let retained = Rc::new(RefCell::new(Vec::<FluentBinding>::new()));
    let (notices, receiver) = mpsc::channel();
    let worker_shared = Arc::clone(&shared);
    let worker_i18n = i18n.clone();
    let worker = thread::spawn(move || {
        let result = worker(&worker_shared, &worker_i18n, receiver);
        if result.is_err() {
            worker_shared.abort.store(true, Ordering::Release);
            for id in [1, 2] {
                if let Ok(requester) = worker_shared.requester(id) {
                    let _ = requester.request_frame();
                }
            }
        }
        result
    });
    let factory_i18n = i18n.clone();
    let factory_shared = Arc::clone(&shared);
    let factory_outcomes = Rc::clone(&outcomes);
    let factory_retained = Rc::clone(&retained);
    let factory_notices = notices.clone();
    let pid = std::process::id();
    let result = run_views_with_observer(
        vec![
            (
                1,
                WindowOptions::new(format!("Apex FluentMulti/1/{pid}"), 420, 180)
                    .with_position(100.0, 100.0),
            ),
            (
                2,
                WindowOptions::new(format!("Apex FluentMulti/2/{pid}"), 420, 180)
                    .with_position(560.0, 100.0),
            ),
        ],
        backend,
        Color::rgb(245, 248, 252),
        move |id, _control| {
            let graph = Reactive::default();
            let binding = FluentBinding::new(factory_i18n.clone(), &graph);
            let observer = binding.observer();
            let message = binding.message("title");
            factory_retained.borrow_mut().push(binding);
            let host = ViewHost::new(graph, move || {
                Element::text(message.to_string())
                    .key("title")
                    .font_size(24.0)
                    .padding(24.0)
            });
            (
                host,
                Probe {
                    id,
                    binding: Some(observer),
                    i18n: factory_i18n.clone(),
                    shared: Arc::clone(&factory_shared),
                    notices: factory_notices.clone(),
                    outcomes: Rc::clone(&factory_outcomes),
                    deadline: None,
                    registration_revision: 0,
                    compensated: false,
                    coalesced_transfers: 0,
                    label: String::new(),
                    labels: Vec::new(),
                    stats: FrameStats::default(),
                    close: false,
                    failed: false,
                },
            )
        },
    );
    if result.is_err() {
        let _ = notices.send(Notice::Abort);
    }
    worker
        .join()
        .map_err(|_| anyhow::anyhow!("Fluent worker panicked"))?
        .map_err(anyhow::Error::msg)?;
    let stats = result.map_err(|error| anyhow::anyhow!("{error:#}"))?;
    anyhow::ensure!(
        stats.len() == 2 && outcomes.borrow().len() == 2,
        "two windows must close and return counters"
    );
    for (id, stats) in stats {
        let outcomes = outcomes.borrow();
        let outcome = outcomes
            .iter()
            .find(|outcome| outcome.id == id)
            .ok_or_else(|| anyhow::anyhow!("missing window {id}"))?;
        let expected: &[&str] = if id == 1 {
            &["English", "Français", "Updated Français"]
        } else {
            &[
                "English",
                "Français",
                "Updated Français",
                "English",
                "After-close English",
                "After-close Français",
            ]
        };
        anyhow::ensure!(
            outcome
                .labels
                .iter()
                .map(String::as_str)
                .eq(expected.iter().copied()),
            "window {id} mounted label sequence failed: {:?}",
            outcome.labels
        );
        anyhow::ensure!(
            !outcome.failed && outcome.compensated && outcome.coalesced_transfers > 0,
            "window {id} registration/revision/weak lifecycle failed"
        );
        anyhow::ensure!(
            stats == outcome.stats && stats.frames() > 0,
            "window {id} lost final raw presentation counters"
        );
        anyhow::ensure!(
            (backend == Backend::Gpu) == (stats.gpu_submissions() > 0),
            "window {id} renderer mismatch"
        );
        anyhow::ensure!(
            !shared
                .requester(id)
                .map_err(anyhow::Error::msg)?
                .request_frame(),
            "window {id} weak requester kept it alive"
        );
        writeln!(
            std::io::stdout().lock(),
            "final window={id} frames={} gpu={} prepare_ns={} present_ns={} sync_ns={} compensated={} coalesced_transfers={} raw={stats:?}",
            stats.frames(),
            stats.gpu_submissions(),
            stats.prepare().as_nanos(),
            stats.present().as_nanos(),
            stats.view_sync().total().as_nanos(),
            outcome.compensated,
            outcome.coalesced_transfers
        )?;
    }
    anyhow::ensure!(
        i18n.set_locale(&["en"]),
        "shared core stopped after both observers closed"
    );
    anyhow::ensure!(
        retained
            .borrow()
            .iter()
            .all(|binding| binding.message("title").to_string() == "After-close English"),
        "retained bindings stopped formatting"
    );
    writeln!(
        std::io::stdout().lock(),
        "PASS shared-fluent actual-two-windows registration-race same-revision idle-200ms local-first-close second-continues closed-weaks backend={backend:?}"
    )?;
    Ok(())
}

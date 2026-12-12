//! Functional two-native-window channel/action probe; no performance/pixel acceptance.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::Write;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use apex_runtime::{
    Backend, Color, Element, FrameRequester, FrameStats, Owner, Reactive, Signal, Ui, ViewHost,
    ViewObserver, Window, WindowOptions, run_views_with_observer,
};

struct Payload(u8); // Deliberately neither Clone nor PartialEq.
type Action = Box<dyn FnOnce(u8) -> Result<(), mpsc::SendError<u8>> + Send>;

struct Endpoint {
    id: u64,
    post: Action,
    after_close: Action,
    late: Action,
    created: mpsc::Sender<Payload>,
    updated: mpsc::Sender<Payload>,
}

enum Notice {
    Presented { id: u64, label: String },
    DeliveryClosed(u64),
    Closed(u64),
    Abort,
}

struct CloseMarker(u64, mpsc::Sender<Notice>);
impl Drop for CloseMarker {
    fn drop(&mut self) {
        let _ = self.1.send(Notice::DeliveryClosed(self.0));
    }
}

#[derive(Default)]
struct Shared {
    requesters: Mutex<Vec<(u64, FrameRequester)>>,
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
            Err(format!("window {id} requester expired"))
        }
    }
}

struct Outcome {
    id: u64,
    labels: Vec<String>,
    created: Vec<u8>,
    updated: Vec<u8>,
    stats: FrameStats,
    failed: bool,
}

struct Probe {
    id: u64,
    shared: Arc<Shared>,
    notices: mpsc::Sender<Notice>,
    outcomes: Rc<RefCell<Vec<Outcome>>>,
    created: Rc<RefCell<Vec<u8>>>,
    updated: Rc<RefCell<Vec<u8>>>,
    deadline: Option<Instant>,
    label: String,
    labels: Vec<String>,
    stats: FrameStats,
    failed: bool,
    close: bool,
}

impl ViewObserver for Probe {
    fn on_frame_requester(&mut self, requester: FrameRequester) {
        match self.shared.requesters.lock() {
            Ok(mut requesters) => requesters.push((self.id, requester)),
            Err(_) => self.failed = true,
        }
        self.deadline = Some(Instant::now() + Duration::from_secs(12));
    }

    fn on_ready(&mut self, window: &Window) {
        if writeln!(
            std::io::stdout().lock(),
            "ready window={} pid={} scale={} physical={}x{}",
            self.id,
            std::process::id(),
            window.scale_factor(),
            window.physical_size().width(),
            window.physical_size().height()
        )
        .is_err()
        {
            self.failed = true;
        }
    }

    fn on_frame(&mut self, now: Instant) -> bool {
        self.failed |= self.deadline.is_some_and(|at| at <= now);
        self.close |= self.shared.abort.load(Ordering::Acquire)
            || (self.id == 1 && self.shared.close_first.load(Ordering::Acquire))
            || (self.id == 2 && self.shared.close_last.load(Ordering::Acquire));
        // Deliberately false: external pending/wake must make the actual host synchronize.
        false
    }

    fn on_view_layout(&mut self, _window: &Window, ui: &Ui) {
        if let Some(label) = ui.find_by_key("status").and_then(|id| ui.label(id)) {
            self.label = label.to_owned();
        } else {
            self.failed = true;
        }
    }

    fn on_presented(&mut self, backend: Backend, stats: FrameStats, _now: Instant) {
        self.stats = stats;
        if self.labels.last() != Some(&self.label) {
            self.labels.push(self.label.clone());
        }
        if writeln!(std::io::stdout().lock(),
            "present window={} label={:?} created={:?} updated={:?} frames={} gpu={} backend={backend:?}",
            self.id, self.label, self.created.borrow(), self.updated.borrow(),
            stats.frames(), stats.gpu_submissions()).is_err()
            || self.notices.send(Notice::Presented { id: self.id, label: self.label.clone() }).is_err() {
            self.failed = true;
        }
    }

    fn next_frame_deadline(&mut self, _now: Instant) -> Option<Instant> {
        self.deadline // One finite watchdog, no recurring UI timer.
    }

    fn should_close(&self) -> bool {
        self.close || self.failed
    }

    fn accepts_input(&self) -> bool {
        false // Input must not supply a missing channel synchronization.
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        self.failed |= !self
            .shared
            .requester(self.id)
            .is_ok_and(|requester| !requester.request_frame());
        self.outcomes.borrow_mut().push(Outcome {
            id: self.id,
            labels: std::mem::take(&mut self.labels),
            created: self.created.borrow().clone(),
            updated: self.updated.borrow().clone(),
            stats: self.stats,
            failed: self.failed,
        });
        let _ = writeln!(std::io::stdout().lock(), "closed window={}", self.id);
        let _ = self.notices.send(Notice::Closed(self.id));
    }
}

fn base(id: u64) -> u8 {
    if id == 1 { 0 } else { 10 }
}

fn label(id: u64, action: u8, created: Option<u8>, updated: Option<u8>) -> String {
    format!("window {id} action {action} created {created:?} updated {updated:?}")
}

fn wait_presented(
    receiver: &mpsc::Receiver<Notice>,
    expected: &[(u64, String)],
) -> Result<(), String> {
    let mut seen = vec![false; expected.len()];
    let deadline = Instant::now() + Duration::from_secs(12);
    while !seen.iter().all(|value| *value) {
        let notice = receiver
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .map_err(|error| format!("presentation timeout: {error}"))?;
        match notice {
            Notice::Presented { id, label } => {
                for (index, (wanted_id, wanted_label)) in expected.iter().enumerate() {
                    seen[index] |= id == *wanted_id && label == *wanted_label;
                }
            }
            Notice::Closed(id) | Notice::DeliveryClosed(id) => {
                return Err(format!("window {id} closed early"));
            }
            Notice::Abort => return Err("native loop failed".to_owned()),
        }
    }
    Ok(())
}

fn wait_closed(receiver: &mpsc::Receiver<Notice>, expected: u64) -> Result<(), String> {
    let (mut closed, mut delivery_closed) = (false, false);
    let deadline = Instant::now() + Duration::from_secs(12);
    while !closed || !delivery_closed {
        match receiver
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .map_err(|error| format!("close timeout: {error}"))?
        {
            Notice::Closed(id) if id == expected => closed = true,
            Notice::DeliveryClosed(id) if id == expected => delivery_closed = true,
            Notice::Closed(id) | Notice::DeliveryClosed(id) => {
                return Err(format!("window {id} closed out of order"));
            }
            Notice::Abort => return Err("native loop failed".to_owned()),
            Notice::Presented { .. } => {}
        }
    }
    Ok(())
}

fn worker(
    shared: &Shared,
    endpoints: mpsc::Receiver<Endpoint>,
    receiver: mpsc::Receiver<Notice>,
) -> Result<(), String> {
    let mut endpoints_by_id = BTreeMap::new();
    for _ in 0..2 {
        let endpoint = endpoints
            .recv_timeout(Duration::from_secs(12))
            .map_err(|error| error.to_string())?;
        if endpoints_by_id.insert(endpoint.id, endpoint).is_some() {
            return Err("duplicate endpoint".to_owned());
        }
    }
    wait_presented(
        &receiver,
        &[(1, label(1, 1, None, None)), (2, label(2, 1, None, None))],
    )?;
    // First synchronization has polled empty channels. No explicit wake can mask the next send.
    thread::sleep(Duration::from_millis(200));
    let first = endpoints_by_id.remove(&1).ok_or("missing endpoint 1")?;
    let second = endpoints_by_id.remove(&2).ok_or("missing endpoint 2")?;
    for endpoint in [&first, &second] {
        for value in [3, 3, 4] {
            endpoint
                .created
                .send(Payload(base(endpoint.id) + value))
                .map_err(|error| error.to_string())?;
        }
        for value in [7, 7, 8] {
            endpoint
                .updated
                .send(Payload(base(endpoint.id) + value))
                .map_err(|error| error.to_string())?;
        }
    }
    (first.post)(2).map_err(|error| error.to_string())?;
    (second.post)(2).map_err(|error| error.to_string())?;
    wait_presented(
        &receiver,
        &[
            (1, label(1, 2, Some(4), Some(8))),
            (2, label(2, 2, Some(14), Some(18))),
        ],
    )?;
    for id in [1, 2] {
        for _ in 0..8 {
            shared.wake(id)?;
        }
        writeln!(std::io::stdout().lock(), "burst window={id} requested=8")
            .map_err(|error| error.to_string())?;
    }
    thread::sleep(Duration::from_millis(150));
    shared.close_first.store(true, Ordering::Release);
    shared.wake(1)?;
    wait_closed(&receiver, 1)?;
    if shared.requester(1)?.request_frame()
        || !matches!((first.late)(9), Err(error) if error.0 == 9)
    {
        return Err("first window weak/sender survived cleanup".to_owned());
    }
    writeln!(std::io::stdout().lock(), "late-rejected window=1 payload=9")
        .map_err(|error| error.to_string())?;
    // Other first-window sender handles are retained until cleanup has actually been observed.
    drop(first.after_close);
    drop(first.created);
    drop(first.updated);
    thread::sleep(Duration::from_millis(150));
    second
        .created
        .send(Payload(15))
        .map_err(|error| error.to_string())?;
    for value in [19, 19, 20] {
        second
            .updated
            .send(Payload(value))
            .map_err(|error| error.to_string())?;
    }
    (second.after_close)(3).map_err(|error| error.to_string())?;
    wait_presented(&receiver, &[(2, label(2, 3, Some(15), Some(20)))])?;
    thread::sleep(Duration::from_millis(200));
    shared.close_last.store(true, Ordering::Release);
    shared.wake(2)?;
    wait_closed(&receiver, 2)?;
    if shared.requester(2)?.request_frame()
        || !matches!((second.late)(9), Err(error) if error.0 == 9)
    {
        return Err("second window weak/sender survived cleanup".to_owned());
    }
    writeln!(std::io::stdout().lock(), "late-rejected window=2 payload=9")
        .map_err(|error| error.to_string())?;
    Ok(())
}

fn observe(
    graph: &Reactive,
    owner: &Owner,
    signal: Signal<Option<Payload>>,
    seen: Rc<RefCell<Vec<u8>>>,
) {
    graph.effect(owner, move || {
        signal.with(|value| {
            if let Some(value) = value {
                seen.borrow_mut().push(value.0);
            }
        })
    });
}

fn main() -> anyhow::Result<()> {
    let arguments = std::env::args().skip(1).collect::<Vec<_>>();
    let backend = match arguments.as_slice() {
        [argument] if argument == "--gpu" => Backend::Gpu,
        [argument] if argument == "--software" => Backend::Software,
        _ => anyhow::bail!("usage: scoped_multi_view --gpu|--software"),
    };
    let shared = Arc::new(Shared::default());
    let outcomes = Rc::new(RefCell::new(Vec::<Outcome>::new()));
    let retained_owners = Rc::new(RefCell::new(Vec::<Rc<Owner>>::new()));
    let (notices, receiver) = mpsc::channel();
    let (endpoints, endpoint_receiver) = mpsc::channel();
    let worker_shared = Arc::clone(&shared);
    let worker = thread::spawn(move || {
        let result = worker(&worker_shared, endpoint_receiver, receiver);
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
    let pid = std::process::id();
    let factory_shared = Arc::clone(&shared);
    let factory_outcomes = Rc::clone(&outcomes);
    let factory_owners = Rc::clone(&retained_owners);
    let factory_notices = notices.clone();
    let result = run_views_with_observer(
        vec![
            (
                1,
                WindowOptions::new(format!("Apex ScopedMulti/1/{pid}"), 420, 180)
                    .with_position(100.0, 100.0),
            ),
            (
                2,
                WindowOptions::new(format!("Apex ScopedMulti/2/{pid}"), 420, 180)
                    .with_position(560.0, 100.0),
            ),
        ],
        backend,
        Color::rgb(245, 248, 252),
        move |id, _control| {
            let graph = Reactive::default();
            let owner = Rc::new(Owner::default());
            factory_owners.borrow_mut().push(Rc::clone(&owner));
            let action = graph.signal(0u8);
            let created_seen = Rc::new(RefCell::new(Vec::new()));
            let updated_seen = Rc::new(RefCell::new(Vec::new()));
            let updated = graph.signal(None::<Payload>);
            // The created signal is installed through a host and read after installation.
            let created_slot = Rc::new(RefCell::new(None::<Signal<Option<Payload>>>));
            let mut host = ViewHost::new(graph.clone(), {
                let (action, updated, created_slot) =
                    (action.clone(), updated.clone(), Rc::clone(&created_slot));
                move || {
                    let created = created_slot
                        .borrow()
                        .as_ref()
                        .and_then(|signal| signal.with(|v| v.as_ref().map(|v| v.0)));
                    let updated = updated.with(|v| v.as_ref().map(|v| v.0));
                    Element::text(label(id, action.get(), created, updated))
                        .key("status")
                        .padding(16.0)
                }
            });
            let pre = host.create_ext_action(&owner, {
                let action = action.clone();
                move |value| action.set(value)
            });
            let pre_failed = pre(1).is_err();
            let post: Action = Box::new(host.create_ext_action(&owner, {
                let action = action.clone();
                move |value| action.set(value)
            }));
            let after_close: Action =
                Box::new(host.create_ext_action(&owner, move |value| action.set(value)));
            let marker = CloseMarker(id, factory_notices.clone());
            let late_notices = factory_notices.clone();
            let late_shared = Arc::clone(&factory_shared);
            let late: Action = Box::new(host.create_ext_action(&owner, move |_| {
                let _ = &marker;
                late_shared.abort.store(true, Ordering::Release);
                let _ = late_notices.send(Notice::Abort);
            }));
            let (created_sender, created_receiver) = mpsc::channel();
            let created = host.create_signal_from_channel(&owner, created_receiver);
            let (updated_sender, updated_receiver) = mpsc::channel();
            let update = host.update_signal_from_channel(&owner, updated.clone(), updated_receiver);
            let mut failed = pre_failed || update.is_err();
            if let Err(error) = update {
                let _ = writeln!(
                    std::io::stderr().lock(),
                    "setup window={id} update-channel-error={error}"
                );
            }
            match created {
                Ok(created) => {
                    observe(&graph, &owner, created.clone(), Rc::clone(&created_seen));
                    created_slot.replace(Some(created));
                }
                Err(error) => {
                    failed = true;
                    let _ = writeln!(
                        std::io::stderr().lock(),
                        "setup window={id} create-channel-error={error}"
                    );
                }
            }
            observe(&graph, &owner, updated, Rc::clone(&updated_seen));
            failed |= endpoints
                .send(Endpoint {
                    id,
                    post,
                    after_close,
                    late,
                    created: created_sender,
                    updated: updated_sender,
                })
                .is_err();
            (
                host,
                Probe {
                    id,
                    shared: Arc::clone(&factory_shared),
                    notices: factory_notices.clone(),
                    outcomes: Rc::clone(&factory_outcomes),
                    created: created_seen,
                    updated: updated_seen,
                    deadline: None,
                    label: String::new(),
                    labels: Vec::new(),
                    stats: FrameStats::default(),
                    failed,
                    close: false,
                },
            )
        },
    );
    if result.is_err() {
        let _ = notices.send(Notice::Abort);
    }
    worker
        .join()
        .map_err(|_| anyhow::anyhow!("scoped worker panicked"))?
        .map_err(anyhow::Error::msg)?;
    let stats = result.map_err(|error| anyhow::anyhow!("{error:#}"))?;
    anyhow::ensure!(
        stats.len() == 2 && outcomes.borrow().len() == 2 && retained_owners.borrow().len() == 2,
        "two real windows and retained external owners required"
    );
    for (id, stats) in stats {
        let outcomes = outcomes.borrow();
        let outcome = outcomes
            .iter()
            .find(|outcome| outcome.id == id)
            .ok_or_else(|| anyhow::anyhow!("missing outcome {id}"))?;
        let expected_created = if id == 1 {
            vec![3, 3, 4]
        } else {
            vec![13, 13, 14, 15]
        };
        let expected_updated = if id == 1 {
            vec![7, 7, 8]
        } else {
            vec![17, 17, 18, 19, 19, 20]
        };
        anyhow::ensure!(
            !outcome.failed
                && outcome.created == expected_created
                && outcome.updated == expected_updated,
            "window {id} lifecycle/non-Clone non-Eq FIFO/equal-write failure"
        );
        let initial = label(id, 1, None, None);
        let burst = label(id, 2, Some(base(id) + 4), Some(base(id) + 8));
        let initial_position = outcome.labels.iter().position(|value| value == &initial);
        let burst_position = outcome.labels.iter().position(|value| value == &burst);
        anyhow::ensure!(
            matches!((initial_position, burst_position), (Some(first), Some(second)) if first < second),
            "window {id} pre/post-Ready mounted labels missing"
        );
        if id == 2 {
            anyhow::ensure!(
                outcome.labels.last() == Some(&label(2, 3, Some(15), Some(20))),
                "second mounted label after first closure"
            );
        }
        anyhow::ensure!(
            stats == outcome.stats
                && stats.frames() > 0
                && (backend == Backend::Gpu) == (stats.gpu_submissions() > 0),
            "window {id} final raw counters/backend mismatch"
        );
        anyhow::ensure!(
            !shared
                .requester(id)
                .map_err(anyhow::Error::msg)?
                .request_frame(),
            "window {id} retained by weak requester"
        );
        writeln!(
            std::io::stdout().lock(),
            "final window={id} labels={:?} created={:?} updated={:?} frames={} gpu={} raw={stats:?}",
            outcome.labels,
            outcome.created,
            outcome.updated,
            stats.frames(),
            stats.gpu_submissions()
        )?;
    }
    writeln!(
        std::io::stdout().lock(),
        "PASS scoped-multi actual-two-windows pre-ready post-empty-sync non-clone-non-eq fifo-equal burst local-close second-continues late-rejected closed-weaks backend={backend:?}"
    )?;
    Ok(())
}

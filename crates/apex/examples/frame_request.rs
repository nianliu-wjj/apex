//! Verify worker wake, a request made inside the frame callback, and weak disposal.

use std::io::Write;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use apex::runtime::{
    Backend, Color, Element, FrameRequester, FrameStats, Reactive, Signal, ViewHost, ViewObserver,
    WindowOptions, run_view_with_observer,
};

struct Probe {
    value: Signal<u8>,
    worker_ready: Arc<AtomicBool>,
    requester: Option<FrameRequester>,
    worker: Option<JoinHandle<bool>>,
    deadline: Option<Instant>,
    phase: u8,
    failed: bool,
    outcome: Rc<Cell<(u8, bool)>>,
    retained: Rc<RefCell<Option<FrameRequester>>>,
}

impl ViewObserver for Probe {
    fn on_frame_requester(&mut self, requester: FrameRequester) {
        self.retained.replace(Some(requester.clone()));
        self.requester = Some(requester);
    }

    fn on_presented(&mut self, _backend: Backend, stats: FrameStats, now: Instant) {
        if writeln!(
            std::io::stdout().lock(),
            "present phase={} frames={}",
            self.phase,
            stats.frames()
        )
        .is_err()
        {
            self.failed = true;
        }
        if self.worker.is_none() {
            self.deadline = Some(now + Duration::from_secs(2));
            let Some(requester) = self.requester.clone() else {
                self.failed = true;
                return;
            };
            let worker_ready = Arc::clone(&self.worker_ready);
            self.worker = Some(thread::spawn(move || {
                thread::sleep(Duration::from_millis(150));
                worker_ready.store(true, Ordering::Release);
                requester.request_frame()
            }));
        }
    }

    fn on_frame(&mut self, now: Instant) -> bool {
        if self.deadline.is_some_and(|at| now >= at) {
            self.failed = true;
            self.phase = 3;
            self.value.set(3);
            return true;
        }
        match self.phase {
            0 if self.worker_ready.load(Ordering::Acquire) => {
                self.phase = 1;
                self.value.set(1);
                for _ in 0..128 {
                    if !self
                        .requester
                        .as_ref()
                        .is_some_and(FrameRequester::request_frame)
                    {
                        self.failed = true;
                    }
                }
                true
            }
            1 => {
                self.phase = 2;
                self.value.set(2);
                true
            }
            _ => false,
        }
    }

    fn next_frame_deadline(&mut self, _now: Instant) -> Option<Instant> {
        self.deadline
    }

    fn should_close(&self) -> bool {
        self.phase >= 2
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        if let Some(worker) = self.worker.take()
            && !matches!(worker.join(), Ok(true))
        {
            self.failed = true;
        }
        self.outcome.set((self.phase, self.failed));
    }
}

fn main() -> anyhow::Result<()> {
    let backend = match std::env::args().nth(1).as_deref() {
        Some("--gpu") => Backend::Gpu,
        Some("--software") => Backend::Software,
        _ => anyhow::bail!("usage: frame_request --gpu|--software"),
    };
    let graph = Reactive::default();
    let value = graph.signal(0);
    let host = ViewHost::new(graph, {
        let value = value.clone();
        move || Element::text(format!("worker phase {}", value.get())).padding(16.0)
    });
    let retained = Rc::new(RefCell::new(None::<FrameRequester>));
    let outcome = Rc::new(Cell::new((0, false)));
    let stats = run_view_with_observer(
        WindowOptions::new(
            format!("Apex FrameRequest/{}", std::process::id()),
            320,
            160,
        ),
        backend,
        Color::rgb(245, 248, 252),
        host,
        Probe {
            value,
            worker_ready: Arc::new(AtomicBool::new(false)),
            requester: None,
            worker: None,
            deadline: None,
            phase: 0,
            failed: false,
            retained: Rc::clone(&retained),
            outcome: Rc::clone(&outcome),
        },
    )
    .map_err(|error| anyhow::anyhow!("{error:#}"))?;
    anyhow::ensure!(
        outcome.get() == (2, false),
        "external wake or callback request was lost"
    );
    anyhow::ensure!(
        stats.frames() >= 3,
        "initial and two changed views must present"
    );
    anyhow::ensure!(
        (backend == Backend::Gpu) == (stats.gpu_submissions() > 0),
        "requested renderer did not present"
    );
    anyhow::ensure!(
        retained
            .borrow()
            .as_ref()
            .is_some_and(|requester| !requester.request_frame()),
        "wake handle kept the application alive"
    );
    writeln!(
        std::io::stdout().lock(),
        "PASS worker-wake callback-request before-deadline closed-weak-handle backend={backend:?}"
    )?;
    Ok(())
}

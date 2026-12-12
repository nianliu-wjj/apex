//! Functional external-action/channel probe; not a performance or pixel test.

use std::cell::{Cell, RefCell};
use std::io::Write;
use std::rc::Rc;
use std::sync::mpsc::{self, SendError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use apex_runtime::{
    Backend, Color, Element, FrameRequester, FrameStats, Owner, Reactive, Signal, ViewHost,
    ViewObserver, Window, WindowOptions, run_view_with_observer,
};

type SendAction = Box<dyn FnOnce(u8) -> Result<(), SendError<u8>> + Send>;

struct Probe {
    action: Signal<u8>,
    channel: Signal<Option<u8>>,
    seen: Rc<RefCell<Vec<u8>>>,
    owner: Rc<Owner>,
    send: Option<SendAction>,
    input: Option<mpsc::Sender<u8>>,
    worker: Option<JoinHandle<bool>>,
    requester: Rc<RefCell<Option<FrameRequester>>>,
    deadline: Option<Instant>,
    failed: bool,
    done: bool,
    outcome: Rc<Cell<bool>>,
}

impl ViewObserver for Probe {
    fn on_frame_requester(&mut self, requester: FrameRequester) {
        self.requester.replace(Some(requester));
    }

    fn on_ready(&mut self, window: &Window) {
        let size = window.physical_size();
        if writeln!(
            std::io::stdout().lock(),
            "ready pid={} scale={} physical={}x{}",
            std::process::id(),
            window.scale_factor(),
            size.width(),
            size.height()
        )
        .is_err()
        {
            self.failed = true;
        }
    }

    fn on_presented(&mut self, backend: Backend, stats: FrameStats, now: Instant) {
        if writeln!(
            std::io::stdout().lock(),
            "present backend={backend:?} frames={} gpu={} action={} channel={:?} fifo={:?}",
            stats.frames(),
            stats.gpu_submissions(),
            self.action.get(),
            self.channel.get(),
            self.seen.borrow()
        )
        .is_err()
        {
            self.failed = true;
        }
        if self.worker.is_none() {
            if self.action.get() != 1 {
                self.failed = true;
            }
            self.deadline = Some(now + Duration::from_secs(2));
            let Some(send) = self.send.take() else {
                self.failed = true;
                return;
            };
            let Some(input) = self.input.take() else {
                self.failed = true;
                return;
            };
            self.worker = Some(thread::spawn(move || {
                thread::sleep(Duration::from_millis(150));
                send(2).is_ok()
                    && input.send(3).is_ok()
                    && input.send(3).is_ok()
                    && input.send(4).is_ok()
            }));
        }
        if self.action.get() == 2 && self.channel.get() == Some(4) {
            self.failed |= *self.seen.borrow() != [3, 3, 4];
            self.owner.dispose();
            self.done = true;
        }
    }

    fn on_frame(&mut self, now: Instant) -> bool {
        if self.deadline.is_some_and(|at| now >= at) {
            self.failed = true;
            self.done = true;
            self.owner.dispose();
        }
        false
    }

    fn next_frame_deadline(&mut self, _now: Instant) -> Option<Instant> {
        self.deadline
    }
    fn should_close(&self) -> bool {
        self.done
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        if let Some(worker) = self.worker.take()
            && !matches!(worker.join(), Ok(true))
        {
            self.failed = true;
        }
        self.outcome.set(self.done && !self.failed);
    }
}

fn main() -> anyhow::Result<()> {
    let backend = match std::env::args().nth(1).as_deref() {
        Some("--gpu") => Backend::Gpu,
        Some("--software") => Backend::Software,
        _ => anyhow::bail!("usage: scoped_channel --gpu|--software"),
    };
    let graph = Reactive::default();
    let owner = Rc::new(Owner::default());
    let action = graph.signal(0u8);
    let channel = graph.signal(None);
    let seen = Rc::new(RefCell::new(Vec::new()));
    graph.effect(&owner, {
        let (channel, seen) = (channel.clone(), Rc::clone(&seen));
        move || {
            if let Some(value) = channel.get() {
                seen.borrow_mut().push(value);
            }
        }
    });
    let mut host = ViewHost::new(graph, {
        let (action, channel) = (action.clone(), channel.clone());
        move || {
            Element::text(format!(
                "action {} / channel {:?}",
                action.get(),
                channel.get()
            ))
            .padding(16.0)
        }
    });
    let before_ready = host.create_ext_action(&owner, {
        let action = action.clone();
        move |value| action.set(value)
    });
    before_ready(1)?;
    let post_ready: SendAction = Box::new(host.create_ext_action(&owner, {
        let action = action.clone();
        move |value| action.set(value)
    }));
    let late_called = Rc::new(Cell::new(false));
    let late: SendAction = Box::new(host.create_ext_action(&owner, {
        let late_called = Rc::clone(&late_called);
        move |_| late_called.set(true)
    }));
    let (input, receiver) = mpsc::channel();
    host.update_signal_from_channel(&owner, channel.clone(), receiver)?;
    let requester = Rc::new(RefCell::new(None));
    let outcome = Rc::new(Cell::new(false));
    let stats = run_view_with_observer(
        WindowOptions::new(
            format!("Apex ScopedChannel/{}", std::process::id()),
            400,
            180,
        ),
        backend,
        Color::rgb(245, 248, 252),
        host,
        Probe {
            action,
            channel,
            seen,
            owner,
            send: Some(post_ready),
            input: Some(input),
            worker: None,
            requester: Rc::clone(&requester),
            deadline: None,
            failed: false,
            done: false,
            outcome: Rc::clone(&outcome),
        },
    )
    .map_err(|error| anyhow::anyhow!("{error:#}"))?;
    anyhow::ensure!(
        outcome.get(),
        "external action/channel functional probe failed"
    );
    anyhow::ensure!(
        stats.frames() >= 2,
        "initial and changed views did not both present"
    );
    anyhow::ensure!(
        (backend == Backend::Gpu) == (stats.gpu_submissions() > 0),
        "renderer selection"
    );
    anyhow::ensure!(
        late(9).is_err() && !late_called.get(),
        "disposed action accepted or ran late payload"
    );
    anyhow::ensure!(
        requester
            .borrow()
            .as_ref()
            .is_some_and(|requester| !requester.request_frame()),
        "window retained after close"
    );
    writeln!(
        std::io::stdout().lock(),
        "PASS scoped-channel pre-ready post-ready fifo-equal scope-dispose closed-sender weak-window backend={backend:?}"
    )?;
    Ok(())
}

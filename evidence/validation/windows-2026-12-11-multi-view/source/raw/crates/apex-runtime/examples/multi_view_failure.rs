//! Native failure cleanup for dynamic ViewHosts. Run each mode in a separate process.

use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;
use std::time::{Duration, Instant};

use apex_runtime::{
    Backend, Color, DispatchError, Element, FrameRequester, FrameStats, MultiWindowControl,
    Reactive, RenderError, Signal, UiError, ViewHost, ViewObserver, WindowOptions,
    run_views_with_observer,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Failure {
    Ready,
    Frame,
    CloseQueue,
}

struct Probe {
    id: u64,
    failure: Failure,
    invalid: Signal<bool>,
    control: MultiWindowControl,
    handles: Rc<RefCell<Vec<(u64, FrameRequester)>>>,
    dropped: Rc<RefCell<Vec<(u64, u64, bool)>>>,
    deadline: Option<Instant>,
    frames: u64,
    opened: bool,
    close: bool,
    injected: bool,
}

impl ViewObserver for Probe {
    fn on_frame_requester(&mut self, requester: FrameRequester) {
        self.handles.borrow_mut().push((self.id, requester));
        self.deadline = Some(Instant::now() + Duration::from_secs(5));
    }

    fn on_frame(&mut self, now: Instant) -> bool {
        if self.id == 2 && self.failure == Failure::Frame {
            self.injected = true;
            self.invalid.set(true);
            true
        } else {
            if self.deadline.is_some_and(|at| at <= now) {
                self.close = true;
            }
            false
        }
    }

    fn on_presented(&mut self, _backend: Backend, stats: FrameStats, now: Instant) {
        self.frames = stats.frames();
        if self.id == 1 && !self.opened {
            self.opened = true;
            if self
                .control
                .open_with_id(2, WindowOptions::new("Apex dynamic failure", 280, 140))
                .is_err()
            {
                self.close = true;
            }
        }
        if self.id == 2 {
            match self.failure {
                Failure::Frame => self.deadline = Some(now),
                Failure::CloseQueue if !self.injected => {
                    // Fill only this event loop's bounded command queue with harmless unknown IDs.
                    // The runtime's subsequent scoped-close request must propagate Full.
                    let mut sent = 0;
                    loop {
                        match self.control.close(u64::MAX) {
                            Ok(()) if sent < 256 => sent += 1,
                            Err(DispatchError::Full) => {
                                self.injected = true;
                                self.close = true;
                                break;
                            }
                            _ => {
                                self.close = true;
                                break;
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn should_close(&self) -> bool {
        self.close
    }

    fn next_frame_deadline(&mut self, _now: Instant) -> Option<Instant> {
        self.deadline
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        let alive = self
            .handles
            .borrow()
            .iter()
            .any(|(id, handle)| *id == self.id && handle.request_frame());
        self.dropped
            .borrow_mut()
            .push((self.id, self.frames, alive));
    }
}

fn main() -> anyhow::Result<()> {
    let arguments = std::env::args().skip(1).collect::<Vec<_>>();
    let (backend, failure) = match arguments.as_slice() {
        [backend, failure] => (
            match backend.as_str() {
                "--gpu" => Backend::Gpu,
                "--software" => Backend::Software,
                _ => anyhow::bail!("expected --gpu or --software"),
            },
            match failure.as_str() {
                "--ready" => Failure::Ready,
                "--frame" => Failure::Frame,
                "--close-queue" => Failure::CloseQueue,
                _ => anyhow::bail!("expected --ready, --frame or --close-queue"),
            },
        ),
        _ => anyhow::bail!(
            "usage: multi_view_failure --gpu|--software --ready|--frame|--close-queue"
        ),
    };
    let handles = Rc::new(RefCell::new(Vec::new()));
    let dropped = Rc::new(RefCell::new(Vec::new()));
    let factory_handles = Rc::clone(&handles);
    let factory_dropped = Rc::clone(&dropped);
    let result = run_views_with_observer(
        vec![(1, WindowOptions::new("Apex failure first", 280, 140))],
        backend,
        Color::rgb(245, 248, 252),
        move |id, control| {
            let graph = Reactive::default();
            let invalid = graph.signal(id == 2 && failure == Failure::Ready);
            let tracked = invalid.clone();
            let host = ViewHost::new(graph, move || {
                if tracked.get() {
                    Element::column([
                        Element::text("first").key("duplicate"),
                        Element::text("second").key("duplicate"),
                    ])
                } else {
                    Element::text(format!("window {id}: ready"))
                }
            });
            (
                host,
                Probe {
                    id,
                    failure,
                    invalid,
                    control,
                    handles: Rc::clone(&factory_handles),
                    dropped: Rc::clone(&factory_dropped),
                    deadline: None,
                    frames: 0,
                    opened: false,
                    close: false,
                    injected: false,
                },
            )
        },
    );
    let expected = match result {
        Err(apex_platform::DesktopError::Callback(RenderError::Ui(UiError::DuplicateKey(key)))) => {
            failure != Failure::CloseQueue && key == "duplicate"
        }
        Err(apex_platform::DesktopError::Callback(RenderError::Dispatch(DispatchError::Full))) => {
            failure == Failure::CloseQueue
        }
        _ => false,
    };
    anyhow::ensure!(expected, "the first native callback error was not returned");
    let dropped = dropped.borrow();
    anyhow::ensure!(
        dropped.len() == 2 && dropped.iter().all(|(_, _, alive)| !alive),
        "failed dynamic initialization or callback leaked a window slot"
    );
    anyhow::ensure!(
        dropped
            .iter()
            .any(|(id, frames, _)| *id == 1 && *frames >= 1),
        "the first actual window was not presented before the dynamic failure"
    );
    anyhow::ensure!(
        handles
            .borrow()
            .iter()
            .all(|(_, handle)| !handle.request_frame()),
        "a retained weak requester still keeps a failed slot alive"
    );
    writeln!(
        std::io::stdout().lock(),
        "PASS actual-dynamic-window failure={failure:?} first-error returned all-slots-dropped weak-closed backend={backend:?}"
    )?;
    Ok(())
}

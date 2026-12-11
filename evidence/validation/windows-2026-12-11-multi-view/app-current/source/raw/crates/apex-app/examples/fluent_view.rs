//! Native Fluent binding: worker locale/replacement, registration race, idle and weak close.

use std::cell::{Cell, RefCell};
use std::io::Write;
use std::rc::Rc;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Sender},
};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use apex_app::{FluentBinding, FluentCatalog, FluentI18n, FluentObserver, Translations};
use apex_runtime::{
    Backend, Color, Element, FrameRequester, FrameStats, Reactive, Signal, Ui, ViewHost,
    ViewObserver, Window, WindowOptions, run_view_with_observer,
};

fn catalog(updated: bool) -> FluentCatalog {
    let mut inputs = Translations::new();
    assert!(inputs.add("en", "title = English\n").is_ok());
    assert!(
        inputs
            .add(
                "fr",
                if updated {
                    "title = Updated Français\n"
                } else {
                    "title = Français\n"
                }
            )
            .is_ok()
    );
    match inputs.build() {
        Ok(catalog) => catalog,
        Err(errors) => unreachable!("{errors:?}"),
    }
}

enum Command {
    Locale,
    Replace,
    Idle,
    Stop,
}

struct Probe {
    binding: FluentObserver,
    i18n: FluentI18n,
    status: Signal<u8>,
    label: Rc<RefCell<String>>,
    retained: Rc<RefCell<Option<FrameRequester>>>,
    requester: Option<FrameRequester>,
    worker: Option<JoinHandle<bool>>,
    commands: Option<Sender<Command>>,
    done: Arc<AtomicBool>,
    deadline: Option<Instant>,
    register_race: bool,
    phase: u8,
    idle_base: Option<u64>,
    idle_callbacks: usize,
    finished: bool,
    failed: bool,
    outcome: Rc<Cell<(u8, bool, usize)>>,
}

impl Probe {
    fn start_worker(&mut self) {
        let Some(requester) = self.requester.clone() else {
            self.failed = true;
            return;
        };
        let (sender, receiver) = mpsc::channel();
        let i18n = self.i18n.clone();
        let done = Arc::clone(&self.done);
        self.commands = Some(sender);
        self.worker = Some(thread::spawn(move || {
            while let Ok(command) = receiver.recv() {
                match command {
                    Command::Locale => {
                        if !i18n.set_locale(&["fr"]) {
                            return false;
                        }
                    }
                    Command::Replace => {
                        if !i18n.replace_catalog(catalog(true)) {
                            return false;
                        }
                    }
                    Command::Idle => {
                        let revision = i18n.revision();
                        if !i18n.set_locale(&["FR"])
                            || i18n.set_locale(&["invalid!", "de"])
                            || i18n.replace_catalog(catalog(true))
                            || i18n.revision() != revision
                        {
                            return false;
                        }
                        // No core wake should occur. One explicit completion
                        // request ends this finite observation window; it is not a poll.
                        thread::sleep(Duration::from_millis(200));
                        done.store(true, Ordering::Release);
                        return requester.request_frame();
                    }
                    Command::Stop => return false,
                }
            }
            false
        }));
    }

    fn send(&mut self, command: Command) {
        if self
            .commands
            .as_ref()
            .is_none_or(|sender| sender.send(command).is_err())
        {
            self.failed = true;
        }
    }
}

impl ViewObserver for Probe {
    fn on_view_layout(&mut self, _window: &Window, ui: &Ui) {
        let label = ui.find_by_key("title").and_then(|id| ui.label(id));
        if let Some(label) = label {
            self.label.replace(label.to_owned());
        } else {
            self.failed = true;
        }
    }

    fn on_frame_requester(&mut self, requester: FrameRequester) {
        self.retained.replace(Some(requester.clone()));
        self.requester = Some(requester.clone());
        // The subscription already exists, but its native requester does not.
        // Compensation must see this revision after installing the weak handle.
        if self.register_race && !self.i18n.set_locale(&["fr"]) {
            self.failed = true;
        }
        self.binding.on_frame_requester(requester);
    }

    fn on_frame(&mut self, now: Instant) -> bool {
        if self.idle_base.is_some() {
            self.idle_callbacks += 1;
        }
        let changed = self.binding.on_frame(now);
        if self.deadline.is_some_and(|at| now >= at) {
            self.failed = true;
            self.finished = true;
            self.status.set(u8::MAX);
            return true;
        }
        if self.done.load(Ordering::Acquire) {
            self.finished = true;
            self.status.set(3);
            return true;
        }
        if self.register_race && self.phase == 0 {
            // Paint a distinct ready status so the compensated signal update
            // is presented before the next worker mutation starts.
            self.status.set(1);
            return true;
        }
        if changed {
            self.status.set(self.phase.min(2));
        }
        changed
    }

    fn on_presented(&mut self, backend: Backend, stats: FrameStats, now: Instant) {
        if self.deadline.is_none() {
            self.deadline = Some(now + Duration::from_secs(5));
        }
        let label = self.label.borrow().clone();
        if writeln!(
            std::io::stdout().lock(),
            "present phase={} label={label:?} frames={} backend={backend:?} gpu={}",
            self.phase,
            stats.frames(),
            stats.gpu_submissions()
        )
        .is_err()
        {
            self.failed = true;
        }
        match self.phase {
            0 if (!self.register_race || self.status.get() == 1)
                && label
                    == if self.register_race {
                        "Français"
                    } else {
                        "English"
                    } =>
            {
                self.start_worker();
                if self.register_race {
                    self.phase = 2;
                    self.send(Command::Replace);
                } else {
                    self.phase = 1;
                    self.send(Command::Locale);
                }
            }
            1 if label == "Français" => {
                self.phase = 2;
                self.send(Command::Replace);
            }
            2 if label == "Updated Français" => {
                self.idle_base = Some(stats.frames());
                self.phase = 3;
                self.send(Command::Idle);
            }
            3 if self.finished => {
                if label != "Updated Français"
                    || self.idle_callbacks != 1
                    || self.idle_base != Some(stats.frames() - 1)
                {
                    self.failed = true;
                }
                self.phase = 4;
            }
            _ => {}
        }
    }

    fn next_frame_deadline(&mut self, _now: Instant) -> Option<Instant> {
        self.deadline
    }
    fn should_close(&self) -> bool {
        self.finished || self.failed
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        // Also unblock recv when rendering or the watchdog ends early.
        if let Some(commands) = self.commands.take() {
            let _ = commands.send(Command::Stop);
        }
        if let Some(worker) = self.worker.take()
            && !matches!(worker.join(), Ok(true))
        {
            self.failed = true;
        }
        self.outcome
            .set((self.phase, self.failed, self.idle_callbacks));
    }
}

fn main() -> anyhow::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    anyhow::ensure!(
        matches!(args.len(), 1 | 2) && (args.len() == 1 || args[1] == "--register-race"),
        "usage: fluent_view --gpu|--software [--register-race]"
    );
    let backend = match args[0].as_str() {
        "--gpu" => Backend::Gpu,
        "--software" => Backend::Software,
        _ => anyhow::bail!("usage: fluent_view --gpu|--software [--register-race]"),
    };
    let register_race = args.iter().any(|arg| arg == "--register-race");
    let graph = Reactive::default();
    let status = graph.signal(0u8);
    let i18n = FluentI18n::new(catalog(false), &["en"]);
    let binding = FluentBinding::new(i18n.clone(), &graph);
    let observer = binding.observer();
    let label = Rc::new(RefCell::new(String::new()));
    let retained = Rc::new(RefCell::new(None::<FrameRequester>));
    let outcome = Rc::new(Cell::new((0, false, 0)));
    let message = binding.message("title");
    let host = ViewHost::new(graph, {
        let status = status.clone();
        move || {
            let text = message.to_string();
            let progress = match status.get() {
                0 => "Starting",
                1 => "Ready",
                2 => "Updated",
                3 => "Complete",
                _ => "Timed out",
            };
            Element::column([
                Element::text(text).key("title").font_size(24.0),
                Element::text(progress),
            ])
            .padding(24.0)
        }
    });
    let stats = run_view_with_observer(
        WindowOptions::new(
            format!("Apex FluentBinding/{register_race}/{}", std::process::id()),
            480,
            200,
        ),
        backend,
        Color::rgb(245, 248, 252),
        host,
        Probe {
            binding: observer,
            i18n: i18n.clone(),
            status,
            label: Rc::clone(&label),
            retained: Rc::clone(&retained),
            requester: None,
            worker: None,
            commands: None,
            done: Arc::new(AtomicBool::new(false)),
            deadline: None,
            register_race,
            phase: 0,
            idle_base: None,
            idle_callbacks: 0,
            finished: false,
            failed: false,
            outcome: Rc::clone(&outcome),
        },
    )
    .map_err(|error| anyhow::anyhow!("{error:#}"))?;
    anyhow::ensure!(
        outcome.get() == (4, false, 1),
        "locale/replacement/race/idle acceptance failed: {:?}",
        outcome.get()
    );
    // Registration compensation can update the title before the first presentation.
    let expected_frames = if register_race { 3 } else { 4 };
    anyhow::ensure!(
        stats.frames() >= expected_frames,
        "changed labels were not presented"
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
        "weak requester kept closed window alive"
    );
    anyhow::ensure!(
        i18n.set_locale(&["en"]),
        "shared core stopped after observer closure"
    );
    anyhow::ensure!(
        binding.message("title").to_string() == "English",
        "retained binding stopped formatting after closure"
    );
    writeln!(
        std::io::stdout().lock(),
        "PASS tracked-message worker-locale worker-replacement register-race={register_race} idle-200ms closed-weak-handle backend={backend:?}"
    )?;
    Ok(())
}

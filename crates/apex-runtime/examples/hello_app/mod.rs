use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail, ensure};
use apex_runtime::{
    AppEvent, Backend, Color, ElementState, Event, FrameStats, HeadlessWindow, Key, MouseButton,
    NamedKey, PhysicalSize, WindowContext, WindowOptions,
};

const BLUE: Color = Color {
    red: 45,
    green: 89,
    blue: 168,
};
const GOLD: Color = Color {
    red: 220,
    green: 151,
    blue: 60,
};

pub(crate) fn run(args: impl Iterator<Item = String>) -> Result<()> {
    let mut backend = Backend::Auto;
    let mut idle = false;
    for arg in args {
        match arg.as_str() {
            "--gpu" => backend = Backend::Gpu,
            "--software" => backend = Backend::Software,
            "--headless" => return headless(),
            "--idle-check" => idle = true,
            _ => bail!("Unknown hello argument: {arg}"),
        }
    }
    let mut app = Hello {
        start: Instant::now(),
        first_frame: None,
        timer: None,
        presented: Arc::new(Mutex::new(FrameStats::default())),
        idle,
        color: BLUE,
    };
    let stats = apex_runtime::run(
        WindowOptions::new("Apex · Space / click to change color", 640, 400),
        backend,
        BLUE,
        |context, event| app.event(context, event),
    )
    .map_err(|error| anyhow::anyhow!("Run Apex hello on the desktop: {error:?}"))?;
    if idle {
        app.first_frame.context("No desktop frame was presented")?;
        let timer = app.timer.context("Idle check did not start")?;
        let baseline = timer
            .join()
            .map_err(|_| anyhow::anyhow!("Idle check timer panicked"))?
            .context("Idle check failed")?;
        ensure!(
            stats == baseline,
            "Expected zero frames and submissions during the 10 s idle interval: {baseline:?} -> {stats:?}"
        );
    }
    apex_log::info!(
        target: "apex.example.hello",
        frames = stats.frames(),
        gpu_submissions = stats.gpu_submissions(),
        idle_check = idle,
        "Apex hello closed"
    );
    Ok(())
}

struct Hello {
    start: Instant,
    first_frame: Option<FrameStats>,
    timer: Option<thread::JoinHandle<Result<FrameStats>>>,
    presented: Arc<Mutex<FrameStats>>,
    idle: bool,
    color: Color,
}

impl Hello {
    fn event(&mut self, context: &mut WindowContext<'_>, event: AppEvent) {
        match event {
            AppEvent::Ready => {
                apex_log::info!(
                    target: "apex.example.hello",
                    scale = context.window().scale_factor(),
                    size = ?context.window().physical_size(),
                    "Apex window ready"
                );
            }
            AppEvent::Presented(backend, stats) => {
                if let Ok(mut latest) = self.presented.lock() {
                    *latest = stats;
                }
                if self.first_frame.is_some() {
                    return;
                }
                self.first_frame = Some(stats);
                apex_log::info!(
                    target: "apex.example.hello",
                    backend = ?backend,
                    startup_ms = self.start.elapsed().as_millis(),
                    "Apex first frame presented"
                );
                if self.idle {
                    let dispatcher = context.dispatcher().clone();
                    let presented = Arc::clone(&self.presented);
                    self.timer = Some(thread::spawn(move || {
                        // Some compositors request a second frame while mapping the window.
                        thread::sleep(Duration::from_secs(1));
                        let baseline = *presented
                            .lock()
                            .map_err(|_| anyhow::anyhow!("Frame counters lock poisoned"))?;
                        thread::sleep(Duration::from_secs(10));
                        dispatcher
                            .request_close()
                            .context("Close the window after the idle interval")?;
                        Ok(baseline)
                    }));
                }
            }
            AppEvent::Window(Event::Keyboard(key))
                if key.state == ElementState::Pressed && !key.repeat =>
            {
                match key.logical_key {
                    Key::Named(NamedKey::Escape) => {
                        if let Err(error) = context.dispatcher().request_close() {
                            apex_log::warn!(
                                target: "apex.example.hello",
                                error = %error,
                                "Could not close Apex hello"
                            );
                        }
                    }
                    Key::Named(NamedKey::Space) => self.toggle(context),
                    // Unbound keys leave the demo unchanged.
                    _ => {}
                }
            }
            AppEvent::Window(Event::PointerButton(MouseButton::Left, ElementState::Pressed)) => {
                self.toggle(context)
            }
            // Other notifications do not change the demo state.
            _ => {}
        }
    }

    fn toggle(&mut self, context: &mut WindowContext<'_>) {
        self.color = if self.color == BLUE { GOLD } else { BLUE };
        context.set_background(self.color);
    }
}

fn headless() -> Result<()> {
    let start = Instant::now();
    let mut window = HeadlessWindow::new(
        PhysicalSize {
            width: 3,
            height: 2,
        },
        BLUE,
    );
    ensure!(
        window.render().context("Render the headless first frame")?,
        "Expected a first frame"
    );
    ensure!(
        window.pixels() == [BLUE.rgb32(); 6],
        "Unexpected headless pixels"
    );
    ensure!(
        !window.render().context("Check for pending headless work")?,
        "Idle headless window rendered again"
    );
    apex_log::info!(
        target: "apex.example.hello",
        startup_us = start.elapsed().as_micros(),
        stats = ?window.stats(),
        "Apex headless frame rendered"
    );
    Ok(())
}

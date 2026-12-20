//! Apex `hello` 示例的无头/桌面运行器：演示首帧呈现、空闲检查与长稳 soak。

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail, ensure};
use apex::runtime::{
    AppEvent, Backend, Color, ElementState, Event, FrameStats, HeadlessWindow, Key, MouseButton,
    NamedKey, PhysicalSize, WindowContext, WindowOptions,
};

const BLUE: Color = Color::rgb(45, 89, 168);
const GOLD: Color = Color::rgb(220, 151, 60);

pub(crate) fn run(args: impl Iterator<Item = String>) -> Result<()> {
    let mut backend = Backend::Auto;
    let mut idle = false;
    let mut soak_seconds: Option<u64> = None;
    for arg in args {
        match arg.as_str() {
            "--gpu" => backend = Backend::Gpu,
            "--software" => backend = Backend::Software,
            "--headless" => return headless(),
            "--idle-check" => idle = true,
            other => {
                if let Some(raw) = other.strip_prefix("--soak-seconds=") {
                    let parsed: u64 = raw.parse().context("invalid --soak-seconds")?;
                    ensure!(parsed > 0, "--soak-seconds must be greater than zero");
                    soak_seconds = Some(parsed);
                } else {
                    bail!("Unknown hello argument: {arg}");
                }
            }
        }
    }
    let mut app = Hello {
        start: Instant::now(),
        first_frame: None,
        ready_at: None,
        timer: None,
        presented: Arc::new(Mutex::new(FrameStats::default())),
        idle,
        soak_seconds,
        soak_timer_started: false,
        color: BLUE,
    };
    let stats = apex::runtime::run(
        WindowOptions::new("Apex · Space / click to change color", 640, 400),
        backend,
        BLUE,
        |context, event| app.event(context, event),
    )
    .map_err(|error| anyhow::anyhow!("Run Apex hello on the desktop: {error:?}"))?;
    if idle || soak_seconds.is_some() {
        app.first_frame.context("No desktop frame was presented")?;
        let timer = app.timer.context("Lifecycle timer did not start")?;
        let baseline = timer
            .join()
            .map_err(|_| anyhow::anyhow!("Lifecycle timer panicked"))?
            .context("Lifecycle timer failed")?;
        if idle {
            ensure!(
                stats == baseline,
                "Expected zero frames and submissions during the 10 s idle interval: {baseline:?} -> {stats:?}"
            );
        }
    }
    apex::log::info!(
        target: "apex.example.hello",
        frames = stats.frames(),
        gpu_submissions = stats.gpu_submissions(),
        idle_check = idle,
        soak_seconds = soak_seconds.unwrap_or(0),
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
    soak_seconds: Option<u64>,
    soak_timer_started: bool,
    color: Color,
    /// 窗口就绪（presenter 已创建）的时刻，用于拆分启动耗时。
    ready_at: Option<Instant>,
}

impl Hello {
    fn event(&mut self, context: &mut WindowContext<'_>, event: AppEvent) {
        match event {
            AppEvent::Ready => {
                self.ready_at = Some(Instant::now());
                apex::log::info!(
                    target: "apex.example.hello",
                    scale = context.window().scale_factor(),
                    size = ?context.window().physical_size(),
                    "Apex window ready"
                );
            }
            AppEvent::Presented(backend, stats, _) => {
                if let Ok(mut latest) = self.presented.lock() {
                    *latest = stats;
                }
                if self.first_frame.is_some() {
                    return;
                }
                self.first_frame = Some(stats);
                apex::log::info!(
                    target: "apex.example.hello",
                    backend = ?backend,
                    startup_ms = self.start.elapsed().as_millis(),
                    since_ready_ms = self.ready_at.map_or(0, |ready| ready.elapsed().as_millis()),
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
                } else if let Some(seconds) = self.soak_seconds
                    && !self.soak_timer_started
                {
                    self.soak_timer_started = true;
                    let dispatcher = context.dispatcher().clone();
                    let presented = Arc::clone(&self.presented);
                    self.timer = Some(thread::spawn(move || {
                        thread::sleep(Duration::from_secs(seconds));
                        let snapshot = *presented
                            .lock()
                            .map_err(|_| anyhow::anyhow!("Frame counters lock poisoned"))?;
                        dispatcher
                            .request_close()
                            .context("Close the window after the soak interval")?;
                        Ok(snapshot)
                    }));
                }
            }
            AppEvent::Window(Event::Keyboard(key))
                if key.state == ElementState::Pressed && !key.repeat =>
            {
                match key.logical_key {
                    Key::Named(NamedKey::Escape) => {
                        if let Err(error) = context.dispatcher().request_close() {
                            apex::log::warn!(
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
    let mut window = HeadlessWindow::new(PhysicalSize::new(3, 2), BLUE);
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
    apex::log::info!(
        target: "apex.example.hello",
        startup_us = start.elapsed().as_micros(),
        stats = ?window.stats(),
        "Apex headless frame rendered"
    );
    Ok(())
}

//! Spring and delayed keyframes presented with one-shot frame requests.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use anyhow::{Context, bail, ensure};
use apex_runtime::{
    AppEvent, Backend, Clock, Color, Easing, Fill, Node, NodeId, Player, Quad, RealClock, Rect,
    RenderError, Spring, Timeline, Track, UiError, WindowContext, WindowOptions, run_with,
};

fn main() -> anyhow::Result<()> {
    let _ = apex_log::init(apex_log::Config::new().with_level(apex_log::Level::Info));
    let mut backend = Backend::Auto;
    let (mut idle, mut reduced) = (false, false);
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--software" => backend = Backend::Software,
            "--gpu" => backend = Backend::Gpu,
            "--idle-check" => idle = true,
            "--reduced-motion" => reduced = true,
            _ => bail!("Unknown animation argument: {arg}"),
        }
    }
    let mut demo = Demo::new(idle, reduced)?;
    let stats = run_with(
        WindowOptions::new("Apex · Spring timeline", 420, 160),
        backend,
        Color::rgb(22, 30, 45),
        |context, event| demo.event(context, event),
    )
    .map_err(|error| anyhow::anyhow!("{error:#}"))?;
    if idle {
        let baseline = demo
            .timer
            .context("Animation did not reach its final frame")?
            .join()
            .map_err(|_| anyhow::anyhow!("Animation observation thread panicked"))??;
        ensure!(demo.ticks > 0 || reduced, "No scheduled frame ran");
        ensure!(
            stats.frames() == baseline,
            "Unexpected frame after animation settled: {baseline} -> {}",
            stats.frames()
        );
    }
    apex_log::info!(
        target: "apex.example.animation",
        frames = stats.frames(),
        ticks = demo.ticks,
        reduced = reduced,
        idle = idle,
        "Apex animation closed"
    );
    Ok(())
}

struct Demo {
    player: Player,
    card: Option<NodeId>,
    started: bool,
    ticks: u64,
    idle: bool,
    reduced: bool,
    frames: Arc<AtomicU64>,
    timer: Option<JoinHandle<anyhow::Result<u64>>>,
}

impl Demo {
    fn new(idle: bool, reduced: bool) -> anyhow::Result<Self> {
        let spring = Spring::new(15.0, 0.48, 1.0)?;
        let timeline = Timeline::new([
            Track::new(
                Duration::ZERO,
                [(Duration::ZERO, 24.0), (Duration::from_millis(900), 280.0)],
                Easing::Spring(spring),
            )?,
            Track::new(
                Duration::from_millis(160),
                [(Duration::ZERO, 28.0), (Duration::from_millis(600), 82.0)],
                Easing::Smooth,
            )?,
        ]);
        let end = timeline.duration();
        let mut player = Player::new(timeline);
        if reduced {
            player.seek(RealClock.now(), end);
        }
        Ok(Self {
            player,
            card: None,
            started: false,
            ticks: 0,
            idle,
            reduced,
            frames: Arc::default(),
            timer: None,
        })
    }

    fn event(
        &mut self,
        context: &mut WindowContext<'_>,
        event: AppEvent,
    ) -> Result<(), RenderError> {
        match event {
            AppEvent::Ready => self.paint(context)?,
            AppEvent::Frame(now) => {
                self.ticks += 1;
                self.player.tick(now);
                self.paint(context)?;
                if self.player.is_running() {
                    // shortcut: use a 16 ms deadline, until the platform exposes display timing.
                    context.schedule_frame_at(now.checked_add(Duration::from_millis(16)));
                }
            }
            AppEvent::Presented(backend, stats) => {
                self.frames.store(stats.frames(), Ordering::Relaxed);
                if !self.started {
                    self.started = true;
                    apex_log::info!(
                        target: "apex.example.animation",
                        backend = ?backend,
                        dpi = context.window().scale_factor(),
                        "Apex animation first frame"
                    );
                    if !self.reduced {
                        let now = RealClock.now();
                        self.player.play(now);
                        context.schedule_frame_at(Some(now));
                    }
                }
                if self.idle && !self.player.is_running() && self.timer.is_none() {
                    let frames = Arc::clone(&self.frames);
                    let dispatcher = context.dispatcher().clone();
                    self.timer = Some(thread::spawn(move || {
                        thread::sleep(Duration::from_secs(1));
                        let baseline = frames.load(Ordering::Relaxed);
                        thread::sleep(Duration::from_secs(2));
                        dispatcher
                            .request_close()
                            .context("Close after settled interval")?;
                        Ok(baseline)
                    }));
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn paint(&mut self, context: &mut WindowContext<'_>) -> Result<(), RenderError> {
        let (Some(x), Some(y)) = (self.player.sample(0), self.player.sample(1)) else {
            return Ok(());
        };
        let Some(bounds) = Rect::from_xywh(x, y, 86.0, 48.0) else {
            return Ok(());
        };
        let quad = Quad::new(bounds, Fill::Solid(Color::rgb(125, 209, 158).into())).rounded(12.0);
        let node = Node {
            draw: Some(quad.into()),
            ..Node::default()
        };
        context
            .update_scene(|scene| {
                if let Some(id) = self.card {
                    scene.update(id, node)
                } else {
                    scene.insert(None, node).map(|id| self.card = Some(id))
                }
            })
            .map_err(UiError::from)?;
        Ok(())
    }
}

use anyhow::{Context, Result, bail, ensure};
use apex_core::Point;
use apex_platform::ScrollDelta;
use apex_runtime::{
    AppEvent, Backend, Color, Event, HeadlessWindow, Node, PhysicalSize, Rect, Scene, WindowOptions,
};
use apex_text::{TextStyle, TextSystem};

const SIZE: PhysicalSize = PhysicalSize {
    width: 520,
    height: 260,
};
const BG: Color = Color {
    red: 23,
    green: 30,
    blue: 48,
};
const FG: Color = Color {
    red: 232,
    green: 239,
    blue: 250,
};
const ROW_HEIGHT: f64 = 64.0;
const COUNT: usize = 24;

pub(crate) fn run(arg: Option<&str>) -> Result<()> {
    let backend = match arg {
        None => Backend::Auto,
        Some("--software") => Backend::Software,
        Some("--gpu") => Backend::Gpu,
        Some("--headless") => return check_scroll(),
        Some(value) => bail!("Unknown text_scroll argument: {value}"),
    };
    let mut demo = Demo::new();
    let mut error = None;
    apex_runtime::run(
        WindowOptions::new(
            "Apex - Scroll text with the mouse wheel",
            SIZE.width,
            SIZE.height,
        ),
        backend,
        BG,
        |ctx, event| {
            let size = ctx.window().physical_size();
            let scale = ctx.window().scale_factor();
            let end = (COUNT as f64 * ROW_HEIGHT - f64::from(size.height) / scale).max(0.0);
            match event {
                AppEvent::Ready
                | AppEvent::Window(Event::Resized(_) | Event::ScaleFactorChanged(_)) => {
                    demo.offset = demo.offset.min(end);
                }
                AppEvent::Window(Event::Scroll(delta)) => {
                    let distance = match delta {
                        ScrollDelta::Lines(point) => point.y * 24.0,
                        ScrollDelta::Pixels(point) => point.y,
                    };
                    let before = demo.offset;
                    demo.offset = (before - distance).clamp(0.0, end);
                    if demo.offset == before {
                        return;
                    }
                }
                _ => return,
            }
            if size.is_drawable() {
                match demo.scene(size, scale) {
                    Ok(scene) => *ctx.scene_mut() = scene,
                    Err(failure) => {
                        error = Some(failure);
                        if let Err(failure) = ctx.dispatcher().request_close() {
                            apex_log::error!(
                                target: "apex.example.text_scroll",
                                error = %failure,
                                "Close invalid text example"
                            );
                        }
                    }
                }
            }
        },
    )
    .map_err(|error| anyhow::anyhow!("Run text example: {error:?}"))?;
    error.map_or(Ok(()), Err)
}

struct Demo {
    text: TextSystem,
    labels: [String; COUNT],
    offset: f64,
}

impl Demo {
    fn new() -> Self {
        Self {
            text: TextSystem::new(),
            labels: std::array::from_fn(|i| {
                format!(
                    "{:02}  Apex UI: wrapped paragraphs retain their shape while scrolling.\n\u{0645}\u{0631}\u{062d}\u{0628}\u{0627}  |  \u{4f60}\u{597d}",
                    i + 1
                )
            }),
            offset: 0.0,
        }
    }

    fn scene(&mut self, size: PhysicalSize, scale: f64) -> Result<Scene> {
        let width = f64::from(size.width) / scale;
        let height = f64::from(size.height) / scale;
        let mut scene = Scene::default();
        // shortcut: rebuild this small example's visible list until the reconciler is integrated.
        for (row, label) in self.labels.iter().enumerate() {
            let top = row as f64 * ROW_HEIGHT - self.offset;
            if top + ROW_HEIGHT <= 0.0 || top >= height {
                continue;
            }
            let clip = Rect::from_xywh(0.0, top as f32, width as f32, ROW_HEIGHT as f32)
                .context("Row clip")?;
            let parent = scene.insert(
                None,
                Node {
                    clip: Some(clip),
                    ..Node::default()
                },
            )?;
            let paragraph = self.text.shape(
                label,
                TextStyle::default(),
                Some((width as f32 - 32.0).max(0.0)),
            )?;
            for glyph in self.text.paint(
                &paragraph,
                Point {
                    x: 16.0,
                    y: top + 9.0,
                },
                scale,
                FG.into(),
            )? {
                scene.insert(
                    Some(parent),
                    Node {
                        draw: Some(glyph.into()),
                        ..Node::default()
                    },
                )?;
            }
        }
        Ok(scene)
    }
}

fn check_scroll() -> Result<()> {
    let mut demo = Demo::new();
    let mut window = HeadlessWindow::new(SIZE, BG);
    *window.scene_mut() = demo.scene(SIZE, 1.0)?;
    ensure!(
        window.render()? && !window.render()?,
        "First frame or idle check failed"
    );
    let first = window.pixels().to_vec();
    ensure!(
        first.iter().any(|pixel| *pixel != 0x00171e30),
        "No text pixels"
    );
    for step in 1..=96 {
        demo.offset = f64::from(step) * 12.0;
        *window.scene_mut() = demo.scene(SIZE, 1.0)?;
        ensure!(
            window.render()? && !window.render()?,
            "Scroll frame or idle check failed"
        );
        if step == 1 {
            ensure!(
                window.pixels() != first,
                "Scrolling did not change any pixels"
            );
        }
    }
    let stats = demo.text.stats();
    ensure!(
        stats.shape_hits > 9 * stats.shape_misses,
        "Shape hit rate did not exceed 90%: {stats:?}"
    );
    ensure!(
        stats.glyph_hits > 9 * stats.glyph_misses,
        "Glyph hit rate did not exceed 90%: {stats:?}"
    );
    apex_log::info!(
        target: "apex.example.text_scroll",
        stats = ?stats,
        frames = window.stats().frames(),
        "Text scroll verification passed"
    );
    Ok(())
}

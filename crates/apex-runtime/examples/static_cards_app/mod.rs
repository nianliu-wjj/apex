use anyhow::{Context, Result, bail, ensure};
use apex_runtime::{
    AppEvent, Backend, Color, Event, Fill, HeadlessWindow, Node, NodeId, PhysicalSize, Quad, Rect,
    Rgba, Scene, WindowOptions,
};

const WIDTH: u32 = 1280;
const HEIGHT: u32 = 720;
const BACKGROUND: Color = Color {
    red: 245,
    green: 246,
    blue: 250,
};
const ACCENT: Color = Color {
    red: 33,
    green: 98,
    blue: 185,
};

pub(crate) fn run(args: impl Iterator<Item = String>) -> Result<()> {
    let mut backend = Backend::Auto;
    let mut check = false;
    let (scene, card, first) = cards()?;
    for arg in args {
        match arg.as_str() {
            "--gpu" => backend = Backend::Gpu,
            "--software" => backend = Backend::Software,
            "--headless" => return headless(scene),
            "--check-gpu" => {
                backend = Backend::Gpu;
                check = true;
            }
            _ => bail!("Unknown static_cards argument: {arg}"),
        }
    }
    let mut initial = Some(scene);
    let mut checked = false;
    let mut failure = None;
    apex_runtime::run(
        WindowOptions::new("Apex · 100 retained cards", WIDTH, HEIGHT),
        backend,
        BACKGROUND,
        |context, event| match event {
            AppEvent::Ready => {
                if let Some(scene) = initial.take() {
                    *context.scene_mut() = scene;
                }
            }
            AppEvent::Presented(backend, stats) => {
                tracing::info!(?backend, ?stats, size = ?context.window().physical_size(), "Card frame presented");
                if check && stats.frames() == 1 {
                    if let Err(error) = context.scene_mut().update(card, first.clone()) {
                        failure = Some(error.into());
                    }
                } else if check && !checked {
                    checked = stats.last_gpu_frame().is_some_and(|frame| {
                        frame.draw_calls == 2 && frame.instance_upload_bytes == 80
                    });
                    if !checked {
                        failure = Some(anyhow::anyhow!("Expected two batches and one instance update, got {stats:?}"));
                    }
                    if let Err(error) = context.dispatcher().request_close() {
                        failure = Some(error.into());
                    }
                }
            }
            AppEvent::Window(Event::Keyboard(key))
                if key.logical_key == apex_runtime::Key::Named(apex_runtime::NamedKey::Escape) =>
            {
                if let Err(error) = context.dispatcher().request_close() {
                    failure = Some(error.into());
                }
            }
            _ => {}
        },
    )
    .map_err(|error| anyhow::anyhow!("Run static cards: {error:?}"))?;
    if let Some(error) = failure {
        return Err(error);
    }
    ensure!(!check || checked, "GPU update was not presented");
    Ok(())
}

fn cards() -> Result<(Scene, NodeId, Node)> {
    let mut scene = Scene::default();
    let mut first = None;
    for y in 0..10 {
        for x in 0..10 {
            let (left, top) = (16.0 + x as f32 * 126.0, 16.0 + y as f32 * 70.0);
            let bounds = Rect::from_xywh(left, top, 112.0, 54.0).context("Card bounds")?;
            let shadow = Rect::from_xywh(left, top + 3.0, 112.0, 54.0).context("Shadow bounds")?;
            scene.insert(
                None,
                Node {
                    draw: Some(
                        Quad::new(
                            shadow,
                            Fill::Solid(Rgba {
                                color: Color::default(),
                                alpha: 46,
                            }),
                        )
                        .rounded(10.0)
                        .feathered(6.0)
                        .into(),
                    ),
                    ..Node::default()
                },
            )?;
            let color = Color {
                red: 66 + x as u8 * 16,
                green: 90 + y as u8 * 12,
                blue: 191,
            };
            let id = scene.insert(
                None,
                Node {
                    draw: Some(
                        Quad::new(
                            bounds,
                            Fill::Vertical {
                                top: color.into(),
                                bottom: ACCENT.into(),
                            },
                        )
                        .rounded(10.0)
                        .into(),
                    ),
                    layer: 1,
                    ..Node::default()
                },
            )?;
            first.get_or_insert((
                id,
                Node {
                    draw: Some(
                        Quad::new(bounds, Fill::Solid(ACCENT.into()))
                            .rounded(10.0)
                            .into(),
                    ),
                    layer: 1,
                    ..Node::default()
                },
            ));
        }
    }
    let (id, update) = first.context("No cards generated")?;
    Ok((scene, id, update))
}

fn headless(scene: Scene) -> Result<()> {
    let mut window = HeadlessWindow::new(
        PhysicalSize {
            width: WIDTH,
            height: HEIGHT,
        },
        BACKGROUND,
    );
    *window.scene_mut() = scene;
    ensure!(
        window.render()? && !window.render()?,
        "Retained headless frame did not settle"
    );
    ensure!(
        window.pixels()[25 * WIDTH as usize + 40] != BACKGROUND.rgb32(),
        "Card not visible"
    );
    tracing::info!(stats = ?window.stats(), "100 cards rasterized without a display");
    Ok(())
}

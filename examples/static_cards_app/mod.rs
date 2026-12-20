//! 静态卡片基准示例：1080p 场景构建、逐帧遥测与软件光栅性能采样。

use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};
use apex::runtime::{
    AppEvent, Backend, Color, Event, Fill, FrameStats, HeadlessWindow, Node, NodeId, PhysicalSize,
    Quad, Rect, Rgba, Scene, WindowOptions,
};

const WIDTH: u32 = 1280;
const HEIGHT: u32 = 720;
const BENCH_SIZE: PhysicalSize = PhysicalSize::new(1920, 1080);
/// 基准预热帧数：首帧要上传纹理与实例，不计入采样。
#[cfg(feature = "gpu")]
const WARMUP: u64 = 12;
const SAMPLES: usize = 150;
const BACKGROUND: Color = Color::rgb(245, 246, 250);
const ACCENT: Color = Color::rgb(33, 98, 185);

pub(crate) fn run(args: impl Iterator<Item = String>) -> Result<()> {
    let mut backend = Backend::Auto;
    let mut check = false;
    let mut bench = false;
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
            "--bench-gpu" => {
                backend = Backend::Gpu;
                bench = true;
            }
            _ => bail!("Unknown static_cards argument: {arg}"),
        }
    }
    ensure!(
        !bench || backend == Backend::Gpu && !check,
        "Benchmark requires GPU and cannot be combined with --check-gpu"
    );
    let mut samples = Vec::with_capacity(SAMPLES);
    let options = WindowOptions::new("Apex \u{00b7} 100 retained cards", WIDTH, HEIGHT)
        .with_decorations(!bench);
    let mut initial = Some(scene);
    let mut checked = false;
    let mut failure = None;
    apex::runtime::run(options, backend, BACKGROUND, |context, event| match event {
        AppEvent::Ready => {
            if let Some(scene) = initial.take() {
                *context.scene_mut() = scene;
            }
        }
        AppEvent::Presented(backend, stats, _) => {
            if bench {
                if samples.len() < SAMPLES && failure.is_none() {
                    match sample(&mut samples, context.window().physical_size(), stats) {
                        Ok(false) => context.window().request_redraw(),
                        result => {
                            failure = result.err();
                            if let Err(error) = context.dispatcher().request_close()
                                && failure.is_none()
                            {
                                failure = Some(error.into());
                            }
                        }
                    }
                }
                return;
            }
            apex::log::info!(
                target: "apex.example.static_cards",
                backend = ?backend,
                stats = ?stats,
                size = ?context.window().physical_size(),
                "Card frame presented"
            );
            if check && stats.frames() == 1 {
                if let Err(error) = context.scene_mut().update(card, first.clone()) {
                    failure = Some(error.into());
                }
            } else if check && !checked {
                // `--check-gpu` 断言的是 GPU 绘制统计；无 `gpu` feature 时该断言不可能成立。
                checked = expect_single_quad_batch(stats);
                if !checked {
                    failure = Some(anyhow::anyhow!(
                        "Expected 200 instances in one draw, an 80-byte instance update and no texture uploads, got {stats:?}"
                    ));
                }
                if let Err(error) = context.dispatcher().request_close() {
                    failure = Some(error.into());
                }
            }
        }
        AppEvent::Window(Event::Keyboard(key))
            if key.logical_key == apex::runtime::Key::Named(apex::runtime::NamedKey::Escape) =>
        {
            if let Err(error) = context.dispatcher().request_close() {
                failure = Some(error.into());
            }
        }
        _ => {}
    })
    .map_err(|error| anyhow::anyhow!("Run static cards: {error:?}"))?;
    if let Some(error) = failure {
        return Err(error);
    }
    ensure!(!check || checked, "GPU update was not presented");
    ensure!(
        !bench || samples.len() == SAMPLES,
        "Benchmark was interrupted before collecting all samples"
    );
    Ok(())
}

fn sample(samples: &mut Vec<Duration>, size: PhysicalSize, stats: FrameStats) -> Result<bool> {
    ensure!(
        size == BENCH_SIZE,
        "Benchmark requires a 1920x1080 physical window; got {size:?}"
    );
    // 基准只在编译了 `gpu` feature 的构建里有意义：没有 wgpu 时不存在
    // `FrameStats::last_gpu_frame()`，此时给出明确错误而不是让示例无法编译。
    #[cfg(not(feature = "gpu"))]
    {
        let _ = (&mut *samples, stats);
        bail!("Benchmark requires a build with the `gpu` feature")
    }

    #[cfg(feature = "gpu")]
    {
        let frame = stats
            .last_gpu_frame()
            .context("Benchmark requires the GPU presenter")?;
        ensure!(
            *frame.draw_calls() < 20,
            "100 cards exceeded the draw budget: {frame:?}"
        );
        if stats.frames() <= WARMUP {
            return Ok(false);
        }
        ensure!(
            *frame.instance_upload_bytes() == 0,
            "Static scene reuploaded instances: {frame:?}"
        );
        samples.push(stats.last_render_time());
        if samples.len() < SAMPLES {
            return Ok(false);
        }
        samples.sort_unstable();
        let p50 = samples[SAMPLES.div_ceil(2) - 1];
        let p99 = samples[(SAMPLES * 99).div_ceil(100) - 1];
        apex::log::info!(
            target: "apex.example.static_cards",
            size = ?size,
            frames = samples.len(),
            p50 = ?p50,
            p99 = ?p99,
            draw_calls = *frame.draw_calls(),
            "Static cards render benchmark"
        );
        ensure!(
            p50 < Duration::from_millis(3) && p99 < Duration::from_millis(8),
            "1080p render time over budget: p50={p50:?}, p99={p99:?}"
        );
        Ok(true)
    }
}

/// `--check-gpu` 的核心断言：100 张卡片与其阴影应合并为 1 次绘制、200 个实例，
/// 更新帧只上传 80 字节实例数据、不重传纹理。
///
/// 未编译 `gpu` feature 时没有 `FrameStats::last_gpu_frame()`，该断言不可能成立，返回 `false`。
#[cfg(feature = "gpu")]
fn expect_single_quad_batch(stats: FrameStats) -> bool {
    stats.last_gpu_frame().is_some_and(|frame| {
        // Cards and shadows share one untextured quad batch, in painter order.
        *frame.draw_calls() == 1
            && *frame.instances() == 200
            && *frame.instance_upload_bytes() == 80
            && *frame.texture_upload_bytes() == 0
    })
}

/// 无 GPU 后端构建下的降级实现：始终不满足 GPU 绘制统计断言。
#[cfg(not(feature = "gpu"))]
const fn expect_single_quad_batch(_stats: FrameStats) -> bool {
    false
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
                Node::default().with_draw(Some(
                    Quad::new(shadow, Fill::Solid(Rgba::new(Color::default(), 46)))
                        .rounded(10.0)
                        .feathered(6.0)
                        .into(),
                )),
            )?;
            let color = Color::rgb(66 + x as u8 * 16, 90 + y as u8 * 12, 191);
            let id = scene.insert(
                None,
                Node::default()
                    .with_draw(Some(
                        Quad::new(
                            bounds,
                            Fill::Vertical {
                                top: color.into(),
                                bottom: ACCENT.into(),
                            },
                        )
                        .rounded(10.0)
                        .into(),
                    ))
                    .with_layer(1),
            )?;
            first.get_or_insert((
                id,
                Node::default()
                    .with_draw(Some(
                        Quad::new(bounds, Fill::Solid(ACCENT.into()))
                            .rounded(10.0)
                            .into(),
                    ))
                    .with_layer(1),
            ));
        }
    }
    let (id, update) = first.context("No cards generated")?;
    Ok((scene, id, update))
}

fn headless(scene: Scene) -> Result<()> {
    let mut window = HeadlessWindow::new(PhysicalSize::new(WIDTH, HEIGHT), BACKGROUND);
    *window.scene_mut() = scene;
    ensure!(
        window.render()? && !window.render()?,
        "Retained headless frame did not settle"
    );
    ensure!(
        window.pixels()[25 * WIDTH as usize + 40] != BACKGROUND.rgb32(),
        "Card not visible"
    );
    apex::log::info!(
        target: "apex.example.static_cards",
        stats = ?window.stats(),
        "100 cards rasterized without a display"
    );
    Ok(())
}

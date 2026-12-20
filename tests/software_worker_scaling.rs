//! 软件光栅 worker 数的实测 A/B：验证提升并行度是否真正缩短 prepare，且像素逐位一致。
//!
//! 测量的绝对耗时随机器差异变化，因此这里只断言「并行不慢于单线程」与「像素完全一致」；
//! 实测中位数通过失败消息携带，便于在需要时用 `--nocapture` 之外的方式复核。

extern crate apex as apex_base;
extern crate apex as apex_render;
use std::time::Instant;

use apex_base::core::{Color, PhysicalSize, Rect};
use apex_base::scene::{Fill, Node, Quad, Scene};
use apex_render::software::Framebuffer;

type Fallible = Result<(), Box<dyn std::error::Error>>;

fn build_scene(items: usize) -> Result<Scene, Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    for index in 0..items {
        let x = (index % 40) as f32 * 24.0;
        let y = (index / 40) as f32 * 20.0;
        let rect = Rect::from_xywh(x, y, 20.0, 16.0).ok_or("quad rect")?;
        let quad = Quad::new(
            rect,
            Fill::Solid(Color::rgb((index % 251) as u8, ((index * 7) % 251) as u8, 120).into()),
        )
        .rounded(3.0);
        scene.insert(None, Node::default().with_draw(Some(quad.into())))?;
    }
    Ok(scene)
}

fn best_of(
    pixels: &mut [u32],
    size: PhysicalSize,
    background: Color,
    items: &[apex_base::scene::PaintItem],
    threads: usize,
) -> Result<f64, Box<dyn std::error::Error>> {
    let mut best = f64::INFINITY;
    for _ in 0..5 {
        let started = Instant::now();
        Framebuffer::draw_to_with_threads(pixels, size, background, 1.0, items, None, threads)?;
        best = best.min(started.elapsed().as_secs_f64() * 1000.0);
    }
    Ok(best)
}

#[test]
fn worker_count_changes_speed_but_never_pixels() -> Fallible {
    let size = PhysicalSize::new(1920, 1080);
    let scene = build_scene(900)?;
    let items = scene.paint_items().to_vec();
    let background = Color::rgb(18, 24, 32);
    let mut baseline = vec![0u32; *size.width() as usize * *size.height() as usize];

    // 1. 不同 worker 数必须产出逐位相同的像素。
    Framebuffer::draw_to_with_threads(&mut baseline, size, background, 1.0, &items, None, 1)?;
    for threads in [2usize, 4, 8, 12, 16] {
        let mut candidate = vec![0u32; baseline.len()];
        Framebuffer::draw_to_with_threads(
            &mut candidate,
            size,
            background,
            1.0,
            &items,
            None,
            threads,
        )?;
        assert_eq!(
            candidate, baseline,
            "threads={threads} must be pixel-identical"
        );
    }

    // 2. 多 worker 的实际耗时不得显著劣化于单线程（扩展收益由实测值体现，不写成机器相关的绝对断言）。
    let mut timings = Vec::new();
    for threads in [1usize, 4, 8, 12] {
        let mut pixels = vec![0u32; baseline.len()];
        timings.push((
            threads,
            best_of(&mut pixels, size, background, &items, threads)?,
        ));
    }
    let single = timings
        .iter()
        .find(|(threads, _)| *threads == 1)
        .map_or(f64::INFINITY, |entry| entry.1);
    let best_parallel = timings
        .iter()
        .filter(|(threads, _)| *threads > 1)
        .map(|entry| entry.1)
        .fold(f64::INFINITY, f64::min);
    assert!(
        best_parallel <= single * 1.2,
        "parallel raster regressed: {timings:?} ms (single={single:.2}, best_parallel={best_parallel:.2})"
    );
    Ok(())
}

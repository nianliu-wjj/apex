//! Tests for 120-180Hz FramePacer, LayoutCache signature skipping, host RenderSurface revision caching,
//! and multi-window dynamic command/deadline coordination.

use std::cell::Cell;
use std::time::{Duration, Instant};

use apex_core::{PhysicalSize, Rect};
use apex_platform::{WindowOptions, WindowSlotTracker};
use apex_runtime::{FramePacer, LayoutCache, LayoutSignatureEntry, RedrawGate, RenderSurface};

#[test]
fn frame_pacer_caps_vsync_and_catches_up_without_drift() {
    let pacer_180 = FramePacer::new(180);
    assert_eq!(pacer_180.target_fps(), 180);
    assert!(pacer_180.interval() <= Duration::from_micros(5_560));

    // 开启 vsync 时按显示器刷新率封顶（如 144Hz）；关闭 vsync 时保留 180Hz 目标。
    let capped = pacer_180.with_vsync_cap(true, Some(144));
    assert_eq!(capped.target_fps(), 144);
    let uncapped = pacer_180.with_vsync_cap(false, Some(144));
    assert_eq!(uncapped.target_fps(), 180);

    // 固定截止时间追赶：延迟 2.3 个周期后直接对齐到第 3 个固定槽位，不产生累积漂移。
    let pacer_120 = FramePacer::new(120);
    let interval = pacer_120.interval();
    let t0 = Instant::now();
    let first = pacer_120.schedule(None, t0);
    assert_eq!(first, t0 + interval);
    let behind_now = first + interval * 2 + Duration::from_millis(1);
    let caught_up = pacer_120.schedule(Some(first), behind_now);
    assert_eq!(caught_up, first + interval * 3);

    // RedrawGate 合并同轮重复重绘请求。
    let mut gate = RedrawGate::default();
    assert!(!gate.take());
    assert!(gate.request());
    assert!(!gate.request());
    assert!(gate.take());
    assert!(!gate.take());
}

#[test]
fn layout_cache_skips_reflow_when_only_paint_changes() -> Result<(), Box<dyn std::error::Error>> {
    let mut cache = LayoutCache::default();
    let vp = PhysicalSize::new(1280, 720);
    let entries = [
        LayoutSignatureEntry::new(Some(120.0), Some(40.0), 8.0, 4.0, 2),
        LayoutSignatureEntry::new(Some(60.0), Some(24.0), 0.0, 0.0, 0),
    ];
    let sig = LayoutCache::compute_signature(vp, &entries);
    assert!(!cache.matches(sig, entries.len()));

    let r1 = Rect::from_xywh(0.0, 0.0, 120.0, 40.0).ok_or("r1")?;
    let r2 = Rect::from_xywh(8.0, 8.0, 60.0, 24.0).ok_or("r2")?;
    cache.store(sig, vec![r1, r2]);

    // 仅改变颜色/透明度时布局签名不变，直接命中缓存。
    assert!(cache.try_reuse(sig, entries.len()).is_some());
    assert_eq!(cache.hits(), 1);

    // 尺寸变化时签名改变，缓存未命中。
    let resized = [
        LayoutSignatureEntry::new(Some(160.0), Some(40.0), 8.0, 4.0, 2),
        LayoutSignatureEntry::new(Some(60.0), Some(24.0), 0.0, 0.0, 0),
    ];
    let sig2 = LayoutCache::compute_signature(vp, &resized);
    assert!(cache.try_reuse(sig2, resized.len()).is_none());
    assert_eq!(cache.misses(), 1);
    Ok(())
}

#[test]
fn render_surface_reuses_bitmap_until_size_or_revision_changes()
-> Result<(), Box<dyn std::error::Error>> {
    let mut surface = RenderSurface::default();
    let draws = Cell::new(0usize);
    let size = PhysicalSize::new(4, 4);

    let b1 = surface
        .sync(size, 1, |s| {
            draws.set(draws.get() + 1);
            vec![255; (*s.width() * *s.height() * 4) as usize]
        })?
        .clone();
    assert_eq!(draws.get(), 1);

    // 相同尺寸与 revision -> 零重绘直接复用原 Bitmap。
    let b2 = surface
        .sync(size, 1, |_| {
            draws.set(draws.get() + 1);
            Vec::new()
        })?
        .clone();
    assert_eq!(draws.get(), 1);
    assert_eq!(b1, b2);
    assert_eq!(surface.cache_hits(), 1);

    // revision 递增 -> 触发重绘并替换旧 Bitmap。
    let b3 = surface
        .sync(size, 2, |s| {
            draws.set(draws.get() + 1);
            vec![128; (*s.width() * *s.height() * 4) as usize]
        })?
        .clone();
    assert_eq!(draws.get(), 2);
    assert_ne!(b1, b3);
    Ok(())
}

#[test]
fn multi_window_slot_tracker_and_vsync_option_work() {
    let opts = WindowOptions::new("HighRefresh", 800, 600).with_vsync(false);
    assert!(!opts.vsync());

    let mut tracker = WindowSlotTracker::default();
    let w1 = tracker.allocate_id();
    let w2 = tracker.allocate_id();
    assert_ne!(w1, w2);
    tracker.register(w1, 100);
    tracker.register(w2, 200);
    assert_eq!(tracker.len(), 2);

    let now = Instant::now();
    let earliest = WindowSlotTracker::earliest_deadline([
        Some(now + Duration::from_millis(16)),
        None,
        Some(now + Duration::from_millis(5)),
    ]);
    assert_eq!(earliest, Some(now + Duration::from_millis(5)));

    assert_eq!(tracker.remove_by_logical(w1), Some(100));
    assert_eq!(tracker.len(), 1);
    assert_eq!(tracker.remove_by_native(200), Some(w2));
    assert!(tracker.is_empty());
}

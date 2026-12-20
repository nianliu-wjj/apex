//! Tests for global 3-tier MotionPolicy, dual-threshold velocity-preserving SpringState,
//! per-animation fps/composition scheduler, decoupled compositor bridge, visibility fair scheduler,
//! multi-window orchestrator, KeepAlive/Teleport/Suspense, blocking pool isolation,
//! AutomationPeer+Patterns/LiveRegion/ExternalEngineTextStream, and DnD frame-commit barrier.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use apex::core::{Point, Rect};
use apex::runtime::dnd::{DragPayload, DragSource, DropTarget, FrameCommitBarrier};
use apex::runtime::{
    AccessibleNameOwner, AnimationScheduler, AutomationPeer, BlockingPool, CompositionMode,
    CompositorBridge, DndManager, DraggableInertia, ExternalEngineTextStream, KeepAliveCache,
    LiveRegionQueue, MotionMode, MotionPolicy, MultiWindowOrchestrator, Politeness,
    PresentPropertyChannel, RangeValuePattern, RecordedFrame, ScrollPattern, ScrollSyncAnimation,
    SelectionPattern, SpringState, SuspenseBoundary, SuspenseState, TeleportRegistry,
    TogglePattern, VisibilityFairScheduler,
};

#[test]
fn motion_policy_spring_retarget_and_scheduler_handle_reduced_motion_and_composition()
-> Result<(), Box<dyn std::error::Error>> {
    let full = MotionPolicy::new(MotionMode::Full).with_max_continuous_fps(60);
    assert_eq!(full.effective_duration_ms(300), 300);
    assert!(full.allows_continuous_animation());

    let reduced = MotionPolicy::new(MotionMode::Reduced);
    assert!(reduced.effective_duration_ms(300) <= 50);
    assert!(!reduced.allows_continuous_animation());

    let disabled = MotionPolicy::new(MotionMode::Disabled);
    assert_eq!(disabled.effective_duration_ms(300), 0);

    // 窗口失焦时停帧策略生效。
    let unfocused = full.with_window_focused(false);
    assert!(!unfocused.allows_continuous_animation());

    // 闭式弹簧支持双阈值收敛与打断重定向速度保持。
    let mut spring = SpringState::new(0.0, 100.0, 220.0, 26.0)?;
    spring.advance(0.05);
    let mid_pos = spring.position();
    let mid_vel = spring.velocity();
    assert!(mid_pos > 0.0 && mid_pos < 100.0);
    assert!(mid_vel > 0.0);
    // 中途打断改目标：位置与瞬时速度保持连续，不归零不跳变。
    spring.retarget(20.0);
    assert!((spring.position() - mid_pos).abs() < 1e-6);
    assert!((spring.velocity() - mid_vel).abs() < 1e-6);
    for _ in 0..400 {
        if spring.is_settled() {
            break;
        }
        spring.advance(1.0 / 60.0);
    }
    assert!(spring.is_settled());
    assert!((spring.position() - 20.0).abs() < 0.05);

    // 帧槽调度器（60fps 槽位 + Replace/Blend/Mute 组合 + seek/revert + 下一帧延迟）。
    let mut sched = AnimationScheduler::new(full);
    let a1 = sched.register_track("x", 0.0, 100.0, 1000, 60, CompositionMode::Replace);
    let a2 = sched.register_track("x", 0.0, 50.0, 1000, 60, CompositionMode::Blend);
    sched.request_frame_in(Duration::from_millis(16));
    assert_eq!(sched.next_frame_delay(), Some(Duration::from_millis(16)));
    sched.tick(500);
    // 500ms 在 60fps 帧槽 (16ms) 下推进 496ms：a1≈49.6，a2≈24.8，Blend 均值应严格落在两轨之间（≈37.2）。
    let blended = sched.resolve_property("x").ok_or("x prop")?;
    assert!(blended > 25.0 && blended < 50.0, "got blended={blended}");
    sched.seek(a1, 1000);
    sched.revert(a2);
    assert_eq!(sched.resolve_property("x"), Some(100.0));

    let mut inertia = DraggableInertia::new(0.0, 0.0, 200.0).with_snap_step(50.0);
    inertia.release(320.0);
    for _ in 0..200 {
        inertia.step(1.0 / 60.0);
    }
    assert!(inertia.is_settled());
    assert_eq!((inertia.position() % 50.0).round(), 0.0);

    let scroll = ScrollSyncAnimation::new(100.0, 500.0);
    assert!((scroll.progress_at(300.0) - 0.5).abs() < 1e-5);
    Ok(())
}

#[test]
fn compositor_fair_scheduler_multiwindow_vue_primitives_and_blocking_pool_work()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. 录制/提交解耦渲染管线。
    let bridge = CompositorBridge::new(4);
    bridge.record(RecordedFrame::new(1, 12))?;
    bridge.record(RecordedFrame::new(2, 18))?;
    bridge.set_paused(true);
    assert!(bridge.consume_next().is_none());
    bridge.set_paused(false);
    let frame = bridge.consume_next().ok_or("frame 1")?;
    assert_eq!(frame.frame_id(), 1);

    // 2. 可见优先 + 隐藏子树每 tick 限 8 项公平调度。
    let mut fair = VisibilityFairScheduler::new(8);
    for i in 0..5 {
        fair.enqueue(i, true);
    }
    for i in 100..125 {
        fair.enqueue(i, false);
    }
    let batch = fair.drain_tick();
    assert_eq!(batch.len(), 5 + 8);
    assert_eq!(fair.pending_hidden(), 17);

    // 3. 多窗口单帧统一编排 + present 期属性通道 0 次场景重建。
    let mut orch = MultiWindowOrchestrator::new();
    orch.register_window(1);
    orch.register_window(2);
    orch.mark_dirty(1, Duration::from_millis(16));
    orch.mark_dirty(2, Duration::from_millis(8));
    let flushed = orch.flush_frame();
    assert_eq!(flushed.len(), 2);
    assert_eq!(orch.earliest_delay(), Some(Duration::from_millis(8)));

    let mut present = PresentPropertyChannel::new();
    present.set_opacity(42, 0.5);
    present.set_translation(42, [10.0, 20.0]);
    assert_eq!(present.scene_rebuilds(), 0);
    assert_eq!(present.opacity(42), Some(0.5));

    // 4. KeepAlive / Teleport / Suspense。
    let mut keep_alive = KeepAliveCache::new(2);
    let events = Arc::new(AtomicUsize::new(0));
    keep_alive.insert("tab-a", String::from("state-a"));
    keep_alive.activate(&"tab-a", |_| {
        events.fetch_add(1, Ordering::Relaxed);
    });
    keep_alive.deactivate(&"tab-a", |_| {
        events.fetch_add(1, Ordering::Relaxed);
    });
    assert_eq!(events.load(Ordering::Relaxed), 2);
    assert_eq!(
        keep_alive.get(&"tab-a").map(String::as_str),
        Some("state-a")
    );

    let mut teleport = TeleportRegistry::new();
    teleport.mount("dialog-1", "root-overlay", 10);
    assert_eq!(teleport.target_of("dialog-1"), Some("root-overlay"));

    let mut suspense = SuspenseBoundary::new();
    assert_eq!(suspense.state(), SuspenseState::Resolved);
    let token = suspense.begin_async();
    assert_eq!(suspense.state(), SuspenseState::Fallback);
    suspense.complete_async(token);
    assert_eq!(suspense.state(), SuspenseState::Resolved);

    // 5. 隔离阻塞池：轻量 IO 池与独立 spawn_blocking 不互相阻塞。
    let pool = BlockingPool::new(2);
    let fast_rx = pool.spawn_io(|| 21 * 2)?;
    let slow_rx = pool.spawn_blocking(|| String::from("blocking-ok"))?;
    assert_eq!(fast_rx.recv()?, 42);
    assert_eq!(slow_rx.recv()?, "blocking-ok");
    Ok(())
}

#[test]
fn automation_peer_live_region_external_text_stream_and_dnd_barrier_work()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. AutomationPeer + 四类 Pattern 对象模型。
    let mut peer = AutomationPeer::new("btn.save", "Save", "Button")
        .with_toggle(TogglePattern::new(false))
        .with_range(RangeValuePattern::new(0.0, 100.0, 50.0))
        .with_selection(SelectionPattern::new(false))
        .with_scroll(ScrollPattern::new(0.0, 0.0, 1000.0, 200.0));
    peer.toggle_mut().ok_or("toggle")?.toggle();
    assert!(peer.toggle().ok_or("toggle")?.is_checked());
    peer.range_mut().ok_or("range")?.set_value(75.0);
    assert_eq!(peer.range().ok_or("range")?.value(), 75.0);
    peer.selection_mut().ok_or("sel")?.select(3);
    assert!(peer.selection().ok_or("sel")?.is_selected(3));
    peer.scroll_mut().ok_or("scroll")?.scroll_to(0.0, 120.0);
    assert_eq!(peer.scroll().ok_or("scroll")?.offset_y(), 120.0);

    // 2. 自动名称所有权（不覆盖显式设置名称）+ 实时播报去噪。
    let mut name_owner = AccessibleNameOwner::new();
    name_owner.set_auto_name("Auto 1");
    assert_eq!(name_owner.effective_name(), "Auto 1");
    name_owner.set_auto_name("Auto 2");
    assert_eq!(name_owner.effective_name(), "Auto 2");
    name_owner.set_explicit_name("Explicit Label");
    name_owner.set_auto_name("Auto 3");
    assert_eq!(name_owner.effective_name(), "Explicit Label");

    let mut live = LiveRegionQueue::new(Duration::from_millis(100));
    assert!(live.announce("Saved", Politeness::Polite, Duration::from_millis(0)));
    // 100ms 去噪窗口内重复同文案被过滤。
    assert!(!live.announce("Saved", Politeness::Polite, Duration::from_millis(50)));
    assert!(live.announce("Error!", Politeness::Assertive, Duration::from_millis(60)));
    assert_eq!(live.drain().len(), 2);

    // 3. 外部文档引擎无障碍文本流：仅在读屏器连接时提供段落全文与 UTF-16 映射。
    let mut stream = ExternalEngineTextStream::new();
    stream.set_paragraph(0, "Hi🚀Apex");
    assert!(stream.paragraph_for_reader(0).is_none());
    stream.set_reader_attached(true);
    assert_eq!(stream.paragraph_for_reader(0), Some("Hi🚀Apex"));
    // "Hi" 占 2 UTF-16 码元，🚀 占 2 UTF-16 码元（UTF-8 占 4 字节），索引 6 -> UTF-16 偏移 4。
    assert_eq!(stream.utf8_to_utf16(0, 6), Some(4));

    // 4. DnD 下一帧已提交屏障 + 默认无障碍播报。
    let mut barrier = FrameCommitBarrier::new();
    barrier.mark_pending_layout();
    assert!(!barrier.is_ready_for_drop_animation());
    barrier.commit_frame();
    assert!(barrier.is_ready_for_drop_animation());

    let mut dnd = DndManager::new();
    let src_rect = Rect::from_xywh(0.0, 0.0, 50.0, 30.0).ok_or("src")?;
    let dst_rect = Rect::from_xywh(100.0, 0.0, 80.0, 50.0).ok_or("dst")?;
    dnd.registry_mut().register_source(DragSource::new(
        1,
        src_rect,
        DragPayload::new("card", "Item A"),
    ));
    dnd.registry_mut()
        .register_target(DropTarget::new(2, dst_rect));
    let _ = dnd.pointer_down(1, Point::new(10.0, 10.0), std::time::Instant::now());
    dnd.pointer_move(Point::new(120.0, 20.0), std::time::Instant::now());
    assert!(!dnd.take_announcements().is_empty());
    Ok(())
}

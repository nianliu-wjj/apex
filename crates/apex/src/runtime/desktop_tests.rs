use super::*;

#[test]
fn desktop_deadlines_pause_for_occlusion_and_minimize_and_accessibility_updates_are_consumed_once()
{
    let now = Instant::now();
    let mut app = App::new(
        Backend::Software,
        true,
        Color::default(),
        |_: &mut WindowContext<'_>, _: AppEvent| Ok(()),
    );
    app.animation_at = Some(now);
    assert_eq!(app.retry_redraw_at(), None);
    app.drawable = true;
    assert_eq!(app.retry_redraw_at(), Some(now));
    let retry = now + Duration::from_millis(8);
    app.retry_at = Some(retry);
    assert_eq!(app.retry_redraw_at(), Some(retry));
    app.occluded = true;
    assert_eq!(app.retry_redraw_at(), None);
    app.occluded = false;
    app.retry_at = None;
    app.animation_at = None;
    assert_eq!(app.retry_redraw_at(), None);
    assert!(app.take_accessibility_update().is_none());
    let update = TreeUpdate {
        nodes: Vec::new(),
        tree: None,
        tree_id: apex::platform::accesskit::TreeId::ROOT,
        focus: apex::platform::accesskit::NodeId(0),
    };
    app.accessibility = Some(update);
    assert!(app.take_accessibility_update().is_some());
    assert!(app.take_accessibility_update().is_none());
}

#[test]
fn hidden_windows_keep_a_logic_deadline_that_is_mutually_exclusive_with_drawing() {
    let now = Instant::now();
    let mut app = App::new(
        Backend::Software,
        true,
        Color::default(),
        |_: &mut WindowContext<'_>, _: AppEvent| Ok(()),
    );
    app.animation_at = Some(now);

    // 可绘制时只有渲染节拍，逻辑路径关闭。
    app.drawable = true;
    app.occluded = false;
    assert_eq!(app.retry_redraw_at(), Some(now));
    assert_eq!(app.hidden_logic_at(), None);

    // 被遮挡：渲染节拍关闭，但逻辑唤醒仍然保留。
    app.occluded = true;
    assert_eq!(app.retry_redraw_at(), None);
    assert_eq!(app.hidden_logic_at(), Some(now));

    // 最小化/零尺寸：同样只保留逻辑唤醒。
    app.occluded = false;
    app.drawable = false;
    assert_eq!(app.retry_redraw_at(), None);
    assert_eq!(app.hidden_logic_at(), Some(now));

    // 两条路径永不同时开启，确保隐藏时不会意外请求绘制。
    app.drawable = true;
    app.occluded = false;
    assert!(app.retry_redraw_at().is_some() && app.hidden_logic_at().is_none());
    app.animation_at = None;
    assert_eq!(app.hidden_logic_at(), None);
}

#[test]
fn closed_frame_requester_is_send_sync_and_does_not_wake() {
    fn send_sync<T: Send + Sync>() {}
    send_sync::<FrameRequester>();
    let requester = FrameRequester(Weak::new());
    assert!(!requester.request_frame());
    assert!(!requester.clone().request_frame());
}

#[test]
fn dropping_window_preserves_full_final_stats_and_last_view_sync() {
    let sink = Rc::new(Cell::new(FrameStats::default()));
    let timing = crate::runtime::ViewSyncTiming {
        build: Duration::from_nanos(11),
        reconcile: Duration::from_nanos(12),
        layout: Duration::from_nanos(13),
        paint: Duration::from_nanos(14),
    };
    let mut reported = FrameStats::default();
    reported.set_view_sync(timing);
    sink.set(reported);
    let mut app = App::new(Backend::Software, false, Color::default(), ());
    app.stats
        .record(None, Duration::from_nanos(101), Duration::from_nanos(100));
    app.stats
        .record(None, Duration::from_nanos(201), Duration::from_nanos(200));
    app.stats.set_render_stages(
        Duration::from_nanos(21),
        Duration::from_nanos(22),
        Duration::from_nanos(23),
    );
    let mut expected = app.stats;
    expected.set_view_sync(timing);
    app.stats_sink = Some(Rc::clone(&sink));
    drop(app);
    assert_eq!(sink.get(), expected);
    assert_eq!(sink.get().frames(), 2);
}

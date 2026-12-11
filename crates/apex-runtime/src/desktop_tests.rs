use super::*;

#[test]
fn desktop_deadlines_pause_for_occlusion_and_minimize_and_accessibility_updates_are_consumed_once()
{
    let now = Instant::now();
    let mut app = App {
        backend: Backend::Software,
        vsync: true,
        background: Color::default(),
        callback: |_: &mut WindowContext<'_>, _: AppEvent| Ok(()),
        graphics: None,
        frame_requests: None,
        scene: Scene::default(),
        items: Vec::new(),
        paint_scratch: PaintScratch::default(),
        scene_dirty: false,
        occluded: false,
        retry_at: None,
        animation_at: Some(now),
        accessibility: None,
        drawable: false,
        stats: FrameStats::default(),
    };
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
        tree_id: apex_platform::accesskit::TreeId::ROOT,
        focus: apex_platform::accesskit::NodeId(0),
    };
    app.accessibility = Some(update);
    assert!(app.take_accessibility_update().is_some());
    assert!(app.take_accessibility_update().is_none());
}

#[test]
fn closed_frame_requester_is_send_sync_and_does_not_wake() {
    fn send_sync<T: Send + Sync>() {}
    send_sync::<FrameRequester>();
    let requester = FrameRequester(Weak::new());
    assert!(!requester.request_frame());
    assert!(!requester.clone().request_frame());
}

//! Wave 1 运行时与平台主链路真接线回归测试。

use std::borrow::Cow;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use apex::components::ThemeTransition;
use apex::core::{PhysicalSize, Point, Rect};
use apex::platform::{
    Clipboard, ClipboardError, ClipboardImage, NotificationPermission, NotificationResponse,
    NotificationSpec, SharedNotificationState, build_windows_toast_xml, current_user_id,
    local_date_snapshot,
};
use apex::reactive::Reactive;
use apex::runtime::{
    ClipboardContent, Element, EmbeddedViewPlan, PointerInput, Scene, Theme, Ui, ViewHost,
    read_rich_clipboard,
};
use apex::text::TextSystem;

#[test]
fn ui_response_records_click_counts_and_scroll_deltas_and_theme_fade_advances()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
    let view = Element::scroll([Element::button("Click Me", || {}).width(120.0).height(40.0)])
        .width(200.0)
        .height(200.0);
    ui.set_view(&mut scene, view)?;
    let now = Instant::now();
    ui.sync_at(&mut scene, PhysicalSize::new(200, 200), 1.0, now)?;

    let pt = Point::new(20.0, 20.0);
    let hit = ui.hit_test(pt).ok_or("button should be hit")?;

    // 透传双击计数 -> Down/Up 后 Ui::response 必须报告 clicked == 2。
    ui.record_pointer_click_count(2);
    let _ = ui.pointer_input(PointerInput::Down { extend: false }, Some(pt))?;
    let _ = ui.pointer_input(PointerInput::Up, Some(pt))?;
    let resp = ui.response(hit).ok_or("response missing")?;
    assert_eq!(resp.clicked(), 2);
    assert!(resp.was_clicked());

    // 滚轮事件必须记录到 Ui::response().scroll_delta()。
    let _ = ui.pointer_input(PointerInput::Scroll(48.0), Some(pt))?;
    let resp_after_scroll = ui.response(hit).ok_or("response missing")?;
    assert!((resp_after_scroll.scroll_delta() - 48.0).abs() < 1e-3);

    ui.clear_frame_responses();
    assert_eq!(ui.response(hit).ok_or("response")?.clicked(), 0);
    assert_eq!(ui.response(hit).ok_or("response")?.scroll_delta(), 0.0);

    // ThemeTransition 托管在 Ui 中：sync_at 自动采样 OKLab 中间色并推进直到结束。
    let transition =
        ThemeTransition::new(Theme::LIGHT, Theme::DARK).with_duration(Duration::from_millis(200));
    ui.start_theme_transition(transition, now);
    assert!(ui.animation_deadline().is_some());
    ui.sync_at(
        &mut scene,
        PhysicalSize::new(200, 200),
        1.0,
        now + Duration::from_millis(100),
    )?;
    assert!(ui.animation_deadline().is_some());
    ui.sync_at(
        &mut scene,
        PhysicalSize::new(200, 200),
        1.0,
        now + Duration::from_millis(250),
    )?;
    assert_eq!(ui.active_theme(), Theme::DARK);
    Ok(())
}

#[test]
fn view_host_drives_timers_presence_and_embedded_input_ownership() {
    let graph = Reactive::default();
    let mut host = ViewHost::new(graph, || Element::text("Host"));
    let now = Instant::now();

    let tid = host.timers_mut().after(Duration::from_millis(50), now);
    assert!(host.subsystems_deadline(now).is_some());
    assert!(!host.tick_subsystems(now + Duration::from_millis(20)));
    assert!(host.tick_subsystems(now + Duration::from_millis(60)));
    assert_eq!(host.last_fired_timers(), &[tid]);

    // 嵌入原生子视图区域覆盖 (10..110, 10..110)，无遮挡时该区域归属原生子视图，Apex 不消费指针。
    let Some(slot) = Rect::from_xywh(10.0, 10.0, 100.0, 100.0) else {
        return;
    };
    host.set_embedded_plan(Some(EmbeddedViewPlan::resolve(slot, &[])));
    assert!(!host.owns_pointer_at(Point::new(50.0, 50.0)));
    assert!(host.owns_pointer_at(Point::new(5.0, 5.0)));
}

#[test]
fn platform_notifications_xml_escape_shared_state_and_local_date_work()
-> Result<(), Box<dyn std::error::Error>> {
    let spec = NotificationSpec::new("Build <ok> & \"done\"", "It's 100% ready");
    let xml = build_windows_toast_xml(&spec);
    assert!(xml.contains("ToastGeneric"));
    assert!(xml.contains("&lt;ok&gt; &amp; &quot;done&quot;"));
    assert!(xml.contains("It&apos;s 100% ready"));

    let shared = SharedNotificationState::new(NotificationPermission::Denied);
    assert!(shared.record_delivery(spec.clone()).is_err());
    shared.set_permission(NotificationPermission::Granted);
    shared.record_delivery(spec)?;
    assert_eq!(shared.delivered_count(), 1);
    shared.push_response(NotificationResponse::new("n1", "open"));
    assert_eq!(shared.drain_responses().len(), 1);

    let today = local_date_snapshot();
    assert!(today.year() >= 2024);
    assert!((1..=12).contains(&today.month()));
    assert!((1..=31).contains(&today.day()));
    assert!(!current_user_id().is_empty());
    Ok(())
}

struct MockRichClipboard {
    image: Option<ClipboardImage<'static>>,
    html: Option<String>,
    text: String,
}

impl Clipboard for MockRichClipboard {
    fn read_text(&mut self) -> Result<String, ClipboardError> {
        Ok(self.text.clone())
    }
    fn write_text(&mut self, text: &str) -> Result<(), ClipboardError> {
        self.text = text.to_owned();
        Ok(())
    }
    fn write_html(&mut self, html: &str, _alt: Option<&str>) -> Result<(), ClipboardError> {
        self.html = Some(html.to_owned());
        Ok(())
    }
    fn read_html(&mut self) -> Result<String, ClipboardError> {
        self.html
            .clone()
            .ok_or(ClipboardError::ClipboardNotSupported)
    }
    fn read_files(&mut self) -> Result<Vec<PathBuf>, ClipboardError> {
        Ok(Vec::new())
    }
    fn read_image(&mut self) -> Result<ClipboardImage<'static>, ClipboardError> {
        self.image
            .take()
            .ok_or(ClipboardError::ClipboardNotSupported)
    }
}

#[test]
fn read_rich_clipboard_prioritizes_image_then_html_then_text()
-> Result<(), Box<dyn std::error::Error>> {
    let mut cb = MockRichClipboard {
        image: Some(ClipboardImage {
            width: 1,
            height: 1,
            bytes: Cow::Owned(vec![255, 0, 0, 255]),
        }),
        html: Some(String::from("<b>hi</b>")),
        text: String::from("hi"),
    };
    assert!(matches!(
        read_rich_clipboard(&mut cb)?,
        ClipboardContent::Image(_)
    ));
    assert!(matches!(
        read_rich_clipboard(&mut cb)?,
        ClipboardContent::Html(ref h) if h == "<b>hi</b>"
    ));
    cb.html = None;
    assert!(matches!(
        read_rich_clipboard(&mut cb)?,
        ClipboardContent::Text(ref t) if t == "hi"
    ));
    Ok(())
}

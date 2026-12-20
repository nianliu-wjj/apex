//! Wave 10 `SUPPLEMENT_AND_OPTIMIZATION.md` §3 全量核心功能与三平台适配验收测试。

use std::cell::RefCell;
use std::rc::Rc;

use apex::app::{PlatformRuntime, PluralForms, format_compact_number, format_currency};
use apex::components::{EventPhase, EventSubscriptionBus, UiConfig, UiEvent, UiScalePolicy};
use apex::core::{Color, PhysicalSize, Point, Rect};
use apex::platform::{
    AlertSoundKind, AlertSoundService, AutoLaunchPolicy, DesktopIntegrationService, DockBadgeSpec,
    FileAssociationSpec, HeadlessDesktopIntegration, HeadlessPermissionService, NativeAlertSound,
    PermissionKind, PermissionService, PermissionStatus, SnapRegion, TaskbarProgressState,
    UrlSchemeSpec, compute_snap_rect, sanitize_plain_notification_text, system_settings_url,
};
use apex::runtime::{HeadlessWindow, Node, Scene, encode_rgb32_png};

#[test]
fn permissions_snap_alert_sound_and_desktop_integration_cover_three_platforms()
-> Result<(), Box<dyn std::error::Error>> {
    // §3.2 三平台权限与设置深链
    assert!(system_settings_url(PermissionKind::Accessibility, "macos").is_some());
    assert!(system_settings_url(PermissionKind::Notifications, "windows").is_some());
    assert_eq!(
        system_settings_url(PermissionKind::Accessibility, "linux"),
        None
    );

    let mut perm = HeadlessPermissionService::for_os("macos");
    perm.set_request_outcome(PermissionStatus::Denied);
    let st = perm.request(PermissionKind::InputMonitoring)?;
    assert!(st.needs_settings_guidance());
    perm.open_system_settings(PermissionKind::InputMonitoring)?;
    assert_eq!(perm.opened_urls().len(), 1);

    // §3.3 窗口分屏吸附几何计算
    let work = Rect::from_xywh(0.0, 0.0, 1920.0, 1040.0).ok_or("work")?;
    let left = compute_snap_rect(work, SnapRegion::LeftHalf).ok_or("left")?;
    assert_eq!(left.size(), [960.0, 1040.0]);
    let br = compute_snap_rect(work, SnapRegion::BottomRightQuarter).ok_or("br")?;
    assert_eq!(br.edges(), [960.0, 520.0, 1920.0, 1040.0]);

    // §3.3 静音模式下 NativeAlertSound 安全跳过真实发声
    let mut muted_sound = NativeAlertSound::new().with_muted(true);
    assert!(muted_sound.is_muted());
    muted_sound.play_alert(AlertSoundKind::Warning)?;

    // §3.3 桌面壳层集成（徽章、任务栏进度、登录自启、文件/深链关联）
    let mut desk = HeadlessDesktopIntegration::default();
    desk.set_dock_badge(Some(&DockBadgeSpec::new("3")))?;
    desk.set_taskbar_progress(TaskbarProgressState::Normal(0.65))?;
    desk.set_auto_launch(&AutoLaunchPolicy::new("Apex", true))?;
    desk.register_shell_integrations(
        &[FileAssociationSpec::new("md", "Markdown")],
        &[UrlSchemeSpec::new("apex", "Apex Deep Link")],
    )?;
    assert_eq!(desk.badge(), Some("3"));
    assert!(desk.auto_launch_enabled());
    assert_eq!(desk.associations(), &["md"]);
    assert_eq!(desk.schemes(), &["apex"]);
    Ok(())
}

#[test]
fn ui_event_bus_capture_target_bubble_and_panic_isolation_work()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let root = scene.insert(None, Node::default())?;
    let child = scene.insert(Some(root), Node::default())?;

    let trace = Rc::new(RefCell::new(Vec::<String>::new()));
    let mut bus = EventSubscriptionBus::new();

    let t1 = Rc::clone(&trace);
    bus.subscribe(root, true, move |ctx, _| {
        assert_eq!(ctx.phase(), EventPhase::Capture);
        t1.borrow_mut().push(String::from("root-capture"));
    });
    // 注册一个故意 panic 的监听器：必须被隔离且不能阻止后续监听器运行。
    bus.subscribe(child, false, |_, _| {
        std::panic::resume_unwind(Box::new("simulated callback failure"));
    });
    let t2 = Rc::clone(&trace);
    bus.subscribe(child, false, move |ctx, _| {
        assert_eq!(ctx.phase(), EventPhase::Target);
        ctx.prevent_default();
        t2.borrow_mut().push(String::from("child-target"));
    });
    let t3 = Rc::clone(&trace);
    bus.subscribe(root, false, move |ctx, _| {
        assert_eq!(ctx.phase(), EventPhase::Bubble);
        t3.borrow_mut().push(String::from("root-bubble"));
    });

    let report = bus.dispatch(
        &[root, child],
        &UiEvent::Click {
            position: Point::new(10.0, 10.0),
            count: 2,
        },
    );
    assert_eq!(report.invoked(), 4);
    assert_eq!(report.panics_isolated(), 1);
    assert!(report.is_default_prevented());
    assert_eq!(
        *trace.borrow(),
        vec!["root-capture", "child-target", "root-bubble"]
    );
    Ok(())
}

#[test]
fn ui_scale_policy_headless_png_capture_and_cldr_six_state_plurals_work()
-> Result<(), Box<dyn std::error::Error>> {
    // §3.5 用户级 UI 缩放策略夹取与叠加
    let cfg = UiConfig::default().with_scale_policy(UiScalePolicy::factor(1.25));
    assert!((cfg.effective_scale(2.0) - 2.5).abs() < 1e-6);
    let clamped = UiScalePolicy::factor(5.0);
    assert!((clamped.multiplier() - 2.0).abs() < 1e-6);

    // §3.6 零外部依赖标准 PNG 截图导出（校验合法 PNG 魔数 + IHDR + IEND）
    let size = PhysicalSize::new(4, 3);
    let mut win = HeadlessWindow::new(size, Color::rgb(45, 89, 168));
    assert!(win.render()?);
    let png = win.capture_png()?;
    assert_eq!(&png[..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
    assert!(png.windows(4).any(|w| w == b"IHDR"));
    assert!(png.windows(4).any(|w| w == b"IDAT"));
    assert!(png.windows(4).any(|w| w == b"IEND"));
    let direct = encode_rgb32_png(size, win.pixels())?;
    assert_eq!(png, direct);

    // §3.7 CLDR 六态复数（阿拉伯语/俄语/希伯来语）与货币/紧凑数字格式化
    let forms = PluralForms::new("{n} item", "{n} items")
        .with_zero("no items")
        .with_two("{n} dual")
        .with_few("{n} few")
        .with_many("{n} many");
    assert_eq!(forms.format_for_locale("ar-SA", 0), "no items");
    assert_eq!(forms.format_for_locale("ar-SA", 2), "2 dual");
    assert_eq!(forms.format_for_locale("ar-SA", 5), "5 few");
    assert_eq!(forms.format_for_locale("ar-SA", 25), "25 many");
    assert_eq!(forms.format_for_locale("ru-RU", 21), "21 item");
    assert_eq!(forms.format_for_locale("ru-RU", 23), "23 few");
    assert_eq!(forms.format_for_locale("ru-RU", 25), "25 many");
    assert_eq!(forms.format_for_locale("he-IL", 2), "2 dual");

    assert_eq!(format_compact_number("en-US", 1_500.0), "1.5K");
    assert_eq!(format_compact_number("zh-CN", 25_000.0), "2.5万");
    assert_eq!(format_currency("en-US", 19.9, "USD"), "$19.90");
    assert_eq!(format_currency("de-DE", 19.9, "EUR"), "19,90 €");
    Ok(())
}

#[test]
fn macos_and_linux_platform_runtime_and_notification_sanitization_work()
-> Result<(), Box<dyn std::error::Error>> {
    // Linux notify-send 纯文本净化：移除控制字符，不向正常引号注入反斜杠。
    let cleaned = sanitize_plain_notification_text("Build \"OK\"\n\x07Done");
    assert_eq!(cleaned, "Build \"OK\" Done");

    // PlatformRuntime 三平台提示音静音模式与 Dock 徽章降级行为一致。
    let rt = PlatformRuntime::new();
    rt.play_alert_sound(AlertSoundKind::Default, true)?;
    if !cfg!(target_os = "macos") {
        assert!(rt.set_dock_badge(Some("3")).is_err());
    }
    Ok(())
}

//! Windows / macOS / Linux 三平台同步能力契约与回归测试套件。
//!
//! 本测试文件在三大桌面平台均可直接编译与运行，验证背景材质意图模型、系统代理、
//! 交互通知、WebView 安全边界、文本服务、窗口状态快照与平台能力探测保持三端同步。

extern crate apex as apex_desktop;
use apex_desktop::platform::{
    BackdropFidelity, BackdropRequest, HeadlessNotificationService, HeadlessTextServices,
    HeadlessWebViewService, NativeServices, NotificationAction, NotificationService,
    NotificationSpec, SystemServices, TextServices, WebViewOptions, WebViewService, WindowOptions,
    WindowStateSnapshot, parse_proxy_from_env, read_system_proxy, resolve_backdrop_for_platform,
};

#[test]
fn three_platform_backdrop_proxy_webview_notifications_and_window_state_stay_in_sync()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. 背景材质四字段契约：减少透明度强制 Solid，无合成器诚实 Emulated。
    let solid = resolve_backdrop_for_platform(BackdropRequest::Mica, true, true);
    assert_eq!(solid.effective(), BackdropRequest::Solid);
    assert_eq!(solid.fidelity(), BackdropFidelity::Solid);

    let emulated = resolve_backdrop_for_platform(BackdropRequest::Vibrancy, false, false);
    assert_eq!(emulated.fidelity(), BackdropFidelity::Emulated);

    // 平台特定原生能力校验（三端各自对齐目标合成器）。
    #[cfg(target_os = "windows")]
    {
        let native = resolve_backdrop_for_platform(BackdropRequest::Mica, false, true);
        assert_eq!(native.fidelity(), BackdropFidelity::Native);
    }
    #[cfg(target_os = "macos")]
    {
        let native = resolve_backdrop_for_platform(BackdropRequest::Vibrancy, false, true);
        assert_eq!(native.fidelity(), BackdropFidelity::Native);
    }
    #[cfg(target_os = "linux")]
    {
        let comp = resolve_backdrop_for_platform(BackdropRequest::Acrylic, false, true);
        assert_eq!(comp.fidelity(), BackdropFidelity::Composited);
    }

    // 2. 系统代理读取与凭据脱敏。
    let _env_proxy = read_system_proxy()?;
    let parsed = parse_proxy_from_env(
        Some("http://user:pass@127.0.0.1:8080"),
        None,
        Some("localhost"),
    );
    assert!(!format!("{parsed:?}").contains("pass"));
    assert!(parsed.should_bypass("localhost"));

    // 3. 交互式通知替换与动作回传。
    let mut notif = HeadlessNotificationService::default();
    let id = notif.notify_with(
        NotificationSpec::new("Sync", "Ready")
            .with_identifier("sync-1")
            .with_action(NotificationAction::new("view", "View")),
    )?;
    assert_eq!(id, "sync-1");
    notif.simulate_response("sync-1", "view");
    assert_eq!(
        notif
            .poll_notification_response()
            .as_ref()
            .map(|r| r.action_id()),
        Some("view")
    );

    // 4. WebView scheme 安全白名单。
    let mut wv = HeadlessWebViewService::default();
    let handle = wv.create(WebViewOptions::default())?;
    assert!(wv.navigate(handle, "javascript:alert(1)").is_err());
    wv.navigate(handle, "https://apex.dev")?;
    wv.close(handle);

    // 5. 文本服务与窗口状态快照。
    let mut ts = HeadlessTextServices::default();
    ts.add_misspelling("helo", vec![String::from("hello")]);
    assert_eq!(ts.check("helo world", "en-US").len(), 1);

    let snap = WindowStateSnapshot::new((1024, 640), Some((40.0, 40.0)), false, false, 1.0);
    assert_eq!(snap.logical_size(), (1024, 640));

    let services = std::sync::Arc::new(NativeServices);
    let _caps = services.capabilities();
    let opts = WindowOptions::new("Parity", 800, 600).with_services(services);
    assert!(opts.services().is_some());
    Ok(())
}

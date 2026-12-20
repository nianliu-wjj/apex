//! Integration tests for platform capabilities, native service contracts, notification escaping,
//! cross-app multi-MIME DragDataTransfer, and headless service test doubles.

extern crate apex as apex_desktop;
use std::path::PathBuf;

use apex_desktop::platform::{
    CapabilitySupport, DragDataTransfer, DragEffect, FileDialogSpec, FileFilter, HeadlessServices,
    MenuItemSpec, MenuSpec, NotificationSpec, PlatformCapabilities, ShortcutSpec, SystemServices,
    TraySpec, escape_notification_text,
};

#[test]
fn platform_services_capabilities_escaping_and_cross_app_transfer_work()
-> Result<(), Box<dyn std::error::Error>> {
    let caps = PlatformCapabilities::detect();
    assert_eq!(caps.accessibility(), CapabilitySupport::Supported);
    assert_eq!(caps.clipboard(), CapabilitySupport::Supported);

    // 通知文案防注入转义（反斜杠、双引号、控制字符）。
    let escaped = escape_notification_text("Build \"OK\"\n\t\\done\x07");
    assert!(!escaped.contains('\x07'));
    assert!(escaped.contains("\\\"OK\\\""));
    assert!(escaped.contains("\\\\done"));

    // 菜单、托盘、快捷键规格与 Headless 替身验证。
    let menu = MenuSpec::new(
        "File",
        [
            MenuItemSpec::new("file.open", "Open"),
            MenuItemSpec::new("file.save", "Save").with_enabled(false),
        ],
    );
    assert_eq!(menu.items().len(), 2);
    assert!(!menu.items()[1].is_enabled());

    let tray = TraySpec::new("Apex Tray", menu.clone());
    assert_eq!(tray.tooltip(), "Apex Tray");

    let shortcut = ShortcutSpec::new("app.save", "s").with_ctrl(true);
    assert!(shortcut.ctrl() && !shortcut.alt());

    let mut headless = HeadlessServices::new();
    headless.queue_picked_file(Some(PathBuf::from("notes.md")));
    let dialog = FileDialogSpec::new("Open Markdown")
        .with_filter(FileFilter::new("Markdown", ["md", "markdown"]));
    assert_eq!(
        headless.pick_file(&dialog)?,
        Some(PathBuf::from("notes.md"))
    );

    headless.notify(&NotificationSpec::new("Apex", "Saved successfully"))?;
    assert_eq!(headless.sent_notifications().len(), 1);

    // 跨应用拖放多 MIME 负载与目标协商（#73）。
    let mut transfer = DragDataTransfer::new()
        .with_plain_text("Hello Apex")
        .with_html("<b>Hello Apex</b>")
        .with_file(PathBuf::from("report.pdf"));
    transfer.insert_mime("application/x-apex-node", b"node-42".to_vec());
    assert_eq!(transfer.plain_text(), Some("Hello Apex"));
    assert_eq!(transfer.html(), Some("<b>Hello Apex</b>"));
    assert_eq!(transfer.files().len(), 1);
    assert_eq!(
        transfer.mime("application/x-apex-node"),
        Some(b"node-42".as_slice())
    );
    assert_eq!(
        transfer.negotiate_effect(DragEffect::Copy, &[DragEffect::Move, DragEffect::Copy]),
        DragEffect::Copy
    );
    assert_eq!(
        transfer.negotiate_effect(DragEffect::Link, &[DragEffect::Copy]),
        DragEffect::None
    );
    Ok(())
}

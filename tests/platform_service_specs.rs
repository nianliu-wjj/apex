//! Service specifications, independent response queues and transfer negotiation.

extern crate apex as apex_desktop;
use std::path::PathBuf;

use apex_desktop::platform::{
    DragDataTransfer, DragEffect, FileDialogSpec, FileFilter, HeadlessServices, MenuItemSpec,
    MenuSpec, NotificationSpec, ShortcutSpec, SystemServices, TraySpec, escape_notification_text,
};

#[test]
fn service_specs_preserve_titles_paths_filters_and_shortcut_modifiers() {
    let filter = FileFilter::new("Images", ["png", "jpg"]);
    assert_eq!(filter.name(), "Images");
    assert_eq!(filter.extensions(), ["png", "jpg"]);
    let spec = FileDialogSpec::new("Open")
        .with_directory("folder")
        .with_filter(filter.clone());
    assert_eq!(spec.title(), "Open");
    assert_eq!(spec.directory(), Some(&PathBuf::from("folder")));
    assert_eq!(spec.filters(), [filter]);
    assert!(FileDialogSpec::new("").directory().is_none());
    let item = MenuItemSpec::new("save", "Save").with_enabled(false);
    assert_eq!(
        (item.id(), item.label(), item.is_enabled()),
        ("save", "Save", false)
    );
    let menu = MenuSpec::new("File", [item]);
    assert_eq!(menu.title(), "File");
    let tray = TraySpec::new("Tray", menu.clone());
    assert_eq!(tray.menu(), &menu);
    let shortcut = ShortcutSpec::new("save", "s")
        .with_ctrl(true)
        .with_alt(true)
        .with_shift(true)
        .with_super(true);
    assert_eq!(
        (
            shortcut.id(),
            shortcut.key(),
            shortcut.ctrl(),
            shortcut.alt(),
            shortcut.shift(),
            shortcut.super_key()
        ),
        ("save", "s", true, true, true, true)
    );
}

#[test]
fn headless_dialog_queues_keep_fifo_cancellation_and_service_isolation()
-> Result<(), Box<dyn std::error::Error>> {
    let mut services = HeadlessServices::new();
    let spec = FileDialogSpec::new("Dialog");
    services.queue_picked_file(None);
    services.queue_picked_file(Some(PathBuf::from("picked")));
    services.queue_saved_file(Some(PathBuf::from("saved")));
    services.queue_picked_folder(Some(PathBuf::from("folder")));
    assert_eq!(services.pick_file(&spec)?, None);
    assert_eq!(services.pick_folder(&spec)?, Some(PathBuf::from("folder")));
    assert_eq!(services.save_file(&spec)?, Some(PathBuf::from("saved")));
    assert_eq!(services.pick_file(&spec)?, Some(PathBuf::from("picked")));
    assert_eq!(services.pick_file(&spec)?, None);
    assert_eq!(services.save_file(&spec)?, None);
    assert_eq!(services.pick_folder(&spec)?, None);
    for index in 0..2 {
        services.notify(&NotificationSpec::new(index.to_string(), "body"))?;
    }
    assert_eq!(services.sent_notifications()[0].title(), "0");
    assert_eq!(services.sent_notifications()[1].body(), "body");
    assert_eq!(
        services.capabilities(),
        apex_desktop::platform::PlatformCapabilities::detect()
    );
    Ok(())
}

#[test]
fn drag_data_replaces_custom_mime_and_requires_mutually_accepted_effect() {
    let mut transfer = DragDataTransfer::new();
    assert_eq!(transfer.plain_text(), None);
    assert_eq!(transfer.html(), None);
    assert!(transfer.files().is_empty());
    transfer.insert_mime("type", vec![1]);
    transfer.insert_mime("type", vec![2]);
    assert_eq!(transfer.mime("type"), Some([2].as_slice()));
    assert_eq!(transfer.mime("missing"), None);
    for effect in [
        DragEffect::None,
        DragEffect::Copy,
        DragEffect::Move,
        DragEffect::Link,
    ] {
        assert_eq!(transfer.negotiate_effect(effect, &[effect]), effect);
        assert_eq!(transfer.negotiate_effect(effect, &[]), DragEffect::None);
    }
    assert_eq!(
        escape_notification_text("中文\r\n\t\0\x7f\\\""),
        "中文   \\\\\\\""
    );
}

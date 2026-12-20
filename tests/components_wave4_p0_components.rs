//! Wave 4 缺失 P0 组件与关键组件修复综合验收测试。

use std::rc::Rc;

use apex::components::widgets::{
    AsyncImageState, CommandPaletteEntry, CommandPaletteNestedState, CommandPalettePage,
    DropdownMenuNode, NavigationMenuItem, QrCodeCorrection, QrCodeModel, QrCodeRenderOptions,
    ToastState, Variant, async_image_view, command_palette_nested, dropdown_menu_tree_view,
    navigation_menu_view,
};
use apex::components::{
    Element, FieldRule, FieldState, OverlayKind, OverlayRequest, OverlayRoot, RichTextModel,
    TextOverflow, TextSpan, Theme, Ui, UiConfig, ValidationIssue, ValidationTrigger, ellipsis_view,
    form_item, overlay_surface,
};
use apex::core::{Color, PhysicalSize, Rect};
use apex::reactive::Reactive;
use apex::scene::{Bitmap, BitmapFormat, Scene};
use apex::text::TextSystem;

#[test]
fn sonner_toast_promise_resolve_reject_and_push_rich_work() {
    let mut toasts = ToastState::new(4);
    let pid = toasts.promise("Uploading...");
    assert_eq!(toasts.len(), 1);
    assert!(toasts.items()[0].is_loading());
    // Loading 状态的 promise Toast 不会因 tick 超时消失。
    toasts.tick(60_000);
    assert_eq!(toasts.len(), 1);

    assert!(toasts.resolve(pid, "Uploaded!", 2_000));
    assert!(!toasts.items()[0].is_loading());
    assert_eq!(toasts.items()[0].variant(), Variant::Primary);

    let pid2 = toasts.promise("Deploying...");
    assert!(toasts.reject(pid2, "Network failed", 3_000));
    assert_eq!(toasts.items()[1].variant(), Variant::Danger);

    let rid = toasts.push_rich(
        "Update ready",
        Some(String::from("v0.2.0 downloaded")),
        Variant::Primary,
        Some(String::from("Restart")),
        5_000,
    );
    assert!(rid > pid2);
    assert_eq!(toasts.items()[2].description(), Some("v0.2.0 downloaded"));
    assert_eq!(toasts.items()[2].action_label(), Some("Restart"));
}

#[test]
fn shadcn_combo_async_image_ellipsis_richtext_form_overlay_mount_cleanly()
-> Result<(), Box<dyn std::error::Error>> {
    let cfg = UiConfig::default();

    let dd_nodes = vec![
        DropdownMenuNode::leaf("new", "New File").with_shortcut("Ctrl+N"),
        DropdownMenuNode::submenu(
            "export",
            "Export",
            vec![
                DropdownMenuNode::leaf("pdf", "Export PDF"),
                DropdownMenuNode::leaf("svg", "Export SVG"),
            ],
        ),
    ];
    let dd = dropdown_menu_tree_view(&dd_nodes, &[String::from("export")], &cfg, |_| {}, |_| {});

    let mut cp_state = CommandPaletteNestedState::new(vec![
        CommandPalettePage::new(
            "root",
            "Commands",
            vec![
                CommandPaletteEntry::command("save", "Save File").with_shortcut("Ctrl+S"),
                CommandPaletteEntry::page_link("theme", "Change Theme", "themes"),
            ],
        ),
        CommandPalettePage::new(
            "themes",
            "Themes",
            vec![CommandPaletteEntry::command("dark", "Dark Mode")],
        ),
    ]);
    assert!(cp_state.push_page("themes"));
    assert_eq!(cp_state.depth(), 2);
    cp_state.set_query("dark");
    assert_eq!(cp_state.filtered_entries().len(), 1);
    let cp = command_palette_nested(&cp_state, &cfg, |_| {}, || {}, |_| {}, |_| {});

    let nav_items = vec![
        NavigationMenuItem::new("docs", "Docs", "Pure-Rust desktop UI guides"),
        NavigationMenuItem::new("api", "API", "28 workspace crates"),
    ];
    let nav = navigation_menu_view(&nav_items, Some("docs"), &cfg, |_| {});

    let bmp = Bitmap::new(
        PhysicalSize::new(2, 2),
        BitmapFormat::Rgba8Srgb,
        vec![255; 16],
    )?;
    let img_loading =
        async_image_view("banner", &AsyncImageState::Loading, 80.0, 40.0, &cfg, || {});
    let img_ready = async_image_view(
        "banner",
        &AsyncImageState::Ready(bmp),
        80.0,
        40.0,
        &cfg,
        || {},
    );
    let img_err = async_image_view(
        "banner",
        &AsyncImageState::Failed(String::from("404")),
        80.0,
        40.0,
        &cfg,
        || {},
    );

    let ell = ellipsis_view(
        "A very long paragraph that must be clamped cleanly",
        16,
        false,
        &cfg,
        |_| {},
    );
    let rt = RichTextModel::new(vec![
        TextSpan::new("See "),
        TextSpan::new("Apex Docs").with_link("https://apex.dev"),
    ])
    .with_overflow(TextOverflow::Ellipsis);
    let rt_clamped = rt.to_element(&Theme::LIGHT);
    let rt_links = rt.to_element_interactive(&Theme::LIGHT, |_| {});

    let reactive = Reactive::default();
    let mut field_raw = FieldState::new(&reactive, "email", "");
    field_raw.add_rule(FieldRule::new(ValidationTrigger::Submit, |v| {
        if v.is_empty() {
            Err(ValidationIssue::error("Required"))
        } else {
            Ok(())
        }
    }));
    let field = Rc::new(field_raw);
    let _ = field.validate_sync(ValidationTrigger::Submit);
    let fi = form_item("Email", &field, Element::text("input"));

    let viewport = Rect::from_xywh(0.0, 0.0, 640.0, 800.0).ok_or("vp")?;
    let mut overlays = OverlayRoot::default();
    let _ = overlays.push(
        OverlayRequest::new(OverlayKind::Dialog, "Confirm", (220.0, 120.0)),
        viewport,
    );
    let entry = overlays.entries().first().ok_or("overlay entry")?;
    let ov = overlay_surface(entry, Element::text("Body"), Some(|| {}));

    let root = Element::column([
        dd,
        cp,
        nav,
        img_loading,
        img_ready,
        img_err,
        ell,
        rt_clamped,
        rt_links,
        fi,
        ov,
    ])
    .width(640.0)
    .height(800.0);

    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
    ui.set_view(&mut scene, root)?;
    ui.sync(&mut scene, PhysicalSize::new(640, 800), 1.0)?;
    assert!(!scene.paint_items().is_empty());
    Ok(())
}

#[test]
fn qr_code_bitmap_honors_alpha_padding_target_size_and_icon_slot()
-> Result<(), Box<dyn std::error::Error>> {
    let model = QrCodeModel::encode_text("https://apex.dev", QrCodeCorrection::High)?;
    let opts = QrCodeRenderOptions::default()
        .with_colors(Color::rgb(10, 20, 30), Color::rgb(240, 245, 250))
        .with_alpha(200, 120)
        .with_padding_px(12)
        .with_target_size_px(160)
        .with_icon_size_pct(20);
    let bmp = model.bitmap(&opts)?;
    assert_eq!(*bmp.size().width(), 160);
    assert_eq!(*bmp.size().height(), 160);
    // 左上角 padding 像素必须带有 light_alpha = 120。
    assert_eq!(bmp.bytes()[3], 120);
    // 正中心 icon 挖空区域像素必须是背景色（alpha == 120），而不是深色模块。
    let center = (80 * 160 + 80) * 4;
    assert_eq!(bmp.bytes()[center + 3], 120);
    // 确认至少存在带 dark_alpha = 200 的深色模块。
    assert!(bmp.bytes().chunks_exact(4).any(|px| px[3] == 200));
    Ok(())
}

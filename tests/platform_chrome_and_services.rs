//! Tests for 7-tuple surface material contracts, Win11 Snap Layouts titlebar hit regions,
//! cutout click-through masks, OS theme/IME surrounding text, and extended desktop services.

extern crate apex as apex_base;
extern crate apex as apex_desktop;
use apex_base::core::{Point, Rect, RoundedRectHit};
use apex_desktop::platform::{
    AutoLaunchPolicy, Backdrop, ChromeHitResult, CutoutWindowMask, DockBadgeSpec,
    FileAssociationSpec, HiddenWindowHeartbeat, ImeReplaceRequest, MenuReservedRole,
    NotificationCategory, OsColorScheme, SurfaceBackend, SurfaceContract, SurfaceFidelity,
    SurfaceMode, SurroundingTextReply, SystemAppearance, TitleBarHitRegion, UrlSchemeSpec,
    resolve_surface_contract,
};

#[test]
fn surface_contract_separates_capability_probe_from_apply_success_and_guards_clear_pixels() {
    // 模拟探测支持 Mica 但系统施用失败：必须同帧回退 PaintedOpaque 且禁止清透明像素。
    let fallback = resolve_surface_contract(
        &[
            Backdrop::Vibrancy { dark: true },
            Backdrop::LiquidGlass { clear: false },
        ],
        |_effect| Some((SurfaceBackend::WindowsDwm, SurfaceFidelity::Native)),
        |_effect| Err(String::from("DWM backdrop apply denied in remote session")),
    );
    assert_eq!(*fallback.surface_mode(), SurfaceMode::PaintedOpaque);
    assert!(!fallback.is_platform_applied());
    assert!(!fallback.allows_clear_pixels());
    assert!(fallback.reason().contains("DWM"));

    // 施用成功时切入 CompositedTransparent 并开放透明清除权限。
    let applied = resolve_surface_contract(
        &[
            Backdrop::LiquidGlass { clear: false },
            Backdrop::Vibrancy { dark: true },
        ],
        |effect| {
            (effect == Backdrop::Vibrancy { dark: true })
                .then_some((SurfaceBackend::MacOsVisualEffect, SurfaceFidelity::Native))
        },
        |_effect| Ok(()),
    );
    assert_eq!(
        *applied.effective_effect(),
        Backdrop::Vibrancy { dark: true }
    );
    assert_eq!(*applied.surface_mode(), SurfaceMode::CompositedTransparent);
    assert!(applied.is_platform_applied());
    assert!(applied.allows_clear_pixels());
    let _: SurfaceContract = applied;
}

#[test]
fn titlebar_hit_region_supports_win11_snap_maximize_and_excludes_interactive_controls()
-> Result<(), Box<dyn std::error::Error>> {
    let bar = Rect::from_xywh(0.0, 0.0, 1200.0, 36.0).ok_or("bar")?;
    let search_input = Rect::from_xywh(300.0, 6.0, 240.0, 24.0).ok_or("search")?;
    let max_btn = Rect::from_xywh(1110.0, 0.0, 45.0, 36.0).ok_or("max")?;
    let close_btn = Rect::from_xywh(1155.0, 0.0, 45.0, 36.0).ok_or("close")?;

    let region = TitleBarHitRegion::new(bar)
        .with_maximize_button(max_btn)
        .with_close_button(close_btn)
        .with_excluded_rect(search_input);

    // 物理像素 (2250, 30) 在 2.0 DPI 下对应逻辑 (1125, 15)，应命中 MaximizeButton（触发 Win11 Snap Layouts）。
    assert_eq!(
        region.hit_test_physical(Point::new(2250.0, 30.0), 2.0),
        ChromeHitResult::MaximizeButton
    );
    assert_eq!(
        region.hit_test_physical(Point::new(2340.0, 30.0), 2.0),
        ChromeHitResult::CloseButton
    );
    // 排除区内的搜索框返回 Client，不被标题栏劫持拖动。
    assert_eq!(
        region.hit_test_logical(Point::new(350.0, 18.0)),
        ChromeHitResult::Client
    );
    assert_eq!(
        region.hit_test_logical(Point::new(100.0, 18.0)),
        ChromeHitResult::Caption
    );
    Ok(())
}

#[test]
fn cutout_mask_passes_through_transparent_corners_and_retains_capture_while_dragging()
-> Result<(), Box<dyn std::error::Error>> {
    let card = Rect::from_xywh(20.0, 20.0, 200.0, 120.0).ok_or("card")?;
    let mut mask = CutoutWindowMask::new();
    mask.add_region(RoundedRectHit::new(card, 24.0));

    assert!(mask.captures_pointer(Point::new(100.0, 80.0)));
    // 卡片圆角外透明区域穿透。
    assert!(!mask.captures_pointer(Point::new(21.0, 21.0)));
    assert!(!mask.captures_pointer(Point::new(5.0, 5.0)));

    // 拖拽开始后即使移入透明区仍必须保持指针捕获。
    mask.set_dragging(true);
    assert!(mask.captures_pointer(Point::new(5.0, 5.0)));
    Ok(())
}

#[test]
fn ime_surrounding_text_system_appearance_and_extended_services_work() {
    let doc = "Hello 中文测试世界! More text around caret.";
    let reply = SurroundingTextReply::from_document(doc, 15, Some(6..15));
    assert!(reply.text().chars().count() <= 512);
    assert!(reply.marked_range().is_some());

    let replace = ImeReplaceRequest::new(6..15, "日本語");
    assert_eq!(replace.replacement(), "日本語");

    let appearance = SystemAppearance::new(OsColorScheme::HighContrast, true, true);
    assert_eq!(*appearance.color_scheme(), OsColorScheme::HighContrast);
    assert!(appearance.is_reduced_motion());

    let mut heartbeat = HiddenWindowHeartbeat::new(90);
    heartbeat.set_visible(false);
    heartbeat.mark_dirty();
    heartbeat.mark_dirty();
    assert!(heartbeat.has_pending_full_redraw());
    assert!(heartbeat.should_run_logic_tick(90));
    // 窗口重新可见时要求补全量绘制。
    assert!(heartbeat.set_visible(true));

    let _role = MenuReservedRole::Quit;
    let _cat = NotificationCategory::new("alert.build", vec!["retry".into(), "dismiss".into()]);
    let _badge = DockBadgeSpec::new("3");
    let _auto = AutoLaunchPolicy::new("ApexApp", true);
    let _assoc = FileAssociationSpec::new("md", "Markdown Document");
    let _scheme = UrlSchemeSpec::new("apex", "Apex Deep Link");
}

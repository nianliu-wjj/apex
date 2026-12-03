//! Integration tests for M4 foundations: ConfigProvider, OverlayRoot collision/modals, Form validation.

use std::time::Duration;

use apex_components::{
    AsyncFieldRule, ConfigOverrides, Density, Direction, Element, FieldRule, FieldState, FormModel,
    OverlayKind, OverlayRequest, OverlayRoot, Placement, Theme, UiConfig, ValidationIssue,
    ValidationTrigger, form_item, overlay_surface,
};
use apex_core::{Point, Rect};
use apex_reactive::Reactive;

#[test]
fn config_merges_nested_overrides_and_tracks_token_version() {
    let base = UiConfig::new();
    assert_eq!(base.direction(), Direction::Ltr);
    assert_eq!(base.density(), Density::Comfortable);
    assert_eq!(base.version(), 1);

    let child = UiConfig::merge(
        &base,
        &ConfigOverrides::new()
            .theme(Theme::DARK)
            .direction(Direction::Rtl)
            .density(Density::Compact)
            .locale("ar-SA")
            .reduced_motion(true),
    );
    assert_eq!(child.theme(), Theme::DARK);
    assert_eq!(child.direction(), Direction::Rtl);
    assert_eq!(child.density(), Density::Compact);
    assert_eq!(child.locale(), "ar-SA");
    assert!(child.reduced_motion());
    assert_eq!(child.version(), 2);

    // No-op override keeps version stable.
    let same = UiConfig::merge(&child, &ConfigOverrides::new().density(Density::Compact));
    assert_eq!(same.version(), 2);
}

#[test]
fn overlay_root_flips_on_collision_enforces_z_order_and_handles_modals() -> anyhow::Result<()> {
    let viewport =
        Rect::from_xywh(0.0, 0.0, 400.0, 300.0).ok_or_else(|| anyhow::anyhow!("valid viewport"))?;
    let mut root = OverlayRoot::with_z_base(2000);

    // Anchor near bottom edge: BottomStart should flip to above the anchor.
    let bottom_anchor =
        Rect::from_xywh(350.0, 260.0, 40.0, 30.0).ok_or_else(|| anyhow::anyhow!("valid anchor"))?;
    let pop_id = root.push(
        OverlayRequest::new(OverlayKind::Popover, "Menu", (120.0, 80.0))
            .anchor(bottom_anchor)
            .placement(Placement::BottomStart),
        viewport,
    );
    let pop_entry = root.get(pop_id).cloned();
    assert!(pop_entry.is_some());
    if let Some(entry) = pop_entry {
        let [left, top, right, bottom] = entry.rect().edges();
        assert_eq!(entry.z(), 2000);
        assert!(bottom <= 260.0, "popover must flip above bottom anchor");
        assert!(right <= 400.0 && left >= 0.0 && top >= 0.0);
        let _surface = overlay_surface(&entry, Element::text("Item 1"), Some(|| {}));
    }
    assert!(!root.is_scroll_locked());

    // Push a modal AlertDialog above the popover.
    let alert_id = root.push(
        OverlayRequest::new(OverlayKind::AlertDialog, "Confirm Delete", (220.0, 140.0)),
        viewport,
    );
    assert!(root.is_scroll_locked());
    assert_eq!(root.active_focus_trap().map(|e| e.id()), Some(alert_id));
    assert_eq!(root.top_at(Point { x: 200.0, y: 150.0 }), Some(alert_id));

    // AlertDialog ignores outside click and Escape.
    assert_eq!(root.handle_outside_click(Point { x: 5.0, y: 5.0 }), None);
    assert_eq!(root.handle_escape(), None);
    assert!(root.dismiss(alert_id));

    // Now popover is top and dismisses on Escape.
    assert!(!root.is_scroll_locked());
    assert_eq!(root.handle_escape(), Some(pop_id));
    assert!(root.entries().is_empty());
    Ok(())
}

#[test]
fn form_pauses_change_validation_during_ime_and_runs_concurrent_async_rules() {
    let reactive = Reactive::default();
    let mut form = FormModel::new();

    let mut username = FieldState::new(&reactive, "username", "");
    username.add_rule(FieldRule::new(ValidationTrigger::Change, |val| {
        if val.trim().is_empty() {
            return Err(ValidationIssue::error("用户名不能为空"));
        }
        if val.len() < 4 {
            return Err(ValidationIssue::warning("建议长度至少 4 位"));
        }
        Ok(())
    }));
    username.add_async_rule(AsyncFieldRule::new(ValidationTrigger::Submit, |val| {
        std::thread::sleep(Duration::from_millis(5));
        if val == "admin" {
            return Err(ValidationIssue::error("用户名已被占用"));
        }
        Ok(())
    }));

    let field = form.register(username);

    // During IME composition, Change rules are paused.
    field.set_composing(true);
    field.set_value("");
    assert!(field.errors().is_empty());

    // Ending composition runs validation on committed value.
    field.set_composing(false);
    assert_eq!(field.errors(), vec!["用户名不能为空"]);

    // Short value yields warning only (valid to submit synchronously).
    field.set_value("ada");
    assert!(field.errors().is_empty());
    assert_eq!(field.warnings(), vec!["建议长度至少 4 位"]);
    let _item = form_item("Username", &field, Element::text(field.value()));

    // Concurrent async validation catches reserved name.
    field.set_value("admin");
    let report = form.validate_all();
    assert!(!report.is_valid());
    assert_eq!(
        report.errors().get("username"),
        Some(&vec![String::from("用户名已被占用")])
    );

    // Valid name clears errors.
    field.set_value("grace_hopper");
    let ok_report = form.validate_all();
    assert!(ok_report.is_valid());
}

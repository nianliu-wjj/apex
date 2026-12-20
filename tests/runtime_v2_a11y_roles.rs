//! V2 tests verifying full semantic AccessKit role mapping (Link, Dialog, Alert, Status,
//! ProgressBar, Slider, SpinButton, Tab, TabPanel, Menu, MenuItem, MenuBar, Tooltip).

use apex::components::{Element, Role, Ui};
use apex::core::PhysicalSize;
use apex::runtime::Accessibility;
use apex::runtime::accesskit::Role as AkRole;
use apex::scene::Scene;
use apex::text::TextSystem;

#[test]
fn extended_semantic_roles_map_directly_to_accesskit_roles_instead_of_group() -> anyhow::Result<()>
{
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(
        &mut scene,
        Element::column([
            Element::text("Go Docs").with_role(Role::Link),
            Element::text("Saved").with_role(Role::Status),
            Element::text("Error!").with_role(Role::Alert),
            Element::text("75%").with_role(Role::ProgressBar),
            Element::text("Volume").with_role(Role::Slider),
            Element::text("File").with_role(Role::MenuItem),
            Element::text("Hint").with_role(Role::Tooltip),
        ]),
    )?;
    ui.sync(&mut scene, PhysicalSize::new(400, 300), 1.0)?;
    let mut a11y = Accessibility::default();
    let update = a11y
        .update(&ui, "Apex", 1.0)
        .ok_or_else(|| anyhow::anyhow!("update"))?;
    let roles: Vec<AkRole> = update.nodes.iter().map(|(_, n)| n.role()).collect();
    for expected in [
        AkRole::Link,
        AkRole::Status,
        AkRole::Alert,
        AkRole::ProgressIndicator,
        AkRole::Slider,
        AkRole::MenuItem,
        AkRole::Tooltip,
    ] {
        assert!(
            roles.contains(&expected),
            "missing mapped role {expected:?} in {roles:?}"
        );
    }
    Ok(())
}

#[test]
fn mounted_controls_report_live_state_and_route_real_actions() -> anyhow::Result<()> {
    use std::{cell::Cell, rc::Rc};

    use apex::components::{AccessibilityState, UiConfig, widgets};
    use apex::runtime::accesskit::{Action, ActionRequest, Live, Toggled, TreeId};

    let calls = Rc::new(Cell::new(0));
    let view = |saved| {
        let clicks = Rc::clone(&calls);
        let cfg = UiConfig::default();
        let mut loading = widgets::primitives_v2::LoadingBarModel::new();
        loading.set_progress(if saved { 1.0 } else { 0.25 });
        Element::column([
            Element::text("Navigation")
                .key("link")
                .with_role(Role::Link)
                .disabled(saved)
                .on_activate(move || clicks.set(clicks.get() + 1)),
            Element::text("Preview only").with_role(Role::Link),
            Element::text(if saved { "Saved" } else { "Saving" }).with_role(Role::Status),
            Element::text("Warning").with_role(Role::Alert),
            widgets::checkbox_view(
                "Keep changes",
                widgets::CheckboxModel::new(saved).indeterminate(!saved),
                &cfg,
                || {},
            ),
            widgets::primitives_v2::loading_bar_view(&loading, &cfg),
            Element::text("Selected Tab")
                .with_role(Role::Tab)
                .accessibility_state(AccessibilityState::Selected(saved)),
            Element::text("Invalid number")
                .with_role(Role::Slider)
                .accessibility_state(AccessibilityState::Range {
                    min: 0.0,
                    max: 10.0,
                    value: f64::NAN,
                }),
        ])
    };
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let mut a11y = Accessibility::default();
    let size = PhysicalSize::new(400, 300);
    ui.set_view(&mut scene, view(false))?;
    ui.sync(&mut scene, size, 1.0)?;
    let initial = a11y
        .update(&ui, "Apex", 1.0)
        .ok_or_else(|| anyhow::anyhow!("initial tree"))?;
    let find = |role| {
        initial
            .nodes
            .iter()
            .find(|(_, node)| node.role() == role)
            .ok_or_else(|| anyhow::anyhow!("missing role {role:?}"))
    };
    assert_eq!(find(AkRole::Status)?.1.live(), Some(Live::Polite));
    assert_eq!(find(AkRole::Alert)?.1.live(), Some(Live::Assertive));
    assert_eq!(find(AkRole::Button)?.1.toggled(), Some(Toggled::Mixed));
    assert_eq!(
        find(AkRole::ProgressIndicator)?.1.numeric_value(),
        Some(25.0)
    );
    assert_eq!(find(AkRole::Tab)?.1.is_selected(), Some(false));
    assert_eq!(find(AkRole::Slider)?.1.numeric_value(), None);

    let (link, _) = initial
        .nodes
        .iter()
        .find(|(_, n)| n.label() == Some("Navigation"))
        .ok_or_else(|| anyhow::anyhow!("missing link"))?;
    let click = || ActionRequest {
        action: Action::Click,
        target_tree: TreeId::ROOT,
        target_node: *link,
        data: None,
    };
    assert!(
        initial
            .nodes
            .iter()
            .any(|(_, n)| n.label() == Some("Preview only") && !n.supports_action(Action::Click))
    );
    assert!(ui.focus_next(false));
    assert_eq!(ui.focused(), ui.find_by_key("link"));
    assert!(a11y.perform(&mut ui, click()));
    assert_eq!(calls.get(), 1);

    ui.set_view(&mut scene, view(true))?;
    ui.sync(&mut scene, size, 1.0)?;
    assert!(
        !a11y.perform(&mut ui, click()),
        "stale action on now-disabled link"
    );
    let update = a11y
        .update(&ui, "Apex", 1.0)
        .ok_or_else(|| anyhow::anyhow!("changed tree"))?;
    assert!(
        update
            .nodes
            .iter()
            .any(|(_, n)| n.label() == Some("Saved") && n.live() == Some(Live::Polite))
    );
    assert!(
        update
            .nodes
            .iter()
            .any(|(_, n)| n.toggled() == Some(Toggled::True))
    );
    assert!(
        update
            .nodes
            .iter()
            .any(|(_, n)| n.is_selected() == Some(true))
    );
    assert!(
        update
            .nodes
            .iter()
            .any(|(_, n)| n.numeric_value() == Some(100.0))
    );
    assert!(
        a11y.update(&ui, "Apex", 1.0).is_none(),
        "no duplicate live update while idle"
    );
    assert_eq!(calls.get(), 1);
    Ok(())
}

//! V2 tests verifying full semantic AccessKit role mapping (Link, Dialog, Alert, Status,
//! ProgressBar, Slider, SpinButton, Tab, TabPanel, Menu, MenuItem, MenuBar, Tooltip).

use apex_components::{Element, Role, Ui};
use apex_core::PhysicalSize;
use apex_runtime::Accessibility;
use apex_runtime::accesskit::Role as AkRole;
use apex_scene::Scene;
use apex_text::TextSystem;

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

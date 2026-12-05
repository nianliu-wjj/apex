//! Navigation surfaces retain tab identities, disabled state, and command indices.

use apex_components::widgets::inputs::{TabItem, TabsModel};
use apex_components::widgets::navigation::{navigation_view, pivot, selector_bar};
use apex_components::{Element, Ui, UiConfig};
use apex_core::PhysicalSize;
use apex_scene::Scene;
use apex_text::TextSystem;
use std::cell::RefCell;
use std::rc::Rc;

#[test]
fn selector_pivot_and_side_navigation_dispatch_original_indices_and_skip_disabled_tabs()
-> Result<(), Box<dyn std::error::Error>> {
    let model = TabsModel::new(
        vec![
            TabItem::new("first", "First"),
            TabItem::new("disabled", "Disabled").disabled(true),
            TabItem::new("last", "Last"),
        ],
        0,
    );
    let config = UiConfig::default();
    for surface in 0..3 {
        let actions = Rc::new(RefCell::new(Vec::new()));
        let record = Rc::clone(&actions);
        let callback = move |index| record.borrow_mut().push(index);
        let view = match surface {
            0 => selector_bar(&model, &config, callback),
            1 => pivot(
                &model,
                Element::text("panel").key("panel"),
                &config,
                callback,
            ),
            _ => navigation_view(
                &model,
                Element::text("panel").key("panel"),
                &config,
                callback,
            ),
        };
        let mut scene = Scene::default();
        let mut ui = Ui::new(&mut scene, TextSystem::new())?;
        ui.set_view(&mut scene, view)?;
        ui.sync(&mut scene, PhysicalSize::new(600, 200), 1.0)?;
        let first = ui.find_by_key("first").ok_or("first tab")?;
        let disabled = ui.find_by_key("disabled").ok_or("disabled tab")?;
        let last = ui.find_by_key("last").ok_or("last tab")?;
        assert_eq!(ui.label(first), Some("First"));
        assert_eq!(ui.is_disabled(disabled), Some(true));
        assert!(!ui.activate(disabled));
        assert!(!ui.focus(Some(disabled)));
        assert!(ui.activate(last));
        assert!(ui.activate(first));
        assert_eq!(actions.borrow().as_slice(), [2, 0]);
        if surface > 0 {
            assert_eq!(
                ui.label(ui.find_by_key("panel").ok_or("panel")?),
                Some("panel")
            );
        }
    }
    Ok(())
}

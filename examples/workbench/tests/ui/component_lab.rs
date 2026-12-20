use super::common::View;
use apex::components::Role;
use apex::reactive::Reactive;
use apex_test::SceneQuery;
use apex_workbench::{
    state::WorkbenchState,
    telemetry::{SamplingMode, TargetRefreshRate},
    ui::component_lab::render_component_lab,
};

#[test]
fn component_controls_run_callbacks_and_keep_numeric_values_in_sync() -> anyhow::Result<()> {
    let graph = Reactive::default();
    let state = WorkbenchState::new(
        &graph,
        SamplingMode::Continuous,
        TargetRefreshRate::Hz120,
        true,
    );
    let render_state = state.clone();
    let mut view = View::new(graph, move || {
        render_component_lab(&render_state, &render_state.ui_config(), 900.0)
    })?;
    view.activate("lab-switch")?;
    assert!(!state.auto_sync());
    assert!(view.labels()?.contains(&"已暂停".to_owned()));
    view.activate("lab-checkbox")?;
    assert!(!state.verbose_hints());
    for label in ["+", "-"] {
        let before = state.slider_value();
        let ui = view.ui()?;
        let buttons: Vec<_> = SceneQuery::new(ui, &view.scene)
            .all_nodes()
            .into_iter()
            .filter(|&id| ui.role(id) == Some(Role::Button) && ui.label(id) == Some(label))
            .collect();
        assert_eq!(buttons.len(), 2, "slider and number controls");
        for button in buttons {
            assert!(ui.activate(button));
        }
        assert_eq!(
            state.slider_value(),
            before + if label == "+" { 8.0 } else { -8.0 }
        );
        view.sync()?;
    }
    for index in 0..3 {
        let ui = view.ui()?;
        let accordion = ui
            .find_by_key(&format!("acc-{index}"))
            .ok_or_else(|| anyhow::anyhow!("accordion"))?;
        let header = ui
            .children(accordion)
            .and_then(|children| children.first())
            .copied()
            .ok_or_else(|| anyhow::anyhow!("accordion header"))?;
        assert!(ui.activate(header));
        view.sync()?;
        assert_eq!(state.accordion_open(), index);
    }
    Ok(())
}

#[test]
fn controlled_email_input_validates_the_value_entered_through_the_ui() -> anyhow::Result<()> {
    let graph = Reactive::default();
    let state = WorkbenchState::new(
        &graph,
        SamplingMode::Continuous,
        TargetRefreshRate::Hz120,
        true,
    );
    let render_state = state.clone();
    let mut view = View::new(graph, move || {
        render_component_lab(&render_state, &render_state.ui_config(), 900.0)
    })?;
    for (value, valid) in [("invalid", false), ("dev@apex.local", true)] {
        let input = view
            .ui()?
            .find_by_key("lab-email-input")
            .ok_or_else(|| anyhow::anyhow!("email input"))?;
        let ui = view
            .host
            .ui_mut()
            .ok_or_else(|| anyhow::anyhow!("mounted UI"))?;
        assert!(ui.set_input_value(input, value));
        view.sync()?;
        assert_eq!(state.email_input(), value);
        view.activate("lab-email-submit")?;
        assert_eq!(state.email_feedback().0, valid);
        assert!(view.labels()?.contains(&format!(
            "校验状态：{}",
            if valid { "正常" } else { "错误" }
        )));
    }
    Ok(())
}

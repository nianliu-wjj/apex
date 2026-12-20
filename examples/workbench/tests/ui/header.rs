use super::common::View;
use apex::components::Density;
use apex::reactive::Reactive;
use apex_workbench::{
    state::WorkbenchState,
    telemetry::{SamplingMode, TargetRefreshRate},
    ui::header::render_header,
};

#[test]
fn toolbar_controls_update_mode_rate_theme_and_density() -> anyhow::Result<()> {
    let graph = Reactive::default();
    let state = WorkbenchState::new(
        &graph,
        SamplingMode::Continuous,
        TargetRefreshRate::Hz120,
        true,
    );
    let render_state = state.clone();
    let mut view = View::new(graph, move || {
        render_header(&render_state, &render_state.ui_config())
    })?;
    view.activate("header-mode-toggle")?;
    assert_eq!(state.sampling_mode(), SamplingMode::OnDemandIdle);
    assert!(view.labels()?.contains(&"切到持续刷新".to_owned()));
    view.activate("header-mode-toggle")?;
    assert_eq!(state.sampling_mode(), SamplingMode::Continuous);
    for rate in TargetRefreshRate::ALL {
        view.activate(&format!("rate-{}", rate.hz()))?;
        assert_eq!(state.target_rate(), rate);
    }
    view.activate("header-theme-toggle")?;
    assert!(!state.is_dark_theme());
    assert!(view.labels()?.contains(&"深色主题".to_owned()));
    view.activate("header-theme-toggle")?;
    assert!(state.is_dark_theme());
    view.activate("header-density-toggle")?;
    assert_eq!(state.density(), Density::Compact);
    assert!(view.labels()?.contains(&"舒适密度".to_owned()));
    view.activate("header-density-toggle")?;
    assert_eq!(state.density(), Density::Comfortable);
    Ok(())
}

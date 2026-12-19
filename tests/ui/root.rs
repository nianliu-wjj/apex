use super::common::View;
use apex::reactive::Reactive;
use apex_workbench::{
    state::{WorkbenchState, WorkbenchTab},
    telemetry::{SamplingMode, TargetRefreshRate},
    ui::render_workbench,
};

#[test]
fn tab_selector_mounts_each_panel_and_preserves_shared_controls() -> anyhow::Result<()> {
    let graph = Reactive::default();
    let state = WorkbenchState::new(
        &graph,
        SamplingMode::Continuous,
        TargetRefreshRate::Hz120,
        true,
    );
    let render_state = state.clone();
    let mut view = View::new(graph, move || render_workbench(&render_state))?;
    for tab in [
        WorkbenchTab::ComponentLab,
        WorkbenchTab::VirtualTable,
        WorkbenchTab::StressLab,
    ] {
        view.activate(&format!("workbench-tab-{}", tab.index()))?;
        assert_eq!(state.active_tab(), tab);
        let key = match tab {
            WorkbenchTab::ComponentLab => "lab-switch",
            WorkbenchTab::VirtualTable => "vtable-data",
            WorkbenchTab::StressLab => "stress-grid",
        };
        assert!(view.ui()?.find_by_key(key).is_some());
        assert!(view.ui()?.find_by_key("header-mode-toggle").is_some());
        assert!(view.ui()?.find_by_key("workbench-fps-bar").is_some());
    }
    Ok(())
}

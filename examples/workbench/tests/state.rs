//! Workbench controls and form feedback through shared reactive state.

use apex::reactive::Reactive;
use apex_workbench::state::{MAX_STRESS_NODES, MIN_STRESS_NODES, WorkbenchState, WorkbenchTab};
use apex_workbench::telemetry::{SamplingMode, TargetRefreshRate};

#[test]
fn controls_clamp_invalid_values_and_share_changes_across_clones() {
    let graph = Reactive::default();
    let state = WorkbenchState::new(
        &graph,
        SamplingMode::Continuous,
        TargetRefreshRate::Hz120,
        true,
    );
    let clone = state.clone();
    for tab in [
        WorkbenchTab::StressLab,
        WorkbenchTab::ComponentLab,
        WorkbenchTab::VirtualTable,
    ] {
        assert_eq!(WorkbenchTab::from_index(tab.index()), tab);
        state.set_active_tab(tab);
        state.set_active_tab(tab);
        assert_eq!(clone.active_tab(), tab);
    }
    assert_eq!(
        WorkbenchTab::from_index(usize::MAX),
        WorkbenchTab::StressLab
    );
    state.set_stress_node_count(0);
    assert_eq!(clone.stress_node_count(), MIN_STRESS_NODES);
    state.adjust_stress_node_count(1000);
    assert_eq!(state.stress_node_count(), MAX_STRESS_NODES);
    let value = state.slider_value();
    for delta in [f64::NAN, f64::INFINITY] {
        state.adjust_slider_value(delta);
    }
    assert_eq!(state.slider_value(), value);
    state.adjust_slider_value(1000.0);
    assert_eq!(state.slider_value(), 100.0);
    state.adjust_slider_value(-1000.0);
    assert_eq!(state.slider_value(), 0.0);
    for delta in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        state.advance_animation_phase(delta);
    }
    assert_eq!(state.animation_phase(), 0.0);
    state.advance_animation_phase(10.0);
    assert!((0.0..std::f32::consts::TAU).contains(&state.animation_phase()));
    state.toggle_auto_sync();
    assert!(!clone.auto_sync());
    state.toggle_verbose_hints();
    assert!(!clone.verbose_hints());
    state.set_accordion_open(2);
    assert_eq!(state.accordion_open(), 2);
    state.set_email_input("invalid".into());
    state.submit_email();
    assert!(!state.email_feedback().0);
    state.set_email_input("dev@apex.local".into());
    state.submit_email();
    assert!(state.email_feedback().0);
    assert_eq!(state.email_input(), "dev@apex.local");
}

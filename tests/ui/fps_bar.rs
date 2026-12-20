use super::common::View;
use anyhow::Context as _;
use apex::components::{ColorToken, Theme};
use apex::core::{Color, PhysicalSize};
use apex::reactive::Reactive;
use apex::runtime::{Backend, HeadlessWindow, ViewHost};
use apex_workbench::{
    state::WorkbenchState,
    telemetry::{FpsTracker, SamplingMode, TargetRefreshRate},
    ui::fps_bar::render_fps_bar,
};
use std::time::Instant;

#[test]
fn telemetry_controls_reset_samples_toggle_mode_and_expand_again() -> anyhow::Result<()> {
    let graph = Reactive::default();
    let state = WorkbenchState::new(
        &graph,
        SamplingMode::Continuous,
        TargetRefreshRate::Hz120,
        true,
    );
    let render_state = state.clone();
    let mut view = View::new(graph, move || {
        render_fps_bar(&render_state, &render_state.ui_config())
    })?;
    let reset = state.reset_nonce();
    view.activate("fps-bar-reset")?;
    assert_eq!(state.reset_nonce(), reset + 1);
    view.activate("fps-bar-mode")?;
    assert_eq!(state.sampling_mode(), SamplingMode::OnDemandIdle);
    let mut tracker = FpsTracker::new(SamplingMode::OnDemandIdle, TargetRefreshRate::Hz120, true);
    tracker.mark_idle();
    state.set_telemetry(tracker.snapshot());
    view.sync()?;
    assert!(view.labels()?.contains(&"空闲零提交".to_owned()));
    assert!(view.labels()?.contains(&"切到持续".to_owned()));
    view.activate("fps-bar-collapse")?;
    assert!(!state.is_fps_expanded());
    assert!(view.labels()?.contains(&"0.0 FPS · 空闲".to_owned()));
    view.activate("fps-bar-expand")?;
    assert!(state.is_fps_expanded());
    Ok(())
}

#[test]
fn telemetry_renders_warning_and_monitor_information_with_all_trend_slots() -> anyhow::Result<()> {
    let graph = Reactive::default();
    let state = WorkbenchState::new(
        &graph,
        SamplingMode::Continuous,
        TargetRefreshRate::Hz120,
        false,
    );
    let mut tracker = FpsTracker::new(SamplingMode::Continuous, TargetRefreshRate::Hz120, false);
    tracker.set_monitor_hz(Some(144));
    tracker.record_frame(Backend::Gpu, 10.0, 1, 1, Some(3), Instant::now());
    state.set_telemetry(tracker.snapshot());
    let render_state = state.clone();
    let view = View::new(graph, move || {
        render_fps_bar(&render_state, &render_state.ui_config())
    })?;
    let labels = view.labels()?;
    assert!(
        labels
            .iter()
            .any(|label| label.contains("屏幕 144Hz") && label.contains("VSync 关"))
    );
    assert!(labels.iter().any(|label| label.contains("Draws: 3")));
    for slot in 0..40 {
        assert!(
            view.ui()?
                .find_by_key(&format!("fps-bar-slot-{slot}"))
                .is_some()
        );
    }
    Ok(())
}

#[test]
fn telemetry_trend_paints_chart_1_with_each_theme_and_retains_budget_colors() -> anyhow::Result<()>
{
    let graph = Reactive::default();
    let state = WorkbenchState::new(
        &graph,
        SamplingMode::Continuous,
        TargetRefreshRate::Hz120,
        false,
    );
    let mut tracker = FpsTracker::new(SamplingMode::Continuous, TargetRefreshRate::Hz120, false);
    let now = Instant::now();
    for (i, duration) in [4.0, 10.0, 16.0].into_iter().enumerate() {
        tracker.record_frame(Backend::Software, duration, i as u64 + 1, 0, None, now);
    }
    state.set_telemetry(tracker.snapshot());

    let size = PhysicalSize::new(1080, 400);
    for theme in [Theme::LIGHT, Theme::DARK, Theme::CONTRAST] {
        let state = state.clone();
        let mut host = ViewHost::new(graph.clone(), move || {
            render_fps_bar(&state, &state.ui_config()).theme(theme)
        });
        let mut window = HeadlessWindow::new(size, Color::rgb(0, 0, 0));
        window.update_scene(|scene| host.sync(scene, size, 1.0))?;
        assert!(window.render()?);
        let ui = host.ui().context("mounted telemetry")?;
        for (i, token) in [ColorToken::Chart1, ColorToken::Warning, ColorToken::Danger]
            .into_iter()
            .enumerate()
        {
            let key = format!("fps-bar-slot-{}", 37 + i);
            let slot = ui.find_by_key(&key).context(key)?;
            // 固定 10 格柱体：底部格始终被着色，中心像素应命中健康度语义色。
            let bar = ui
                .children(slot)
                .and_then(|children| children.last().copied())
                .context("bar")?;
            let [l, t, r, b] = ui.bounds(bar).context("bar bounds")?.edges();
            let x = ((l + r) * 0.5) as usize;
            let y = ((t + b) * 0.5) as usize;
            assert!(x < *size.width() as usize && y < *size.height() as usize);
            let pixel = window.pixels()[y * *size.width() as usize + x] & 0x00ff_ffff;
            assert_eq!(pixel, theme.color(token).rgb32(), "{token:?} center pixel");
        }
    }
    Ok(())
}

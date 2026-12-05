//! Root UI composition assembling the top header, error-bounded active tab, and collapsible FPS bar.

pub mod component_lab;
pub mod fps_bar;
pub mod header;
pub mod stress_lab;
pub mod virtual_table;

use apex_components::widgets::inputs::{TabItem, TabsModel};
use apex_components::widgets::navigation::selector_bar;
use apex_components::widgets::{Variant, alert};
use apex_components::{ColorToken, Element};

use crate::state::{WorkbenchState, WorkbenchTab};

/// Workspace panel height when the bottom FPS monitor bar is expanded.
const EXPANDED_BODY_HEIGHT: f32 = 360.0;

/// Workspace panel height when the bottom FPS monitor bar is collapsed.
const COLLAPSED_BODY_HEIGHT: f32 = 500.0;

/// Builds the complete reactive root [`Element`] tree for the Apex Workbench window.
pub fn render_workbench(state: &WorkbenchState) -> Element {
    let config = state.ui_config();
    let active_tab = state.active_tab();

    let tabs = TabsModel::new(
        (0..3)
            .map(|index| {
                TabItem::new(
                    format!("workbench-tab-{index}"),
                    WorkbenchTab::from_index(index).label(),
                )
            })
            .collect(),
        active_tab.index(),
    );
    let state_tab = state.clone();
    let tab_bar = selector_bar(&tabs, &config, move |index| {
        state_tab.set_active_tab(WorkbenchTab::from_index(index));
    });

    // 使用 Element::error_boundary 包裹活动标签页，并在内部直接读取响应式状态，
    // 确保复用同一 key 的组件作用域在主题/密度/底栏折叠切换时始终收到最新配置。
    let state_body = state.clone();
    let state_fallback = state.clone();
    let active_panel = Element::error_boundary(
        move |_| {
            let panel_config = state_body.ui_config();
            let body_height = if state_body.is_fps_expanded() {
                EXPANDED_BODY_HEIGHT
            } else {
                COLLAPSED_BODY_HEIGHT
            };
            match state_body.active_tab() {
                WorkbenchTab::StressLab => Ok(stress_lab::render_stress_lab(
                    &state_body,
                    &panel_config,
                    body_height,
                )),
                WorkbenchTab::ComponentLab => Ok(component_lab::render_component_lab(
                    &state_body,
                    &panel_config,
                    body_height,
                )),
                WorkbenchTab::VirtualTable => {
                    virtual_table::render_virtual_table_tab(&state_body, &panel_config, body_height)
                }
            }
        },
        move |failure| {
            apex_log::error!(
                target: "apex.workbench.ui",
                failure = ?failure,
                "Active workbench tab failed; rendering fallback panel"
            );
            let fallback_config = state_fallback.ui_config();
            alert(
                "当前标签页渲染异常",
                format!("已由 ErrorBoundary 隔离故障：{failure:?}"),
                Variant::Danger,
                &fallback_config,
            )
        },
    )
    .key("workbench-active-panel");

    // 底部监控栏独立挂载在独立组件作用域中，100ms 节流刷新遥测快照时不会波及顶栏或主标签页。
    let state_fps = state.clone();
    let fps_bar_component = Element::component(move |_| {
        let bar_config = state_fps.ui_config();
        fps_bar::render_fps_bar(&state_fps, &bar_config)
    })
    .key("workbench-fps-bar");

    Element::column([
        header::render_header(state, &config),
        tab_bar,
        active_panel,
        fps_bar_component,
    ])
    .padding(12.0)
    .gap(10.0)
    .background_token(ColorToken::Canvas)
    .theme(config.theme())
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use apex_core::{Color, PhysicalSize};
    use apex_reactive::Reactive;
    use apex_runtime::{Backend, HeadlessWindow, ViewHost};

    use super::render_workbench;
    use crate::state::{WorkbenchState, WorkbenchTab};
    use crate::telemetry::{FpsTracker, SamplingMode, TargetRefreshRate};

    #[test]
    fn workbench_ui_renders_collapsed_and_expanded_fps_bar_headlessly()
    -> Result<(), Box<dyn std::error::Error>> {
        let graph = Reactive::default();
        let state = WorkbenchState::new(
            &graph,
            SamplingMode::Continuous,
            TargetRefreshRate::Hz120,
            true,
        );
        let mut tracker = FpsTracker::new(SamplingMode::Continuous, TargetRefreshRate::Hz120, true);
        let base = Instant::now();
        for idx in 0..45_u64 {
            tracker.record_frame(
                Backend::Software,
                1.2 + (idx % 5) as f64 * 0.4,
                idx + 1,
                0,
                None,
                base + Duration::from_millis(idx * 8),
            );
        }
        state.set_telemetry(tracker.snapshot());

        let state_view = state.clone();
        let mut host = ViewHost::new(graph, move || render_workbench(&state_view));
        let size = PhysicalSize::new(1080, 740);
        let bg = Color::rgb(16, 20, 28);
        let mut window = HeadlessWindow::new(size, bg);

        window.update_scene(|scene| host.sync(scene, size, 1.0))?;
        assert!(window.render()?);
        let first_pixel = window.pixels().first().copied().unwrap_or(0);
        assert!(window.pixels().iter().any(|&px| px != first_pixel));

        // 折叠底部监控栏并切换到组件实验室再次同步渲染。
        state.toggle_fps_expanded();
        state.set_active_tab(WorkbenchTab::ComponentLab);
        window.update_scene(|scene| host.sync(scene, size, 1.0))?;
        assert!(window.render()?);

        // 切换到十万行虚拟表并展开底部监控栏再次同步渲染。
        state.toggle_fps_expanded();
        state.set_active_tab(WorkbenchTab::VirtualTable);
        window.update_scene(|scene| host.sync(scene, size, 1.0))?;
        assert!(window.render()?);

        let ui = host.ui().ok_or("mounted virtual table")?;
        for key in ["vtable-sort", "vtable-filter"] {
            assert!(ui.activate(ui.find_by_key(key).ok_or("table action")?));
        }
        window.update_scene(|scene| host.sync(scene, size, 1.0))?;
        assert!(window.render()?);
        let ui = host.ui().ok_or("updated virtual table")?;
        let table = ui.find_by_key("vtable-data").ok_or("table")?;
        assert_eq!(ui.table_dimensions(table), Some((33_335, 6)));
        let body = ui.children(table).ok_or("header and body")?[1];
        let row = ui.children(body).ok_or("visible rows")?[0];
        let cell = ui.children(row).ok_or("visible cells")?[0];
        let text = ui.children(cell).ok_or("cell contents")?[0];
        assert_eq!(ui.label(text), Some("JOB-100000"));
        Ok(())
    }
}

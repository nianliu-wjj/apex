//! Apex Data Workbench 核心应用编排：DataGrid 排序聚合、DockWorkspace 布局往返与无头验收。

use std::io::{self, Write};
use std::time::Instant;

use apex::app::PlatformRuntime;
use apex::canvas::ChartSeries;
use apex::components::widgets::{
    ChartKind, ChartViewModel, MultiSelectModel, MultiSelectOption, chart_view,
    multi_select_combobox_view,
};
use apex::components::{
    AggregateOp, ColorToken, DataGridModel, DockArea, DockPanel, DockWorkspace, Element, KeyedRow,
    Theme, UiConfig, group_and_aggregate,
};
use apex::core::{Color, PhysicalSize, Rgba};
use apex::platform::{Backdrop, WindowOptions};
use apex::reactive::Reactive;
use apex::runtime::{Backend, HeadlessWindow, ViewHost, run_view};

const WINDOW_WIDTH: u32 = 1024;
const WINDOW_HEIGHT: u32 = 680;

#[derive(Debug, Clone)]
struct MetricRow {
    id: u32,
    region: String,
    latency_ms: f64,
}

impl KeyedRow<u32> for MetricRow {
    fn row_key(&self) -> u32 {
        self.id
    }
}

/// 启动 Apex Data Workbench（支持 `--headless` 与 `--software` 命令行开关）。
///
/// # Errors
/// 场景构建、布局反序列化、无头渲染或原生窗口运行失败时返回错误。
pub fn run() -> anyhow::Result<()> {
    let started = Instant::now();
    let headless = std::env::args().any(|a| a == "--headless");
    let software = std::env::args().any(|a| a == "--software");

    let platform = PlatformRuntime::new();
    let runtime_report = platform.report(Backdrop::None);
    let window_options = platform.prepare_window_options(
        "data-workbench",
        WindowOptions::new("Apex Data Workbench", WINDOW_WIDTH, WINDOW_HEIGHT),
        None,
    );

    // 1. DataGrid 模型：排序、筛选、行选与分组聚合。
    let mut grid = DataGridModel::<u32, MetricRow>::new(vec![
        MetricRow {
            id: 1,
            region: String::from("ap-east"),
            latency_ms: 14.2,
        },
        MetricRow {
            id: 2,
            region: String::from("us-west"),
            latency_ms: 28.6,
        },
        MetricRow {
            id: 3,
            region: String::from("ap-east"),
            latency_ms: 11.8,
        },
        MetricRow {
            id: 4,
            region: String::from("eu-central"),
            latency_ms: 35.0,
        },
    ]);
    grid.sort_by(|a, b| a.latency_ms.total_cmp(&b.latency_ms));
    grid.select_key(1);
    let summaries = group_and_aggregate(
        grid.rows(),
        |row| row.region.clone(),
        |row| row.latency_ms,
        AggregateOp::Avg,
    );

    // 2. DockWorkspace 布局序列化往返校验。
    let mut dock = DockWorkspace::new();
    dock.add_panel(
        DockPanel::new("filters", "Filters", DockArea::Left, 220.0).with_preferred_extent(220.0),
    );
    dock.add_panel(DockPanel::new(
        "grid",
        "Metrics Grid",
        DockArea::Right,
        640.0,
    ));
    let serialized = dock.serialize_layout();
    let restored_dock =
        DockWorkspace::deserialize_layout(&serialized).map_err(|err| anyhow::anyhow!("{err}"))?;
    let panel_count = restored_dock.panels().len();

    let accent: Rgba = Theme::LIGHT.color(ColorToken::Action).into();
    let values: Vec<f32> = grid.rows().iter().map(|r| r.latency_ms as f32).collect();
    let chart = ChartViewModel::new(
        "Latency Distribution (ms)",
        ChartKind::Bar,
        vec![ChartSeries::new("latency", values, accent)],
        460.0,
        150.0,
    );
    let regions = MultiSelectModel::new(vec![
        MultiSelectOption::new("ap-east", "AP East"),
        MultiSelectOption::new("us-west", "US West"),
        MultiSelectOption::new("eu-central", "EU Central"),
    ]);
    let row_count = grid.rows().len();
    let group_count = summaries.len();
    let rows_preview: Vec<String> = grid
        .rows()
        .iter()
        .map(|r| format!("#{} [{}] {:.1} ms", r.id, r.region, r.latency_ms))
        .collect();

    let graph = Reactive::default();
    let selected_region = graph.signal(String::new());
    let clear_count = graph.signal(0u32);
    let host = ViewHost::new(graph, move || {
        let cfg = UiConfig::default();
        let sel_sig = selected_region.clone();
        let clr_sig = clear_count.clone();
        let row_els: Vec<Element> = rows_preview
            .iter()
            .map(|line| {
                Element::text(line.clone())
                    .padding(6.0)
                    .background_token(ColorToken::Surface)
            })
            .collect();
        Element::column([
            Element::text(format!(
                "Apex Data Workbench · {row_count} rows · {group_count} groups · {panel_count} dock panels"
            ))
            .font_size(20.0)
            .foreground_token(ColorToken::Action),
            multi_select_combobox_view(
                &regions,
                &cfg,
                move |region| {
                    sel_sig.set(region.to_owned());
                },
                move || {
                    clr_sig.update(|c| *c = c.saturating_add(1));
                },
            ),
            chart_view(&chart, &cfg),
            Element::column(row_els).gap(4.0),
        ])
        .padding(16.0)
        .gap(12.0)
    });

    if headless {
        let size = PhysicalSize::new(WINDOW_WIDTH, WINDOW_HEIGHT);
        let mut window = HeadlessWindow::new(size, Color::rgb(245, 248, 252));
        let mut host = host;
        window.update_scene(|scene| host.sync(scene, size, 1.0))?;
        anyhow::ensure!(window.render()?, "first headless frame must render");
        anyhow::ensure!(!window.render()?, "idle frame must not repaint");
        let non_bg = window
            .pixels()
            .iter()
            .filter(|&&p| p != Color::rgb(245, 248, 252).rgb32())
            .count();
        anyhow::ensure!(non_bg > 0, "data-workbench frame must have visible content");
        let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
        let json = format!(
            "{{\"app\":\"data-workbench\",\"mode\":\"headless\",\"passed\":true,\"os\":\"{}\",\"arch\":\"{}\",\"rows\":{},\"groups\":{},\"dock_panels\":{},\"screens\":{},\"non_bg_pixels\":{},\"elapsed_ms\":{elapsed_ms:.3}}}\n",
            std::env::consts::OS,
            std::env::consts::ARCH,
            row_count,
            group_count,
            panel_count,
            runtime_report.screen_count(),
            non_bg
        );
        io::stdout().write_all(json.as_bytes())?;
        apex::log::info!(
            target: "apex.app.data_workbench",
            rows = row_count,
            groups = group_count,
            non_bg = non_bg,
            "data-workbench headless acceptance passed"
        );
        return Ok(());
    }

    let backend = if software {
        Backend::Software
    } else {
        Backend::Auto
    };
    let _ = run_view(window_options, backend, Color::rgb(245, 248, 252), host)
        .map_err(|err| anyhow::anyhow!("run data-workbench failed: {err:?}"))?;
    Ok(())
}

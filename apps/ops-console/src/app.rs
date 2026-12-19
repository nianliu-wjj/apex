//! Apex Ops Console 核心应用编排：VT 终端模型、遥测图表与无头验收。

use std::io::{self, Write};
use std::time::Instant;

use apex::app::{PlatformRuntime, Store};
use apex::canvas::ChartSeries;
use apex::components::widgets::{
    ChartKind, ChartViewModel, MeterSpec, TerminalLineSnapshot, TerminalViewModel, chart_view,
    meter_view, terminal_view,
};
use apex::components::{ColorToken, Element, Theme, UiConfig};
use apex::core::{Color, PhysicalSize, Rgba};
use apex::platform::{Backdrop, WindowOptions};
use apex::reactive::Reactive;
use apex::runtime::{Backend, HeadlessWindow, ViewHost, run_view};
use apex::terminal::TerminalModel;

const WINDOW_WIDTH: u32 = 960;
const WINDOW_HEIGHT: u32 = 640;

/// 启动 Apex Ops Console（支持 `--headless` 与 `--software` 命令行开关）。
///
/// # Errors
/// 场景构建、无头渲染或原生窗口运行失败时返回错误。
pub fn run() -> anyhow::Result<()> {
    let started = Instant::now();
    let headless = std::env::args().any(|a| a == "--headless");
    let software = std::env::args().any(|a| a == "--software");

    // 1. 跨平台宿主运行期与窗口选项裁剪。
    let platform = PlatformRuntime::new();
    let runtime_report = platform.report(Backdrop::Vibrancy { dark: true });
    let window_options = platform.prepare_window_options(
        "ops-console",
        WindowOptions::new("Apex Ops Console", WINDOW_WIDTH, WINDOW_HEIGHT),
        None,
    );

    // 2. 应用级状态与真实 VT 终端模型解析。
    let graph = Reactive::default();
    let store = Store::new(graph.clone(), "ops-telemetry", 0usize);
    store.mutate("boot", |count| *count += 1);
    let mut vt = TerminalModel::new(12, 80, 200);
    vt.feed(b"\x1b[32m[ok]\x1b[0m apex-render DX12/Metal/Vulkan ready\r\n");
    vt.feed(b"\x1b[36m[info]\x1b[0m 120Hz frame budget p50=0.3ms\r\n");
    let vt_lines: Vec<String> = (0..4)
        .map(|row| vt.active_grid().row_text(row))
        .filter(|line| !line.trim().is_empty())
        .collect();

    let mut term_view = TerminalViewModel::new("ops-shell", 8, 80);
    for (idx, line) in vt_lines.iter().enumerate() {
        term_view.push_line(TerminalLineSnapshot::new(
            (idx + 1) as u64,
            line.clone(),
            false,
        ));
    }

    let accent: Rgba = Theme::DARK.color(ColorToken::Action).into();
    let chart = ChartViewModel::new(
        "Frame Time (ms)",
        ChartKind::Bar,
        vec![ChartSeries::new(
            "p50",
            vec![0.28, 0.31, 0.25, 0.34, 0.29, 0.27],
            accent,
        )],
        420.0,
        140.0,
    );
    let cpu_meter = MeterSpec::with_all(String::from("CPU Load"), 34.0, 0.0, 100.0, 0.7, 0.9);
    let line_count = vt_lines.len();
    let dispatch_count = store.get();

    let host = ViewHost::new(graph, move || {
        let cfg = UiConfig::default();
        Element::column([
            Element::text("Apex Ops Console · Live Telemetry & Terminal")
                .font_size(20.0)
                .foreground_token(ColorToken::Action),
            Element::row([
                chart_view(&chart, &cfg),
                meter_view(&cpu_meter, 200.0, &cfg),
            ])
            .gap(16.0),
            terminal_view(&term_view, &cfg),
        ])
        .padding(16.0)
        .gap(12.0)
    });

    if headless {
        let size = PhysicalSize::new(WINDOW_WIDTH, WINDOW_HEIGHT);
        let mut window = HeadlessWindow::new(size, Color::rgb(18, 22, 28));
        let mut host = host;
        window.update_scene(|scene| host.sync(scene, size, 1.0))?;
        anyhow::ensure!(window.render()?, "first headless frame must render");
        anyhow::ensure!(!window.render()?, "idle frame must not repaint");
        let non_bg = window
            .pixels()
            .iter()
            .filter(|&&p| p != Color::rgb(18, 22, 28).rgb32())
            .count();
        anyhow::ensure!(non_bg > 0, "ops-console frame must have visible content");
        let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
        let json = format!(
            "{{\"app\":\"ops-console\",\"mode\":\"headless\",\"passed\":true,\"os\":\"{}\",\"arch\":\"{}\",\"vt_lines\":{},\"store_dispatches\":{},\"screens\":{},\"non_bg_pixels\":{},\"elapsed_ms\":{elapsed_ms:.3}}}\n",
            std::env::consts::OS,
            std::env::consts::ARCH,
            line_count,
            dispatch_count,
            runtime_report.screen_count(),
            non_bg
        );
        io::stdout().write_all(json.as_bytes())?;
        apex::log::info!(
            target: "apex.app.ops_console",
            vt_lines = line_count,
            non_bg = non_bg,
            "ops-console headless acceptance passed"
        );
        return Ok(());
    }

    let backend = if software {
        Backend::Software
    } else {
        Backend::Auto
    };
    let _ = run_view(window_options, backend, Color::rgb(18, 22, 28), host)
        .map_err(|err| anyhow::anyhow!("run ops-console failed: {err:?}"))?;
    Ok(())
}

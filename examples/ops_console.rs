//! Real Application #2: System Telemetry & Terminal Console (token-monitor + motty class app).
//! Combines `apex-terminal`, `apex-canvas` charts, `apex-macos` Notch controller,
//! `apex-inspector`, `apex-app` Store/AppBus, and `apex-runtime` with `--headless` verification.

use apex::app::{AppBus, Store};
use apex::canvas::{CanvasScene, ChartSeries, bar_chart, export_svg};
use apex::components::widgets::flow;
use apex::components::{ColorToken, Element, Role, Theme};
use apex::core::{PhysicalSize, Point, Rect};
use apex::inspector::{CacheSummary, Inspector};
use apex::macos::{NotchController, NotchMetrics, NotchState, compute_notch_geometry};
use apex::reactive::Reactive;
use apex::runtime::{Backend, HeadlessWindow, ScreenInfo, ViewHost, WindowOptions, run_view};
use apex::terminal::TerminalModel;

const WINDOW_WIDTH: u32 = 720;
const WINDOW_HEIGHT: u32 = 480;
const CHART_WIDTH: f32 = 320.0;
const CHART_HEIGHT: f32 = 120.0;

fn frame_chart(theme: Theme) -> CanvasScene {
    let series = ChartSeries::new(
        "frame_ms",
        vec![0.18, 0.22, 0.19, 0.35, 0.21, 0.17],
        theme.color(ColorToken::Chart2).into(),
    );
    bar_chart(&series, CHART_WIDTH, CHART_HEIGHT)
}

fn cpu_chart(theme: Theme) -> CanvasScene {
    let series = ChartSeries::new(
        "cpu_load",
        vec![0.16, 0.20, 0.28, 0.21, 0.19, 0.184],
        theme.color(ColorToken::Chart3).into(),
    );
    bar_chart(&series, CHART_WIDTH, CHART_HEIGHT)
}

fn memory_chart(theme: Theme) -> CanvasScene {
    let series = ChartSeries::new(
        "resident_mb",
        vec![20.0, 22.0, 28.0, 26.0, 25.0, 24.0],
        theme.color(ColorToken::Chart4).into(),
    );
    bar_chart(&series, CHART_WIDTH, CHART_HEIGHT)
}

fn submits_chart(theme: Theme) -> CanvasScene {
    let series = ChartSeries::new(
        "gpu_submits",
        vec![3.0, 4.0, 3.0, 6.0, 3.0, 2.0],
        theme.color(ColorToken::Chart5).into(),
    );
    bar_chart(&series, CHART_WIDTH, CHART_HEIGHT)
}

fn chart_view(chart: &CanvasScene, title: &str, key: &str) -> Element {
    let mut previous_right = 0.0;
    let bars = chart.nodes().iter().filter_map(|node| {
        let (left, top, right, bottom) = node.path().bounds()?;
        let fill = node.style().fill_color()?;
        let gap = left - previous_right;
        previous_right = right;
        Some([
            Element::column([]).width(gap),
            Element::column([
                Element::column([]).height(top),
                Element::column([]).height(bottom - top).background(fill),
            ])
            .width(right - left),
        ])
    });
    Element::column([
        Element::text(title).foreground_token(ColorToken::Text),
        Element::row(bars.flatten())
            .width(CHART_WIDTH)
            .height(CHART_HEIGHT)
            .background_token(ColorToken::Surface)
            .key(key)
            .with_role(Role::Image)
            .accessibility_label(format!("{title}, six samples")),
    ])
    .gap(4.0)
}

fn telemetry_charts_view(
    frame: &CanvasScene,
    cpu: &CanvasScene,
    memory: &CanvasScene,
    submits: &CanvasScene,
) -> Element {
    flow(
        [
            chart_view(frame, "Frame time (ms)", "frame-chart"),
            chart_view(cpu, "CPU load (%)", "cpu-chart"),
            chart_view(memory, "Resident memory (MB)", "memory-chart"),
            chart_view(submits, "GPU submits (active)", "submits-chart"),
        ],
        12.0,
    )
}

fn main() -> anyhow::Result<()> {
    let headless = std::env::args().any(|a| a == "--headless");
    let software = std::env::args().any(|a| a == "--software");

    // 1. Live terminal model feeding VT status output.
    let mut term = TerminalModel::new(6, 60, 128);
    term.feed(
        b"\x1b]0;ops@apex-cluster\x07\x1b[1;32m[OK]\x1b[0m Cluster healthy: 3 nodes online\r\n",
    );
    term.feed(b"CPU 18.4% | GPU 0 idle submits | RSS 24 MB\r\n");
    let term_line0 = term.active_grid().row_text(0);
    let term_line1 = term.active_grid().row_text(1);

    // 2. Vector bar chart + SVG telemetry export.
    let theme = Theme::DARK;
    let frame = frame_chart(theme);
    let cpu = cpu_chart(theme);
    let memory = memory_chart(theme);
    let submits = submits_chart(theme);
    for chart in [&frame, &cpu, &memory, &submits] {
        assert!(export_svg(chart, CHART_WIDTH, CHART_HEIGHT).contains("<svg"));
    }

    // 3. Notch surface controller preview state.
    let screen_rect =
        Rect::from_xywh(0.0, 0.0, 1512.0, 982.0).ok_or_else(|| anyhow::anyhow!("screen rect"))?;
    let screen = ScreenInfo::new(
        0,
        "Console Display",
        screen_rect,
        screen_rect,
        2.0,
        0.0,
        None,
        None,
    );
    let geom = compute_notch_geometry(&screen, NotchMetrics::default())
        .ok_or_else(|| anyhow::anyhow!("notch geom"))?;
    let mut notch = NotchController::new(geom);
    notch.set_state(NotchState::Hovered);
    let notch_frame = notch.tick(0.016, Some(Point::new(756.0, 12.0)));
    let notch_status = format!(
        "Notch {:?} | passthrough={}",
        notch_frame.state(),
        notch_frame.mouse_passthrough()
    );

    // 4. Reactive Store + typed AppBus.
    let graph = Reactive::default();
    let store = Store::new(graph.clone(), "ops", String::from("Cluster Online"));
    let bus = AppBus::<String>::new();
    let _sub = bus.subscribe(|_| Ok(()));
    let _ = bus.emit(&String::from("telemetry.tick"));
    let status = store.get();

    let host = ViewHost::new(graph, move || {
        Element::column([
            Element::text(format!("Apex Ops Console — {status}"))
                .font_size(20.0)
                .foreground_token(ColorToken::Action),
            Element::text(format!("Terminal: {term_line0}")).foreground_token(ColorToken::Text),
            Element::text(term_line1.clone()).foreground_token(ColorToken::Text),
            Element::text(notch_status.clone())
                .padding(8.0)
                .background_token(ColorToken::Surface),
            telemetry_charts_view(&frame, &cpu, &memory, &submits),
        ])
        .padding(16.0)
        .gap(10.0)
        .background_token(ColorToken::Canvas)
        .theme(theme)
    });

    if headless {
        let size = PhysicalSize::new(WINDOW_WIDTH, WINDOW_HEIGHT);
        let mut host = host;
        let mut win = HeadlessWindow::new(size, theme.color(ColorToken::Canvas));
        win.update_scene(|scene| host.sync(scene, size, 1.0))?;
        assert!(win.render()?);
        let mut inspector = Inspector::new();
        inspector.set_cache_summary(CacheSummary::new(100, 2, 200, 1, 16_384));
        if let Some(ui) = host.ui() {
            let vp = Rect::from_xywh(0.0, 0.0, WINDOW_WIDTH as f32, WINDOW_HEIGHT as f32)
                .ok_or_else(|| anyhow::anyhow!("vp"))?;
            let snap = inspector.capture(ui, win.scene(), win.stats(), vp);
            assert!(!snap.nodes().is_empty());
            let summary = format!(
                "{{\"example\":\"ops_console\",\"size\":\"{}x{}\",\"frames\":1,\"nodes\":{},\"status\":\"ok\"}}\n",
                size.width(),
                size.height(),
                snap.nodes().len()
            );
            let _ = std::io::Write::write_all(&mut std::io::stdout(), summary.as_bytes());
        }
        return Ok(());
    }

    let backend = if software {
        Backend::Software
    } else if std::env::args().any(|a| a == "--gpu") {
        Backend::Gpu
    } else {
        Backend::Auto
    };
    run_view(
        WindowOptions::new("Apex Ops Console", WINDOW_WIDTH, WINDOW_HEIGHT),
        backend,
        theme.color(ColorToken::Canvas),
        host,
    )
    .map_err(|e| anyhow::anyhow!("{e:#}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use anyhow::Context as _;
    use apex::components::ThemeDocument;
    use apex::core::Color;

    use super::*;

    #[test]
    fn frame_chart_uses_chart_2_for_svg_and_software_bars_in_each_mode() -> anyhow::Result<()> {
        check_telemetry_chart(ColorToken::Chart2, "frame-chart", frame_chart)
    }

    #[test]
    fn cpu_chart_uses_chart_3_for_svg_and_software_bars_in_each_mode() -> anyhow::Result<()> {
        check_telemetry_chart(ColorToken::Chart3, "cpu-chart", cpu_chart)
    }

    #[test]
    fn memory_chart_uses_chart_4_for_svg_and_software_bars_in_each_mode() -> anyhow::Result<()> {
        check_telemetry_chart(ColorToken::Chart4, "memory-chart", memory_chart)
    }

    #[test]
    fn submits_chart_uses_chart_5_for_svg_and_software_bars_in_each_mode() -> anyhow::Result<()> {
        check_telemetry_chart(ColorToken::Chart5, "submits-chart", submits_chart)
    }

    fn check_telemetry_chart(
        token: ColorToken,
        key: &str,
        make_chart: fn(Theme) -> CanvasScene,
    ) -> anyhow::Result<()> {
        let size = PhysicalSize::new(WINDOW_WIDTH, WINDOW_HEIGHT);
        let mut custom = ThemeDocument::derive_from_seed("custom", Color::rgb(0, 95, 184), false);
        custom.set_override(token, Color::rgb(177, 49, 87));
        for theme in [
            Theme::LIGHT,
            Theme::DARK,
            Theme::CONTRAST,
            custom.resolve_theme(),
        ] {
            let chart = make_chart(theme);
            let color = theme.color(token);
            for other in [
                ColorToken::Chart2,
                ColorToken::Chart3,
                ColorToken::Chart4,
                ColorToken::Chart5,
            ] {
                if other != token {
                    assert_ne!(color, theme.color(other));
                }
            }
            let svg = export_svg(&chart, CHART_WIDTH, CHART_HEIGHT);
            let fill = format!(
                "fill=\"rgba({},{},{},1.000)\"",
                color.red(),
                color.green(),
                color.blue(),
            );
            assert_eq!(chart.nodes().len(), 6);
            assert_eq!(svg.matches("<path ").count(), 6);
            assert_eq!(svg.matches(&fill).count(), 6);

            let frame = frame_chart(theme);
            let cpu = cpu_chart(theme);
            let memory = memory_chart(theme);
            let submits = submits_chart(theme);
            let mut host = ViewHost::new(Reactive::default(), move || {
                telemetry_charts_view(&frame, &cpu, &memory, &submits)
                    .padding(16.0)
                    .theme(theme)
            });
            let mut win = HeadlessWindow::new(size, theme.color(ColorToken::Canvas));
            win.update_scene(|scene| host.sync(scene, size, 1.0))?;
            assert!(win.render()?);
            let ui = host.ui().context("missing telemetry UI")?;
            let plot = ui.find_by_key(key).context("missing telemetry plot")?;
            let [l, t, r, b] = ui.bounds(plot).context("missing plot bounds")?.edges();
            assert!((r - l - CHART_WIDTH).abs() < 0.1 && (b - t - CHART_HEIGHT).abs() < 0.1);
            assert!(l >= 0.0 && t >= 0.0 && r <= WINDOW_WIDTH as f32 && b <= WINDOW_HEIGHT as f32);
            let pixel_at = |x: f32, y: f32| {
                assert!(
                    x >= 0.0 && x < *size.width() as f32 && y >= 0.0 && y < *size.height() as f32
                );
                win.pixels()[y as usize * *size.width() as usize + x as usize] & 0x00ff_ffff
            };
            assert_eq!(
                pixel_at(l + 1.0, t + 1.0),
                theme.color(ColorToken::Surface).rgb32()
            );
            for bar in chart.nodes() {
                let (left, top, right, bottom) =
                    bar.path().bounds().context("missing bar bounds")?;
                let pixel = pixel_at(l + (left + right) * 0.5, t + (top + bottom) * 0.5);
                assert_eq!(pixel, color.rgb32(), "{} center pixel", bar.label());
            }
        }
        Ok(())
    }
}

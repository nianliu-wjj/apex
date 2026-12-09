//! Real Application #2: System Telemetry & Terminal Console (token-monitor + motty class app).
//! Combines `apex-terminal`, `apex-canvas` charts, `apex-macos` Notch controller,
//! `apex-inspector`, `apex-app` Store/AppBus, and `apex-runtime` with `--headless` verification.

use apex_app::{AppBus, Store};
use apex_canvas::{CanvasScene, ChartSeries, bar_chart, export_svg};
use apex_components::{ColorToken, Element, Role, Theme};
use apex_core::{PhysicalSize, Point, Rect};
use apex_inspector::{CacheSummary, Inspector};
use apex_macos::{NotchController, NotchMetrics, NotchState, compute_notch_geometry};
use apex_reactive::Reactive;
use apex_runtime::{Backend, HeadlessWindow, ScreenInfo, ViewHost, WindowOptions, run_view};
use apex_terminal::TerminalModel;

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

fn frame_chart_view(chart: &CanvasScene) -> Element {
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
    Element::row(bars.flatten())
        .width(CHART_WIDTH)
        .height(CHART_HEIGHT)
        .background_token(ColorToken::Surface)
        .with_role(Role::Image)
        .accessibility_label("Frame time in milliseconds, six samples")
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
    let chart_scene = frame_chart(theme);
    let chart_bars = chart_scene.nodes().len();
    let svg = export_svg(&chart_scene, CHART_WIDTH, CHART_HEIGHT);
    assert!(svg.contains("<svg"));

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
            Element::text(format!(
                "Telemetry chart bars: {chart_bars} | {notch_status}"
            ))
            .padding(8.0)
            .background_token(ColorToken::Surface),
            frame_chart_view(&chart_scene),
        ])
        .padding(16.0)
        .gap(10.0)
        .background_token(ColorToken::Canvas)
        .theme(theme)
    });

    if headless {
        let size = PhysicalSize::new(720, 360);
        let mut host = host;
        let mut win = HeadlessWindow::new(size, theme.color(ColorToken::Canvas));
        win.update_scene(|scene| host.sync(scene, size, 1.0))?;
        assert!(win.render()?);
        let mut inspector = Inspector::new();
        inspector.set_cache_summary(CacheSummary::new(100, 2, 200, 1, 16_384));
        if let Some(ui) = host.ui() {
            let vp =
                Rect::from_xywh(0.0, 0.0, 720.0, 360.0).ok_or_else(|| anyhow::anyhow!("vp"))?;
            let snap = inspector.capture(ui, win.scene(), win.stats(), vp);
            assert!(!snap.nodes().is_empty());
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
        WindowOptions::new("Apex Ops Console", 720, 360),
        backend,
        theme.color(ColorToken::Canvas),
        host,
    )
    .map_err(|e| anyhow::anyhow!("{e:#}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_chart_uses_chart_2_for_svg_and_software_bars_in_each_mode() -> anyhow::Result<()> {
        let size = PhysicalSize::new(CHART_WIDTH as u32, CHART_HEIGHT as u32);
        let mut custom = apex_components::ThemeDocument::derive_from_seed(
            "custom",
            apex_core::Color::rgb(0, 95, 184),
            false,
        );
        custom.set_override(ColorToken::Chart2, apex_core::Color::rgb(95, 40, 158));
        for theme in [
            Theme::LIGHT,
            Theme::DARK,
            Theme::CONTRAST,
            custom.resolve_theme(),
        ] {
            let chart = frame_chart(theme);
            let color = theme.color(ColorToken::Chart2);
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

            let model = chart.clone();
            let mut host = ViewHost::new(Reactive::default(), move || {
                frame_chart_view(&model).theme(theme)
            });
            let mut win = HeadlessWindow::new(size, theme.color(ColorToken::Canvas));
            win.update_scene(|scene| host.sync(scene, size, 1.0))?;
            assert!(win.render()?);
            assert_eq!(
                win.pixels()[0] & 0x00ff_ffff,
                theme.color(ColorToken::Surface).rgb32()
            );
            for bar in chart.nodes() {
                let (left, top, right, bottom) = bar
                    .path()
                    .bounds()
                    .ok_or_else(|| anyhow::anyhow!("missing bar bounds"))?;
                let x = ((left + right) * 0.5) as usize;
                let y = ((top + bottom) * 0.5) as usize;
                let pixel = win.pixels()[y * *size.width() as usize + x] & 0x00ff_ffff;
                assert_eq!(pixel, color.rgb32(), "{} center pixel", bar.label());
            }
        }
        Ok(())
    }
}

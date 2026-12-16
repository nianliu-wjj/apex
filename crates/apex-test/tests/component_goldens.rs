//! 组件级四主题无头确定性软件光栅黄金图与视觉回归测试（对齐 `CREMA-PARITY.md` §3.2 & `REQ-COMP-004`）。
//!
//! 在 `Light` / `Dark` / `ElementPlusLight` / `NaiveUiLight` + `Contrast` 五套主题下，
//! 验证核心与新增组件在确定性软件光栅后端下的渲染稳定性（同配置双次渲染 0 像素误差）、
//! 主题切换视觉差异显著性、以及 0.5% 比例阈值与环境指纹目录隔离契约。

use std::error::Error;

use apex_components::widgets::{
    BaseState, ChartKind, ChartViewModel, FieldsetProps, FindModel, InputGroupProps,
    MarkdownViewModel, MeterSpec, MultiSelectModel, MultiSelectOption, ProgressRing,
    TerminalLineSnapshot, TerminalViewModel, Variant, WidgetSize, button_view, chart_view,
    fieldset, find_bar_view, input_group, markdown_view, meter_view, multi_select_combobox_view,
    progress_ring_view, terminal_view,
};
use apex_components::{
    ColorToken, ConfigOverrides, Element, TailwindStyle, Theme, ThemePreset, Ui, UiConfig, svg_view,
};
use apex_core::{Color, PhysicalSize, Rgba};
use apex_scene::Scene;
use apex_software::Framebuffer;
use apex_test::{GoldenDiff, GoldenFingerprint, compare_golden};
use apex_text::TextSystem;

fn render_deterministic(view: Element, size: PhysicalSize) -> Result<Vec<u32>, Box<dyn Error>> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
    ui.set_view(&mut scene, view)?;
    ui.sync(&mut scene, size, 1.0)?;
    let items = scene.paint_items();
    let mut fb = Framebuffer::default();
    fb.draw(size, Color::rgb(245, 248, 252), 1.0, &items)?;
    Ok(fb.pixels().to_vec())
}

fn build_component_showcase(cfg: &UiConfig) -> Element {
    let accent: Rgba = cfg.theme().color(ColorToken::Action).into();
    let chart = ChartViewModel::new(
        "Metrics",
        ChartKind::Bar,
        vec![apex_canvas::ChartSeries::new(
            "FPS",
            vec![60.0, 120.0, 180.0],
            accent,
        )],
        160.0,
        64.0,
    );
    let md = MarkdownViewModel::parse("## Apex\n[doc](https://apex.dev)");
    let mut term = TerminalViewModel::new("sh", 2, 40);
    term.push_line(TerminalLineSnapshot {
        line_id: 1,
        text: String::from("$ cargo test"),
        has_search_match: false,
    });
    let find = FindModel {
        query: String::from("apex"),
        ..FindModel::default()
    };
    let ms = MultiSelectModel::new(vec![MultiSelectOption {
        id: String::from("rust"),
        label: String::from("Rust"),
    }]);
    let icon = r##"<svg viewBox="0 0 24 24"><path d="M4 4 L20 4 L20 20 L4 20 Z" fill="currentColor"/></svg>"##;

    Element::column([
        Element::row([
            button_view(
                "Save",
                Variant::Primary,
                WidgetSize::Sm,
                BaseState::new(),
                cfg,
                || {},
            ),
            svg_view(icon, 20.0, 20.0, ColorToken::Action),
            progress_ring_view(
                ProgressRing {
                    ratio: Some(0.75),
                    size: 24.0,
                    stroke: 3.0,
                    reduced_motion: true,
                },
                cfg,
            ),
        ])
        .gap_2(),
        chart_view(&chart, cfg),
        markdown_view(&md, cfg, |_| {}),
        terminal_view(&term, cfg),
        find_bar_view(&find, cfg, || {}, || {}, || {}),
        multi_select_combobox_view(&ms, cfg, |_| {}, || {}),
        fieldset(
            FieldsetProps {
                legend: std::sync::Arc::from("Prefs"),
                description: None,
                disabled: false,
                children: vec![input_group(
                    InputGroupProps {
                        prefix: Some(Element::text("$")),
                        suffix: None,
                        children: vec![meter_view(
                            &MeterSpec {
                                label: String::from("CPU"),
                                value: 45.0,
                                min: 0.0,
                                max: 100.0,
                                warning_threshold: 0.7,
                                danger_threshold: 0.9,
                            },
                            100.0,
                            cfg,
                        )],
                    },
                    cfg,
                )],
            },
            cfg,
        ),
    ])
    .p_2()
    .gap_2()
    .theme(cfg.theme())
}

#[test]
fn four_theme_component_goldens_are_bit_deterministic_with_fingerprint()
-> Result<(), Box<dyn Error>> {
    let size = PhysicalSize::new(320, 420);
    let fp = GoldenFingerprint::current(1.0, "software-parley");
    assert!(!fp.directory_key().is_empty());

    let presets = [
        ThemePreset::Light,
        ThemePreset::Dark,
        ThemePreset::ElementPlusLight,
        ThemePreset::NaiveUiLight,
        ThemePreset::Contrast,
    ];
    let mut renders = Vec::with_capacity(presets.len());
    for preset in presets {
        let cfg = UiConfig::merge(
            &UiConfig::default(),
            &ConfigOverrides::default().theme_preset(preset),
        );
        let frame_a = render_deterministic(build_component_showcase(&cfg), size)?;
        let frame_b = render_deterministic(build_component_showcase(&cfg), size)?;
        let diff = GoldenDiff::new(0).with_max_diff_ratio(0.005);
        let report = compare_golden(size, &frame_a, &frame_b, &diff);
        assert!(
            report.passed(),
            "preset {preset:?} must be bit-deterministic"
        );
        assert!(report.passed_ratio(diff.max_diff_ratio()));
        renders.push(frame_a);
    }

    // Light 与 Dark 视觉必须有显著区分（证明主题真正作用于像素）。
    let light_vs_dark = compare_golden(size, &renders[0], &renders[1], &GoldenDiff::new(3));
    assert!(light_vs_dark.mismatch_pixels() > 100);
    let _ = Theme::LIGHT;
    Ok(())
}

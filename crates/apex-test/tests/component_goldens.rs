//! 组件级四主题无头确定性软件光栅黄金图与视觉回归测试（对齐 `CREMA-PARITY.md` §3.2 & `REQ-COMP-004`）。
//!
//! 在 `Light` / `Dark` / `ElementPlusLight` / `NaiveUiLight` + `Contrast` 五套主题下，
//! 验证核心与新增组件在确定性软件光栅后端下的渲染稳定性（同配置双次渲染 0 像素误差）、
//! 主题切换视觉差异显著性、以及 0.5% 比例阈值与环境指纹目录隔离契约。

use std::error::Error;

use apex::components::widgets::{
    BaseState, ChartKind, ChartViewModel, FieldsetProps, FindModel, InputGroupProps,
    MarkdownViewModel, MeterSpec, MultiSelectModel, MultiSelectOption, ProgressRing,
    TerminalLineSnapshot, TerminalViewModel, Variant, WidgetSize, button_view, chart_view,
    fieldset, find_bar_view, input_group, markdown_view, meter_view, multi_select_combobox_view,
    progress_ring_view, terminal_view,
};
use apex::components::{
    ColorToken, ConfigOverrides, Element, TailwindStyle, Theme, ThemePreset, Ui, UiConfig, svg_view,
};
use apex::core::{Color, PhysicalSize, Rgba};
use apex::scene::Scene;
use apex::software::Framebuffer;
use apex::text::TextSystem;
use apex_test::{GoldenDiff, GoldenFingerprint, compare_golden};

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
        vec![apex::canvas::ChartSeries::new(
            "FPS",
            vec![60.0, 120.0, 180.0],
            accent,
        )],
        160.0,
        64.0,
    );
    let md = MarkdownViewModel::parse("## Apex\n[doc](https://apex.dev)");
    let mut term = TerminalViewModel::new("sh", 2, 40);
    term.push_line(TerminalLineSnapshot::new(1, "$ cargo test", false));
    let find = FindModel::default().with_query("apex");
    let ms = MultiSelectModel::new(vec![MultiSelectOption::new("rust", "Rust")]);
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
            progress_ring_view(ProgressRing::with_all(Some(0.75), 24.0, 3.0, true), cfg),
        ])
        .gap_2(),
        chart_view(&chart, cfg),
        markdown_view(&md, cfg, |_| {}),
        terminal_view(&term, cfg),
        find_bar_view(&find, cfg, || {}, || {}, || {}),
        multi_select_combobox_view(&ms, cfg, |_| {}, || {}),
        fieldset(
            FieldsetProps::new(
                "Prefs",
                vec![input_group(
                    InputGroupProps::new(vec![meter_view(
                        &MeterSpec::with_all(String::from("CPU"), 45.0, 0.0, 100.0, 0.7, 0.9),
                        100.0,
                        cfg,
                    )])
                    .with_prefix(Element::text("$")),
                    cfg,
                )],
            ),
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

    let workspace_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .ok_or("workspace root")?;
    let baseline_dir = workspace_root
        .join("tests/goldens/component-showcase")
        .join(fp.directory_key());
    let mode = match std::env::var("APEX_COMPONENT_GOLDEN").as_deref() {
        Ok("update") => "update",
        Ok("check") => "check",
        Ok("skip") => "skip",
        Ok(other) => return Err(format!("unknown APEX_COMPONENT_GOLDEN mode: {other}").into()),
        // 缺省默认走 check：缺失平台基线时显式失败而不是静默退回双次自比。
        Err(_) => "check",
    };
    if mode == "check" && !baseline_dir.is_dir() {
        return Err(format!(
            "missing baseline directory {}; run APEX_COMPONENT_GOLDEN=update on this platform",
            baseline_dir.display()
        )
        .into());
    }
    let only_filter = std::env::var("APEX_COMPONENT_ONLY").ok();

    let presets = [
        ("light", ThemePreset::Light),
        ("dark", ThemePreset::Dark),
        ("element-plus-light", ThemePreset::ElementPlusLight),
        ("naive-ui-light", ThemePreset::NaiveUiLight),
        ("contrast", ThemePreset::Contrast),
    ];
    let mut renders = Vec::with_capacity(presets.len());
    for (slug, preset) in presets {
        if let Some(only) = only_filter.as_deref()
            && only != slug
            && only != "all"
        {
            continue;
        }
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

        let png_path = baseline_dir.join(format!("{slug}.png"));
        match mode {
            "update" => {
                std::fs::create_dir_all(&baseline_dir)?;
                let rgb: Vec<u8> = frame_a
                    .iter()
                    .flat_map(|pixel| [(pixel >> 16) as u8, (pixel >> 8) as u8, *pixel as u8])
                    .collect();
                image::save_buffer(
                    &png_path,
                    &rgb,
                    *size.width(),
                    *size.height(),
                    image::ColorType::Rgb8,
                )?;
            }
            "check" => {
                let expected = image::open(&png_path)
                    .map_err(|e| format!("missing baseline {}: {e}", png_path.display()))?
                    .to_rgb8();
                assert_eq!(expected.dimensions(), (*size.width(), *size.height()));
                let expected_pixels: Vec<u32> = expected
                    .pixels()
                    .map(|rgb| u32::from_be_bytes([0, rgb[0], rgb[1], rgb[2]]))
                    .collect();
                let baseline_diff = GoldenDiff::new(3).with_max_diff_ratio(0.005);
                let baseline_report =
                    compare_golden(size, &frame_a, &expected_pixels, &baseline_diff);
                assert!(
                    baseline_report.passed_ratio(baseline_diff.max_diff_ratio()),
                    "baseline regression for {slug}: {baseline_report:?}"
                );
            }
            _ => {}
        }
        renders.push(frame_a);
    }

    // Light 与 Dark 视觉必须有显著区分（证明主题真正作用于像素）。
    if renders.len() >= 2 {
        let light_vs_dark = compare_golden(size, &renders[0], &renders[1], &GoldenDiff::new(3));
        assert!(light_vs_dark.mismatch_pixels() > 100);
    }
    let _ = Theme::LIGHT;
    Ok(())
}

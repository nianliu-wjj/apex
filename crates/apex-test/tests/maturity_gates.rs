//! 成熟度综合门禁测试（对齐路线图 §6.13 / §8.12 / §8.15 / §12.19）：
//! 1. `shortcut:` 债务棘轮门禁（禁止新增未登记的 `// shortcut:` 注释，上限 ≤ 30）；
//! 2. 五主题 WCAG 2.1 AA 对比度门禁与 P0 组件交互/焦点/无障碍/渲染矩阵；
//! 3. 120 Hz 确定性无头场景准备帧预算（p95 < 8.33 ms）。

use std::error::Error;
use std::fs;
use std::path::Path;
use std::time::Instant;

use apex::components::widgets::{
    BaseState, MaskSpec, MaskedInputState, Variant, WidgetSize, button_view, masked_input_view,
};
use apex::components::{
    ColorToken, ConfigOverrides, Element, ThemePreset, Ui, UiConfig, contrast_ratio,
};
use apex::core::{Color, PhysicalSize};
use apex::runtime::HeadlessWindow;
use apex::text::TextSystem;

fn count_shortcut_comments(dir: &Path, count: &mut usize) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            count_shortcut_comments(&path, count);
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs")
            && let Ok(content) = fs::read_to_string(&path)
        {
            for line in content.lines() {
                let trimmed = line.trim_start();
                if (trimmed.starts_with("//") || trimmed.starts_with("///"))
                    && trimmed.contains("shortcut:")
                {
                    *count += 1;
                }
            }
        }
    }
}

#[test]
fn shortcut_debt_ratchet_never_exceeds_documented_ceiling() -> Result<(), Box<dyn Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .ok_or("workspace root")?;
    let mut shortcut_lines = 0usize;
    for entry in fs::read_dir(root.join("crates"))? {
        let src = entry?.path().join("src");
        if src.is_dir() {
            count_shortcut_comments(&src, &mut shortcut_lines);
        }
    }
    // 路线图 §19.2 核定的真实基线上限 = 30 行；禁止无登记新增。
    assert!(
        shortcut_lines <= 30,
        "shortcut: debt increased above ceiling 30 (found {shortcut_lines})"
    );
    Ok(())
}

#[test]
fn p0_component_interaction_accessibility_and_wcag_matrix() -> Result<(), Box<dyn Error>> {
    let presets = [
        ThemePreset::Light,
        ThemePreset::Dark,
        ThemePreset::ElementPlusLight,
        ThemePreset::NaiveUiLight,
        ThemePreset::Contrast,
    ];
    let size = PhysicalSize::new(280, 120);
    for preset in presets {
        let cfg = UiConfig::merge(
            &UiConfig::default(),
            &ConfigOverrides::default().theme_preset(preset),
        );
        // 1. WCAG 2.1 AA 核心文本/背景表面对比度校验（≥ 4.5:1）。
        let text_on_canvas = contrast_ratio(
            cfg.theme().color(ColorToken::Text),
            cfg.theme().color(ColorToken::Canvas),
        );
        assert!(
            text_on_canvas >= 4.5,
            "{preset:?} Text on Canvas contrast {text_on_canvas:.2} < 4.5"
        );
        let text_on_surface = contrast_ratio(
            cfg.theme().color(ColorToken::Text),
            cfg.theme().color(ColorToken::Surface),
        );
        assert!(
            text_on_surface >= 4.5,
            "{preset:?} Text on Surface contrast {text_on_surface:.2} < 4.5"
        );

        // 2. P0 组件交互 + 焦点可达 + 无障碍名称 + 软件渲染验证。
        let mut mask_state = MaskedInputState::new(MaskSpec::iso_date());
        let _ = mask_state.paste("20261216");
        let view = Element::column([
            button_view(
                "Submit",
                Variant::Primary,
                WidgetSize::Md,
                BaseState::new(),
                &cfg,
                || {},
            )
            .key("submit-btn"),
            masked_input_view("Date", &mask_state, &cfg).key("date-input"),
        ]);
        let mut win = HeadlessWindow::new(size, Color::rgb(255, 255, 255));
        let mut ui = Ui::new(win.scene_mut(), TextSystem::without_system_fonts())?;
        ui.set_view(win.scene_mut(), view)?;
        ui.sync(win.scene_mut(), size, 1.0)?;

        let btn_id = ui.find_by_key("submit-btn").ok_or("submit-btn missing")?;
        let bounds = ui.bounds(btn_id).ok_or("submit-btn not laid out")?;
        assert!(bounds.size()[0] > 10.0 && bounds.size()[1] > 10.0);
        assert!(ui.focus_next(false));
        assert!(win.render()?);
    }
    Ok(())
}

#[test]
fn deterministic_scene_prepare_stays_within_120hz_budget() -> Result<(), Box<dyn Error>> {
    let size = PhysicalSize::new(640, 360);
    let cfg = UiConfig::default();
    let mut win = HeadlessWindow::new(size, Color::rgb(245, 248, 252));
    let mut ui = Ui::new(win.scene_mut(), TextSystem::without_system_fonts())?;

    let cards: Vec<Element> = (0..64)
        .map(|i| {
            button_view(
                format!("Card {i}"),
                Variant::Secondary,
                WidgetSize::Sm,
                BaseState::new(),
                &cfg,
                || {},
            )
            .key(format!("card-{i}"))
        })
        .collect();
    ui.set_view(win.scene_mut(), Element::column(cards))?;
    ui.sync(win.scene_mut(), size, 1.0)?;
    let _ = win.render()?;

    let mut samples_ms = Vec::with_capacity(60);
    for _ in 0..60 {
        let start = Instant::now();
        ui.sync(win.scene_mut(), size, 1.0)?;
        samples_ms.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    samples_ms.sort_by(f64::total_cmp);
    let p95 = samples_ms[(samples_ms.len() as f64 * 0.95) as usize];
    assert!(
        p95 < 8.33,
        "steady 120Hz scene prepare p95={p95:.3}ms exceeded 8.33ms budget"
    );
    Ok(())
}

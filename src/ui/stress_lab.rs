//! Tab 1: Animated load stress grid allowing live FPS observation across 16..=256 dynamic cards.

use std::time::Duration;

use apex::components::widgets::{BaseState, Variant, WidgetSize, badge, button_view, flow};
use apex::components::{ColorToken, Element, Ui, UiConfig, UiError};
use apex::core::{Color, Rgba};
use apex::runtime::stagger;

use crate::state::{MAX_STRESS_NODES, MIN_STRESS_NODES, WorkbenchState};

/// Preset active-node workloads for quick one-click benchmarking.
const LOAD_PRESETS: [(&str, usize); 4] = [
    ("轻载 16", 16),
    ("中载 64", 64),
    ("重载 192", 192),
    ("极限 256", 256),
];

/// Renders the Stress Lab panel with load controls, live phase indicator, and pulsing card grid.
pub fn render_stress_lab(
    state: &WorkbenchState,
    config: &UiConfig,
    viewport_height: f32,
) -> Element {
    let node_count = state.stress_node_count();
    let running = state.is_animation_running();
    let phase = state.animation_phase();
    let is_dark = state.is_dark_theme();

    let state_dec = state.clone();
    let state_inc = state.clone();
    let state_anim = state.clone();

    let preset_buttons = LOAD_PRESETS.into_iter().map(|(label, count)| {
        let selected = node_count == count;
        let state_preset = state.clone();
        button_view(
            label,
            if selected {
                Variant::Primary
            } else {
                Variant::Secondary
            },
            WidgetSize::Sm,
            BaseState::new().with_selected(selected),
            config,
            move || state_preset.set_stress_node_count(count),
        )
        .key(format!("stress-preset-{count}"))
    });

    let mut controls = vec![
        badge(format!("活跃节点: {node_count}"), Variant::Primary, config),
        button_view(
            "-16",
            Variant::Secondary,
            WidgetSize::Sm,
            BaseState::new().with_disabled(node_count <= MIN_STRESS_NODES),
            config,
            move || state_dec.adjust_stress_node_count(-16),
        )
        .key("stress-dec"),
        button_view(
            "+16",
            Variant::Secondary,
            WidgetSize::Sm,
            BaseState::new().with_disabled(node_count >= MAX_STRESS_NODES),
            config,
            move || state_inc.adjust_stress_node_count(16),
        )
        .key("stress-inc"),
        button_view(
            if running {
                "暂停动画"
            } else {
                "恢复动画"
            },
            if running {
                Variant::Warning
            } else {
                Variant::Success
            },
            WidgetSize::Sm,
            BaseState::new(),
            config,
            move || state_anim.toggle_animation_running(),
        )
        .key("stress-anim-toggle"),
    ];
    controls.extend(preset_buttons);

    let phase_bar = Element::row([
        Element::fixed_text(phase_label(phase), 145.0, 16.0)
            .key("stress-phase")
            .font_size(12.0)
            .foreground_token(ColorToken::Text),
        Element::text("调节节点规模或切换顶栏刷新率档位，在底部监控栏实时观测 FPS 与帧耗时变化")
            .font_size(12.0)
            .foreground_token(ColorToken::TextSecondary),
    ])
    .gap(10.0);

    // 固定数字标签尺寸，不因每帧更新的百分比触发布局。
    let cards = (0..node_count).map(|idx| {
        let wave = card_wave(phase, idx);
        let accent = wave_color(wave, is_dark);
        Element::row([
            Element::column([])
                .width(3.0)
                .height(26.0)
                .radius(1.5)
                .background(accent),
            Element::column([
                Element::text(format!("#{:03}", idx + 1))
                    .font_size(12.0)
                    .foreground_token(ColorToken::Text),
                Element::fixed_text(wave_label(wave), 49.0, 15.0)
                    .font_size(11.0)
                    .tabular_numbers(true)
                    .foreground_token(ColorToken::TextSecondary),
            ])
            .gap(2.0),
        ])
        .key(format!("stress-card-{idx}"))
        .width(68.0)
        .height(44.0)
        .padding(6.0)
        .gap(4.0)
        .radius(config.tokens().radius_md())
        .background_token(ColorToken::Layer)
    });

    let scroll_height = (viewport_height - 86.0).max(120.0);
    let grid_scroll = Element::scroll([flow(cards, 6.0).padding(6.0).key("stress-grid")])
        .height(scroll_height)
        .scrollbar(true)
        .keyboard_scroll(true)
        .radius(config.tokens().radius_md())
        .background_token(ColorToken::Canvas);

    Element::column([flow(controls, 6.0), phase_bar, grid_scroll])
        .gap(8.0)
        .padding(10.0)
        .radius(config.tokens().radius_lg())
        .background_token(ColorToken::Surface)
}

pub(crate) fn update_wave(
    ui: &mut Ui,
    state: &WorkbenchState,
    refresh_labels: bool,
) -> Result<(), UiError> {
    let Some(grid) = ui.find_by_key("stress-grid") else {
        return Ok(());
    };
    let phase = state.animation_phase();
    if refresh_labels && let Some(label) = ui.find_by_key("stress-phase") {
        ui.set_fixed_text(label, phase_label(phase))?;
    }
    let count = ui.children(grid).map_or(0, <[_]>::len);
    let dark = state.is_dark_theme();
    for index in 0..count {
        let Some((indicator, content)) = ui
            .children(grid)
            .and_then(|ids| ui.children(*ids.get(index)?))
            .and_then(|ids| Some((*ids.first()?, *ids.get(1)?)))
        else {
            continue;
        };
        let wave = card_wave(phase, index);
        ui.set_background(indicator, wave_color(wave, dark));
        if refresh_labels
            && let Some(label) = ui.children(content).and_then(|ids| ids.get(1)).copied()
        {
            let value = wave_label(wave);
            if ui.label(label) != Some(value) {
                ui.set_fixed_text(label, value)?;
            }
        }
    }
    Ok(())
}

fn phase_label(phase: f32) -> String {
    format!("动画相位 {phase:.2} rad")
}

fn card_wave(phase: f32, index: usize) -> f32 {
    let delay = stagger(index as u32, Duration::from_millis(112)).as_secs_f32();
    ((phase - delay * 2.4).sin() + 1.0) * 0.5
}

fn wave_label(wave: f32) -> &'static str {
    const LABELS: [&str; 21] = [
        "0%", "5%", "10%", "15%", "20%", "25%", "30%", "35%", "40%", "45%", "50%", "55%", "60%",
        "65%", "70%", "75%", "80%", "85%", "90%", "95%", "100%",
    ];
    LABELS[(wave * 20.0).round() as usize]
}

/// Maps normalized wave intensity (`0.0..=1.0`) onto a blue-teal-violet accent.
fn wave_color(wave: f32, dark_theme: bool) -> Rgba {
    let t = wave.clamp(0.0, 1.0);
    if dark_theme {
        let r = (32.0 + t * 76.0) as u8;
        let g = (82.0 + (1.0 - (t - 0.5).abs() * 2.0) * 86.0) as u8;
        let b = (150.0 + (1.0 - t) * 75.0) as u8;
        Color::rgb(r, g, b).into()
    } else {
        let r = (36.0 + t * 88.0) as u8;
        let g = (96.0 + (1.0 - (t - 0.5).abs() * 2.0) * 72.0) as u8;
        let b = (168.0 + (1.0 - t) * 62.0) as u8;
        Color::rgb(r, g, b).into()
    }
}

//! Top global toolbar for sampling mode, refresh-rate tiers, theme, and density switching.

use apex_components::widgets::{BaseState, Variant, WidgetSize, badge, button_view, flow};
use apex_components::{ColorToken, Density, Element, UiConfig};

use crate::state::WorkbenchState;
use crate::telemetry::{SamplingMode, TargetRefreshRate};

/// Renders the persistent workbench header containing global controls and status badges.
pub fn render_header(state: &WorkbenchState, config: &UiConfig) -> Element {
    let mode = state.sampling_mode();
    let active_rate = state.target_rate();
    let is_dark = state.is_dark_theme();
    let is_compact = state.density() == Density::Compact;

    let mode_badge_variant = match mode {
        SamplingMode::Continuous => Variant::Success,
        SamplingMode::OnDemandIdle => Variant::Secondary,
    };

    let state_mode = state.clone();
    let mode_btn = button_view(
        match mode {
            SamplingMode::Continuous => "切到空闲零提交",
            SamplingMode::OnDemandIdle => "切到持续刷新",
        },
        Variant::Primary,
        WidgetSize::Sm,
        BaseState::new(),
        config,
        move || state_mode.toggle_sampling_mode(),
    )
    .key("header-mode-toggle");

    let rate_buttons = TargetRefreshRate::ALL.into_iter().map(|rate| {
        let selected = rate == active_rate;
        let state_rate = state.clone();
        button_view(
            rate.label(),
            if selected {
                Variant::Primary
            } else {
                Variant::Secondary
            },
            WidgetSize::Sm,
            BaseState::new().with_selected(selected),
            config,
            move || state_rate.set_target_rate(rate),
        )
        .key(format!("rate-{}", rate.hz()))
    });

    let state_theme = state.clone();
    let theme_btn = button_view(
        if is_dark {
            "浅色主题"
        } else {
            "深色主题"
        },
        Variant::Secondary,
        WidgetSize::Sm,
        BaseState::new(),
        config,
        move || state_theme.toggle_theme(),
    )
    .key("header-theme-toggle");

    let state_density = state.clone();
    let density_btn = button_view(
        if is_compact {
            "舒适密度"
        } else {
            "紧凑密度"
        },
        Variant::Secondary,
        WidgetSize::Sm,
        BaseState::new(),
        config,
        move || state_density.toggle_density(),
    )
    .key("header-density-toggle");

    let left_group = flow(
        [
            Element::text("Apex Workbench")
                .font_size(18.0)
                .foreground_token(ColorToken::Action),
            badge(mode.label(), mode_badge_variant, config),
            mode_btn,
        ],
        8.0,
    );

    let rate_group = flow(rate_buttons, 4.0);
    let style_group = flow([theme_btn, density_btn], 6.0);

    flow([left_group, rate_group, style_group], 12.0)
        .padding(10.0)
        .radius(config.tokens().radius_lg())
        .background_token(ColorToken::Surface)
}

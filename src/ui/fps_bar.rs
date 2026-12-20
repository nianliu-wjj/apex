//! Collapsible bottom real-time FPS & render-time monitoring bar with live 40-frame trend chart.

use apex::components::widgets::{BaseState, Variant, WidgetSize, badge, button_view, flow, grid};
use apex::components::{ColorToken, Element, TailwindStyle, UiConfig};

use crate::state::WorkbenchState;
use crate::telemetry::{
    FrameBudgetHealth, HISTORY_CAPACITY, HistorySample, SamplingMode, TelemetrySnapshot,
};

/// Pixel height of the mini bar-chart plotting area.
const CHART_HEIGHT: f32 = 40.0;

/// Pixel width of each individual frame bar slot.
const BAR_SLOT_WIDTH: f32 = 10.0;

/// Renders the collapsible bottom real-time FPS and render-time telemetry bar.
pub fn render_fps_bar(state: &WorkbenchState, config: &UiConfig) -> Element {
    let snap = state.telemetry();
    let expanded = state.is_fps_expanded();

    if expanded {
        render_expanded_bar(state, &snap, config)
    } else {
        render_collapsed_bar(state, &snap, config)
    }
}

/// Renders the compact single-row collapsed telemetry strip (~42px).
fn render_collapsed_bar(
    state: &WorkbenchState,
    snap: &TelemetrySnapshot,
    config: &UiConfig,
) -> Element {
    let status = status_token(snap.health(), snap.is_idle());
    let fps_label = if snap.is_idle() {
        String::from("0.0 FPS · 空闲")
    } else {
        format!("{:.1} FPS", snap.live_fps())
    };

    let state_expand = state.clone();
    let expand_btn = button_view(
        "展开监控 ▲",
        Variant::Primary,
        WidgetSize::Sm,
        BaseState::new(),
        config,
        move || state_expand.toggle_fps_expanded(),
    )
    .key("fps-bar-expand");

    let dot = Element::column([])
        .width(10.0)
        .height(10.0)
        .radius(5.0)
        .background_token(status);

    flow(
        [
            Element::row([
                dot,
                // 固定宽度文本使 100ms 节流遥测刷新只触发绘制而不再触发布局重排。
                Element::fixed_text(fps_label, 124.0, 20.0)
                    .font_size(14.0)
                    .foreground_token(status),
            ])
            .gap(6.0),
            Element::fixed_text(
                format!(
                    "渲染 {:.2} ms (Avg {:.2} / P95 {:.2} ms)",
                    snap.last_render_ms(),
                    snap.avg_ms(),
                    snap.p95_ms()
                ),
                300.0,
                18.0,
            )
            .font_size(13.0)
            .foreground_token(ColorToken::Text),
            badge(
                format!("{} {}Hz", snap.mode().label(), snap.effective_target_hz()),
                Variant::Secondary,
                config,
            ),
            badge(snap.backend_label(), Variant::Secondary, config),
            expand_btn,
        ],
        10.0,
    )
    .padding(8.0)
    .radius(config.tokens().radius_lg())
    .background_token(ColorToken::Surface)
}

/// Renders the expanded telemetry drawer with 4 metric cards and live 40-frame trend bar chart.
fn render_expanded_bar(
    state: &WorkbenchState,
    snap: &TelemetrySnapshot,
    config: &UiConfig,
) -> Element {
    let status = status_token(snap.health(), snap.is_idle());
    let health_badge_label = if snap.is_idle() {
        "空闲零提交"
    } else {
        snap.health().label()
    };
    let health_badge_variant = if snap.is_idle() {
        Variant::Secondary
    } else {
        match snap.health() {
            FrameBudgetHealth::Healthy => Variant::Success,
            FrameBudgetHealth::Warning => Variant::Warning,
            FrameBudgetHealth::OverBudget => Variant::Danger,
        }
    };

    let state_mode = state.clone();
    let state_reset = state.clone();
    let state_collapse = state.clone();

    let top_row = flow(
        [
            Element::text("实时 FPS 与渲染耗时监控")
                .font_size(14.0)
                .foreground_token(ColorToken::Text),
            badge(health_badge_label, health_badge_variant, config),
            button_view(
                match snap.mode() {
                    SamplingMode::Continuous => "切到空闲",
                    SamplingMode::OnDemandIdle => "切到持续",
                },
                Variant::Secondary,
                WidgetSize::Sm,
                BaseState::new(),
                config,
                move || state_mode.toggle_sampling_mode(),
            )
            .key("fps-bar-mode"),
            button_view(
                "重置采样",
                Variant::Secondary,
                WidgetSize::Sm,
                BaseState::new(),
                config,
                move || state_reset.request_telemetry_reset(),
            )
            .key("fps-bar-reset"),
            button_view(
                "折叠监控 ▼",
                Variant::Primary,
                WidgetSize::Sm,
                BaseState::new(),
                config,
                move || state_collapse.toggle_fps_expanded(),
            )
            .key("fps-bar-collapse"),
        ],
        8.0,
    );

    let monitor_text = match snap.monitor_hz() {
        Some(hz) => format!("屏幕 {hz}Hz"),
        None => String::from("屏幕 未知"),
    };
    let vsync_text = if snap.vsync_enabled() {
        "VSync 开"
    } else {
        "VSync 关"
    };
    let draws_text = match snap.last_gpu_draw_calls() {
        Some(calls) => format!("Draws: {calls}"),
        None => String::from("Draws: CPU 光栅"),
    };

    let fps_card = metric_tile(
        "实时帧率",
        if snap.is_idle() {
            String::from("0.0 FPS")
        } else {
            format!("{:.1} FPS", snap.live_fps())
        },
        status,
        format!(
            "有效 {}Hz · {} · {}",
            snap.effective_target_hz(),
            monitor_text,
            vsync_text
        ),
        config,
    );

    let latency_card = metric_tile(
        "渲染耗时分布 (ms)",
        format!("Avg {:.2} / P95 {:.2}", snap.avg_ms(), snap.p95_ms()),
        ColorToken::Text,
        format!(
            "P50 {:.2} · P99 {:.2} · Max {:.2} (预算 {:.2})",
            snap.p50_ms(),
            snap.p99_ms(),
            snap.max_ms(),
            snap.budget_ms()
        ),
        config,
    );

    let budget_card = metric_tile(
        "预算健康度",
        format!("达标率 {:.1}%", snap.budget_pass_rate()),
        status,
        format!(
            "超预算 {} 帧 · 样本 {}/120",
            snap.over_budget_frames(),
            snap.sample_count()
        ),
        config,
    );

    let pipeline_card = metric_tile(
        "渲染管线",
        format!("后端: {}", snap.backend_label()),
        ColorToken::Action,
        format!(
            "总帧 {} · GPU 提交 {} · {}",
            snap.total_frames(),
            snap.gpu_submissions(),
            draws_text
        ),
        config,
    );

    let metrics_grid = grid(4, [fps_card, latency_card, budget_card, pipeline_card], 8.0);
    let trend_strip = render_trend_chart(snap, config);

    let stages = snap.last_frame_stats().map_or_else(|| "等待阶段采样".to_owned(), |stats| {
        let sync = stats.view_sync();
        let ms = |duration: std::time::Duration| duration.as_secs_f64() * 1000.0;
        format!("整帧 {:.2} · 构建 {:.2} · 协调 {:.2} · 布局 {:.2} · 绘制 {:.2} · 准备 {:.2} · 呈现 {:.2} ms",
            ms(stats.last_frame_time()), ms(*sync.build()), ms(*sync.reconcile()), ms(*sync.layout()),
            ms(*sync.paint() + stats.paint_list()), ms(stats.prepare()), ms(stats.present()))
    });
    let counters = snap
        .inspected_counts()
        .map_or_else(String::new, |(nodes, items)| {
            format!("检查器：{nodes} 节点 · {items} 图元")
        });
    #[cfg(feature = "gpu")]
    let counters = {
        let mut counters = counters;
        if let Some(gpu) = snap
            .last_frame_stats()
            .and_then(|stats| stats.last_gpu_frame())
        {
            use std::fmt::Write as _;
            let _ = write!(
                counters,
                "   GPU：{} 实例 · 上传 {} / {} B",
                gpu.instances(),
                gpu.instance_upload_bytes(),
                gpu.texture_upload_bytes()
            );
            if let Some(duration) = gpu.sampled_pass_time() {
                let _ = write!(
                    counters,
                    " · 通道采样 {:.2} ms",
                    duration.as_secs_f64() * 1000.0
                );
            }
        }
        counters
    };
    let diagnostics = Element::column(
        [
            Element::fixed_text(stages, 860.0, 14.0),
            Element::fixed_text(counters, 940.0, 14.0),
        ]
        .map(|line| {
            line.font_size(11.0)
                .foreground_token(ColorToken::TextSecondary)
        }),
    );
    Element::column([top_row, metrics_grid, trend_strip, diagnostics])
        .gap(8.0)
        .padding(10.0)
        .radius(config.tokens().radius_lg())
        .background_token(ColorToken::Surface)
}

/// Renders one compact telemetry metric card.
fn metric_tile(
    title: &str,
    primary_value: String,
    primary_color: ColorToken,
    subtitle: String,
    config: &UiConfig,
) -> Element {
    Element::column([
        Element::text(title.to_owned())
            .font_size(11.0)
            .foreground_token(ColorToken::TextSecondary),
        // 固定尺寸文本让 10Hz 遥测刷新保持纯绘制更新，不触发整树重排。
        Element::fixed_text(primary_value, 205.0, 22.0)
            .font_size(18.0)
            .tabular_numbers(true)
            .foreground_token(primary_color),
        Element::fixed_text(subtitle, 205.0, 14.0)
            .font_size(11.0)
            .foreground_token(ColorToken::Text),
    ])
    .padding(8.0)
    .gap(3.0)
    .radius(config.tokens().radius_md())
    .background_token(ColorToken::Canvas)
}

/// 趋势柱的高度刻度数（保持 4px 步进的离散高度档位）。
const TREND_CELLS: usize = 10;

/// 单档逻辑高度（像素）。
const TREND_CELL_HEIGHT: f32 = CHART_HEIGHT / TREND_CELLS as f32;

/// Renders the live 40-frame color-coded mini bar-chart trend strip aligned to the bottom baseline.
///
/// 每个槽位只用一个底部对齐的实心矩形表示已填充部分（高度按 [`TREND_CELL_HEIGHT`] 量化），
/// 视觉与逐格堆叠一致，但 10Hz 遥测刷新时每个槽位只需协调 1 个子节点而不是 10 个。
fn render_trend_chart(snap: &TelemetrySnapshot, config: &UiConfig) -> Element {
    let history = snap.history();
    let missing_leading = HISTORY_CAPACITY.saturating_sub(history.len());
    let mut bars = Vec::with_capacity(HISTORY_CAPACITY);

    // 左侧未填满槽位使用低对比度基线刻度占位，保持柱状图总宽度稳定不抖动。
    for idx in 0..missing_leading {
        bars.push(render_empty_bar_slot(idx));
    }
    for (offset, sample) in history.iter().enumerate() {
        bars.push(render_sample_bar(missing_leading + offset, *sample));
    }

    let bars_row = Element::row(bars)
        .gap(2.0)
        .padding(4.0)
        .radius(config.tokens().radius_sm())
        .background_token(ColorToken::Canvas);

    let legend = Element::column([
        Element::text(format!("最近 {} 帧耗时趋势", HISTORY_CAPACITY))
            .font_size(12.0)
            .foreground_token(ColorToken::Text),
        Element::text(format!(
            "中线=预算 {:.2}ms · 绿<=预算 / 琥珀<=1.5x / 红>1.5x",
            snap.budget_ms()
        ))
        .font_size(11.0)
        .foreground_token(ColorToken::TextSecondary),
    ])
    .gap(3.0);

    flow([bars_row, legend], 12.0)
}

fn render_empty_bar_slot(slot_idx: usize) -> Element {
    let baseline = Element::column([])
        .width(BAR_SLOT_WIDTH)
        .height(TREND_CELL_HEIGHT)
        .background_token(ColorToken::Divider);
    Element::column([baseline])
        .justify_end()
        .key(format!("fps-bar-slot-{slot_idx}"))
        .relayout_boundary(true)
        .width(BAR_SLOT_WIDTH)
        .height(CHART_HEIGHT)
}

fn render_sample_bar(slot_idx: usize, sample: HistorySample) -> Element {
    let bar_h = (sample.height_ratio() * CHART_HEIGHT).clamp(3.0, CHART_HEIGHT);
    let filled = ((bar_h / TREND_CELL_HEIGHT).ceil() as usize).clamp(1, TREND_CELLS);
    let token = match sample.health() {
        FrameBudgetHealth::Healthy => ColorToken::Chart1,
        health => status_token(health, false),
    };
    let bar = Element::column([])
        .width(BAR_SLOT_WIDTH)
        .height(TREND_CELL_HEIGHT * filled as f32)
        .background_token(token);
    Element::column([bar])
        .justify_end()
        .key(format!("fps-bar-slot-{slot_idx}"))
        .relayout_boundary(true)
        .width(BAR_SLOT_WIDTH)
        .height(CHART_HEIGHT)
}

/// Resolves semantic indicator color for budget health or zero-idle standby.
fn status_token(health: FrameBudgetHealth, is_idle: bool) -> ColorToken {
    if is_idle {
        return ColorToken::TextTertiary;
    }
    match health {
        FrameBudgetHealth::Healthy => ColorToken::Success,
        FrameBudgetHealth::Warning => ColorToken::Warning,
        FrameBudgetHealth::OverBudget => ColorToken::Danger,
    }
}

//! Tab 3: 100,000-row virtualized data table demonstrating smooth scrolling performance.

use apex::components::widgets::{BaseState, Variant, WidgetSize, badge, button_view, flow};
use apex::components::{ColorToken, Element, TableColumn, UiConfig, UiError};

use crate::state::WorkbenchState;

pub use crate::state::VIRTUAL_ROW_COUNT;

/// Fixed logical height of each row in pixels.
const ROW_HEIGHT: f32 = 26.0;

/// Renders the 100,000-row virtual table tab inside `viewport_height`.
///
/// # Errors
/// Propagates [`UiError`] if virtual table column configuration is rejected by Apex.
pub fn render_virtual_table_tab(
    state: &WorkbenchState,
    config: &UiConfig,
    viewport_height: f32,
) -> Result<Element, UiError> {
    let wide_id = state.is_wide_id_column();
    let id_width = if wide_id { 150.0 } else { 90.0 };
    let state_col = state.clone();
    let state_sort = state.clone();
    let state_filter = state.clone();
    let rows = state.table_rows()?;
    let descending = state.table_descending();
    let running_only = state.table_running_only();

    let toolbar = flow(
        [
            badge(
                format!("{} / {VIRTUAL_ROW_COUNT} 行", rows.len()),
                Variant::Primary,
                config,
            ),
            button_view(
                if wide_id {
                    "还原 ID 列宽"
                } else {
                    "加宽 ID 列宽"
                },
                Variant::Secondary,
                WidgetSize::Sm,
                BaseState::new(),
                config,
                move || state_col.toggle_wide_id_column(),
            )
            .key("vtable-col-width"),
            button_view(
                if descending {
                    "ID：降序"
                } else {
                    "ID：升序"
                },
                Variant::Secondary,
                WidgetSize::Sm,
                BaseState::new(),
                config,
                move || state_sort.toggle_table_sort(),
            )
            .key("vtable-sort"),
            button_view(
                if running_only {
                    "状态：运行中"
                } else {
                    "状态：全部"
                },
                Variant::Secondary,
                WidgetSize::Sm,
                BaseState::new(),
                config,
                move || state_filter.toggle_table_filter(),
            )
            .key("vtable-filter"),
            Element::text("滚动表格并查看底部实时帧率")
                .font_size(12.0)
                .foreground_token(ColorToken::TextSecondary),
        ],
        8.0,
    );

    let columns = [
        TableColumn::new("ID", id_width),
        TableColumn::new("任务名称", 220.0),
        TableColumn::new("状态", 110.0),
        TableColumn::new("区域", 110.0),
        TableColumn::new("耗时(ms)", 110.0),
        TableColumn::new("重试", 80.0),
    ];

    let table_height = (viewport_height - 56.0).max(140.0);
    let table = Element::virtual_table(rows.len(), ROW_HEIGHT, &columns, move |index, col| {
        let row = rows[index];
        let label = match col {
            0 => format!("JOB-{:06}", row + 1),
            1 => format!("Pipeline Render Job #{:06}", row + 1),
            2 => ["运行中", "已完成", "排队中"][row % 3].to_owned(),
            3 => ["华东-1", "华北-2", "华南-1", "海外-1"][row % 4].to_owned(),
            4 => format!("{:.2}", 0.35 + ((row * 17) % 45) as f32 * 0.12),
            _ => (row % 5).to_string(),
        };
        Element::text(label)
            .font_size(13.0)
            .padding(4.0)
            .foreground_token(ColorToken::Text)
            .background_token(if index.is_multiple_of(2) {
                ColorToken::Surface
            } else {
                ColorToken::Canvas
            })
    })?
    .key("vtable-data")
    .height(table_height);

    Ok(Element::column([toolbar, table])
        .gap(8.0)
        .padding(10.0)
        .radius(config.tokens().radius_lg())
        .background_token(ColorToken::Surface))
}

//! M4 全部 P0 核心组件与 Floem 视图组合原语（见 `docs/apex-optimization-requirements.md` §6.6 C1 & §6.8.3）：
//!
//! - [`ChartViewModel`] / [`chart_view`]：复用 `apex-canvas` 图表族真正矢量上屏 + 交互 tooltip/图例 + ARIA 数据表回退；
//! - [`MarkdownViewModel`] / [`markdown_view`]：复用 `apex-markdown` AST + URL 消毒 + 块级/行内渲染；
//! - [`TerminalViewModel`] / [`terminal_view`]：视口行/滚动/光标/搜索高亮终端视图（无环解耦）；
//! - [`FindModel`] / [`find_bar_view`]：编辑器/Markdown/文本视图共享查找替换条；
//! - [`MultiSelectModel`] / [`multi_select_combobox_view`]：chips + 过滤 + 全选/清空 + 键盘删除；
//! - [`FieldsetProps`] / [`fieldset`]、[`InputGroupProps`] / [`input_group`]、[`form_view`]：表单结构与首错字段聚焦；
//! - Floem 核心视图原语：[`dyn_stack`]、[`dyn_container`]、[`dyn_view`]、[`value_container`]、[`decorator`]、[`stem`]。

use std::rc::Rc;
use std::sync::Arc;

use apex::canvas::{
    CanvasScene, ChartSeries, ChartTooltip, HeatmapCell, InteractiveChart, area_chart, bar_chart,
    decimate_lttb, donut_chart, heatmap_chart, line_chart, pie_chart, scatter_chart, sparkline,
};
use apex::core::Rgba;
use apex::markdown::{Block, Inline, parse_markdown, sanitize_url};
use apex::reactive::Signal;

use crate::components::form::FormModel;
use crate::components::svg_view::{VectorFrame, vector_frame_view};
use crate::components::tw::TailwindStyle;
use crate::components::widgets::{BaseState, Variant, WidgetSize, button_view};
use crate::components::{ColorToken, Element, Role, UiConfig};

// =============================================================================
// 1. ChartView（P0：Line / Area / Bar / Pie / Donut / Scatter / Sparkline + ARIA 表）
// =============================================================================

/// 支持的图表类型。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ChartKind {
    /// 折线图。
    #[default]
    Line,
    /// 面积图。
    Area,
    /// 柱状图。
    Bar,
    /// 水平柱状图。
    HorizontalBar,
    /// 饼图。
    Pie,
    /// 环形图。
    Donut,
    /// 散点图。
    Scatter,
    /// 迷你趋势线。
    Sparkline,
    /// 二维热力图。
    HeatMap,
}

/// 图表数据模型：封装系列数据、LTTB 降采样阈值、交互图例/tooltip 与 ARIA 数据表摘要。
#[derive(Debug, Clone)]
pub struct ChartViewModel {
    title: String,
    kind: ChartKind,
    series: Vec<ChartSeries>,
    width: f32,
    height: f32,
    max_points: usize,
    interactive: InteractiveChart,
    active_tooltip: Option<ChartTooltip>,
}

impl ChartViewModel {
    /// 创建图表模型（默认超过 2048 点自动 LTTB 降采样以保持 120–180 Hz）。
    #[must_use]
    pub fn new(
        title: impl Into<String>,
        kind: ChartKind,
        series: Vec<ChartSeries>,
        width: f32,
        height: f32,
    ) -> Self {
        let width = width.max(64.0);
        let height = height.max(48.0);
        let interactive = InteractiveChart::new(series.clone(), width, height);
        Self {
            title: title.into(),
            kind,
            series,
            width,
            height,
            max_points: 2048,
            interactive,
            active_tooltip: None,
        }
    }

    /// 切换指定图例的可见性（直接代理至 `InteractiveChart`）。
    pub fn toggle_series_at(&mut self, x: f32, y: f32) -> bool {
        self.interactive.toggle_series_at(x, y)
    }

    /// 指针悬停命中测试，更新当前 tooltip 信息。
    pub fn hover_at(&mut self, x: f32, y: f32, radius: f32) -> Option<&ChartTooltip> {
        self.active_tooltip = self.interactive.hit_test_tooltip(x, y, radius);
        self.active_tooltip.as_ref()
    }

    /// 缩放时间/横轴窗口。
    pub fn zoom(&mut self, factor: f32, anchor_ratio: f32) {
        self.interactive.zoom(factor, anchor_ratio);
    }

    /// 平移视口。
    pub fn pan(&mut self, delta_x: f32) {
        self.interactive.pan(delta_x);
    }

    /// 当前命中的 tooltip。
    #[must_use]
    pub const fn active_tooltip(&self) -> Option<&ChartTooltip> {
        self.active_tooltip.as_ref()
    }

    /// 内部交互图表对象。
    #[must_use]
    pub const fn interactive(&self) -> &InteractiveChart {
        &self.interactive
    }

    /// 为读屏器生成结构化数据表摘要（满足 §9.5 ChartView ARIA 表格回退契约）。
    #[must_use]
    pub fn accessible_summary(&self) -> String {
        let mut parts = Vec::with_capacity(self.series.len() + 1);
        parts.push(format!("Chart: {}", self.title));
        for (idx, s) in self.series.iter().enumerate() {
            if !self.interactive.is_series_visible(idx) {
                continue;
            }
            let count = s.values().len();
            let (min_v, max_v) = s
                .values()
                .iter()
                .copied()
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(mn, mx), v| {
                    (mn.min(v), mx.max(v))
                });
            if count > 0 && min_v.is_finite() && max_v.is_finite() {
                parts.push(format!(
                    "{}: {count} points, min {min_v:.1}, max {max_v:.1}",
                    s.label()
                ));
            }
        }
        parts.join("; ")
    }

    /// 将当前全部可见系列合成为 `CanvasScene`（支持多系列叠加、Pie/Donut 五色调色板与大序列 LTTB 降采样）。
    #[must_use]
    pub fn build_canvas_scene(&self, fallback_color: Rgba) -> CanvasScene {
        self.build_canvas_scene_with_palette([fallback_color; 5])
    }

    /// 使用主题 5 色调色板将全部可见系列合成为 `CanvasScene`。
    #[must_use]
    pub fn build_canvas_scene_with_palette(&self, palette: [Rgba; 5]) -> CanvasScene {
        let visible_series: Vec<(usize, &ChartSeries)> = self
            .series
            .iter()
            .enumerate()
            .filter(|(idx, _)| self.interactive.is_series_visible(*idx))
            .collect();
        let Some((_, primary)) = visible_series.first().copied() else {
            return CanvasScene::new();
        };
        let decimate = |vals: &[f32]| -> Vec<f32> {
            if vals.len() > self.max_points {
                decimate_lttb(vals, self.max_points)
            } else {
                vals.to_vec()
            }
        };
        let values = decimate(primary.values());
        let primary_color = palette[0];
        match self.kind {
            ChartKind::Line | ChartKind::Area | ChartKind::Bar => {
                let mut combined = CanvasScene::new();
                for (vis_pos, (_, series)) in visible_series.iter().enumerate() {
                    let color = palette[vis_pos % palette.len()];
                    let ds = ChartSeries::new(series.label(), decimate(series.values()), color);
                    let sub = match self.kind {
                        ChartKind::Line => line_chart(&ds, self.width, self.height),
                        ChartKind::Area => area_chart(&ds, self.width, self.height),
                        _ => bar_chart(&ds, self.width, self.height),
                    };
                    for (node_idx, node) in sub.nodes().iter().enumerate() {
                        combined.add_node(
                            format!("s{vis_pos}-n{node_idx}"),
                            node.path().clone(),
                            node.style(),
                            node.transform(),
                        );
                    }
                }
                combined
            }
            ChartKind::HorizontalBar => {
                let mut scene = CanvasScene::new();
                let max_v = values.iter().copied().fold(0.0_f32, f32::max).max(1.0);
                let row_h = (self.height / values.len().max(1) as f32).max(6.0);
                for (i, &v) in values.iter().enumerate() {
                    let bar_w = ((v.max(0.0) / max_v) * (self.width - 16.0)).max(2.0);
                    let y = i as f32 * row_h + 2.0;
                    scene.add_node(
                        format!("hbar-{i}"),
                        apex::canvas::Path::rect(4.0, y, bar_w, (row_h - 4.0).max(2.0)),
                        apex::canvas::PaintStyle::fill(palette[i % palette.len()]),
                        apex::canvas::Transform2D::IDENTITY,
                    );
                }
                scene
            }
            ChartKind::Sparkline => {
                let downsampled = ChartSeries::new(primary.label(), values, primary_color);
                sparkline(&downsampled, self.width, self.height)
            }
            ChartKind::HeatMap => {
                let cols = ((values.len() as f32).sqrt().ceil() as usize).max(1);
                let rows = values.len().div_ceil(cols).max(1);
                let cells: Vec<HeatmapCell> = values
                    .iter()
                    .enumerate()
                    .map(|(i, &v)| HeatmapCell::new(i / cols, i % cols, v))
                    .collect();
                heatmap_chart(&cells, rows, cols, self.width, self.height)
            }
            ChartKind::Pie => {
                let slices: Vec<(&str, f32, Rgba)> = values
                    .iter()
                    .enumerate()
                    .map(|(i, &v)| (primary.label(), v.max(0.0), palette[i % palette.len()]))
                    .collect();
                pie_chart(&slices, self.width.min(self.height))
            }
            ChartKind::Donut => {
                let slices: Vec<(&str, f32, Rgba)> = values
                    .iter()
                    .enumerate()
                    .map(|(i, &v)| (primary.label(), v.max(0.0), palette[i % palette.len()]))
                    .collect();
                donut_chart(&slices, self.width.min(self.height))
            }
            ChartKind::Scatter => {
                let pts: Vec<[f32; 2]> = values
                    .iter()
                    .enumerate()
                    .map(|(i, &v)| [i as f32, v])
                    .collect();
                scatter_chart(&pts, self.width, self.height, primary_color)
            }
        }
    }
}

/// 渲染真正的矢量图表视图（多系列 5 色调色板 + 图例 + 读屏数据表摘要）。
pub fn chart_view(model: &ChartViewModel, config: &UiConfig) -> Element {
    let theme = config.theme();
    let palette = [
        theme.color(ColorToken::Chart1).into(),
        theme.color(ColorToken::Chart2).into(),
        theme.color(ColorToken::Chart3).into(),
        theme.color(ColorToken::Chart4).into(),
        theme.color(ColorToken::Chart5).into(),
    ];
    let canvas_scene = model.build_canvas_scene_with_palette(palette);
    let frame = VectorFrame::from_canvas_scene(&canvas_scene, [model.width, model.height]);
    let graphic = vector_frame_view(frame, model.width, model.height, ColorToken::Action)
        .accessibility_label(model.accessible_summary());

    let mut children = vec![
        Element::text(model.title.clone())
            .with_role(Role::Heading)
            .text_sm()
            .font_semibold()
            .text_color(ColorToken::Text),
        graphic,
    ];
    // 渲染多系列图例条
    if !model.series.is_empty() {
        let tokens = [
            ColorToken::Chart1,
            ColorToken::Chart2,
            ColorToken::Chart3,
            ColorToken::Chart4,
            ColorToken::Chart5,
        ];
        let legend_items: Vec<Element> = model
            .series
            .iter()
            .enumerate()
            .map(|(idx, s)| {
                let visible = model.interactive.is_series_visible(idx);
                Element::row([
                    Element::column([])
                        .width(10.0)
                        .height(10.0)
                        .radius(2.0)
                        .background_token(if visible {
                            tokens[idx % tokens.len()]
                        } else {
                            ColorToken::Disabled
                        }),
                    Element::text(s.label().to_owned())
                        .text_xs()
                        .text_color(if visible {
                            ColorToken::Text
                        } else {
                            ColorToken::TextSecondary
                        }),
                ])
                .gap(4.0)
                .items_center()
            })
            .collect();
        children.push(Element::row(legend_items).gap(10.0));
    }
    if let Some(tip) = model.active_tooltip() {
        children.push(
            Element::text(format!("{}: {:.1}", tip.series_label(), tip.value()))
                .with_role(Role::Tooltip)
                .text_xs()
                .text_color(ColorToken::TextSecondary),
        );
    }
    Element::column(children)
        .p_3()
        .gap_2()
        .bg(ColorToken::Layer)
        .rounded_md()
        .theme(config.theme())
}

// =============================================================================
// 2. MarkdownView（P0：安全 AST 渲染 + URL 消毒 + 链接回调）
// =============================================================================

/// Markdown 视图数据模型：缓存解析后的块树并安全消毒所有超链接 URL。
#[derive(Debug, Clone)]
pub struct MarkdownViewModel {
    source: String,
    blocks: Vec<Block>,
    sanitized_links: Vec<(String, String)>,
}

impl MarkdownViewModel {
    /// 解析一段 Markdown 文档，自动剥离 `javascript:` / 不安全 URL。
    #[must_use]
    pub fn parse(source: impl Into<String>) -> Self {
        let source = source.into();
        let blocks = parse_markdown(&source);
        let mut sanitized_links = Vec::new();
        for block in &blocks {
            collect_safe_links(block, &mut sanitized_links);
        }
        Self {
            source,
            blocks,
            sanitized_links,
        }
    }

    /// 原始 Markdown 文本。
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }

    /// 解析得到的块级 AST。
    #[must_use]
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// 文档中所有通过 [`sanitize_url`] 白名单的安全链接 `(label, url)`。
    #[must_use]
    pub fn safe_links(&self) -> &[(String, String)] {
        &self.sanitized_links
    }
}

fn collect_safe_links(block: &Block, out: &mut Vec<(String, String)>) {
    let scan = |inlines: &[Inline], out: &mut Vec<(String, String)>| {
        for inline in inlines {
            if let Inline::Link { label, url } = inline
                && let Some(clean) = sanitize_url(url)
            {
                out.push((label.clone(), clean));
            }
        }
    };
    match block {
        Block::Heading { inlines, .. } | Block::Paragraph(inlines) | Block::BlockQuote(inlines) => {
            scan(inlines, out)
        }
        Block::List { items, .. } => {
            for item in items {
                scan(item, out);
            }
        }
        Block::CodeBlock { .. } | Block::MathBlock(_) | Block::ThematicBreak => {}
    }
}

fn flatten_inlines(inlines: &[Inline]) -> String {
    let mut out = String::new();
    for inline in inlines {
        match inline {
            Inline::Text(s)
            | Inline::Emphasis(s)
            | Inline::Strong(s)
            | Inline::Code(s)
            | Inline::MathInline(s) => out.push_str(s),
            Inline::Link { label, .. } => out.push_str(label),
        }
    }
    out
}

/// 渲染 Markdown 块树为保留元素列，并向安全链接绑定点击回调。
pub fn markdown_view(
    model: &MarkdownViewModel,
    config: &UiConfig,
    on_link: impl Fn(&str) + 'static,
) -> Element {
    let on_link: Rc<dyn Fn(&str)> = Rc::new(on_link);
    let mut rows = Vec::with_capacity(model.blocks.len());

    for (idx, block) in model.blocks.iter().enumerate() {
        let el = match block {
            Block::Heading { level, inlines } => {
                let text = flatten_inlines(inlines);
                let size = match level {
                    1 => 24.0,
                    2 => 20.0,
                    3 => 18.0,
                    _ => 15.0,
                };
                Element::text(text)
                    .with_role(Role::Heading)
                    .font_size(size)
                    .font_weight(700)
                    .foreground_token(ColorToken::Text)
            }
            Block::Paragraph(inlines) => render_inline_row(inlines, config, &on_link),
            Block::CodeBlock { language, code } => Element::column([
                Element::text(if language.is_empty() {
                    String::from("code")
                } else {
                    language.clone()
                })
                .text_xs()
                .text_color(ColorToken::TextSecondary),
                Element::text(code.clone())
                    .text_sm()
                    .text_color(ColorToken::Text),
            ])
            .p_3()
            .gap_1()
            .bg(ColorToken::Subtle)
            .rounded_md(),
            Block::List { ordered, items } => {
                let list_rows: Vec<Element> = items
                    .iter()
                    .enumerate()
                    .map(|(i, item)| {
                        let prefix = if *ordered {
                            format!("{}. ", i + 1)
                        } else {
                            String::from("• ")
                        };
                        Element::row([
                            Element::text(prefix).text_color(ColorToken::TextSecondary),
                            render_inline_row(item, config, &on_link),
                        ])
                        .gap_1()
                    })
                    .collect();
                Element::column(list_rows).gap_1().pl(12.0)
            }
            Block::BlockQuote(inlines) => {
                Element::column([render_inline_row(inlines, config, &on_link)])
                    .p_2()
                    .pl(12.0)
                    .bg(ColorToken::Subtle)
                    .border_1(ColorToken::Stroke)
                    .rounded_sm()
            }
            Block::MathBlock(expr) => Element::text(expr.clone())
                .p_2()
                .bg(ColorToken::Subtle)
                .rounded_sm()
                .text_color(ColorToken::Text),
            Block::ThematicBreak => Element::column([])
                .w_full()
                .h_px(1.0)
                .bg(ColorToken::Divider),
        };
        rows.push(el.key(format!("md-block-{idx}")));
    }

    Element::scroll(rows).gap_2().p_3().theme(config.theme())
}

fn render_inline_row(inlines: &[Inline], config: &UiConfig, on_link: &Rc<dyn Fn(&str)>) -> Element {
    let mut parts = Vec::with_capacity(inlines.len());
    for inline in inlines {
        match inline {
            Inline::Text(t) => parts.push(Element::text(t.clone()).text_color(ColorToken::Text)),
            Inline::Emphasis(t) => parts.push(
                Element::text(t.clone())
                    .italic_text()
                    .text_color(ColorToken::Text),
            ),
            Inline::Strong(t) => parts.push(
                Element::text(t.clone())
                    .font_bold()
                    .text_color(ColorToken::Text),
            ),
            Inline::Code(t) => parts.push(
                Element::text(t.clone())
                    .px_1()
                    .bg(ColorToken::Subtle)
                    .rounded_sm()
                    .text_color(ColorToken::Text),
            ),
            Inline::MathInline(t) => {
                parts.push(Element::text(t.clone()).text_color(ColorToken::Action));
            }
            Inline::Link { label, url } => {
                // 仅对通过安全白名单消毒的 URL 绑定点击回调，阻断 javascript:/data: 注入。
                if let Some(clean_url) = sanitize_url(url) {
                    let cb = Rc::clone(on_link);
                    let target = clean_url.clone();
                    parts.push(
                        Element::button(label.clone(), move || cb(&target))
                            .with_role(Role::Link)
                            .text_color(ColorToken::Action)
                            .theme(config.theme()),
                    );
                } else {
                    parts.push(Element::text(label.clone()).text_color(ColorToken::TextSecondary));
                }
            }
        }
    }
    Element::row(parts).flex_wrap().gap_1()
}

// =============================================================================
// 3. TerminalView（P0：视口行/滚动/光标/搜索高亮）
// =============================================================================

/// 终端单行快照（与 `apex-terminal::Grid` 无环解耦）。
#[derive(Debug, Clone, PartialEq, Eq, apex_macros::Getter, apex_macros::Setter)]
pub struct TerminalLineSnapshot {
    line_id: u64,
    text: String,
    has_search_match: bool,
}

impl TerminalLineSnapshot {
    /// 构造终端单行快照。
    #[must_use]
    pub fn new(line_id: u64, text: impl Into<String>, has_search_match: bool) -> Self {
        Self {
            line_id,
            text: text.into(),
            has_search_match,
        }
    }
}

/// 终端视图模型。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TerminalViewModel {
    title: String,
    rows: usize,
    cols: usize,
    lines: Vec<TerminalLineSnapshot>,
    scroll_offset: usize,
    cursor: (usize, usize),
}

impl TerminalViewModel {
    /// 创建指定尺寸的终端视图模型。
    #[must_use]
    pub fn new(title: impl Into<String>, rows: usize, cols: usize) -> Self {
        Self {
            title: title.into(),
            rows: rows.max(1),
            cols: cols.max(1),
            lines: Vec::new(),
            scroll_offset: 0,
            cursor: (0, 0),
        }
    }

    /// 写入新行快照并自动吸附到底部（如果此前位于底部）。
    pub fn push_line(&mut self, line: TerminalLineSnapshot) {
        let at_bottom = self.scroll_offset + self.rows >= self.lines.len();
        self.lines.push(line);
        if at_bottom && self.lines.len() > self.rows {
            self.scroll_offset = self.lines.len() - self.rows;
        }
    }

    /// 滚动视口偏移（自动钳制在合法范围）。
    pub fn scroll_by(&mut self, delta: isize) {
        let max_offset = self.lines.len().saturating_sub(self.rows);
        let next = if delta.is_negative() {
            self.scroll_offset.saturating_sub(delta.unsigned_abs())
        } else {
            self.scroll_offset.saturating_add(delta as usize)
        };
        self.scroll_offset = next.min(max_offset);
    }

    /// 更新终端光标 `(row, col)`。
    pub fn set_cursor(&mut self, row: usize, col: usize) {
        self.cursor = (
            row.min(self.rows.saturating_sub(1)),
            col.min(self.cols.saturating_sub(1)),
        );
    }

    /// 当前可见视口行切片。
    #[must_use]
    pub fn visible_lines(&self) -> &[TerminalLineSnapshot] {
        if self.lines.is_empty() {
            return &[];
        }
        let start = self.scroll_offset.min(self.lines.len());
        let end = (start + self.rows).min(self.lines.len());
        &self.lines[start..end]
    }

    /// 当前滚动偏移。
    #[must_use]
    pub const fn scroll_offset(&self) -> usize {
        self.scroll_offset
    }

    /// 当前光标位置。
    #[must_use]
    pub const fn cursor(&self) -> (usize, usize) {
        self.cursor
    }
}

/// 渲染终端视图（支持稳定行 key、搜索命中高亮与状态栏光标指示）。
pub fn terminal_view(model: &TerminalViewModel, config: &UiConfig) -> Element {
    let mut rows = Vec::with_capacity(model.visible_lines().len() + 1);
    for line in model.visible_lines() {
        let mut el = Element::text(line.text.clone())
            .text_sm()
            .tabular_nums()
            .text_color(ColorToken::Text)
            .key(format!("term-line-{}", line.line_id));
        if line.has_search_match {
            el = el.bg(ColorToken::Selection);
        }
        rows.push(el);
    }
    let status = Element::text(format!(
        "{} — {}x{} ln {}:{}",
        model.title,
        model.cols,
        model.rows,
        model.cursor.0 + 1,
        model.cursor.1 + 1
    ))
    .with_role(Role::Status)
    .text_xs()
    .text_color(ColorToken::TextSecondary);
    rows.push(status);

    Element::column(rows)
        .p_2()
        .gap_1()
        .bg(ColorToken::Surface)
        .border_1(ColorToken::Stroke)
        .rounded_md()
        .accessibility_label(format!("Terminal {}", model.title))
        .theme(config.theme())
}

// =============================================================================
// 4. FindBar（P0：编辑器/Markdown/文本视图共享查找替换条）
// =============================================================================

/// 单条查找匹配字节区间。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FindMatch {
    start: usize,
    end: usize,
}

impl FindMatch {
    /// 构造查找匹配区间。
    #[must_use]
    pub const fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    /// 起始字节偏移。
    #[must_use]
    pub const fn start(&self) -> usize {
        self.start
    }

    /// 结束字节偏移（不含）。
    #[must_use]
    pub const fn end(&self) -> usize {
        self.end
    }
}

/// 共享查找/替换状态模型（见 §6.8.3）。
#[derive(Debug, Default, Clone, PartialEq, Eq, apex_macros::Getter, apex_macros::Setter)]
pub struct FindModel {
    query: String,
    replace: String,
    case_sensitive: bool,
    matches: Vec<FindMatch>,
    current: usize,
}

impl FindModel {
    /// 以指定查询关键字初始化查找模型。
    #[must_use]
    pub fn with_query(mut self, query: impl Into<String>) -> Self {
        self.query = query.into();
        self
    }

    /// 在目标全文中刷新全部匹配项。
    pub fn search_in(&mut self, haystack: &str) {
        self.matches.clear();
        if self.query.is_empty() {
            self.current = 0;
            return;
        }
        if self.case_sensitive {
            let mut offset = 0usize;
            while let Some(pos) = haystack[offset..].find(&self.query) {
                let start = offset + pos;
                let end = start + self.query.len();
                self.matches.push(FindMatch { start, end });
                offset = end;
            }
        } else {
            let lower_haystack = haystack.to_lowercase();
            let lower_query = self.query.to_lowercase();
            if lower_haystack.len() == haystack.len() {
                let mut offset = 0usize;
                while let Some(pos) = lower_haystack[offset..].find(&lower_query) {
                    let start = offset + pos;
                    let end = start + lower_query.len();
                    self.matches.push(FindMatch { start, end });
                    offset = end;
                }
            }
        }
        if self.matches.is_empty() {
            self.current = 0;
        } else {
            self.current %= self.matches.len();
        }
    }

    /// 跳转到下一匹配（循环）。
    pub fn next_match(&mut self) -> Option<FindMatch> {
        if self.matches.is_empty() {
            return None;
        }
        self.current = (self.current + 1) % self.matches.len();
        self.matches.get(self.current).copied()
    }

    /// 跳转到上一匹配（循环）。
    pub fn prev_match(&mut self) -> Option<FindMatch> {
        if self.matches.is_empty() {
            return None;
        }
        self.current = (self.current + self.matches.len() - 1) % self.matches.len();
        self.matches.get(self.current).copied()
    }

    /// 替换当前匹配并返回新全文，随后重新扫描匹配。
    #[must_use]
    pub fn replace_current(&mut self, haystack: &str) -> String {
        let Some(m) = self.matches.get(self.current).copied() else {
            return haystack.to_owned();
        };
        if m.end > haystack.len()
            || !haystack.is_char_boundary(m.start)
            || !haystack.is_char_boundary(m.end)
        {
            return haystack.to_owned();
        }
        let mut out = String::with_capacity(haystack.len() + self.replace.len());
        out.push_str(&haystack[..m.start]);
        out.push_str(&self.replace);
        out.push_str(&haystack[m.end..]);
        self.search_in(&out);
        out
    }

    /// 替换全部匹配并返回 `(新全文, 替换次数)`。
    #[must_use]
    pub fn replace_all(&mut self, haystack: &str) -> (String, usize) {
        if self.matches.is_empty() {
            return (haystack.to_owned(), 0);
        }
        let count = self.matches.len();
        let mut out = String::with_capacity(haystack.len());
        let mut last = 0usize;
        for &m in &self.matches {
            if m.start >= last && m.end <= haystack.len() {
                out.push_str(&haystack[last..m.start]);
                out.push_str(&self.replace);
                last = m.end;
            }
        }
        out.push_str(&haystack[last..]);
        self.search_in(&out);
        (out, count)
    }
}

/// 渲染共享查找/替换条（支持多语言文案与完整替换/大小写交互扩展）。
pub fn find_bar_view(
    model: &FindModel,
    config: &UiConfig,
    on_prev: impl Fn() + 'static,
    on_next: impl Fn() + 'static,
    on_replace: impl Fn() + 'static,
) -> Element {
    find_bar_view_interactive(
        model,
        config,
        |_| {},
        |_| {},
        || {},
        on_prev,
        on_next,
        on_replace,
        || {},
    )
}

/// 完整交互式查找/替换条：真实查询与替换 `Element::text_input`、区分大小写切换、上/下匹配与全部替换。
#[allow(clippy::too_many_arguments)]
pub fn find_bar_view_interactive(
    model: &FindModel,
    config: &UiConfig,
    on_query: impl Fn(String) + 'static,
    on_replacement: impl Fn(String) + 'static,
    on_toggle_case: impl Fn() + 'static,
    on_prev: impl Fn() + 'static,
    on_next: impl Fn() + 'static,
    on_replace: impl Fn() + 'static,
    on_replace_all: impl Fn() + 'static,
) -> Element {
    let summary = if model.matches.is_empty() {
        String::from("0/0")
    } else {
        format!("{}/{}", model.current + 1, model.matches.len())
    };
    Element::row([
        Element::text_input(
            config.text_resolved("find"),
            std::rc::Rc::<str>::from(model.query.as_str()),
            on_query,
        )
        .width(120.0)
        .height(30.0)
        .with_role(Role::SearchInput)
        .theme(config.theme()),
        Element::text_input(
            config.text_resolved("replace"),
            std::rc::Rc::<str>::from(model.replace.as_str()),
            on_replacement,
        )
        .width(100.0)
        .height(30.0)
        .theme(config.theme()),
        Element::text(summary)
            .with_role(Role::Status)
            .text_xs()
            .tabular_nums()
            .text_color(ColorToken::TextSecondary),
        button_view(
            "Aa",
            if model.case_sensitive {
                Variant::Primary
            } else {
                Variant::Ghost
            },
            WidgetSize::Sm,
            BaseState::new().with_selected(model.case_sensitive),
            config,
            on_toggle_case,
        ),
        button_view(
            config.text_resolved("previous_match"),
            Variant::Secondary,
            WidgetSize::Sm,
            BaseState::new(),
            config,
            on_prev,
        ),
        button_view(
            config.text_resolved("next_match"),
            Variant::Secondary,
            WidgetSize::Sm,
            BaseState::new(),
            config,
            on_next,
        ),
        button_view(
            config.text_resolved("replace"),
            Variant::Primary,
            WidgetSize::Sm,
            BaseState::new(),
            config,
            on_replace,
        ),
        button_view(
            config.text_resolved("replace_all"),
            Variant::Secondary,
            WidgetSize::Sm,
            BaseState::new(),
            config,
            on_replace_all,
        ),
    ])
    .p_2()
    .gap_2()
    .items_center()
    .bg(ColorToken::Layer)
    .border_1(ColorToken::Stroke)
    .rounded_md()
    .theme(config.theme())
}

// =============================================================================
// 5. MultiSelectComboBox（P0：chips + 过滤 + 全选/清空 + 键盘删除）
// =============================================================================

/// 多选组合框选项。
#[derive(Debug, Clone, PartialEq, Eq, apex_macros::Getter, apex_macros::Setter)]
pub struct MultiSelectOption {
    id: String,
    label: String,
}

impl MultiSelectOption {
    /// 构造多选组合框选项。
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
        }
    }
}

/// 多选组合框状态模型（见 §6.8.3）。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct MultiSelectModel {
    options: Vec<MultiSelectOption>,
    selected: Vec<String>,
    filter: String,
    highlighted: usize,
    open: bool,
}

impl MultiSelectModel {
    /// 用候选项列表初始化。
    #[must_use]
    pub fn new(options: Vec<MultiSelectOption>) -> Self {
        Self {
            options,
            selected: Vec::new(),
            filter: String::new(),
            highlighted: 0,
            open: false,
        }
    }

    /// 设置过滤关键字。
    pub fn set_filter(&mut self, query: impl Into<String>) {
        self.filter = query.into();
        self.highlighted = 0;
    }

    /// 返回匹配当前过滤条件的候选项。
    #[must_use]
    pub fn filtered_options(&self) -> Vec<&MultiSelectOption> {
        let q = self.filter.trim().to_lowercase();
        self.options
            .iter()
            .filter(|opt| q.is_empty() || opt.label.to_lowercase().contains(&q))
            .collect()
    }

    /// 切换指定选项的勾选态。
    pub fn toggle(&mut self, id: &str) {
        if let Some(pos) = self.selected.iter().position(|x| x == id) {
            self.selected.remove(pos);
        } else if self.options.iter().any(|opt| opt.id == id) {
            self.selected.push(id.to_owned());
        }
    }

    /// 全选当前过滤后的所有选项。
    pub fn select_all_filtered(&mut self) {
        let ids: Vec<String> = self
            .filtered_options()
            .into_iter()
            .map(|o| o.id.clone())
            .collect();
        for id in ids {
            if !self.selected.contains(&id) {
                self.selected.push(id);
            }
        }
    }

    /// 清空全部已选项。
    pub fn clear(&mut self) {
        self.selected.clear();
    }

    /// 空输入框时按 Backspace 删除最后一个 chip（见 §9.4 交互契约）。
    pub fn backspace_chip(&mut self) -> Option<String> {
        if self.filter.is_empty() {
            self.selected.pop()
        } else {
            self.filter.pop();
            None
        }
    }

    /// 已选值切片。
    #[must_use]
    pub fn selected(&self) -> &[String] {
        &self.selected
    }

    /// 打开/关闭下拉列表。
    pub fn set_open(&mut self, open: bool) {
        self.open = open;
    }
}

/// 渲染多选组合框（chips 区 + 操作按钮 + 过滤选项列表）。
pub fn multi_select_combobox_view(
    model: &MultiSelectModel,
    config: &UiConfig,
    on_toggle: impl Fn(&str) + 'static,
    on_clear: impl Fn() + 'static,
) -> Element {
    let on_toggle = Rc::new(on_toggle);
    let chips: Vec<Element> = model
        .selected
        .iter()
        .map(|id| {
            let cb = Rc::clone(&on_toggle);
            let target = id.clone();
            Element::button(format!("{id} ×"), move || cb(&target))
                .px_2()
                .py_1()
                .bg(ColorToken::Selected)
                .text_color(ColorToken::OnSelected)
                .rounded_full()
                .key(format!("chip-{id}"))
        })
        .collect();

    let mut rows = vec![
        Element::row([
            Element::row(chips).flex_wrap().gap_1(),
            button_view(
                "Clear",
                Variant::Secondary,
                WidgetSize::Sm,
                BaseState::new(),
                config,
                on_clear,
            ),
        ])
        .justify_between()
        .items_center()
        .gap_2(),
    ];

    if model.open {
        let items: Vec<Element> = model
            .filtered_options()
            .into_iter()
            .map(|opt| {
                let checked = model.selected.contains(&opt.id);
                let cb = Rc::clone(&on_toggle);
                let target = opt.id.clone();
                let prefix = if checked { "[x] " } else { "[ ] " };
                Element::button(format!("{prefix}{}", opt.label), move || cb(&target))
                    .with_role(Role::MenuItem)
                    .key(format!("ms-opt-{}", opt.id))
            })
            .collect();
        rows.push(
            Element::column(items)
                .with_role(Role::Menu)
                .p_1()
                .gap_1()
                .bg(ColorToken::Overlay)
                .border_1(ColorToken::Stroke)
                .rounded_md(),
        );
    }

    Element::column(rows)
        .p_2()
        .gap_2()
        .bg(ColorToken::Surface)
        .border_1(ColorToken::Stroke)
        .rounded_md()
        .theme(config.theme())
}

// =============================================================================
// 6. Fieldset / InputGroup / FormView（P0：表单族统一契约与错误聚焦）
// =============================================================================

/// `Fieldset` 属性（见 §6.8.3 API 草案）。
pub struct FieldsetProps {
    legend: Arc<str>,
    description: Option<Arc<str>>,
    disabled: bool,
    children: Vec<Element>,
}

impl FieldsetProps {
    /// 构造语义化表单分组属性。
    #[must_use]
    pub fn new(legend: impl Into<Arc<str>>, children: Vec<Element>) -> Self {
        Self {
            legend: legend.into(),
            description: None,
            disabled: false,
            children,
        }
    }

    /// 设置补充说明。
    #[must_use]
    pub fn with_description(mut self, description: impl Into<Arc<str>>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// 设置整组禁用态。
    #[must_use]
    pub const fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// 分组标题。
    #[must_use]
    pub fn legend(&self) -> &str {
        &self.legend
    }

    /// 补充说明。
    #[must_use]
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    /// 是否禁用。
    #[must_use]
    pub const fn is_disabled(&self) -> bool {
        self.disabled
    }
}

/// 渲染语义化表单分组 `Fieldset`。
pub fn fieldset(props: FieldsetProps, config: &UiConfig) -> Element {
    let mut rows = vec![
        Element::text(props.legend.to_string())
            .with_role(Role::Heading)
            .text_sm()
            .font_semibold()
            .text_color(if props.disabled {
                ColorToken::OnDisabled
            } else {
                ColorToken::Text
            }),
    ];
    if let Some(desc) = props.description {
        rows.push(
            Element::text(desc.to_string())
                .text_xs()
                .text_color(ColorToken::TextSecondary),
        );
    }
    rows.extend(props.children);
    let mut container = Element::column(rows)
        .p_3()
        .gap_2()
        .bg(ColorToken::Layer)
        .border_1(ColorToken::Stroke)
        .rounded_md()
        .accessibility_label(props.legend.to_string())
        .theme(config.theme());
    if props.disabled {
        container = container.disabled(true);
    }
    container
}

/// `InputGroup` 属性（见 §6.8.3 API 草案）。
pub struct InputGroupProps {
    prefix: Option<Element>,
    suffix: Option<Element>,
    children: Vec<Element>,
}

impl InputGroupProps {
    /// 构造前后缀输入组合属性。
    #[must_use]
    pub fn new(children: Vec<Element>) -> Self {
        Self {
            prefix: None,
            suffix: None,
            children,
        }
    }

    /// 设置前缀槽位。
    #[must_use]
    pub fn with_prefix(mut self, prefix: Element) -> Self {
        self.prefix = Some(prefix);
        self
    }

    /// 设置后缀槽位。
    #[must_use]
    pub fn with_suffix(mut self, suffix: Element) -> Self {
        self.suffix = Some(suffix);
        self
    }
}

/// 渲染前后缀组合输入框 `InputGroup`。
pub fn input_group(props: InputGroupProps, config: &UiConfig) -> Element {
    let mut items = Vec::with_capacity(props.children.len() + 2);
    if let Some(pre) = props.prefix {
        items.push(pre);
    }
    items.extend(props.children);
    if let Some(suf) = props.suffix {
        items.push(suf);
    }
    Element::row(items)
        .items_center()
        .gap_1()
        .px_2()
        .py_1()
        .bg(ColorToken::Surface)
        .border_1(ColorToken::Stroke)
        .rounded_md()
        .theme(config.theme())
}

/// 校验整张表单并返回首个无效字段名称（供宿主聚焦首错字段并向读屏播报，见 §9.4 Form 契约）。
#[must_use]
pub fn validate_and_first_invalid_field(form: &FormModel) -> Option<String> {
    let report = form.validate_all();
    report.errors().keys().next().cloned()
}

/// 渲染结构化 `FormView`（字段列表 + 提交按钮 + 验证错误汇总）。
pub fn form_view(
    form: &FormModel,
    fields: Vec<Element>,
    submit_label: &str,
    config: &UiConfig,
    on_submit: impl Fn() + 'static,
) -> Element {
    let report = form.validate_all();
    let mut children = fields;
    if !report.is_valid() {
        let summary = report
            .errors()
            .iter()
            .map(|(field, msgs)| format!("{field}: {}", msgs.join(", ")))
            .collect::<Vec<_>>()
            .join("; ");
        children.push(
            Element::text(summary)
                .with_role(Role::Alert)
                .text_xs()
                .text_color(ColorToken::Danger),
        );
    }
    children.push(button_view(
        submit_label,
        Variant::Primary,
        WidgetSize::Md,
        BaseState::new(),
        config,
        on_submit,
    ));
    Element::column(children)
        .p_3()
        .gap_3()
        .theme(config.theme())
}

// =============================================================================
// 7. Floem 核心视图组合原语（dyn_stack / dyn_container / dyn_view / value_container / decorator / stem）
// =============================================================================

/// Floem `dyn_stack` 对标：按稳定 key 动态渲染响应式列表，保持 keyed 节点身份。
pub fn dyn_stack<T, K, KF, VF>(items: Signal<Vec<T>>, key_fn: KF, view_fn: VF) -> Element
where
    T: Clone + 'static,
    K: ToString + 'static,
    KF: Fn(&T) -> K + 'static,
    VF: Fn(T) -> Element + 'static,
{
    Element::component(move |_cx| {
        let current = items.get();
        let children: Vec<Element> = current
            .into_iter()
            .map(|item| {
                let k = key_fn(&item).to_string();
                view_fn(item).key(k)
            })
            .collect();
        Element::column(children)
    })
}

/// Floem `dyn_container` 对标：根据响应式状态动态切换子视图容器。
pub fn dyn_container<T, F>(state: Signal<T>, builder: F) -> Element
where
    T: Clone + 'static,
    F: Fn(T) -> Element + 'static,
{
    Element::component(move |_cx| builder(state.get()))
}

/// Floem `dyn_view` 对标：响应式闭包直接产出单子视图。
pub fn dyn_view<F>(builder: F) -> Element
where
    F: Fn() -> Element + 'static,
{
    Element::component(move |_cx| builder())
}

/// Floem `value_container` 对标：把任意值快照包装并传递给视图构造器。
pub fn value_container<T, F>(value: T, view_fn: F) -> Element
where
    F: FnOnce(T) -> Element,
{
    view_fn(value)
}

/// Floem `decorator` 对标：无侵入装饰器函数，链式包裹目标视图的样式或事件。
pub fn decorator(child: Element, decorate: impl FnOnce(Element) -> Element) -> Element {
    decorate(child)
}

/// Floem `stem` 对标：创建带语义键的容器根骨架。
pub fn stem(key: impl Into<Rc<str>>, children: impl IntoIterator<Item = Element>) -> Element {
    Element::column(children).key(key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::form::{FieldRule, FieldState};
    use apex::core::PhysicalSize;
    use apex::reactive::Reactive;
    use apex::scene::{Primitive, Scene};
    use apex::text::TextSystem;

    #[test]
    fn chart_view_renders_real_vector_paths_and_exposes_a11y_summary()
    -> Result<(), Box<dyn std::error::Error>> {
        let cfg = UiConfig::default();
        let accent: Rgba = cfg.theme().color(ColorToken::Action).into();
        let series = ChartSeries::new("Revenue", vec![10.0, 25.0, 18.0, 42.0], accent);
        let model = ChartViewModel::new("Q4", ChartKind::Bar, vec![series], 240.0, 120.0);
        assert!(model.accessible_summary().contains("Revenue: 4 points"));

        let mut scene = Scene::default();
        let mut ui = crate::components::Ui::new(&mut scene, TextSystem::without_system_fonts())?;
        ui.set_view(&mut scene, chart_view(&model, &cfg))?;
        ui.sync(&mut scene, PhysicalSize::new(320, 200), 1.0)?;

        let path_count = scene
            .paint_items()
            .iter()
            .filter(|i| matches!(i.draw(), Primitive::Path(_)))
            .count();
        assert!(path_count >= 4, "bar chart must emit real PathPrim bars");
        Ok(())
    }

    #[test]
    fn markdown_view_sanitizes_javascript_urls_and_preserves_safe_links() {
        let src = "# Title\n\n[safe](https://apex.dev) and [bad](javascript:alert(1))\n\n```rust\nfn main() {}\n```";
        let model = MarkdownViewModel::parse(src);
        assert_eq!(model.safe_links().len(), 1);
        assert_eq!(model.safe_links()[0].1, "https://apex.dev");
        let _el = markdown_view(&model, &UiConfig::default(), |_| {});
    }

    #[test]
    fn terminal_view_tracks_scrollback_and_viewport_window() {
        let mut model = TerminalViewModel::new("bash", 2, 80);
        for i in 0..5u64 {
            model.push_line(TerminalLineSnapshot {
                line_id: i + 1,
                text: format!("line-{i}"),
                has_search_match: i == 3,
            });
        }
        assert_eq!(model.scroll_offset(), 3);
        assert_eq!(model.visible_lines().len(), 2);
        assert_eq!(model.visible_lines()[0].text, "line-3");
        model.scroll_by(-2);
        assert_eq!(model.scroll_offset(), 1);
        let _el = terminal_view(&model, &UiConfig::default());
    }

    #[test]
    fn find_model_cycles_matches_and_replaces_accurately() {
        let mut find = FindModel {
            query: String::from("apex"),
            replace: String::from("APEX"),
            ..FindModel::default()
        };
        let text = "Apex ui apex engine APEX";
        find.search_in(text);
        assert_eq!(find.matches.len(), 3);
        assert_eq!(find.next_match().map(|m| m.start), Some(8));
        assert_eq!(find.prev_match().map(|m| m.start), Some(0));
        let (replaced, count) = find.replace_all(text);
        assert_eq!(count, 3);
        assert_eq!(replaced, "APEX ui APEX engine APEX");
    }

    #[test]
    fn multi_select_filters_selects_all_and_backspaces_chips() {
        let mut ms = MultiSelectModel::new(vec![
            MultiSelectOption {
                id: String::from("rs"),
                label: String::from("Rust"),
            },
            MultiSelectOption {
                id: String::from("ts"),
                label: String::from("TypeScript"),
            },
        ]);
        ms.set_filter("ru");
        assert_eq!(ms.filtered_options().len(), 1);
        ms.select_all_filtered();
        assert_eq!(ms.selected(), &[String::from("rs")]);
        ms.set_filter("");
        assert_eq!(ms.backspace_chip(), Some(String::from("rs")));
        assert!(ms.selected().is_empty());
    }

    #[test]
    fn form_fieldset_reports_first_invalid_field_for_focus() {
        let reactive = Reactive::default();
        let mut form = FormModel::default();
        let mut email = FieldState::new(&reactive, "email", "");
        email.add_rule(FieldRule::new(
            crate::components::ValidationTrigger::Submit,
            |v| {
                if v.trim().is_empty() {
                    Err(crate::components::ValidationIssue::error("required"))
                } else {
                    Ok(())
                }
            },
        ));
        form.register(email);
        assert_eq!(
            validate_and_first_invalid_field(&form),
            Some(String::from("email"))
        );
        let cfg = UiConfig::default();
        let _fs = fieldset(
            FieldsetProps {
                legend: Arc::from("Account"),
                description: Some(Arc::from("Enter credentials")),
                disabled: false,
                children: vec![input_group(
                    InputGroupProps {
                        prefix: Some(Element::text("@")),
                        suffix: None,
                        children: vec![Element::text("user")],
                    },
                    &cfg,
                )],
            },
            &cfg,
        );
    }

    #[test]
    fn floem_view_primitives_mount_and_react_to_signals() -> Result<(), Box<dyn std::error::Error>>
    {
        let graph = Reactive::default();
        let list = graph.signal(vec!["one", "two"]);
        let view = stem(
            "root-stem",
            [
                decorator(dyn_stack(list.clone(), |s| *s, Element::text), |el| {
                    el.p_2()
                }),
                dyn_container(list.clone(), |v| Element::text(format!("len={}", v.len()))),
                dyn_view(|| value_container("ok", Element::text)),
            ],
        );
        let mut scene = Scene::default();
        let mut ui = crate::components::Ui::with_reactive(
            &mut scene,
            TextSystem::without_system_fonts(),
            graph.clone(),
        )?;
        ui.set_view(&mut scene, view)?;
        graph.flush(64);
        ui.apply_component_updates(&mut scene)?;
        ui.sync(&mut scene, PhysicalSize::new(200, 120), 1.0)?;
        assert!(ui.find_by_key("one").is_some());
        assert!(ui.find_by_key("two").is_some());

        // 响应式更新信号后 dyn_stack 增量挂载新 key。
        list.set(vec!["one", "two", "three"]);
        graph.flush(64);
        ui.apply_component_updates(&mut scene)?;
        ui.sync(&mut scene, PhysicalSize::new(200, 120), 1.0)?;
        assert!(ui.find_by_key("three").is_some());
        Ok(())
    }
}

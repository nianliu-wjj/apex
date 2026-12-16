//! 交互式思维导图 `Element` 视图组件（对齐 `docs/MISSING-FEATURES-REQUIREMENTS.md` §5.5 `REQ-PRO-006`）。
//!
//! 包装 `apex_canvas::MindMapDocument`，提供节点选择、折叠、矢量连线与节点上屏（经 `svg_view`），
//! 并支持键盘/按钮触发撤销、重做与缩放视图。

use std::rc::Rc;

use apex_canvas::MindMapDocument;

use crate::svg_view::svg_view;
use crate::tw::TailwindStyle;
use crate::widgets::{BaseState, Variant, WidgetSize, button_view};
use crate::{ColorToken, Element, Role, UiConfig};

/// 交互式思维导图视图状态。
#[derive(Debug, Clone)]
pub struct MindMapViewState {
    /// 当前选中节点 UID。
    pub selected_uid: Option<u64>,
    /// 当前画布缩放倍率（`0.25..=3.0`）。
    pub zoom: f32,
}

impl Default for MindMapViewState {
    fn default() -> Self {
        Self {
            selected_uid: None,
            zoom: 1.0,
        }
    }
}

/// 渲染交互式思维导图视图（顶部操作条 + 矢量 SVG 画布 + 节点大纲选择列表）。
pub fn mindmap_view(
    doc: &MindMapDocument,
    state: &MindMapViewState,
    size: [f32; 2],
    config: &UiConfig,
    on_select: impl Fn(u64) + 'static,
    on_undo: impl Fn() + 'static,
    on_redo: impl Fn() + 'static,
) -> Element {
    let [width, height] = size;
    let on_select = Rc::new(on_select);
    let svg = doc.export_svg();
    let placed = doc.compute_layout();
    let canvas = svg_view(
        svg,
        (width * state.zoom.clamp(0.25, 3.0)).max(120.0),
        (height * state.zoom.clamp(0.25, 3.0)).max(80.0),
        ColorToken::Text,
    )
    .accessibility_label("Mind Map Canvas");

    let node_buttons: Vec<Element> = placed
        .iter()
        .map(|p| {
            let uid = *p.uid();
            let label = doc
                .find_node(uid)
                .map_or_else(|| format!("Node {uid}"), |n| n.text().to_owned());
            let selected = state.selected_uid == Some(uid);
            let cb = Rc::clone(&on_select);
            Element::button(label, move || cb(uid))
                .px_2()
                .py_1()
                .bg(if selected {
                    ColorToken::Selected
                } else {
                    ColorToken::Subtle
                })
                .key(format!("mm-node-{uid}"))
        })
        .collect();

    Element::column([
        Element::row([
            Element::text("Mind Map")
                .with_role(Role::Heading)
                .text_sm()
                .font_semibold(),
            button_view(
                "Undo",
                Variant::Secondary,
                WidgetSize::Sm,
                BaseState::new(),
                config,
                on_undo,
            ),
            button_view(
                "Redo",
                Variant::Secondary,
                WidgetSize::Sm,
                BaseState::new(),
                config,
                on_redo,
            ),
        ])
        .items_center()
        .gap_2(),
        canvas,
        Element::row(node_buttons).flex_wrap().gap_1(),
    ])
    .p_2()
    .gap_2()
    .bg(ColorToken::Layer)
    .border_1(ColorToken::Stroke)
    .rounded_md()
    .theme(config.theme())
}

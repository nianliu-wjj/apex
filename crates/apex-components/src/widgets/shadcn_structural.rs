//! shadcn/ui 结构组件：`Label`、`AspectRatio`、`ToggleGroup`。
//!
//! 这三个组件在 shadcn 里是「薄封装」：本身没有复杂状态，价值在于把语义与约束
//! 固定下来，让使用方不必每次都手写同一段 Element 树。
//!
//! - `Label`：与表单控件关联的文本标签。shadcn 的 `htmlFor` 在 Apex 里对应
//!   **可访问名归属**——标签只负责显示，关联由 `form_item` 的 label 参数建立，
//!   因此这里额外提供 `label_for` 版本，把标签文本挂到目标控件的无障碍名上。
//! - `AspectRatio`：按比例约束子元素高度。实现直接落在 Taffy 的 `aspect_ratio`
//!   上，因此高度由宽度推导，不需要测量回调。
//! - `ToggleGroup`：一组可切换按钮，支持单选（`type="single"`）与多选
//!   （`type="multiple"`）两种模式。选中集合由调用方持有的 `Signal` 决定，
//!   组件本身不保存状态。

use std::rc::Rc;

use apex_reactive::Signal;

use crate::widgets::{BaseState, Variant, WidgetSize, button_view};
use crate::{Element, UiConfig};

/// 与某个表单字段关联的标签。
///
/// `text` 是显示文本；`field_label` 是同一段文本在无障碍树里的用途——两者通常一致，
/// 但允许不同（例如视觉上写「邮箱」、朗读为「电子邮箱地址」）。
pub fn label_view(text: impl Into<String>, field_label: impl Into<String>) -> Element {
    let text = text.into();
    let field_label = field_label.into();
    Element::text(text)
        .accessibility_label(field_label)
        .font_size(13.0)
        .key("label")
}

/// 纯展示标签（不建立必填/错误语义，只标记「这是某个区域的标题」）。
pub fn label_section_view(text: impl Into<String>) -> Element {
    Element::text(text.into()).font_size(13.0).font_weight(600)
}

/// 按比例约束子元素的容器（shadcn `AspectRatio`）。
///
/// `ratio` 是 `width / height`；例如 `16.0 / 9.0`。非有限或非正值会被忽略，
/// 容器退化为普通块级元素而不是产生 NaN 尺寸。
pub fn aspect_ratio_view(ratio: f32, child: Element) -> Element {
    // 不设固定宽度：填充父级给出的可用宽度，再由比例推导高度。
    // 固定成某个像素值会让「16:9」在不同容器里失去意义。
    Element::row([child]).aspect_ratio(ratio)
}

/// `ToggleGroup` 的选择模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToggleGroupMode {
    /// 单选：始终恰好有一个处于按下状态。
    Single,
    /// 多选：任意数量可以同时按下。
    Multiple,
}

/// 一个 `ToggleGroup` 条目。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToggleItem {
    key: Rc<str>,
    label: String,
}

impl ToggleItem {
    /// 用稳定键与显示文本创建条目。
    #[must_use]
    pub fn new(key: impl Into<Rc<str>>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
        }
    }

    /// 稳定键（用于选择集合）。
    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }

    /// 显示文本。
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }
}

/// 把一次点击应用到选择集合。
///
/// 单选模式下点击已选中项**保持选中**（与 Radix 的 `type="single"` 默认行为一致，
/// 不会把组变成空选择）；多选模式下切换该项。
#[must_use]
pub fn apply_toggle(mode: ToggleGroupMode, current: &[Rc<str>], clicked: &str) -> Vec<Rc<str>> {
    match mode {
        ToggleGroupMode::Single => vec![Rc::from(clicked)],
        ToggleGroupMode::Multiple => {
            let mut next: Vec<Rc<str>> = current.to_vec();
            if let Some(index) = next.iter().position(|key| &**key == clicked) {
                next.remove(index);
            } else {
                next.push(Rc::from(clicked));
            }
            next
        }
    }
}

/// 一组可切换按钮。
///
/// `selected` 由调用方持有；每次点击通过 `apply_toggle` 计算出新集合并写回。
/// 组件不保存内部状态，因此与响应式系统天然一致：重排或重建不会丢失选择。
pub fn toggle_group_view(
    items: impl IntoIterator<Item = ToggleItem>,
    selected: Signal<Vec<Rc<str>>>,
    mode: ToggleGroupMode,
    config: &UiConfig,
    on_change: impl Fn(Vec<Rc<str>>) + 'static,
) -> Element {
    let on_change = Rc::new(on_change);
    let buttons: Vec<Element> = items
        .into_iter()
        .map(|item| {
            let key = Rc::clone(&item.key);
            let is_selected = selected
                .try_get()
                .is_some_and(|current| current.contains(&key));
            let handler_selected = selected.clone();
            let handler_mode = mode;
            let handler_key = Rc::clone(&item.key);
            let handler = Rc::clone(&on_change);
            let state = BaseState::new().with_selected(is_selected);
            button_view(
                item.label,
                if is_selected {
                    Variant::Primary
                } else {
                    Variant::Secondary
                },
                WidgetSize::Sm,
                state,
                config,
                move || {
                    // 从信号里读当前集合而不是捕获快照：并发/嵌套更新时不会丢写。
                    let current = handler_selected.try_get().unwrap_or_default();
                    let next = apply_toggle(handler_mode, &current, &handler_key);
                    handler_selected.set(next.clone());
                    handler(next);
                },
            )
            .key(item.key.to_string())
        })
        .collect();
    Element::row(buttons).gap(0.0).key("toggle-group")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_mode_keeps_exactly_one_selection() {
        let first = apply_toggle(ToggleGroupMode::Single, &[], "a");
        assert_eq!(first.len(), 1);
        assert_eq!(&*first[0], "a");

        let second = apply_toggle(ToggleGroupMode::Single, &first, "b");
        assert_eq!(second.len(), 1, "single mode never accumulates");
        assert_eq!(&*second[0], "b");

        // 点击已选中项保持选中，不清空。
        let same = apply_toggle(ToggleGroupMode::Single, &second, "b");
        assert_eq!(same.len(), 1);
        assert_eq!(&*same[0], "b");
    }

    #[test]
    fn multiple_mode_toggles_independently() {
        let start = apply_toggle(ToggleGroupMode::Multiple, &[], "a");
        assert_eq!(start.len(), 1);
        let both = apply_toggle(ToggleGroupMode::Multiple, &start, "b");
        assert_eq!(both.len(), 2);
        // 再点 a 取消它，b 保留。
        let only_b = apply_toggle(ToggleGroupMode::Multiple, &both, "a");
        assert_eq!(only_b.len(), 1);
        assert_eq!(&*only_b[0], "b");
    }

    #[test]
    fn aspect_ratio_view_sets_the_taffy_ratio() {
        let element = aspect_ratio_view(16.0 / 9.0, Element::row([]));
        let ratio = element.layout_style().aspect_ratio;
        assert!(ratio.is_some());
        assert!((ratio.unwrap_or(0.0) - 16.0 / 9.0).abs() < 1e-6);
        // 不写死宽度：宽度由父级拉伸决定（`Dimension::Auto` 在拉伸容器里即填充）。
        assert_eq!(
            element.layout_style().size.width,
            apex_layout::style::Dimension::auto()
        );
    }

    #[test]
    fn invalid_aspect_ratio_is_ignored() {
        for bad in [0.0_f32, -1.0, f32::NAN] {
            let element = aspect_ratio_view(bad, Element::row([]));
            assert!(element.layout_style().aspect_ratio.is_none());
        }
    }

    #[test]
    fn toggle_items_expose_their_key_and_label() {
        let item = ToggleItem::new("bold", "粗体");
        assert_eq!(item.key(), "bold");
        assert_eq!(item.label(), "粗体");
    }
}

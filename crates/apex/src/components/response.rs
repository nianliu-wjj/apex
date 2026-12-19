//! 控件交互结果快照（CPUI `Response` 对标）。
//!
//! 上游 CPUI 每次布局/绘制后返回一个 `Response`，把「这个控件现在处于什么交互状态」
//! 打包成一个值：是否悬停、是否按下、是否聚焦、点击了几次、拖动了多远、滚动偏移。
//! Apex 的保留场景把这些状态分散在 [`crate::components::Ui`] 的多个字段里，调用方要分别查询；
//! 本模块提供一个**只读聚合视图**，便于自定义控件与测试以一致的方式读取。
//!
//! 它不是新的状态来源：所有字段都来自 `Ui` 已经维护的状态，构造是零成本的拷贝。

use apex::core::Point;

/// 一个控件在某一帧的交互结果。
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Response {
    hovered: bool,
    pressed: bool,
    focused: bool,
    focus_visible: bool,
    disabled: bool,
    clicked: u8,
    scroll_delta: f32,
    pointer: Option<Point>,
}

impl Response {
    /// 构造一个只含位置的初始结果。
    #[must_use]
    pub const fn new(pointer: Option<Point>) -> Self {
        Self {
            pointer,
            ..Self::empty()
        }
    }

    /// 构造一个全部为「未交互」的结果。
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            hovered: false,
            pressed: false,
            focused: false,
            focus_visible: false,
            disabled: false,
            clicked: 0,
            scroll_delta: 0.0,
            pointer: None,
        }
    }

    /// 指针是否悬停在该控件上。
    #[must_use]
    pub const fn hovered(self) -> bool {
        self.hovered
    }

    /// 指针是否按下在该控件上。
    #[must_use]
    pub const fn pressed(self) -> bool {
        self.pressed
    }

    /// 是否持有键盘焦点。
    #[must_use]
    pub const fn focused(self) -> bool {
        self.focused
    }

    /// 焦点是否应显示焦点环（键盘导航产生，鼠标点击不产生）。
    #[must_use]
    pub const fn focus_visible(self) -> bool {
        self.focus_visible
    }

    /// 是否处于禁用态。禁用控件不应报告 `clicked`。
    #[must_use]
    pub const fn disabled(self) -> bool {
        self.disabled
    }

    /// 本帧内完成的点击次数（多击时 > 1）。
    #[must_use]
    pub const fn clicked(self) -> u8 {
        self.clicked
    }

    /// 本帧的滚动增量（逻辑像素，正数向下）。
    #[must_use]
    pub const fn scroll_delta(self) -> f32 {
        self.scroll_delta
    }

    /// 触发交互时的指针位置（逻辑像素）。
    #[must_use]
    pub const fn pointer(self) -> Option<Point> {
        self.pointer
    }

    /// 是否真的被点击了（未被禁用且 `clicked > 0`）。
    #[must_use]
    pub const fn was_clicked(self) -> bool {
        self.clicked > 0 && !self.disabled
    }

    /// 是否应绘制悬停反馈（悬停且未禁用）。
    #[must_use]
    pub const fn shows_hover(self) -> bool {
        self.hovered && !self.disabled
    }

    /// 设置悬停状态。
    #[must_use]
    pub const fn with_hovered(mut self, hovered: bool) -> Self {
        self.hovered = hovered;
        self
    }

    /// 设置按下状态。
    #[must_use]
    pub const fn with_pressed(mut self, pressed: bool) -> Self {
        self.pressed = pressed;
        self
    }

    /// 设置焦点状态与焦点可见性。
    #[must_use]
    pub const fn with_focus(mut self, focused: bool, visible: bool) -> Self {
        self.focused = focused;
        // 没有焦点就谈不上「焦点可见」。
        self.focus_visible = focused && visible;
        self
    }

    /// 设置禁用状态。禁用时清空点击次数——禁用控件不应产生点击结果。
    #[must_use]
    pub const fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        if disabled {
            self.clicked = 0;
        }
        self
    }

    /// 记录本帧点击次数。
    #[must_use]
    pub const fn with_clicked(mut self, count: u8) -> Self {
        self.clicked = if self.disabled { 0 } else { count };
        self
    }

    /// 记录本帧滚动增量。
    #[must_use]
    pub const fn with_scroll_delta(mut self, delta: f32) -> Self {
        self.scroll_delta = delta;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_response_is_inert() {
        let response = Response::empty();
        assert!(!response.hovered());
        assert!(!response.pressed());
        assert!(!response.focused());
        assert!(!response.focus_visible());
        assert!(!response.disabled());
        assert_eq!(response.clicked(), 0);
        assert!(!response.was_clicked());
        assert!(!response.shows_hover());
        assert_eq!(response.pointer(), None);
    }

    #[test]
    fn disabled_suppresses_click_and_hover_feedback() {
        let response = Response::empty()
            .with_hovered(true)
            .with_clicked(2)
            .with_disabled(true);
        assert_eq!(response.clicked(), 0, "禁用时点击计数被清零");
        assert!(!response.was_clicked());
        assert!(!response.shows_hover(), "禁用时不绘制悬停反馈");
    }

    #[test]
    fn focus_visible_requires_focus() {
        let visible_without_focus = Response::empty().with_focus(false, true);
        assert!(!visible_without_focus.focused());
        assert!(!visible_without_focus.focus_visible());

        let focused = Response::empty().with_focus(true, true);
        assert!(focused.focused());
        assert!(focused.focus_visible());

        // 鼠标点击产生焦点但不产生焦点环。
        let mouse_focus = Response::empty().with_focus(true, false);
        assert!(mouse_focus.focused());
        assert!(!mouse_focus.focus_visible());
    }

    #[test]
    fn click_count_and_pointer_are_reported() {
        let point = Point::new(12.0, 34.0);
        let response = Response::new(Some(point)).with_clicked(3);
        assert_eq!(response.clicked(), 3);
        assert!(response.was_clicked());
        assert_eq!(response.pointer(), Some(point));
    }
}

//! M5-Batch 1：布局壳、窗口控制、菜单按钮与增强输入族（15 项，对齐 §6.8.3）。
//!
//! 包含：
//! 1. GPUI 布局原语（`deferred_view` / `anchored_view` / `container_query_view` / `uniform_list_view`）
//! 2. 窗口壳扩展（`WindowBackdropCapability` / `scroll_bar_view` / `LayerShellHint`）
//! 3. `Expander`（`ExpanderModel` / `expander_view`）
//! 4. `Attach`（`AttachSide` / `AttachSpec` / `attach_rect` / `attach_view`）
//! 5. `NavigationStack`（`NavigationRoute` / `NavigationStackModel` / `navigation_stack_view`）
//! 6. `WindowDragArea` & `WindowResizeArea`（Floem `drag_window_area` 全对标）
//! 7. `StatusBar`（三槽状态栏）
//! 8. `MenuButton`（SplitButton / CompoundButton / DropDownButton 统一模型）
//! 9. `ColorPicker` HSV/透明度/最近色完整模型
//! 10. `DecimalInput` / `NumberInput` 区域格式、千分位与单位解析
//! 11. `AutoSuggestBox` 异步防抖与代际防竞态模型
//! 12. `TokenField` / `TagInput` 粘贴拆分、校验与重排模型
//! 13. `ShortcutRecorder` 快捷键捕获与冲突检测
//! 14. `FileDropZone` 拖入高亮、扩展名/大小白名单校验与取消重试
//! 15. `Questionnaire` 多步骤问卷向导

use std::collections::HashSet;
use std::rc::Rc;

use apex::core::{Color, Rect, Rgba};

use crate::components::overlay::{OverlayEntry, OverlayKind, Placement, compute_overlay_rect};
use crate::components::tw::TailwindStyle;
use crate::components::widgets::{BaseState, Variant, WidgetSize, button_view};
use crate::components::{AccessibilityState, ColorToken, Element, Role, UiConfig};

// =============================================================================
// 1. GPUI 布局原语：Deferred / Anchored / ContainerQuery / UniformList
// =============================================================================

/// 延迟构建视图（GPUI `Deferred` 对标）：在挂载时再求值闭包，适合高优先级浮层与懒挂载子树。
pub fn deferred_view(build: impl Fn() -> Element + 'static) -> Element {
    Element::component(move |_cx| build())
}

/// 锚定与碰撞翻转定位容器（GPUI `Anchored` 对标）：根据锚点与视口边界自动翻转避免溢出。
pub fn anchored_view(
    anchor: Rect,
    overlay_size: [f32; 2],
    viewport: Rect,
    placement: Placement,
    child: Element,
) -> (Element, Rect) {
    let resolved = compute_overlay_rect(
        OverlayKind::Popover,
        Some(anchor),
        (overlay_size[0], overlay_size[1]),
        viewport,
        placement,
        4.0,
    );
    let [left, top, ..] = resolved.edges();
    let [w, h] = resolved.size();
    let el = Element::column([child])
        .absolute()
        .inset_xy(left, top)
        .width(w)
        .height(h)
        .clip(true);
    (el, resolved)
}

/// 按容器可用宽度动态选择样式分支的容器查询原语（GPUI `ContainerQuery` 对标）。
pub fn container_query_view(
    container_width: f32,
    breakpoint_px: f32,
    compact: impl FnOnce() -> Element,
    wide: impl FnOnce() -> Element,
) -> Element {
    if container_width < breakpoint_px {
        compact()
    } else {
        wide()
    }
}

/// 等高快路径虚拟列表（GPUI `UniformList` 对标）：直接复用 `Element::virtual_list`。
pub fn uniform_list_view(
    item_count: usize,
    row_height: f32,
    viewport_height: f32,
    render_row: impl Fn(usize) -> Element + 'static,
) -> Element {
    let h = row_height.max(12.0);
    match Element::virtual_list(item_count, h, render_row) {
        Ok(list) => list.height(viewport_height.max(h)).scrollbar(true),
        Err(_) => Element::column([]).height(viewport_height.max(h)),
    }
}

// =============================================================================
// 2. 窗口壳扩展：Backdrop 协商 / 独立 ScrollBar / LayerShell 提示
// =============================================================================

/// 窗口材质能力协商结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowBackdropCapability {
    /// Windows 11 Mica / Acrylic。
    WindowsDwm,
    /// macOS NSVisualEffectView。
    MacOsVibrancy,
    /// Linux 合成器模糊（KWin/Wayland）。
    LinuxCompositor,
    /// 平台不支持，回退半透明自绘表面。
    SoftwareFallback,
}

/// Wayland `wlr-layer-shell` 浮层层级提示（对齐 GPUI `layer_shell`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayerShellLayer {
    /// 背景层。
    Background,
    /// 底层。
    Bottom,
    /// 顶层（菜单/面板）。
    Top,
    /// 覆盖层（通知/锁屏）。
    Overlay,
}

/// 独立可组合滚动条视图（对齐 Fluent-Qt `ScrollBar`）。
pub fn scroll_bar_view(
    viewport_len: f32,
    content_len: f32,
    offset: f32,
    thickness: f32,
    config: &UiConfig,
) -> Element {
    let track_len = viewport_len.max(16.0);
    let ratio = if content_len > viewport_len && content_len > 0.0 {
        (viewport_len / content_len).clamp(0.1, 1.0)
    } else {
        1.0
    };
    let thumb_len = (track_len * ratio).max(16.0);
    let max_scroll = (content_len - viewport_len).max(0.0);
    let travel = (track_len - thumb_len).max(0.0);
    let thumb_top = if max_scroll > 0.0 {
        (offset.clamp(0.0, max_scroll) / max_scroll) * travel
    } else {
        0.0
    };
    let thumb = Element::column([])
        .width(thickness.max(4.0))
        .height(thumb_len)
        .mt(thumb_top)
        .bg(ColorToken::Action)
        .rounded_full();
    Element::column([thumb])
        .width(thickness.max(4.0))
        .height(track_len)
        .bg(ColorToken::Subtle)
        .rounded_full()
        .theme(config.theme())
}

// =============================================================================
// 3. Expander（对齐 Fluent-Qt `Expander`）
// =============================================================================

/// 折叠展开面板状态模型（见 §6.8.3）。
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct ExpanderModel {
    /// 标题文本。
    header: String,
    /// 是否处于展开态。
    expanded: bool,
    /// 是否禁用交互。
    disabled: bool,
}

impl ExpanderModel {
    /// 创建折叠面板模型。
    #[must_use]
    pub fn new(header: impl Into<String>, expanded: bool) -> Self {
        Self {
            header: header.into(),
            expanded,
            disabled: false,
        }
    }

    /// 切换展开状态（禁用时忽略）。
    pub fn toggle(&mut self) {
        if !self.disabled {
            self.expanded = !self.expanded;
        }
    }
}

/// 渲染 `Expander`（带 chevron 指示器、ARIA `Expanded` 状态与折叠内容区）。
pub fn expander_view(
    model: &ExpanderModel,
    body: Element,
    config: &UiConfig,
    on_toggle: impl Fn() + 'static,
) -> Element {
    let chevron = if model.expanded { "▾" } else { "▸" };
    let mut trigger = Element::button(format!("{chevron} {}", model.header), on_toggle)
        .accessibility_state(AccessibilityState::Expanded(model.expanded))
        .w_full()
        .p_2()
        .bg(ColorToken::Subtle)
        .text_color(ColorToken::Text)
        .rounded_sm();
    if model.disabled {
        trigger = trigger.disabled(true);
    }
    let mut rows = vec![trigger];
    if model.expanded {
        rows.push(Element::column([body]).p_2().clip(true));
    }
    Element::column(rows)
        .bg(ColorToken::Layer)
        .border_1(ColorToken::Stroke)
        .rounded_md()
        .theme(config.theme())
}

// =============================================================================
// 4. Attach（MyGo 边缘吸附布局原语）
// =============================================================================

/// 吸附目标边（见 §6.8.3）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachSide {
    /// 吸附父矩形顶边。
    Top,
    /// 吸附父矩形底边。
    Bottom,
    /// 吸附父矩形左边。
    Left,
    /// 吸附父矩形右边。
    Right,
}

/// 吸附布局参数。
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct AttachSpec {
    /// 目标吸附边。
    side: AttachSide,
    /// 垂直于吸附边的像素偏移。
    offset: f32,
    /// 吸附元素尺寸 `[width, height]`。
    size: [f32; 2],
}

/// Taffy 布局后处理计算吸附矩形（不参与父级流式分配，不遮挡兄弟命中区）。
#[must_use]
pub fn attach_rect(parent: Rect, spec: AttachSpec) -> Option<Rect> {
    let [pl, pt, pr, pb] = parent.edges();
    let [pw, ph] = parent.size();
    let [w, h] = [spec.size[0].max(1.0), spec.size[1].max(1.0)];
    let (x, y) = match spec.side {
        AttachSide::Top => (pl + (pw - w) * 0.5, pt + spec.offset),
        AttachSide::Bottom => (pl + (pw - w) * 0.5, pb - h - spec.offset),
        AttachSide::Left => (pl + spec.offset, pt + (ph - h) * 0.5),
        AttachSide::Right => (pr - w - spec.offset, pt + (ph - h) * 0.5),
    };
    Rect::from_xywh(x, y, w, h)
}

/// 将子元素按 `AttachSpec` 包装为绝对定位吸附节点。
pub fn attach_view(spec: AttachSpec, child: Element) -> Element {
    let mut el = Element::column([child])
        .absolute()
        .width(spec.size[0].max(1.0))
        .height(spec.size[1].max(1.0));
    let off = apex::layout::style::LengthPercentageAuto::length(spec.offset);
    match spec.side {
        AttachSide::Top => el.style.inset.top = off,
        AttachSide::Bottom => el.style.inset.bottom = off,
        AttachSide::Left => el.style.inset.left = off,
        AttachSide::Right => el.style.inset.right = off,
    }
    el
}

// =============================================================================
// 5. NavigationStack / Pages / StackView（带返回栈与状态保留）
// =============================================================================

/// 导航栈中的单条路由记录。
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct NavigationRoute {
    /// 稳定路由键（用于保留树状态复用与深链定位）。
    key: String,
    /// 页面标题。
    title: String,
}

/// 路由导航栈模型（支持 push / pop / replace / forward 历史往返）。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct NavigationStackModel {
    stack: Vec<NavigationRoute>,
    forward_stack: Vec<NavigationRoute>,
}

impl NavigationStackModel {
    /// 用根路由初始化导航栈。
    #[must_use]
    pub fn with_root(route: NavigationRoute) -> Self {
        Self {
            stack: vec![route],
            forward_stack: Vec::new(),
        }
    }

    /// 压入新页面并清空前进栈。
    pub fn push(&mut self, route: NavigationRoute) {
        self.stack.push(route);
        self.forward_stack.clear();
    }

    /// 返回上一页（至少保留根页面）；返回被弹出的路由并压入前进栈。
    pub fn pop(&mut self) -> Option<NavigationRoute> {
        if self.stack.len() <= 1 {
            return None;
        }
        let popped = self.stack.pop()?;
        self.forward_stack.push(popped.clone());
        Some(popped)
    }

    /// 前进到此前 `pop` 出去的页面。
    pub fn go_forward(&mut self) -> Option<&NavigationRoute> {
        let next = self.forward_stack.pop()?;
        self.stack.push(next);
        self.stack.last()
    }

    /// 替换栈顶路由。
    pub fn replace(&mut self, route: NavigationRoute) {
        if let Some(top) = self.stack.last_mut() {
            *top = route;
        } else {
            self.stack.push(route);
        }
        self.forward_stack.clear();
    }

    /// 当前栈顶活动路由。
    #[must_use]
    pub fn current(&self) -> Option<&NavigationRoute> {
        self.stack.last()
    }

    /// 是否可后退。
    #[must_use]
    pub fn can_go_back(&self) -> bool {
        self.stack.len() > 1
    }

    /// 是否可前进。
    #[must_use]
    pub fn can_go_forward(&self) -> bool {
        !self.forward_stack.is_empty()
    }

    /// 当前栈深度。
    #[must_use]
    pub fn depth(&self) -> usize {
        self.stack.len()
    }
}

/// 渲染 `NavigationStack`（顶部返回栏 + 当前 keyed 路由页面）。
pub fn navigation_stack_view(
    model: &NavigationStackModel,
    config: &UiConfig,
    on_back: impl Fn() + 'static,
    render_page: impl FnOnce(&NavigationRoute) -> Element,
) -> Element {
    let Some(cur) = model.current() else {
        return Element::column([]).theme(config.theme());
    };
    let mut header = vec![];
    if model.can_go_back() {
        header.push(button_view(
            "← Back",
            Variant::Secondary,
            WidgetSize::Sm,
            BaseState::new(),
            config,
            on_back,
        ));
    }
    header.push(
        Element::text(cur.title.clone())
            .with_role(Role::Heading)
            .text_base()
            .font_semibold()
            .text_color(ColorToken::Text),
    );
    let page = render_page(cur).key(cur.key.clone());
    Element::column([Element::row(header).items_center().gap_2().p_2(), page])
        .gap_2()
        .theme(config.theme())
}

// =============================================================================
// 6. WindowDragArea / WindowResizeArea（Floem 窗口拖拽与边缘缩放区域）
// =============================================================================

/// 窗口可拖拽缩放边缘。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowResizeEdge {
    /// 北（上）。
    North,
    /// 南（下）。
    South,
    /// 东（右）。
    East,
    /// 西（左）。
    West,
    /// 东北。
    NorthEast,
    /// 西北。
    NorthWest,
    /// 东南。
    SouthEast,
    /// 西南。
    SouthWest,
}

/// 透明窗口拖拽命中区（对标 Floem `drag_window_area`）：子元素可通过 `no_drag` 排除。
pub fn window_drag_area(
    child: Element,
    height: f32,
    on_drag_start: impl Fn() + 'static,
) -> Element {
    Element::row([child])
        .w_full()
        .height(height.max(24.0))
        .on_activate(on_drag_start)
        .key("window-drag-area")
}

/// 窗口边缘缩放命中区（对标 Floem `drag_resize_window_area`）。
pub fn window_resize_area(
    edge: WindowResizeEdge,
    size_px: f32,
    on_resize_start: impl Fn(WindowResizeEdge) + 'static,
) -> Element {
    Element::column([])
        .width(size_px.max(4.0))
        .height(size_px.max(4.0))
        .on_activate(move || on_resize_start(edge))
        .key(format!("window-resize-{edge:?}"))
}

// =============================================================================
// 7. StatusBar（三槽状态栏）
// =============================================================================

/// 状态栏左/中/右三槽。
#[derive(apex_macros::Getter, apex_macros::Setter, apex_macros::AllArgsConstructor)]
pub struct StatusBarSlots {
    /// 左侧信息（分支、模式、状态）。
    leading: Vec<Element>,
    /// 中间信息（任务进度）。
    center: Vec<Element>,
    /// 右侧信息（行列号、编码、语言）。
    trailing: Vec<Element>,
}

/// 渲染三槽桌面 `StatusBar`（带 `Role::Status` 语义）。
pub fn status_bar_view(slots: StatusBarSlots, config: &UiConfig) -> Element {
    Element::row([
        Element::row(slots.leading).items_center().gap_2(),
        Element::row(slots.center).items_center().gap_2(),
        Element::row(slots.trailing).items_center().gap_2(),
    ])
    .with_role(Role::Status)
    .w_full()
    .px_3()
    .py_1()
    .justify_between()
    .items_center()
    .bg(ColorToken::Layer)
    .border_1(ColorToken::Divider)
    .theme(config.theme())
}

// =============================================================================
// 8. MenuButton（统一 SplitButton / CompoundButton / DropDownButton）
// =============================================================================

/// 菜单按钮条目。
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct MenuButtonItem {
    /// 稳定标识。
    id: String,
    /// 显示文本。
    label: String,
    /// 是否禁用。
    disabled: bool,
}

/// 统一菜单按钮模型（支持主动作 + 展开菜单，Alt+Down / Esc 控制）。
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct MenuButtonModel {
    /// 主按钮标签。
    label: String,
    /// 可选次级描述（CompoundButton）。
    description: Option<String>,
    /// 是否拆分为主按钮 + ▾ 下拉（SplitButton）。
    split: bool,
    /// 下拉菜单是否展开。
    open: bool,
    /// 菜单条目。
    items: Vec<MenuButtonItem>,
}

impl MenuButtonModel {
    /// 切换菜单展开状态。
    pub fn toggle_open(&mut self) {
        self.open = !self.open;
    }

    /// 关闭菜单（Esc / light dismiss）。
    pub fn close(&mut self) {
        self.open = false;
    }
}

/// 渲染统一 `MenuButton` / `SplitButton` / `CompoundButton` / `DropDownButton`。
pub fn menu_button_view(
    model: &MenuButtonModel,
    config: &UiConfig,
    on_primary: impl Fn() + 'static,
    on_toggle_menu: impl Fn() + 'static,
    on_select: impl Fn(&str) + 'static,
) -> Element {
    let on_select = Rc::new(on_select);
    let mut header = Vec::new();
    if model.split {
        header.push(button_view(
            &model.label,
            Variant::Primary,
            WidgetSize::Md,
            BaseState::new(),
            config,
            on_primary,
        ));
        header.push(
            button_view(
                "▾",
                Variant::Secondary,
                WidgetSize::Md,
                BaseState::new(),
                config,
                on_toggle_menu,
            )
            .accessibility_state(AccessibilityState::Expanded(model.open)),
        );
    } else {
        let label = match &model.description {
            Some(desc) => format!("{} — {desc} ▾", model.label),
            None => format!("{} ▾", model.label),
        };
        header.push(
            button_view(
                &label,
                Variant::Secondary,
                WidgetSize::Md,
                BaseState::new(),
                config,
                on_toggle_menu,
            )
            .accessibility_state(AccessibilityState::Expanded(model.open)),
        );
    }

    let mut rows = vec![Element::row(header).gap_1().items_center()];
    if model.open {
        let menu_items: Vec<Element> = model
            .items
            .iter()
            .map(|item| {
                let cb = Rc::clone(&on_select);
                let id = item.id.clone();
                let mut btn = Element::button(item.label.clone(), move || cb(&id))
                    .with_role(Role::MenuItem)
                    .key(format!("mb-item-{}", item.id));
                if item.disabled {
                    btn = btn.disabled(true);
                }
                btn
            })
            .collect();
        rows.push(
            Element::column(menu_items)
                .with_role(Role::Menu)
                .p_1()
                .gap_1()
                .bg(ColorToken::Overlay)
                .border_1(ColorToken::Stroke)
                .rounded_md(),
        );
    }
    Element::column(rows).gap_1().theme(config.theme())
}

// =============================================================================
// 9. ColorPicker 增强（HSV 模型 + Alpha 透明度 + 最近色 LRU）
// =============================================================================

/// HSV + Alpha 颜色空间表示（见 §6.8.3）。
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct HsvColor {
    /// 色相角 `[0.0, 360.0)`。
    hue: f32,
    /// 饱和度 `[0.0, 1.0]`。
    saturation: f32,
    /// 明度 `[0.0, 1.0]`。
    value: f32,
    /// 不透明度 `[0.0, 1.0]`。
    alpha: f32,
}

impl HsvColor {
    /// 转换为 sRGB [`Rgba`]。
    #[must_use]
    pub fn to_rgba(self) -> Rgba {
        let h = self.hue.rem_euclid(360.0);
        let s = self.saturation.clamp(0.0, 1.0);
        let v = self.value.clamp(0.0, 1.0);
        let c = v * s;
        let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
        let m = v - c;
        let (r1, g1, b1) = if h < 60.0 {
            (c, x, 0.0)
        } else if h < 120.0 {
            (x, c, 0.0)
        } else if h < 180.0 {
            (0.0, c, x)
        } else if h < 240.0 {
            (0.0, x, c)
        } else if h < 300.0 {
            (x, 0.0, c)
        } else {
            (c, 0.0, x)
        };
        let to_u8 = |f: f32| ((f + m).clamp(0.0, 1.0) * 255.0).round() as u8;
        let color = Color::from_linear_rgb([
            srgb_u8_to_linear(to_u8(r1)),
            srgb_u8_to_linear(to_u8(g1)),
            srgb_u8_to_linear(to_u8(b1)),
        ]);
        Rgba::new(color, (self.alpha.clamp(0.0, 1.0) * 255.0).round() as u8)
    }

    /// 格式化为 `#RRGGBBAA` 十六进制字符串。
    #[must_use]
    pub fn to_hex(self) -> String {
        let rgba = self.to_rgba();
        let c = rgba.color();
        format!(
            "#{:02X}{:02X}{:02X}{:02X}",
            c.red(),
            c.green(),
            c.blue(),
            *rgba.alpha()
        )
    }
}

fn srgb_u8_to_linear(v: u8) -> f64 {
    let s = f64::from(v) / 255.0;
    if s <= 0.04045 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

/// 完整 HSV 颜色选择器模型（支持色相/饱和度/明度/透明度步进与最近色历史）。
#[derive(
    Debug,
    Clone,
    PartialEq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct HsvColorPickerModel {
    /// 当前选中 HSV 颜色。
    current: HsvColor,
    /// 最近选用颜色列表（最多 8 个）。
    recent: Vec<Rgba>,
}

impl HsvColorPickerModel {
    /// 创建 HSV 颜色选择器模型。
    #[must_use]
    pub fn new(initial: HsvColor) -> Self {
        Self {
            current: initial,
            recent: Vec::new(),
        }
    }

    /// 提交当前颜色到最近色表（去重、限长 8）。
    pub fn commit_recent(&mut self) {
        let rgba = self.current.to_rgba();
        self.recent.retain(|&c| c != rgba);
        self.recent.insert(0, rgba);
        self.recent.truncate(8);
    }
}

/// 渲染 HSV 颜色选择器视图（色块预览 + Hex 值 + 最近色列表）。
pub fn hsv_color_picker_view(model: &HsvColorPickerModel, config: &UiConfig) -> Element {
    let preview = Element::column([])
        .size_px(48.0, 28.0)
        .bg(model.current.to_rgba())
        .border_1(ColorToken::Stroke)
        .rounded_sm();
    let recent_row: Vec<Element> = model
        .recent
        .iter()
        .enumerate()
        .map(|(i, &c)| {
            Element::column([])
                .size_px(18.0, 18.0)
                .bg(c)
                .border_1(ColorToken::Stroke)
                .rounded_sm()
                .key(format!("recent-color-{i}"))
        })
        .collect();
    Element::column([
        Element::row([
            preview,
            Element::text(model.current.to_hex())
                .text_sm()
                .tabular_nums()
                .text_color(ColorToken::Text),
        ])
        .items_center()
        .gap_2(),
        Element::row(recent_row).gap_1(),
    ])
    .p_2()
    .gap_2()
    .bg(ColorToken::Layer)
    .border_1(ColorToken::Stroke)
    .rounded_md()
    .theme(config.theme())
}

// =============================================================================
// 10. NumberInput / DecimalInput（区域格式 + 小数位 + 单位 + 钳制）
// =============================================================================

/// 数值区域格式化选项（见 §6.8.3）。
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct NumberFormat {
    /// 小数点符号（如 `'.'` 或德/法语 `','`）。
    decimal_separator: char,
    /// 千分位分隔符（可选）。
    grouping_separator: Option<char>,
    /// 保留小数位数。
    decimals: usize,
    /// 可选后缀单位（如 `"px"` / `"%"` / `"kg"`）。
    unit: Option<String>,
}

impl Default for NumberFormat {
    fn default() -> Self {
        Self {
            decimal_separator: '.',
            grouping_separator: Some(','),
            decimals: 2,
            unit: None,
        }
    }
}

/// 数值/小数输入框模型（支持文本解析、边界钳制、步进与错误态）。
#[derive(
    Debug,
    Clone,
    PartialEq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct DecimalInputModel {
    /// 当前有效数值。
    value: f64,
    /// 下限。
    min: f64,
    /// 上限。
    max: f64,
    /// 步进值。
    step: f64,
    /// 区域格式配置。
    format: NumberFormat,
    /// 最近解析错误。
    error: Option<String>,
}

impl DecimalInputModel {
    /// 按区域格式解析用户输入文本并钳制到 `[min, max]`。
    pub fn parse_and_apply(&mut self, raw: &str) -> Result<f64, String> {
        let mut s = raw.trim().to_owned();
        if let Some(unit) = &self.format.unit
            && let Some(stripped) = s.strip_suffix(unit.as_str())
        {
            s = stripped.trim().to_owned();
        }
        if let Some(grp) = self.format.grouping_separator {
            s = s.replace(grp, "");
        }
        if self.format.decimal_separator != '.' {
            s = s.replace(self.format.decimal_separator, ".");
        }
        match s.parse::<f64>() {
            Ok(v) if v.is_finite() => {
                let clamped = v.clamp(self.min, self.max);
                self.value = clamped;
                self.error = None;
                Ok(clamped)
            }
            _ => {
                let msg = format!("invalid number `{raw}`");
                self.error = Some(msg.clone());
                Err(msg)
            }
        }
    }

    /// 按步长增减（正/负步数）。
    pub fn step_by(&mut self, steps: i32) {
        self.value = (self.value + f64::from(steps) * self.step).clamp(self.min, self.max);
        self.error = None;
    }

    /// 按区域格式输出显示文本。
    #[must_use]
    pub fn formatted(&self) -> String {
        let mut s = format!("{:.*}", self.format.decimals, self.value);
        if self.format.decimal_separator != '.' {
            s = s.replace('.', &self.format.decimal_separator.to_string());
        }
        if let Some(unit) = &self.format.unit {
            s.push(' ');
            s.push_str(unit);
        }
        s
    }
}

/// 渲染区域化数值输入框（带 `Role::SpinButton` 与 ARIA 数值范围）。
pub fn decimal_input_view(
    model: &DecimalInputModel,
    config: &UiConfig,
    on_dec: impl Fn() + 'static,
    on_inc: impl Fn() + 'static,
) -> Element {
    Element::row([
        button_view(
            "-",
            Variant::Secondary,
            WidgetSize::Sm,
            BaseState::new(),
            config,
            on_dec,
        ),
        Element::text(model.formatted())
            .with_role(Role::SpinButton)
            .accessibility_state(AccessibilityState::Range {
                min: model.min,
                max: model.max,
                value: model.value,
            })
            .tabular_nums()
            .px_2()
            .text_color(if model.error.is_some() {
                ColorToken::Danger
            } else {
                ColorToken::Text
            }),
        button_view(
            "+",
            Variant::Secondary,
            WidgetSize::Sm,
            BaseState::new(),
            config,
            on_inc,
        ),
    ])
    .items_center()
    .gap_1()
    .p_1()
    .bg(ColorToken::Surface)
    .border_1(if model.error.is_some() {
        ColorToken::Danger
    } else {
        ColorToken::Stroke
    })
    .rounded_md()
    .theme(config.theme())
}

// =============================================================================
// 11. AutoSuggestBox（防抖 + 异步代际防竞态）
// =============================================================================

/// 异步建议搜索状态。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub enum SuggestStatus {
    /// 空闲。
    #[default]
    Idle,
    /// 等待防抖或异步查询返回。
    Loading,
    /// 查询失败。
    Error(String),
}

/// 防抖与代际隔离的自动建议框模型（防止旧异步结果覆盖新查询）。
#[derive(Debug, Default, Clone, PartialEq, Eq, apex_macros::Getter, apex_macros::Setter)]
pub struct AutoSuggestModel {
    /// 当前输入查询。
    query: String,
    /// 建议列表。
    suggestions: Vec<String>,
    /// 状态。
    status: SuggestStatus,
    /// 防抖时长（毫秒，默认 200ms）。
    debounce_ms: u32,
    /// 单调递增查询代际，丢弃过期响应。
    generation: u64,
    /// 当前高亮下标。
    highlighted: usize,
}

impl AutoSuggestModel {
    /// 变更输入并推进代际号，返回新代际供异步请求携带。
    pub fn on_input(&mut self, query: impl Into<String>) -> u64 {
        self.query = query.into();
        self.generation = self.generation.saturating_add(1);
        self.status = SuggestStatus::Loading;
        self.highlighted = 0;
        self.generation
    }

    /// 投递异步查询结果；若 `gen != current_gen` 则丢弃（返回 `false`）。
    pub fn deliver_results(
        &mut self,
        generation: u64,
        results: Result<Vec<String>, String>,
    ) -> bool {
        if generation != self.generation {
            return false;
        }
        match results {
            Ok(items) => {
                self.suggestions = items;
                self.status = SuggestStatus::Idle;
            }
            Err(err) => {
                self.suggestions.clear();
                self.status = SuggestStatus::Error(err);
            }
        }
        true
    }
}

/// 渲染 `AutoSuggestBox`。
pub fn auto_suggest_box_view(
    model: &AutoSuggestModel,
    config: &UiConfig,
    on_pick: impl Fn(&str) + 'static,
) -> Element {
    let on_pick = Rc::new(on_pick);
    let mut rows = vec![
        Element::text(if model.query.is_empty() {
            String::from("Search suggestions...")
        } else {
            model.query.clone()
        })
        .with_role(Role::SearchInput)
        .p_2()
        .bg(ColorToken::Surface)
        .border_1(ColorToken::Stroke)
        .rounded_sm(),
    ];
    match &model.status {
        SuggestStatus::Loading => rows.push(Element::text("Loading...").text_xs()),
        SuggestStatus::Error(err) => rows.push(
            Element::text(err.clone())
                .with_role(Role::Alert)
                .text_xs()
                .text_color(ColorToken::Danger),
        ),
        SuggestStatus::Idle => {
            for (idx, item) in model.suggestions.iter().enumerate() {
                let cb = Rc::clone(&on_pick);
                let val = item.clone();
                rows.push(
                    Element::button(item.clone(), move || cb(&val))
                        .with_role(Role::ListItem)
                        .key(format!("suggest-{idx}")),
                );
            }
        }
    }
    Element::column(rows).gap_1().theme(config.theme())
}

// =============================================================================
// 12. TokenField / TagInput（粘贴拆分 + 最大数校验 + 重排）
// =============================================================================

/// 标签/令牌输入模型（见 §6.8.3）。
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct TokenFieldModel {
    /// 已确认令牌。
    tokens: Vec<String>,
    /// 最大允许数量。
    max_tokens: usize,
    /// 允许的粘贴分隔符。
    delimiters: Vec<char>,
}

impl Default for TokenFieldModel {
    fn default() -> Self {
        Self {
            tokens: Vec::new(),
            max_tokens: 32,
            delimiters: vec![',', ';', '\n'],
        }
    }
}

impl TokenFieldModel {
    /// 按分隔符批量粘贴拆分并去重追加，返回实际新增条数。
    pub fn paste_text(&mut self, pasted: &str) -> usize {
        let mut added = 0usize;
        for part in pasted.split(|c| self.delimiters.contains(&c)) {
            let trimmed = part.trim();
            if trimmed.is_empty()
                || self.tokens.len() >= self.max_tokens
                || self.tokens.iter().any(|t| t == trimmed)
            {
                continue;
            }
            self.tokens.push(trimmed.to_owned());
            added += 1;
        }
        added
    }

    /// 交换两个标签位置以支持键盘/拖拽重排。
    pub fn move_token(&mut self, from: usize, to: usize) -> bool {
        if from >= self.tokens.len() || to >= self.tokens.len() || from == to {
            return false;
        }
        let item = self.tokens.remove(from);
        self.tokens.insert(to, item);
        true
    }

    /// 删除指定索引标签。
    pub fn remove_at(&mut self, index: usize) -> Option<String> {
        (index < self.tokens.len()).then(|| self.tokens.remove(index))
    }
}

/// 渲染 `TokenField` / `TagInput`。
pub fn token_field_view(
    model: &TokenFieldModel,
    config: &UiConfig,
    on_remove: impl Fn(usize) + 'static,
) -> Element {
    let on_remove = Rc::new(on_remove);
    let pills: Vec<Element> = model
        .tokens
        .iter()
        .enumerate()
        .map(|(i, token)| {
            let cb = Rc::clone(&on_remove);
            Element::button(format!("{token} ×"), move || cb(i))
                .px_2()
                .py_1()
                .bg(ColorToken::Subtle)
                .rounded_full()
                .key(format!("token-{i}-{token}"))
        })
        .collect();
    Element::row(pills)
        .flex_wrap()
        .gap_1()
        .p_2()
        .bg(ColorToken::Surface)
        .border_1(ColorToken::Stroke)
        .rounded_md()
        .theme(config.theme())
}

// =============================================================================
// 13. ShortcutRecorder（快捷键捕获 + 冲突检测 + 跨平台显示）
// =============================================================================

/// 快捷键录制器模型（见 §6.8.3）。
#[derive(
    Debug,
    Default,
    Clone,
    PartialEq,
    Eq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct ShortcutRecorderModel {
    /// 是否正在录制。
    recording: bool,
    /// 当前绑定的规范化按键组合（如 `"Primary+Shift+P"`）。
    current: Option<String>,
    /// 冲突警告文本。
    conflict: Option<String>,
}

impl ShortcutRecorderModel {
    /// 捕获一条按键组合并对照 `occupied` 冲突集合；`"Escape"` 取消录制，`"Backspace"` 清空。
    pub fn record_key(&mut self, chord: &str, occupied: &HashSet<String>) {
        if !self.recording {
            return;
        }
        let normalized = chord.trim();
        if normalized.eq_ignore_ascii_case("Escape") {
            self.recording = false;
            return;
        }
        if normalized.eq_ignore_ascii_case("Backspace") {
            self.current = None;
            self.conflict = None;
            self.recording = false;
            return;
        }
        if occupied.contains(normalized) {
            self.conflict = Some(format!(
                "Shortcut `{normalized}` conflicts with existing command"
            ));
        } else {
            self.current = Some(normalized.to_owned());
            self.conflict = None;
            self.recording = false;
        }
    }
}

/// 渲染 `ShortcutRecorder`。
pub fn shortcut_recorder_view(
    model: &ShortcutRecorderModel,
    config: &UiConfig,
    on_start: impl Fn() + 'static,
) -> Element {
    let label = if model.recording {
        String::from("Press keys... (Esc to cancel)")
    } else {
        model
            .current
            .clone()
            .unwrap_or_else(|| String::from("Unassigned"))
    };
    let mut rows = vec![button_view(
        &label,
        Variant::Secondary,
        WidgetSize::Md,
        BaseState::new(),
        config,
        on_start,
    )];
    if let Some(conflict) = &model.conflict {
        rows.push(
            Element::text(conflict.clone())
                .with_role(Role::Alert)
                .text_xs()
                .text_color(ColorToken::Danger),
        );
    }
    Element::column(rows).gap_1().theme(config.theme())
}

// =============================================================================
// 14. FileDropZone / Attachment（拖入高亮 + 扩展名/大小安全校验 + 取消/重试）
// =============================================================================

/// 附件传输状态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttachmentStatus {
    /// 等待上传。
    Pending,
    /// 上传中（进度 0..=100）。
    Uploading(u8),
    /// 已完成。
    Done,
    /// 已取消。
    Cancelled,
    /// 失败可重试。
    Failed(String),
}

/// 单个拖入附件条目。
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct AttachmentEntry {
    /// 文件名。
    name: String,
    /// 字节大小。
    size_bytes: u64,
    /// 当前状态。
    status: AttachmentStatus,
}

/// 文件拖放区模型（带扩展名白名单与大小预算校验）。
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct FileDropZoneModel {
    /// 指针是否正在拖入悬停（高亮提示）。
    dragging_over: bool,
    /// 允许的扩展名白名单（空表示允许全部）。
    allowed_extensions: Vec<String>,
    /// 单文件最大字节数。
    max_file_bytes: u64,
    /// 附件列表。
    items: Vec<AttachmentEntry>,
}

impl Default for FileDropZoneModel {
    fn default() -> Self {
        Self {
            dragging_over: false,
            allowed_extensions: Vec::new(),
            max_file_bytes: 32 * 1024 * 1024,
            items: Vec::new(),
        }
    }
}

impl FileDropZoneModel {
    /// 校验并接收拖入文件；非法扩展名或超限大小返回明确错误。
    ///
    /// # Errors
    /// 超出大小限制或不在扩展名白名单时返回原因字符串。
    pub fn accept_file(&mut self, name: impl Into<String>, size_bytes: u64) -> Result<(), String> {
        let name = name.into();
        if size_bytes > self.max_file_bytes {
            return Err(format!(
                "file `{name}` exceeds max size {}",
                self.max_file_bytes
            ));
        }
        if !self.allowed_extensions.is_empty() {
            let ext = name
                .rsplit('.')
                .next()
                .map(str::to_ascii_lowercase)
                .unwrap_or_default();
            if !self
                .allowed_extensions
                .iter()
                .any(|allowed| allowed.trim_start_matches('.').eq_ignore_ascii_case(&ext))
            {
                return Err(format!("file extension `.{ext}` is not allowed"));
            }
        }
        self.items.push(AttachmentEntry {
            name,
            size_bytes,
            status: AttachmentStatus::Pending,
        });
        self.dragging_over = false;
        Ok(())
    }

    /// 取消指定下标任务。
    pub fn cancel(&mut self, index: usize) {
        if let Some(item) = self.items.get_mut(index) {
            item.status = AttachmentStatus::Cancelled;
        }
    }

    /// 重试失败或取消的任务。
    pub fn retry(&mut self, index: usize) {
        if let Some(item) = self.items.get_mut(index)
            && matches!(
                item.status,
                AttachmentStatus::Failed(_) | AttachmentStatus::Cancelled
            )
        {
            item.status = AttachmentStatus::Pending;
        }
    }
}

/// 渲染 `FileDropZone` / `Attachment`。
pub fn file_drop_zone_view(model: &FileDropZoneModel, config: &UiConfig) -> Element {
    let mut rows = vec![
        Element::text(if model.dragging_over {
            "Release to drop files"
        } else {
            "Drop files here"
        })
        .text_sm()
        .text_color(if model.dragging_over {
            ColorToken::Action
        } else {
            ColorToken::TextSecondary
        }),
    ];
    for (idx, item) in model.items.iter().enumerate() {
        rows.push(
            Element::text(format!(
                "{} ({} B) — {:?}",
                item.name, item.size_bytes, item.status
            ))
            .text_xs()
            .key(format!("attach-{idx}")),
        );
    }
    Element::column(rows)
        .p_4()
        .gap_2()
        .bg(if model.dragging_over {
            ColorToken::Selected
        } else {
            ColorToken::Subtle
        })
        .border_2(if model.dragging_over {
            ColorToken::Action
        } else {
            ColorToken::Stroke
        })
        .rounded_md()
        .theme(config.theme())
}

// =============================================================================
// 15. Questionnaire（多步问卷向导）
// =============================================================================

/// 问卷题型。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuestionKind {
    /// 单选题（候选列表）。
    SingleChoice(Vec<String>),
    /// 多选题。
    MultiChoice(Vec<String>),
    /// 自由文本题。
    Text,
    /// 1..=5 评分题。
    Rating {
        /// 最大分值。
        max_stars: u8,
    },
}

/// 单个问卷步骤。
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct QuestionStep {
    /// 唯一题号 ID。
    id: String,
    /// 题目提示。
    prompt: String,
    /// 题型。
    kind: QuestionKind,
    /// 是否必答。
    required: bool,
}

/// 多步骤问卷状态模型（见 §6.8.3）。
#[derive(
    Debug,
    Default,
    Clone,
    PartialEq,
    Eq,
    apex_macros::Getter,
    apex_macros::Setter,
    apex_macros::AllArgsConstructor,
)]
pub struct QuestionnaireModel {
    /// 步骤列表。
    steps: Vec<QuestionStep>,
    /// 当前步骤下标。
    current_step: usize,
    /// 题目 ID → 回答文本。
    answers: std::collections::BTreeMap<String, String>,
    /// 是否已提交。
    submitted: bool,
}

impl QuestionnaireModel {
    /// 回答指定题目。
    pub fn answer(&mut self, question_id: impl Into<String>, value: impl Into<String>) {
        self.answers.insert(question_id.into(), value.into());
    }

    /// 校验当前步骤并前进到下一步。
    ///
    /// # Errors
    /// 必答题未作答时返回错误提示。
    pub fn next_step(&mut self) -> Result<usize, String> {
        if let Some(step) = self.steps.get(self.current_step)
            && step.required
            && self
                .answers
                .get(&step.id)
                .is_none_or(|v| v.trim().is_empty())
        {
            return Err(format!("question `{}` is required", step.id));
        }
        if self.current_step + 1 < self.steps.len() {
            self.current_step += 1;
        }
        Ok(self.current_step)
    }

    /// 校验所有必答题并提交问卷。
    ///
    /// # Errors
    /// 存在未回答的必答题时返回首个缺失题目 ID。
    pub fn submit(&mut self) -> Result<(), String> {
        for step in &self.steps {
            if step.required
                && self
                    .answers
                    .get(&step.id)
                    .is_none_or(|v| v.trim().is_empty())
            {
                return Err(format!("missing required answer for `{}`", step.id));
            }
        }
        self.submitted = true;
        Ok(())
    }

    /// 完成进度百分比（`0.0..=1.0`）。
    #[must_use]
    pub fn progress(&self) -> f32 {
        if self.steps.is_empty() {
            1.0
        } else {
            ((self.current_step + 1) as f32 / self.steps.len() as f32).clamp(0.0, 1.0)
        }
    }
}

/// 渲染 `Questionnaire` 问卷视图：按题型（单选/多选/文本/评分）渲染对应答题控件与下一步按钮。
pub fn questionnaire_view(
    model: &QuestionnaireModel,
    config: &UiConfig,
    on_next: impl Fn() + 'static,
) -> Element {
    questionnaire_view_interactive(model, config, |_, _| {}, on_next)
}

/// 完整交互式问卷视图：按 `QuestionKind` 渲染真实单选/多选/文本输入/星级评分并回传作答 `(step_id, answer)`。
pub fn questionnaire_view_interactive(
    model: &QuestionnaireModel,
    config: &UiConfig,
    on_answer: impl Fn(String, String) + 'static,
    on_next: impl Fn() + 'static,
) -> Element {
    use std::rc::Rc;

    let on_answer = Rc::new(on_answer);
    let mut children: Vec<Element> = Vec::new();
    if model.submitted {
        children.push(
            Element::text("Questionnaire Submitted")
                .with_role(Role::Heading)
                .text_base()
                .font_semibold(),
        );
    } else if let Some(step) = model.steps.get(model.current_step) {
        let current_answer = model.answers.get(&step.id).map_or("", String::as_str);
        children.push(
            Element::text(format!(
                "Step {}/{}: {}",
                model.current_step + 1,
                model.steps.len(),
                step.prompt
            ))
            .with_role(Role::Heading)
            .text_base()
            .font_semibold(),
        );
        match &step.kind {
            QuestionKind::SingleChoice(options) | QuestionKind::MultiChoice(options) => {
                let opts: Vec<Element> = options
                    .iter()
                    .map(|opt| {
                        let selected = current_answer == opt;
                        let sid = step.id.clone();
                        let val = opt.clone();
                        let cb = Rc::clone(&on_answer);
                        button_view(
                            opt.clone(),
                            if selected {
                                Variant::Primary
                            } else {
                                Variant::Secondary
                            },
                            WidgetSize::Sm,
                            BaseState::new().with_selected(selected),
                            config,
                            move || cb(sid.clone(), val.clone()),
                        )
                    })
                    .collect();
                children.push(Element::row(opts).gap(6.0));
            }
            QuestionKind::Text => {
                let sid = step.id.clone();
                let cb = Rc::clone(&on_answer);
                children.push(
                    Element::text_input(
                        step.prompt.as_str(),
                        Rc::<str>::from(current_answer),
                        move |txt| cb(sid.clone(), txt),
                    )
                    .height(34.0)
                    .theme(config.theme()),
                );
            }
            QuestionKind::Rating { max_stars } => {
                let stars: Vec<Element> = (1..=(*max_stars).max(1))
                    .map(|s| {
                        let sid = step.id.clone();
                        let cb = Rc::clone(&on_answer);
                        let label = format!("{s}★");
                        let selected = current_answer == s.to_string();
                        button_view(
                            label,
                            if selected {
                                Variant::Primary
                            } else {
                                Variant::Ghost
                            },
                            WidgetSize::Sm,
                            BaseState::new().with_selected(selected),
                            config,
                            move || cb(sid.clone(), s.to_string()),
                        )
                    })
                    .collect();
                children.push(Element::row(stars).gap(4.0));
            }
        }
    } else {
        children.push(
            Element::text("Empty Questionnaire")
                .with_role(Role::Heading)
                .text_base()
                .font_semibold(),
        );
    }

    children.push(button_view(
        config.text_resolved("forward"),
        Variant::Primary,
        WidgetSize::Sm,
        BaseState::new(),
        config,
        on_next,
    ));
    Element::column(children)
        .p_3()
        .gap_2()
        .bg(ColorToken::Layer)
        .border_1(ColorToken::Stroke)
        .rounded_md()
        .theme(config.theme())
}

/// 用于辅助验证 `OverlayEntry` 在外部组合中可用的占位引用。
#[allow(dead_code)]
pub(crate) fn _keep_overlay_entry_type(_: &OverlayEntry) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attach_nav_stack_and_menu_button_contracts_work() -> Result<(), Box<dyn std::error::Error>> {
        let parent = Rect::from_xywh(10.0, 20.0, 200.0, 100.0).ok_or("parent")?;
        let attached = attach_rect(
            parent,
            AttachSpec {
                side: AttachSide::Right,
                offset: 8.0,
                size: [30.0, 20.0],
            },
        )
        .ok_or("attached")?;
        assert!((attached.edges()[0] - (210.0 - 30.0 - 8.0)).abs() < 0.01);

        let mut nav = NavigationStackModel::with_root(NavigationRoute {
            key: String::from("home"),
            title: String::from("Home"),
        });
        nav.push(NavigationRoute {
            key: String::from("settings"),
            title: String::from("Settings"),
        });
        assert!(nav.can_go_back());
        assert_eq!(nav.pop().map(|r| r.key), Some(String::from("settings")));
        assert!(nav.can_go_forward());
        assert_eq!(nav.go_forward().map(|r| r.key.as_str()), Some("settings"));

        let mut mb = MenuButtonModel {
            label: String::from("Save"),
            description: None,
            split: true,
            open: false,
            items: vec![MenuButtonItem {
                id: String::from("save-as"),
                label: String::from("Save As..."),
                disabled: false,
            }],
        };
        mb.toggle_open();
        assert!(mb.open);
        mb.close();
        assert!(!mb.open);
        Ok(())
    }

    #[test]
    fn color_number_suggest_token_shortcut_dropzone_and_questionnaire_contracts_work()
    -> Result<(), String> {
        let mut cp = HsvColorPickerModel::new(HsvColor {
            hue: 0.0,
            saturation: 1.0,
            value: 1.0,
            alpha: 1.0,
        });
        assert_eq!(cp.current.to_hex(), "#FF0000FF");
        cp.commit_recent();
        assert_eq!(cp.recent.len(), 1);

        let mut num = DecimalInputModel {
            value: 0.0,
            min: 0.0,
            max: 100.0,
            step: 0.5,
            format: NumberFormat {
                decimal_separator: ',',
                grouping_separator: Some('.'),
                decimals: 2,
                unit: Some(String::from("kg")),
            },
            error: None,
        };
        assert!((num.parse_and_apply("12,5 kg")? - 12.5).abs() < 1e-6);
        assert_eq!(num.formatted(), "12,50 kg");
        assert!(num.parse_and_apply("not-a-num").is_err());

        let mut suggest = AutoSuggestModel::default();
        let g1 = suggest.on_input("ap");
        let g2 = suggest.on_input("apex");
        // 过期代际响应被丢弃（防竞态）。
        assert!(!suggest.deliver_results(g1, Ok(vec![String::from("apple")])));
        assert!(suggest.deliver_results(g2, Ok(vec![String::from("apex-ui")])));
        assert_eq!(suggest.suggestions, vec![String::from("apex-ui")]);

        let mut tokens = TokenFieldModel::default();
        assert_eq!(tokens.paste_text("rust, gui; rust, floem"), 3);
        assert!(tokens.move_token(2, 0));
        assert_eq!(tokens.tokens[0], "floem");

        let mut rec = ShortcutRecorderModel {
            recording: true,
            ..ShortcutRecorderModel::default()
        };
        let occupied = HashSet::from([String::from("Primary+S")]);
        rec.record_key("Primary+S", &occupied);
        assert!(rec.conflict.is_some());
        rec.record_key("Primary+K", &occupied);
        assert_eq!(rec.current.as_deref(), Some("Primary+K"));

        let mut drop = FileDropZoneModel {
            allowed_extensions: vec![String::from("png")],
            max_file_bytes: 1024,
            ..FileDropZoneModel::default()
        };
        assert!(drop.accept_file("malware.exe", 100).is_err());
        assert!(drop.accept_file("big.png", 4096).is_err());
        drop.accept_file("icon.png", 512)?;
        drop.cancel(0);
        drop.retry(0);
        assert_eq!(drop.items[0].status, AttachmentStatus::Pending);

        let mut q = QuestionnaireModel {
            steps: vec![QuestionStep {
                id: String::from("q1"),
                prompt: String::from("Rating?"),
                kind: QuestionKind::Rating { max_stars: 5 },
                required: true,
            }],
            ..QuestionnaireModel::default()
        };
        assert!(q.submit().is_err());
        q.answer("q1", "5");
        q.submit()?;
        assert!(q.submitted);
        Ok(())
    }
}

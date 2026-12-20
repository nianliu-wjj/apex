use std::rc::Rc;

use apex::core::{CursorStyle, Rgba};
use apex::layout::style::{Display, FlexDirection, LengthPercentage, Overflow};
use apex::layout::style_helpers::{length, line};
use apex::layout::{Size, Style};
use apex::reactive::Owner;
use apex::scene::{Bitmap, BlendMode, LayerSpec};
use apex::text::TextLineHeight;

use crate::components::component::{Build, ComponentFailure};
use crate::components::config::Direction;
use crate::components::edit::Field;
use crate::components::pointer::Handlers;
use crate::components::theme::ColorSource;
use crate::components::{
    BoxShadow, ColorToken, Cx, FocusRingSpec, IntoView, Material, ShadowSpec, Theme,
};

/// The intrinsic semantic role of a mounted element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Role {
    /// A grouping or layout node.
    Group,
    /// A decorative subtree omitted from accessibility projection.
    Presentation,
    /// A vertical scrolling viewport.
    Scroll,
    /// A scrolling list that mounts only a window of its rows.
    VirtualList,
    /// A grid that mounts only the current window of rows and columns.
    VirtualGrid,
    /// A scrolling tree with keyed expansion and windowed items.
    VirtualTree,
    /// An item within a virtual tree.
    TreeItem,
    /// A logical row within a virtual list.
    ListItem,
    /// A section heading, with its text as the accessible name.
    Heading,
    /// A data table with a header and virtualized rows.
    Table,
    /// The scrolling row group of a data table.
    TableBody,
    /// A header or data row of a table.
    TableRow,
    /// A column header of a table.
    TableColumnHeader,
    /// A data cell of a table.
    TableCell,
    /// Static text.
    Text,
    /// Named visual media that is not itself an interactive control.
    Image,
    /// A control that invokes an action.
    Button,
    /// An editable single-line text field.
    TextInput,
    /// A multiline code input with a virtual scrolling viewport.
    CodeEditor,
    /// A single-line search field.
    SearchInput,
    /// A navigable hyperlink.
    Link,
    /// A modal or non-modal dialog container.
    Dialog,
    /// An assertive alert region.
    Alert,
    /// A polite live status region.
    Status,
    /// A determinate or indeterminate progress indicator.
    ProgressBar,
    /// A bounded range slider control.
    Slider,
    /// A numeric spinbutton control.
    SpinButton,
    /// A tab selector header.
    Tab,
    /// A tab panel region.
    TabPanel,
    /// A popup menu container.
    Menu,
    /// A selectable menu item.
    MenuItem,
    /// A horizontal top-level menu bar.
    MenuBar,
    /// A floating tooltip description.
    Tooltip,
}

/// Value projected to assistive technology for a control with no text field.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AccessibilityState {
    /// Work is in progress for this control.
    Busy,
    /// Whether this control is selected in a group.
    Selected(bool),
    /// Whether the associated disclosure content is open.
    Expanded(bool),
    /// A pressed or checked state (`None` means mixed).
    Toggled(Option<bool>),
    /// A finite, read-only numeric range.
    Range {
        /// Inclusive lower limit.
        min: f64,
        /// Inclusive upper limit.
        max: f64,
        /// Current value.
        value: f64,
    },
}

#[derive(Default)]
pub(crate) struct AccessibilityData {
    pub(crate) label: Option<Rc<str>>,
    pub(crate) state: Option<AccessibilityState>,
    pub(crate) multiselectable: bool,
}

/// A typed description of one UI node. Rebuilding it need not replace the mounted node.
///
/// ```
/// use apex::components::Element;
/// let view = Element::column([
///     Element::text("Apex"),
///     Element::button("Save", || {}).key("save"),
/// ]).padding(12.0).gap(8.0);
/// # let _ = view;
/// ```
#[must_use]
pub struct Element {
    pub(crate) key: Option<Rc<str>>,
    pub(crate) build: Option<Build>,
    pub(crate) role: Role,
    pub(crate) label: Option<Rc<str>>,
    pub(crate) disabled: bool,
    pub(crate) cursor: Option<CursorStyle>,
    pub(crate) field: Option<Field>,
    pub(crate) editor_line: Option<Box<crate::components::widgets::code_editor::EditorLine>>,
    pub(crate) bitmap: Option<Bitmap>,
    /// 矢量图元（SVG 视图等）。与 `bitmap` 二选一，同时存在时位图优先。
    pub(crate) vector: Option<crate::components::svg_view::VectorSpec>,
    pub(crate) browser_button_keys: bool,
    pub(crate) activate: Option<Rc<dyn Fn()>>,
    pub(crate) accessibility: Option<Box<AccessibilityData>>,
    pub(crate) modal: Option<Box<crate::components::focus::Modal>>,
    pub(crate) animated_container: Option<Box<crate::components::widgets::AnimatedContainer>>,
    pub(crate) animated_layout: Option<Box<crate::components::widgets::AnimatedLayout>>,
    pub(crate) particle_system: Option<Box<crate::components::widgets::ParticleSystem>>,
    pub(crate) number_animation: Option<Box<crate::components::widgets::NumberAnimation>>,
    pub(crate) shared_placement: Option<Box<crate::components::widgets::shared_element::Placement>>,
    pub(crate) handlers: Handlers,
    pub(crate) on_mount: Option<Mount>,
    pub(crate) children: Vec<Self>,
    pub(crate) tree_item: Option<Box<crate::components::virtual_tree::TreeItem>>,
    pub(crate) rows: Option<Box<crate::components::virtual_list::Rows>>,
    pub(crate) logical_column: Option<usize>,
    pub(crate) table_column_count: Option<usize>,
    pub(crate) style: Style,
    pub(crate) paint: PaintStyle,
    pub(crate) theme: Option<Theme>,
    pub(crate) explicit_direction: Option<Direction>,
    pub(crate) show_scrollbar: bool,
    pub(crate) keyboard_scroll: bool,
    pub(crate) font_size: f32,
    pub(crate) font_weight: u16,
    pub(crate) font_family: Option<Rc<str>>,
    pub(crate) tabular_numbers: bool,
    pub(crate) italic: bool,
    pub(crate) line_height: TextLineHeight,
    pub(crate) classes: Option<Rc<str>>,
    /// `line-clamp-N` 的行数上限。
    pub(crate) line_clamp: Option<u16>,
    /// `truncate`：单行省略。
    pub(crate) truncate: bool,
    /// `text-*` 四态水平对齐。
    pub(crate) alignment: Option<apex::text::LineAlignment>,
    /// `sticky_top` 记录的纵向贴附约束。
    pub(crate) pending_sticky: Option<crate::components::StickyAxis>,
    /// 显式重布局边界：外框固定，内部变化仅重算子树的布局。
    pub(crate) relayout_boundary: bool,
    /// 显式 Tab 焦点序（0 为自然文档序，>0 为显式优先序，对齐 GPUI `tab_stop` / §6.8.3）。
    pub(crate) tab_index: u32,
}

pub(crate) type Mount = Box<dyn FnOnce(&Owner)>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum QuietButton {
    Standard(bool),
    Sidebar(bool),
}

impl QuietButton {
    pub(crate) const fn selected(self) -> bool {
        match self {
            Self::Standard(selected) | Self::Sidebar(selected) => selected,
        }
    }

    pub(crate) const fn is_sidebar(self) -> bool {
        matches!(self, Self::Sidebar(_))
    }
}

#[derive(Clone, PartialEq)]
pub(crate) enum ShadowStyle {
    Single(BoxShadow),
    Stack(Rc<[BoxShadow]>),
}

impl ShadowStyle {
    pub(crate) fn as_slice(&self) -> &[BoxShadow] {
        match self {
            Self::Single(shadow) => std::slice::from_ref(shadow),
            Self::Stack(shadows) => shadows,
        }
    }
}

#[derive(Clone, PartialEq)]
pub(crate) struct PaintStyle {
    pub(crate) background: Option<ColorSource>,
    pub(crate) foreground: Option<ColorSource>,
    pub(crate) material: Option<Material>,
    pub(crate) quiet_button: Option<QuietButton>,
    pub(crate) shimmer_phase: Option<f32>,
    pub(crate) button_recipe: Option<(
        crate::components::widgets::Variant,
        crate::components::widgets::BaseState,
    )>,
    pub(crate) radius: f32,
    pub(crate) clip: bool,
    pub(crate) fixed_text: bool,
    pub(crate) center_text: bool,
    pub(crate) text_decoration: crate::components::TextDecoration,
    /// `uppercase` / `lowercase` / `capitalize` 显示变换。
    pub(crate) text_transform: crate::components::TextTransform,
    /// `tracking-*` 字距（逻辑像素）。
    pub(crate) letter_spacing: f32,
    pub(crate) elevation: Option<u8>,
    pub(crate) shadow: Option<ShadowStyle>,
    pub(crate) text_shadow: Option<([f32; 2], Rgba)>,
    pub(crate) press_travel: [f32; 2],
    pub(crate) ring: Option<(ColorSource, f32)>,
    pub(crate) focus_ring: Option<(FocusRingSpec, bool)>,
    pub(crate) layer_spec: Option<LayerSpec>,
    pub(crate) watermark: Option<Rc<crate::components::widgets::WatermarkSpec>>,
    pub(crate) fixed_watermark_container: Option<i32>,
    /// 是否对该节点及其子树禁用物理像素网格吸附，保留精确的逻辑子像素边界。
    pub(crate) subpixel_layout: bool,
    /// `transition-*` 配置；`None` 表示不做过渡。
    pub(crate) transition: Option<crate::components::css::TransitionSpec>,
    /// 过渡的目标透明度。
    pub(crate) transition_opacity: f32,
    /// 过渡的目标位移。
    pub(crate) transition_translate: [f32; 2],
    /// 过渡的目标缩放。
    pub(crate) transition_scale: [f32; 2],
    /// 过渡的目标背景色（仅实色）。
    pub(crate) transition_background: Option<Rgba>,
    /// 过渡的目标前景色。
    pub(crate) transition_foreground: Rgba,
    /// 过渡的目标边框色。
    pub(crate) transition_border: Option<Rgba>,
    /// 系统是否要求减少动态效果（过渡会立即吸附）。
    pub(crate) reduced_motion: bool,
    /// 由 Tailwind 链式 API 显式写入的属性位掩码（保证「链式方法 > style! > CSS 类」优先级，见 §4.3）。
    pub(crate) tw_overrides: u8,
    /// 由内联 setter 在 `.classes(...)` 之后显式写入的属性位掩码（调用 `.classes()` 时重置，保证后写优先）。
    pub(crate) inline_overrides: u8,
}

/// Tailwind 链式与显式内联属性覆盖位掩码常量（链式/内联 > style! > CSS 类）。
pub(crate) const TW_OVERRIDE_BG: u8 = 0b0000_0001;
pub(crate) const TW_OVERRIDE_FG: u8 = 0b0000_0010;
pub(crate) const TW_OVERRIDE_RADIUS: u8 = 0b0000_0100;
pub(crate) const TW_OVERRIDE_RING: u8 = 0b0000_1000;
pub(crate) const TW_OVERRIDE_SHADOW: u8 = 0b0001_0000;
pub(crate) const TW_OVERRIDE_PADDING: u8 = 0b0010_0000;
pub(crate) const TW_OVERRIDE_GAP: u8 = 0b0100_0000;

impl Element {
    /// Creates a horizontal flex container.
    pub fn row(children: impl IntoIterator<Item = Self>) -> Self {
        Self::flex(FlexDirection::Row, children)
    }

    /// Creates a vertical flex container.
    pub fn column(children: impl IntoIterator<Item = Self>) -> Self {
        Self::flex(FlexDirection::Column, children)
    }

    /// Overlaps children in one grid cell; later children paint above earlier ones.
    pub fn stack(children: impl IntoIterator<Item = Self>) -> Self {
        let mut element = Self::leaf(Role::Group, None);
        element.style.display = Display::Grid;
        element.children = children
            .into_iter()
            .map(|mut child| {
                child.style.grid_row = line(1);
                child.style.grid_column = line(1);
                child
            })
            .collect();
        element
    }

    /// Clips a vertically scrolling column. Give the viewport a bounded height with
    /// [`Self::height`] or a constrained layout. Wrap items in a column to add spacing.
    pub fn scroll(children: impl IntoIterator<Item = Self>) -> Self {
        let mut content = Self::column(children);
        content.style.flex_shrink = 0.0;
        let mut element = Self::column([content]);
        element.role = Role::Scroll;
        element.style.overflow.y = Overflow::Scroll;
        element
    }

    fn flex(direction: FlexDirection, children: impl IntoIterator<Item = Self>) -> Self {
        let mut element = Self::leaf(Role::Group, None);
        element.style.display = Display::Flex;
        element.style.flex_direction = direction;
        element.children = children.into_iter().collect();
        element
    }

    /// Creates a text leaf from UTF-8 content.
    pub fn text(label: impl Into<Rc<str>>) -> Self {
        Self::leaf(Role::Text, Some(label.into()))
    }

    /// Creates an image element directly from a pre-decoded [`Bitmap`] (aligned with P1-3).
    pub fn bitmap(bitmap: Bitmap) -> Self {
        let width = *bitmap.size().width() as f32;
        let height = *bitmap.size().height() as f32;
        let mut element = Self::leaf(Role::Image, None).width(width).height(height);
        element.vector = None;
        element.bitmap = Some(bitmap);
        element
    }

    /// 渲染富文本行内片段模型（将 `rich_text::RichTextModel` 接入 `Element` 主链路，#89）。
    pub fn rich_text(model: &crate::components::rich_text::RichTextModel, theme: &Theme) -> Self {
        model.to_element(theme)
    }

    /// 渲染应用了 [`crate::components::text_transform::TextTransform`] 大小写变换的文本元素（#89）。
    pub fn text_transformed(
        text: &str,
        transform: crate::components::text_transform::TextTransform,
    ) -> Self {
        Self::text(transform.apply(text))
    }

    /// 渲染东亚 Ruby 注音（上方小字注音 + 下方基准正文，#92）。
    pub fn ruby_text(annotation: &apex::text::RubyAnnotation, base_font_size: f32) -> Self {
        let base_sz = if base_font_size.is_finite() && base_font_size > 0.0 {
            base_font_size
        } else {
            14.0
        };
        let ruby_sz = (base_sz * annotation.scale().clamp(0.3, 0.9)).max(8.0);
        Self::column([
            Self::text(annotation.ruby().to_owned()).font_size(ruby_sz),
            Self::text(annotation.base().to_owned()).font_size(base_sz),
        ])
        .accessibility_label(format!("{} ({})", annotation.base(), annotation.ruby()))
    }

    /// 声明该输入元素的拼写检查偏好（与 `apex-platform::TextServices` 扩展点衔接，#91）。
    pub fn spellcheck(self, enabled: bool) -> Self {
        if enabled {
            self
        } else {
            self.accessibility_label("spellcheck-off")
        }
    }

    /// 为元素标注键位上下文作用域名（配合 `ContextualKeymap` 沿焦点路径派发动作，#94）。
    pub fn key_context(self, context: &str) -> Self {
        self.key(format!("ctx:{context}"))
    }

    /// 使用 [`apex::icons::IconCatalog`] 渲染字体图标并在缺字时自动回退矢量 SVG（#97）。
    pub fn icon_glyph(
        catalog: &apex::icons::IconCatalog,
        preferred_family: Option<&str>,
        name: &str,
        size: f32,
        token: ColorToken,
    ) -> Self {
        match catalog.resolve(preferred_family, name) {
            Some(apex::icons::ResolvedIcon::FontCodepoint { family, codepoint }) => {
                Self::text(codepoint.to_string())
                    .font_family(family)
                    .font_size(size)
                    .foreground_token(token)
                    .accessibility_label(name)
            }
            Some(apex::icons::ResolvedIcon::FontLigature { family, ligature }) => {
                Self::text(ligature)
                    .font_family(family)
                    .font_size(size)
                    .foreground_token(token)
                    .accessibility_label(name)
            }
            Some(apex::icons::ResolvedIcon::VectorSvg(svg)) => {
                crate::components::svg_view::svg_view(svg, size, size, token)
                    .accessibility_label(name)
            }
            None => Self::text("?").font_size(size).accessibility_label(name),
        }
    }

    /// 原生平台服务承载元素占位槽（如 WebView / 视频表面，带自绘降级描述，#103 & A5）。
    pub fn native_host(service_name: &str, width: f32, height: f32) -> Self {
        Self::leaf(
            Role::Group,
            Some(Rc::from(format!("[native:{service_name}]"))),
        )
        .width(width)
        .height(height)
        .accessibility_label(format!("Native host: {service_name}"))
    }

    /// Creates a text leaf measured by its declared size, not its glyphs.
    /// Text is clipped to the content box and does not provide an intrinsic baseline.
    pub fn fixed_text(label: impl Into<Rc<str>>, width: f32, height: f32) -> Self {
        let mut element = Self::text(label).width(width).height(height);
        element.paint.fixed_text = true;
        element
    }

    /// Replaces the theme focus indicator with a ring shown on keyboard-visible focus.
    pub fn focus_ring(mut self, ring: FocusRingSpec) -> Self {
        self.paint.focus_ring = Some((ring, true));
        self
    }

    /// Replaces the theme focus indicator with a ring for any focus modality, including pointer focus.
    /// Use [`Self::focus_ring`] for keyboard-visible focus only.
    pub fn focus_outline(mut self, ring: FocusRingSpec) -> Self {
        self.paint.focus_ring = Some((ring, false));
        self
    }

    /// Creates a labeled button that invokes `activate` when enabled.
    pub fn button(label: impl Into<Rc<str>>, activate: impl Fn() + 'static) -> Self {
        Self::leaf(Role::Button, Some(label.into()))
            .padding(8.0)
            .radius(6.0)
            .on_activate(activate)
    }

    /// A native button with a centered label and rounded normal line metrics.
    /// Enter repeats, while Space shows the pressed style on key-down and activates on key-up.
    pub fn browser_button(label: impl Into<Rc<str>>, activate: impl Fn() + 'static) -> Self {
        let mut button = Self::button(label, activate);
        button.browser_button_keys = true;
        button.paint.center_text = true;
        button
    }

    /// Makes a semantic control such as a link or tab activatable by pointer, keyboard or AT.
    pub fn on_activate(mut self, activate: impl Fn() + 'static) -> Self {
        self.activate = Some(Rc::new(activate));
        self
    }

    /// Overrides the accessible name without changing the visible content.
    pub fn accessibility_label(mut self, label: impl Into<Rc<str>>) -> Self {
        self.accessibility.get_or_insert_with(Box::default).label = Some(label.into());
        self
    }

    /// Exposes a control's current state; non-finite or reversed ranges are ignored.
    pub fn accessibility_state(mut self, state: AccessibilityState) -> Self {
        let state = match state {
            AccessibilityState::Range { min, max, value } => {
                (min.is_finite() && max.is_finite() && value.is_finite() && min <= max).then(|| {
                    AccessibilityState::Range {
                        min,
                        max,
                        value: value.clamp(min, max),
                    }
                })
            }
            state => Some(state),
        };
        if state.is_some() || self.accessibility.is_some() {
            self.accessibility.get_or_insert_with(Box::default).state = state;
        }
        self
    }

    /// Creates a controlled single-line text input with an accessible name.
    /// Feed the changed value back into the next view description. Composition is
    /// not sent to `on_change` until committed. Values must not contain controls or
    /// line separators and must fit in [`apex::text::MAX_TEXT_BYTES`].
    pub fn text_input(
        label: impl Into<Rc<str>>,
        value: impl Into<Rc<str>>,
        on_change: impl Fn(String) + 'static,
    ) -> Self {
        let mut element = Self::leaf(Role::TextInput, Some(label.into()))
            .width(240.0)
            .height(36.0)
            .padding(8.0)
            .radius(4.0);
        element.field = Some(Field::new(value.into(), on_change));
        element
    }

    /// Invokes the handler with the committed value when a text field is submitted.
    /// Has no effect on other elements or an active IME composition.
    pub fn on_text_submit(mut self, on_submit: impl Fn(String) + 'static) -> Self {
        if let Some(field) = &mut self.field {
            field.on_submit = Some(Rc::new(on_submit));
        }
        self
    }

    /// Describes a retained component evaluated in its own reactive scope when mounted.
    /// The scope survives reconciliation with the same sibling key and builder type.
    /// The returned view is laid out inside a single-child column.
    pub fn component<F, V>(build: F) -> Self
    where
        F: Fn(Cx<'_>) -> V + 'static,
        V: IntoView,
    {
        let mut element = Self::column([]);
        element.build = Some(Build::new(build));
        element
    }

    /// Mounts a component inside an error boundary that catches both returned [`crate::components::UiError`]
    /// values and Rust panics (`catch_unwind`), rendering `fallback` instead of tearing down the window.
    pub fn error_boundary<F, V, B>(build: F, fallback: B) -> Self
    where
        F: Fn(Cx<'_>) -> V + 'static,
        V: IntoView,
        B: Fn(&ComponentFailure) -> Self + 'static,
    {
        let mut element = Self::column([]);
        element.build = Some(Build::error_boundary(build, fallback));
        element
    }

    fn leaf(role: Role, label: Option<Rc<str>>) -> Self {
        Self {
            role,
            label,
            key: None,
            build: None,
            disabled: false,
            cursor: None,
            field: None,
            editor_line: None,
            bitmap: None,
            vector: None,
            browser_button_keys: false,
            activate: None,
            accessibility: None,
            modal: None,
            animated_container: None,
            animated_layout: None,
            particle_system: None,
            number_animation: None,
            shared_placement: None,
            handlers: Handlers::default(),
            on_mount: None,
            children: Vec::new(),
            tree_item: None,
            rows: None,
            logical_column: None,
            table_column_count: None,
            style: Style::default(),
            theme: None,
            explicit_direction: None,
            show_scrollbar: false,
            keyboard_scroll: false,
            paint: PaintStyle {
                background: None,
                material: None,
                quiet_button: None,
                shimmer_phase: None,
                button_recipe: None,
                foreground: None,
                radius: 0.0,
                clip: false,
                fixed_text: false,
                center_text: false,
                text_decoration: crate::components::TextDecoration::None,
                text_transform: crate::components::TextTransform::None,
                letter_spacing: 0.0,
                elevation: None,
                shadow: None,
                text_shadow: None,
                press_travel: [0.0; 2],
                ring: None,
                focus_ring: None,
                layer_spec: None,
                watermark: None,
                fixed_watermark_container: None,
                subpixel_layout: false,
                transition: None,
                transition_opacity: 1.0,
                transition_translate: [0.0; 2],
                transition_scale: [1.0; 2],
                transition_background: None,
                transition_foreground: Rgba::default(),
                transition_border: None,
                reduced_motion: false,
                tw_overrides: 0,
                inline_overrides: 0,
            },
            font_size: 16.0,
            font_weight: 400,
            font_family: None,
            tabular_numbers: false,
            italic: false,
            line_height: TextLineHeight::Normal,
            classes: None,
            line_clamp: None,
            truncate: false,
            alignment: None,
            pending_sticky: None,
            relayout_boundary: false,
            tab_index: 0,
        }
    }

    /// 将节点声明为显式重布局边界：其外框尺寸固定，内部尺寸变化只重算该子树，
    /// 不会波及祖先或兄弟节点（要求节点自身同时设置了确定宽高，否则会回退整树重排）。
    pub const fn relayout_boundary(mut self, enabled: bool) -> Self {
        self.relayout_boundary = enabled;
        self
    }

    /// 设置显式 Tab 焦点序：`0` 遵循自然序，`>0` 按升序优先参与键盘焦点遍历（见 §6.8.3）。
    pub const fn tab_index(mut self, index: u32) -> Self {
        self.tab_index = index;
        self
    }

    /// 读取当前元素的 `tab_index`。
    #[must_use]
    pub const fn tab_index_value(&self) -> u32 {
        self.tab_index
    }

    /// 当前节点的 Taffy 布局样式（含 `classes` 已应用的令牌）。用于测试与检查器。
    #[must_use]
    pub const fn layout_style(&self) -> &Style {
        &self.style
    }

    /// 当前行高设置。
    #[must_use]
    pub const fn line_height_value(&self) -> TextLineHeight {
        self.line_height
    }

    /// 当前显示期文字变换。
    #[must_use]
    pub const fn text_transform_value(&self) -> crate::components::TextTransform {
        self.paint.text_transform
    }

    /// 当前字距（逻辑像素）。
    #[must_use]
    pub const fn letter_spacing_value(&self) -> f32 {
        self.paint.letter_spacing
    }

    /// `text-*` 四态水平对齐；未设置时为 `None`。
    #[must_use]
    pub const fn alignment_value(&self) -> Option<apex::text::LineAlignment> {
        self.alignment
    }

    /// 是否按行居中。
    #[must_use]
    pub const fn centers_text(&self) -> bool {
        self.paint.center_text
    }

    /// Applies Tailwind CSS v4 / UnoCSS atomic utility classes and semantic shortcuts (e.g.
    /// `"card hover:bg-blue-700 dark:bg-slate-800 p-4 rounded-lg shadow-md"`).
    ///
    /// Layout tokens (`p-*`, `px-*`, `py-*`, `gap-*`, `w-*`, `h-*`, `text-*` size) apply immediately
    /// to layout style, while interactive/theme/responsive variants (`hover:`, `active:`, `focus:`,
    /// `disabled:`, `dark:`, `rtl:`, `sm:`..`2xl:`) evaluate dynamically inside `Ui::sync`.
    pub fn classes(mut self, class_list: impl Into<Rc<str>>) -> Self {
        self.paint.inline_overrides = 0;
        let rc: Rc<str> = class_list.into();
        let compiler = crate::components::css::UtilityCompiler::default();
        let base = compiler.evaluate(&rc, &crate::components::css::StyleState::new());
        let [pt, pr, pb, pl] = base.padding();
        if let Some(v) = pt {
            self.style.padding.top = LengthPercentage::length(positive(v));
        }
        if let Some(v) = pr {
            self.style.padding.right = LengthPercentage::length(positive(v));
        }
        if let Some(v) = pb {
            self.style.padding.bottom = LengthPercentage::length(positive(v));
        }
        if let Some(v) = pl {
            self.style.padding.left = LengthPercentage::length(positive(v));
        }
        if let Some(g) = base.gap() {
            let g = positive(g);
            self.style.gap = Size {
                width: LengthPercentage::length(g),
                height: LengthPercentage::length(g),
            };
        }
        if let Some(w) = base.width() {
            self.style.size.width = length(positive(w));
        }
        if let Some(h) = base.height() {
            self.style.size.height = length(positive(h));
        }
        if let Some(fs) = base.font_size() {
            self.font_size = fs.clamp(0.5, 128.0);
        }
        if let Some(weight) = base.font_weight() {
            self.font_weight = weight.clamp(1, 1000);
        }
        if let Some(height) = base.line_height() {
            self.line_height = TextLineHeight::absolute(height);
        }
        // 布局工具类直接映射到 Taffy `Style`：display / flex 方向与对齐 / overflow / 网格。
        // 只有容器类节点会用到这些字段；叶子节点设置 display 也会被布局树正常处理。
        if let Some(kind) = base.display() {
            self.style.display = match kind {
                crate::components::css::DisplayKind::Flex => Display::Flex,
                crate::components::css::DisplayKind::Grid => Display::Grid,
                crate::components::css::DisplayKind::Block => Display::Block,
                // Taffy 没有 inline 布局模型：inline 系列按块级处理，由绘制层决定实际排布。
                crate::components::css::DisplayKind::Inline
                | crate::components::css::DisplayKind::InlineFlex
                | crate::components::css::DisplayKind::InlineBlock => Display::Block,
                crate::components::css::DisplayKind::Hidden => Display::None,
            };
        }
        if let Some(dir) = base.flex_direction() {
            self.style.flex_direction = dir;
        }
        if let Some(wrap) = base.flex_wrap() {
            self.style.flex_wrap = wrap;
        }
        if let Some(align) = base.align_items() {
            self.style.align_items = align;
        }
        if let Some(justify) = base.justify_content() {
            self.style.justify_content = justify;
        }
        if let Some(align) = base.align_self() {
            self.style.align_self = Some(align);
        }
        if let Some(grow) = base.flex_grow() {
            self.style.flex_grow = grow;
        }
        if let Some(shrink) = base.flex_shrink() {
            self.style.flex_shrink = shrink;
        }
        if let Some([x, y]) = base.overflow() {
            self.style.overflow.x = x;
            self.style.overflow.y = y;
        }
        if let Some(n) = base.grid_columns() {
            use apex::layout::style_helpers::{fr, repeat};
            let tracks = vec![fr(1.0); n.min(12) as usize];
            self.style.grid_template_columns = vec![repeat(n.min(12), tracks)];
        }
        if let Some(n) = base.grid_rows() {
            use apex::layout::style_helpers::{fr, repeat};
            let tracks = vec![fr(1.0); n.min(12) as usize];
            self.style.grid_template_rows = vec![repeat(n.min(12), tracks)];
        }
        if let Some(count) = base.column_span() {
            use apex::layout::style_helpers::span;
            self.style.grid_column = span(count);
        }
        if let Some(count) = base.row_span() {
            use apex::layout::style_helpers::span;
            self.style.grid_row = span(count);
        }
        // 排版工具类：对齐、大小写、截断、行高、字距、装饰、斜体。
        if let Some(align) = base.text_align() {
            // 四态对齐交给 TextStyle；`center_text` 只保留给旧的居中通道。
            self.alignment = Some(match align {
                crate::components::css::TextAlignKind::Left => apex::text::LineAlignment::Start,
                crate::components::css::TextAlignKind::Center => apex::text::LineAlignment::Center,
                crate::components::css::TextAlignKind::Right => apex::text::LineAlignment::End,
                crate::components::css::TextAlignKind::Justify => {
                    apex::text::LineAlignment::Justify
                }
            });
            self.paint.center_text = matches!(align, crate::components::css::TextAlignKind::Center);
        }
        if let Some(transform) = base.text_transform() {
            self.paint.text_transform = match transform {
                crate::components::css::TextTransformKind::Uppercase => {
                    crate::components::TextTransform::Uppercase
                }
                crate::components::css::TextTransformKind::Lowercase => {
                    crate::components::TextTransform::Lowercase
                }
                crate::components::css::TextTransformKind::Capitalize => {
                    crate::components::TextTransform::Capitalize
                }
                crate::components::css::TextTransformKind::None => {
                    crate::components::TextTransform::None
                }
            };
        }
        if let Some(mult) = base.leading() {
            self.line_height = TextLineHeight::relative(mult);
        }
        // 过渡配置与目标值：目标取自本次解析出的静态视觉属性。实际插值由
        // `Ui::advance_transitions` 在每帧推进。
        //
        // 位移目标只用**像素**部分：`components` 需要元素实际尺寸才能解析分数位移，
        // 而类名解析阶段还没有布局结果。分数位移在过渡期间按 0 处理，是明确记录的限制。
        if base.transition().has_transition() {
            self.paint.transition = Some(base.transition());
            self.paint.transition_opacity = base.opacity().unwrap_or(1.0);
            let (translate, scale) = base.transform().pixel_components();
            self.paint.transition_translate = translate;
            self.paint.transition_scale = scale;
            self.paint.transition_background = match base.background_fill() {
                Some(apex::scene::Fill::Solid(color)) => Some(color),
                _ => None,
            };
            if let Some(color) = base.foreground() {
                self.paint.transition_foreground = color;
            }
            self.paint.transition_border = None;
        }
        if base.truncate() {
            self.truncate = true;
        }
        if let Some(clamp) = base.line_clamp() {
            // `line-clamp-0` 是 `line-clamp-none` 的编码，表示取消限制。
            self.line_clamp = (clamp > 0).then_some(clamp);
        }
        if let Some(px) = base.tracking() {
            self.paint.letter_spacing = px;
        }
        if let Some(decoration) = base.decoration() {
            self.paint.text_decoration = match decoration {
                crate::components::css::DecorationKind::Underline => {
                    crate::components::TextDecoration::Underline
                }
                crate::components::css::DecorationKind::LineThrough => {
                    crate::components::TextDecoration::LineThrough
                }
                crate::components::css::DecorationKind::NoUnderline => {
                    crate::components::TextDecoration::None
                }
            };
        }
        if let Some(italic) = base.italic() {
            self.italic = italic;
        }
        self.classes = Some(rc);
        self
    }

    /// Sets an explicit layout flow direction (`Ltr` or `Rtl`) inherited by all descendant nodes
    /// that do not declare their own direction override.
    pub fn direction(mut self, direction: Direction) -> Self {
        self.explicit_direction = Some(direction);
        self.style.direction = match direction {
            Direction::Ltr => apex::layout::style::Direction::Ltr,
            Direction::Rtl => apex::layout::style::Direction::Rtl,
        };
        self
    }

    /// Enables or disables rendering a proportional vertical scrollbar overlay on a [`Role::Scroll`] viewport.
    pub const fn scrollbar(mut self, visible: bool) -> Self {
        self.show_scrollbar = visible;
        self
    }

    /// Enables or disables keyboard focus and arrow/page scrolling on a [`Role::Scroll`] viewport.
    pub const fn keyboard_scroll(mut self, enabled: bool) -> Self {
        self.keyboard_scroll = enabled;
        self
    }

    /// Assigns an identity unique among siblings so state survives reordering.
    pub fn key(mut self, key: impl Into<Rc<str>>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Overrides the semantic accessibility [`Role`] exposed to platform assistive technologies.
    pub const fn with_role(mut self, role: Role) -> Self {
        self.role = role;
        self
    }

    /// Installs resources or child effects when this element receives a new identity.
    /// Register teardown using the supplied owner; reordering does not run this again.
    pub fn on_mount(mut self, mount: impl FnOnce(&Owner) + 'static) -> Self {
        self.on_mount = Some(Box::new(mount));
        self
    }

    /// Uses a low-emphasis button surface with an optional selected state.
    pub const fn quiet_button(mut self, selected: bool) -> Self {
        self.paint.quiet_button = Some(QuietButton::Standard(selected));
        self
    }

    pub(crate) const fn sidebar_button(mut self, selected: bool) -> Self {
        self.paint.quiet_button = Some(QuietButton::Sidebar(selected));
        self
    }

    /// Sets the control's disabled state.
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the native mouse cursor over this subtree unless a descendant overrides it.
    pub const fn cursor(mut self, cursor: CursorStyle) -> Self {
        self.cursor = Some(cursor);
        self
    }

    /// Replaces the underlying Taffy layout style.
    pub fn layout(mut self, style: Style) -> Self {
        self.style = style;
        self
    }

    /// Applies a typed style transformation, such as one built with [`crate::components::style!`].
    pub fn styled(self, style: impl FnOnce(Self) -> Self) -> Self {
        style(self)
    }

    /// Controls flex shrink when the parent is smaller than its contents (zero keeps the size).
    pub const fn flex_shrink(mut self, factor: f32) -> Self {
        if factor.is_finite() && factor >= 0.0 {
            self.style.flex_shrink = factor;
        }
        self
    }

    /// Sets the desired width in logical pixels.
    pub fn width(mut self, width: f32) -> Self {
        self.style.size.width = length(positive(width));
        self
    }

    /// Sets the desired height in logical pixels.
    pub fn height(mut self, height: f32) -> Self {
        self.style.size.height = length(positive(height));
        self
    }

    /// 设置绝对/相对定位的左上偏移坐标 `(left, top)`（逻辑像素）。
    pub fn inset_xy(mut self, left: f32, top: f32) -> Self {
        if left.is_finite() {
            self.style.inset.left = length(left);
        }
        if top.is_finite() {
            self.style.inset.top = length(top);
        }
        self
    }

    /// 按优先级设置容器过窄时的收缩权重（`0` = 永不收缩，`1..=255` 数值越大越优先收缩，`cpui.core-widgets.layout-shrink-priority`）。
    pub fn shrink_priority(mut self, priority: u8) -> Self {
        self.style.flex_shrink = f32::from(priority);
        self
    }

    /// 声明式条件区域（`nsh.reactive.dynamic`）：条件为真时构建子视图，否则返回零尺寸占位容器。
    pub fn show(visible: bool, then: impl FnOnce() -> Self) -> Self {
        if visible { then() } else { Self::column([]) }
    }

    /// 声明式动态重建区域（`nsh.reactive.dynamic`）：将细粒度响应式读取隔离在局部组件作用域内。
    pub fn dynamic(build: impl Fn() -> Self + 'static) -> Self {
        Self::component(move |_cx| build())
    }

    /// 声明式键控迭代列表（`nsh.reactive.dynamic`）：自动为每个渲染项绑定稳定 `key` 以复用保留节点。
    pub fn for_each_keyed<T>(
        items: impl IntoIterator<Item = T>,
        key_fn: impl Fn(&T) -> String,
        render: impl Fn(&T) -> Self,
    ) -> Self {
        let children: Vec<Self> = items
            .into_iter()
            .map(|item| {
                let key = key_fn(&item);
                render(&item).key(key)
            })
            .collect();
        Self::column(children)
    }

    /// 设为 sticky 元素：在滚动容器内向上滚动时贴住距顶部 `inset` 的位置。
    ///
    /// 只记录约束；实际平移由布局后调用
    /// [`crate::components::sticky_translation`] 结合滚动位置计算（Taffy 明确把 sticky 偏移留给调用方）。
    pub fn sticky_top(mut self, inset: f32) -> Self {
        self.style.position = apex::layout::style::Position::Sticky;
        self.pending_sticky = Some(crate::components::StickyAxis::new(inset));
        self
    }

    /// 当前 sticky 约束（若设置了 [`Self::sticky_top`]）。
    #[must_use]
    pub const fn sticky_axis(&self) -> Option<crate::components::StickyAxis> {
        self.pending_sticky
    }

    /// 设置宽高比（`width / height`），对应 CSS `aspect-ratio`。
    ///
    /// Taffy 用宽高比计算「已知一边时另一边」；非有限值或非正值会被忽略，
    /// 因为 0 与负数在布局上没有意义，静默忽略比产生 NaN 尺寸更安全。
    pub fn aspect_ratio(mut self, ratio: f32) -> Self {
        if ratio.is_finite() && ratio > 0.0 {
            self.style.aspect_ratio = Some(ratio);
        }
        self
    }

    /// Sets padding on all sides in logical pixels.
    pub fn padding(mut self, padding: f32) -> Self {
        let padding = LengthPercentage::length(positive(padding));
        self.style.padding.left = padding;
        self.style.padding.top = padding;
        self.style.padding.right = padding;
        self.style.padding.bottom = padding;
        self.paint.inline_overrides |= TW_OVERRIDE_PADDING;
        self
    }

    /// Sets row and column gaps in logical pixels.
    pub fn gap(mut self, gap: f32) -> Self {
        let gap = LengthPercentage::length(positive(gap));
        self.style.gap = Size {
            width: gap,
            height: gap,
        };
        self.paint.inline_overrides |= TW_OVERRIDE_GAP;
        self
    }

    /// Sets a solid background without affecting layout.
    pub const fn background(mut self, color: Rgba) -> Self {
        self.paint.material = None;
        self.paint.background = Some(ColorSource::Literal(color));
        self.paint.inline_overrides |= TW_OVERRIDE_BG;
        self
    }

    /// Sets the node's text color without affecting layout.
    pub const fn foreground(mut self, color: Rgba) -> Self {
        self.paint.foreground = Some(ColorSource::Literal(color));
        self.paint.inline_overrides |= TW_OVERRIDE_FG;
        self
    }

    /// Paints the background with a token from the nearest theme.
    pub const fn background_token(mut self, token: ColorToken) -> Self {
        self.paint.material = None;
        self.paint.background = Some(ColorSource::Token(token));
        self
    }

    /// Paints a themed backdrop without changing layout. Replaces any background.
    pub const fn material(mut self, material: Material) -> Self {
        self.paint.background = None;
        self.paint.material = Some(material);
        self
    }

    /// Paints text with a token from the nearest theme.
    pub const fn foreground_token(mut self, token: ColorToken) -> Self {
        self.paint.foreground = Some(ColorSource::Token(token));
        self
    }

    /// Sets the palette for this element and descendants without another theme.
    pub const fn theme(mut self, theme: Theme) -> Self {
        self.theme = Some(theme);
        self
    }

    /// Sets the background corner radius without affecting layout.
    pub fn radius(mut self, radius: f32) -> Self {
        self.paint.radius = positive(radius);
        self.paint.inline_overrides |= TW_OVERRIDE_RADIUS;
        self
    }

    /// Assigns a Token V3 elevation tier (`0..=4`), emitting a real analytical SDF [`apex::scene::ShadowQuad`].
    pub const fn elevation(mut self, level: u8) -> Self {
        self.paint.elevation = Some(if level > 4 { 4 } else { level });
        self
    }

    /// Replaces authored box shadows with a single analytic outer shadow.
    pub fn shadow(mut self, spec: ShadowSpec) -> Self {
        self.paint.shadow = Some(ShadowStyle::Single(BoxShadow::Outset(spec)));
        self
    }

    /// Replaces authored box shadows with a single analytic inner shadow.
    pub fn inset_shadow(mut self, spec: ShadowSpec) -> Self {
        self.paint.shadow = Some(ShadowStyle::Single(BoxShadow::Inset(spec)));
        self
    }

    /// Replaces authored box shadows. The first entry of each kind is painted on top of
    /// subsequent entries of that kind. An empty stack suppresses token elevation.
    pub fn box_shadows(mut self, shadows: impl Into<Rc<[BoxShadow]>>) -> Self {
        self.paint.shadow = Some(ShadowStyle::Stack(shadows.into()));
        self
    }

    /// Moves a [`Self::browser_button`] by logical `[dx, dy]` while the primary pointer
    /// or Space is held, hiding its outer shadow. The resting layout is unchanged.
    /// A zero displacement resets the effect; non-finite displacements are ignored.
    pub fn press_travel(mut self, displacement: [f32; 2]) -> Self {
        if displacement.into_iter().all(f32::is_finite) {
            self.paint.press_travel = displacement;
        }
        self
    }

    /// Draws a theme-token border / ring outline (`ring-1`, `ring-2`, card 1px stroke) around the box.
    pub fn ring_token(mut self, token: ColorToken, width: f32) -> Self {
        let w = positive(width);
        self.paint.ring = (w > 0.0).then_some((ColorSource::Token(token), w));
        self
    }

    /// Sets group opacity (`0.0..=1.0`) inherited by this node and its descendants via [`LayerSpec`].
    pub fn opacity(mut self, opacity: f32) -> Self {
        let prev = self.paint.layer_spec.unwrap_or_default();
        self.paint.layer_spec = Some(prev.with_opacity(opacity));
        self
    }

    /// Sets Porter-Duff / W3C [`BlendMode`] compositing via [`LayerSpec`].
    pub fn blend_mode(mut self, mode: BlendMode) -> Self {
        let prev = self.paint.layer_spec.unwrap_or_default();
        self.paint.layer_spec = Some(prev.with_blend(mode));
        self
    }

    /// Sets backdrop blur radius (`0..=32` logical px) executed via Dual-Kawase GPU / box CPU blur.
    pub fn backdrop_blur(mut self, radius: f32) -> Self {
        let prev = self.paint.layer_spec.unwrap_or_default();
        self.paint.layer_spec = Some(prev.with_backdrop_blur(positive(radius)));
        self
    }

    /// Clips the element's contents (including descendants) to its border box.
    pub const fn clip(mut self, enabled: bool) -> Self {
        self.paint.clip = enabled;
        self
    }

    /// Disables physical-pixel edge snapping for this element and its descendants during geometry
    /// projection so fractional DPI scales (such as 125% or 150%) preserve exact logical coordinates.
    pub const fn subpixel_layout(mut self, enabled: bool) -> Self {
        self.paint.subpixel_layout = enabled;
        self
    }

    /// Selects a CSS-style comma-separated list of font families for this node.
    pub fn font_family(mut self, family: impl Into<Rc<str>>) -> Self {
        self.font_family = Some(family.into());
        self
    }

    /// Sets an underline or strike-through without affecting text measurement.
    pub const fn text_decoration(mut self, decoration: crate::components::TextDecoration) -> Self {
        self.paint.text_decoration = decoration;
        self
    }

    /// Paints a crisp shadow behind the label glyphs at logical `[dx, dy]`, without
    /// changing measurement. Non-finite offsets are ignored.
    pub fn text_shadow(mut self, offset: [f32; 2], color: Rgba) -> Self {
        // shortcut: a single unblurred glyph shadow; add a mask filter for blurred shadows.
        if offset.into_iter().all(f32::is_finite) {
            self.paint.text_shadow = Some((offset, color));
        }
        self
    }

    /// Aligns digits in changing readouts when the font supports tabular numerals.
    pub const fn tabular_numbers(mut self, enabled: bool) -> Self {
        self.tabular_numbers = enabled;
        self
    }

    /// Sets the font size in logical pixels. The shaping backend accepts `0.5..=128.0`.
    pub const fn font_size(mut self, size: f32) -> Self {
        self.font_size = size;
        self
    }

    /// Selects the font weight for shaping and painting, clamped to `1..=1000`.
    pub fn font_weight(mut self, weight: u16) -> Self {
        self.font_weight = weight.clamp(1, 1000);
        self
    }

    /// Sets the measured and painted line-box height without scaling the glyphs.
    pub const fn line_height(mut self, height: TextLineHeight) -> Self {
        self.line_height = height;
        self
    }

    /// Requests italic text in both layout measurement and painting.
    pub const fn italic(mut self, enabled: bool) -> Self {
        self.italic = enabled;
        self
    }
}

fn positive(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

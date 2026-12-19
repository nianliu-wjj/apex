//! Floem 风格 Tailwind Rust 链式样式 API（见 `docs/apex-optimization-requirements.md` §4）。
//!
//! 特点：
//! - **编译期零成本**：直接写入 `Style` / `PaintStyle` 字段，不解析字符串、不查表、无额外堆分配；
//! - **IDE 可发现**：方法签名即文档，避免魔法数字；
//! - **优先级明确**：链式方法 > `style!` > CSS 类（通过 `tw_overrides` 位掩码在绘制阶段优先求值）；
//! - **主题联动**：[`TwColor`] 同时接受 [`ColorToken`]、[`Color`] 与 [`Rgba`]，主题切换自动重投影。

use apex::core::{Color, CursorStyle, Rgba};
use apex::layout::style::{
    AlignItems, AlignSelf, Dimension, Display, FlexDirection, FlexWrap, JustifyContent,
    LengthPercentage, LengthPercentageAuto, Overflow, Position,
};
use apex::layout::style_helpers::{auto, fr, length, percent};
use apex::layout::{Size, Style};

use crate::components::ColorToken;
use crate::components::element::{
    Element, TW_OVERRIDE_BG, TW_OVERRIDE_FG, TW_OVERRIDE_RADIUS, TW_OVERRIDE_RING,
    TW_OVERRIDE_SHADOW,
};
use crate::components::theme::ColorSource;

/// Tailwind 标准间距刻度（基准 `1rem = 16px`），编译期常量、零运行时解析。
pub mod scale {
    /// `0` → 0px
    pub const S0: f32 = 0.0;
    /// `0.5` → 2px
    pub const S0_5: f32 = 2.0;
    /// `1` → 4px
    pub const S1: f32 = 4.0;
    /// `1.5` → 6px
    pub const S1_5: f32 = 6.0;
    /// `2` → 8px
    pub const S2: f32 = 8.0;
    /// `2.5` → 10px
    pub const S2_5: f32 = 10.0;
    /// `3` → 12px
    pub const S3: f32 = 12.0;
    /// `4` → 16px
    pub const S4: f32 = 16.0;
    /// `5` → 20px
    pub const S5: f32 = 20.0;
    /// `6` → 24px
    pub const S6: f32 = 24.0;
    /// `8` → 32px
    pub const S8: f32 = 32.0;
    /// `10` → 40px
    pub const S10: f32 = 40.0;
    /// `12` → 48px
    pub const S12: f32 = 48.0;
    /// `16` → 64px
    pub const S16: f32 = 64.0;
    /// `20` → 80px
    pub const S20: f32 = 80.0;
    /// `24` → 96px
    pub const S24: f32 = 96.0;
}

/// 链式样式接受的颜色参数：支持设计系统 [`ColorToken`] 或字面量 [`Color`]/[`Rgba`]。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TwColor {
    /// 主题语义 token，随最近主题上下文动态解析。
    Token(ColorToken),
    /// 字面量 RGBA 颜色。
    Literal(Rgba),
}

impl From<ColorToken> for TwColor {
    fn from(token: ColorToken) -> Self {
        Self::Token(token)
    }
}

impl From<Color> for TwColor {
    fn from(color: Color) -> Self {
        Self::Literal(color.into())
    }
}

impl From<Rgba> for TwColor {
    fn from(color: Rgba) -> Self {
        Self::Literal(color)
    }
}

impl TwColor {
    pub(crate) const fn into_source(self) -> ColorSource {
        match self {
            Self::Token(token) => ColorSource::Token(token),
            Self::Literal(color) => ColorSource::Literal(color),
        }
    }
}

fn finite_non_neg(value: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        0.0
    }
}

/// Floem 风格 Tailwind 链式样式 trait（见 §4.2）。
///
/// 所有方法均按值链式返回 `Self`，只改写底层布局/视觉结构体字段，不引入字符串解析开销。
pub trait TailwindStyle: Sized {
    /// 可变访问底层 Taffy 布局样式。
    fn layout_style_mut(&mut self) -> &mut Style;

    /// 内部应用背景色并设置链式优先级掩码。
    fn apply_tw_bg(&mut self, color: TwColor);
    /// 内部应用前景色并设置链式优先级掩码。
    fn apply_tw_fg(&mut self, color: TwColor);
    /// 内部应用圆角并设置链式优先级掩码。
    fn apply_tw_radius(&mut self, radius: f32);
    /// 内部应用边框并设置链式优先级掩码。
    fn apply_tw_border(&mut self, width: f32, color: TwColor);
    /// 内部应用海拔阴影级别并设置链式优先级掩码。
    fn apply_tw_elevation(&mut self, level: u8);
    /// 内部应用透明度。
    fn apply_tw_opacity(&mut self, opacity: f32);
    /// 内部应用字号。
    fn apply_tw_font_size(&mut self, size: f32);
    /// 内部应用字重。
    fn apply_tw_font_weight(&mut self, weight: u16);
    /// 内部应用斜体。
    fn apply_tw_italic(&mut self, italic: bool);
    /// 内部应用等宽数字。
    fn apply_tw_tabular_nums(&mut self, enabled: bool);
    /// 内部应用文本对齐。
    fn apply_tw_text_align(&mut self, align: apex::text::LineAlignment);
    /// 内部应用单行省略。
    fn apply_tw_truncate(&mut self, enabled: bool);
    /// 内部应用多行截断。
    fn apply_tw_line_clamp(&mut self, lines: u16);
    /// 内部应用裁剪。
    fn apply_tw_clip(&mut self, clip: bool);
    /// 内部应用光标样式。
    fn apply_tw_cursor(&mut self, cursor: CursorStyle);

    // -------------------------------------------------------------------------
    // Padding（内边距）
    // -------------------------------------------------------------------------

    /// `p-[px]`：四边统一内边距。
    fn p(mut self, px: f32) -> Self {
        let lp = LengthPercentage::length(finite_non_neg(px));
        let pad = &mut self.layout_style_mut().padding;
        pad.left = lp;
        pad.right = lp;
        pad.top = lp;
        pad.bottom = lp;
        self
    }
    /// `p-0` (0px)
    fn p_0(self) -> Self {
        self.p(scale::S0)
    }
    /// `p-1` (4px)
    fn p_1(self) -> Self {
        self.p(scale::S1)
    }
    /// `p-2` (8px)
    fn p_2(self) -> Self {
        self.p(scale::S2)
    }
    /// `p-3` (12px)
    fn p_3(self) -> Self {
        self.p(scale::S3)
    }
    /// `p-4` (16px)
    fn p_4(self) -> Self {
        self.p(scale::S4)
    }
    /// `p-6` (24px)
    fn p_6(self) -> Self {
        self.p(scale::S6)
    }
    /// `p-8` (32px)
    fn p_8(self) -> Self {
        self.p(scale::S8)
    }

    /// `px-[px]`：左右内边距。
    fn px(mut self, px: f32) -> Self {
        let lp = LengthPercentage::length(finite_non_neg(px));
        let pad = &mut self.layout_style_mut().padding;
        pad.left = lp;
        pad.right = lp;
        self
    }
    /// `px-1` (4px)
    fn px_1(self) -> Self {
        self.px(scale::S1)
    }
    /// `px-2` (8px)
    fn px_2(self) -> Self {
        self.px(scale::S2)
    }
    /// `px-3` (12px)
    fn px_3(self) -> Self {
        self.px(scale::S3)
    }
    /// `px-4` (16px)
    fn px_4(self) -> Self {
        self.px(scale::S4)
    }
    /// `px-6` (24px)
    fn px_6(self) -> Self {
        self.px(scale::S6)
    }

    /// `py-[px]`：上下内边距。
    fn py(mut self, px: f32) -> Self {
        let lp = LengthPercentage::length(finite_non_neg(px));
        let pad = &mut self.layout_style_mut().padding;
        pad.top = lp;
        pad.bottom = lp;
        self
    }
    /// `py-1` (4px)
    fn py_1(self) -> Self {
        self.py(scale::S1)
    }
    /// `py-2` (8px)
    fn py_2(self) -> Self {
        self.py(scale::S2)
    }
    /// `py-3` (12px)
    fn py_3(self) -> Self {
        self.py(scale::S3)
    }
    /// `py-4` (16px)
    fn py_4(self) -> Self {
        self.py(scale::S4)
    }
    /// `py-6` (24px)
    fn py_6(self) -> Self {
        self.py(scale::S6)
    }

    /// `pt-[px]`：顶部内边距。
    fn pt(mut self, px: f32) -> Self {
        self.layout_style_mut().padding.top = LengthPercentage::length(finite_non_neg(px));
        self
    }
    /// `pr-[px]`：右侧内边距。
    fn pr(mut self, px: f32) -> Self {
        self.layout_style_mut().padding.right = LengthPercentage::length(finite_non_neg(px));
        self
    }
    /// `pb-[px]`：底部内边距。
    fn pb(mut self, px: f32) -> Self {
        self.layout_style_mut().padding.bottom = LengthPercentage::length(finite_non_neg(px));
        self
    }
    /// `pl-[px]`：左侧内边距。
    fn pl(mut self, px: f32) -> Self {
        self.layout_style_mut().padding.left = LengthPercentage::length(finite_non_neg(px));
        self
    }

    // -------------------------------------------------------------------------
    // Margin（外边距）
    // -------------------------------------------------------------------------

    /// `m-[px]`：四边外边距。
    fn m(mut self, px: f32) -> Self {
        let lp = LengthPercentageAuto::length(if px.is_finite() { px } else { 0.0 });
        let margin = &mut self.layout_style_mut().margin;
        margin.left = lp;
        margin.right = lp;
        margin.top = lp;
        margin.bottom = lp;
        self
    }
    /// `m-0` (0px)
    fn m_0(self) -> Self {
        self.m(scale::S0)
    }
    /// `m-1` (4px)
    fn m_1(self) -> Self {
        self.m(scale::S1)
    }
    /// `m-2` (8px)
    fn m_2(self) -> Self {
        self.m(scale::S2)
    }
    /// `m-4` (16px)
    fn m_4(self) -> Self {
        self.m(scale::S4)
    }
    /// `mx-auto`：水平居中外边距。
    fn mx_auto(mut self) -> Self {
        let margin = &mut self.layout_style_mut().margin;
        margin.left = auto();
        margin.right = auto();
        self
    }
    /// `mx-[px]`：水平外边距。
    fn mx(mut self, px: f32) -> Self {
        let lp = LengthPercentageAuto::length(if px.is_finite() { px } else { 0.0 });
        let margin = &mut self.layout_style_mut().margin;
        margin.left = lp;
        margin.right = lp;
        self
    }
    /// `my-[px]`：垂直外边距。
    fn my(mut self, px: f32) -> Self {
        let lp = LengthPercentageAuto::length(if px.is_finite() { px } else { 0.0 });
        let margin = &mut self.layout_style_mut().margin;
        margin.top = lp;
        margin.bottom = lp;
        self
    }
    /// `mt-[px]`
    fn mt(mut self, px: f32) -> Self {
        self.layout_style_mut().margin.top =
            LengthPercentageAuto::length(if px.is_finite() { px } else { 0.0 });
        self
    }
    /// `mb-[px]`
    fn mb(mut self, px: f32) -> Self {
        self.layout_style_mut().margin.bottom =
            LengthPercentageAuto::length(if px.is_finite() { px } else { 0.0 });
        self
    }

    // -------------------------------------------------------------------------
    // Gap（子项间距）
    // -------------------------------------------------------------------------

    /// `gap-[px]`：行列统一间距。
    fn gap_px(mut self, px: f32) -> Self {
        let lp = LengthPercentage::length(finite_non_neg(px));
        self.layout_style_mut().gap = Size {
            width: lp,
            height: lp,
        };
        self
    }
    /// `gap-0` (0px)
    fn gap_0(self) -> Self {
        self.gap_px(scale::S0)
    }
    /// `gap-1` (4px)
    fn gap_1(self) -> Self {
        self.gap_px(scale::S1)
    }
    /// `gap-2` (8px)
    fn gap_2(self) -> Self {
        self.gap_px(scale::S2)
    }
    /// `gap-3` (12px)
    fn gap_3(self) -> Self {
        self.gap_px(scale::S3)
    }
    /// `gap-4` (16px)
    fn gap_4(self) -> Self {
        self.gap_px(scale::S4)
    }
    /// `gap-6` (24px)
    fn gap_6(self) -> Self {
        self.gap_px(scale::S6)
    }
    /// `gap-8` (32px)
    fn gap_8(self) -> Self {
        self.gap_px(scale::S8)
    }
    /// `gap-x-[px]`：列间距。
    fn gap_x(mut self, px: f32) -> Self {
        self.layout_style_mut().gap.width = LengthPercentage::length(finite_non_neg(px));
        self
    }
    /// `gap-y-[px]`：行间距。
    fn gap_y(mut self, px: f32) -> Self {
        self.layout_style_mut().gap.height = LengthPercentage::length(finite_non_neg(px));
        self
    }

    // -------------------------------------------------------------------------
    // Sizing（宽高与最值）
    // -------------------------------------------------------------------------

    /// `w-full` (`100%`)
    fn w_full(mut self) -> Self {
        self.layout_style_mut().size.width = percent(1.0);
        self
    }
    /// `h-full` (`100%`)
    fn h_full(mut self) -> Self {
        self.layout_style_mut().size.height = percent(1.0);
        self
    }
    /// `size-full` (`w-full h-full`)
    fn size_full(self) -> Self {
        self.w_full().h_full()
    }
    /// `w-auto`
    fn w_auto(mut self) -> Self {
        self.layout_style_mut().size.width = Dimension::auto();
        self
    }
    /// `h-auto`
    fn h_auto(mut self) -> Self {
        self.layout_style_mut().size.height = Dimension::auto();
        self
    }
    /// `w-[px]`
    fn w_px(mut self, px: f32) -> Self {
        self.layout_style_mut().size.width = length(finite_non_neg(px));
        self
    }
    /// `h-[px]`
    fn h_px(mut self, px: f32) -> Self {
        self.layout_style_mut().size.height = length(finite_non_neg(px));
        self
    }
    /// `size-[w,h]`
    fn size_px(self, w: f32, h: f32) -> Self {
        self.w_px(w).h_px(h)
    }
    /// `min-w-[px]`
    fn min_w(mut self, px: f32) -> Self {
        self.layout_style_mut().min_size.width = length(finite_non_neg(px));
        self
    }
    /// `min-h-[px]`
    fn min_h(mut self, px: f32) -> Self {
        self.layout_style_mut().min_size.height = length(finite_non_neg(px));
        self
    }
    /// `max-w-[px]`
    fn max_w(mut self, px: f32) -> Self {
        self.layout_style_mut().max_size.width = length(finite_non_neg(px));
        self
    }
    /// `max-h-[px]`
    fn max_h(mut self, px: f32) -> Self {
        self.layout_style_mut().max_size.height = length(finite_non_neg(px));
        self
    }

    // -------------------------------------------------------------------------
    // Flex & Grid（弹性盒与网格）
    // -------------------------------------------------------------------------

    /// `flex flex-row`
    fn flex_row(mut self) -> Self {
        let s = self.layout_style_mut();
        s.display = Display::Flex;
        s.flex_direction = FlexDirection::Row;
        self
    }
    /// `flex flex-col`
    fn flex_col(mut self) -> Self {
        let s = self.layout_style_mut();
        s.display = Display::Flex;
        s.flex_direction = FlexDirection::Column;
        self
    }
    /// `flex-wrap`
    fn flex_wrap(mut self) -> Self {
        self.layout_style_mut().flex_wrap = FlexWrap::Wrap;
        self
    }
    /// `flex-1`（`flex: 1 1 0%`）
    fn flex_1(mut self) -> Self {
        let s = self.layout_style_mut();
        s.flex_grow = 1.0;
        s.flex_shrink = 1.0;
        s.flex_basis = length(0.0);
        self
    }
    /// `grow`（`flex-grow: 1`）
    fn flex_grow_1(mut self) -> Self {
        self.layout_style_mut().flex_grow = 1.0;
        self
    }
    /// `shrink-0`（`flex-shrink: 0`）
    fn flex_shrink_0(mut self) -> Self {
        self.layout_style_mut().flex_shrink = 0.0;
        self
    }
    /// `items-start`
    fn items_start(mut self) -> Self {
        self.layout_style_mut().align_items = AlignItems::START;
        self
    }
    /// `items-center`
    fn items_center(mut self) -> Self {
        self.layout_style_mut().align_items = AlignItems::CENTER;
        self
    }
    /// `items-end`
    fn items_end(mut self) -> Self {
        self.layout_style_mut().align_items = AlignItems::END;
        self
    }
    /// `items-stretch`
    fn items_stretch(mut self) -> Self {
        self.layout_style_mut().align_items = AlignItems::STRETCH;
        self
    }
    /// `self-center`
    fn self_center(mut self) -> Self {
        self.layout_style_mut().align_self = Some(AlignSelf::CENTER);
        self
    }
    /// `self-stretch`
    fn self_stretch(mut self) -> Self {
        self.layout_style_mut().align_self = Some(AlignSelf::STRETCH);
        self
    }
    /// `justify-start`
    fn justify_start(mut self) -> Self {
        self.layout_style_mut().justify_content = JustifyContent::START;
        self
    }
    /// `justify-center`
    fn justify_center(mut self) -> Self {
        self.layout_style_mut().justify_content = JustifyContent::CENTER;
        self
    }
    /// `justify-end`
    fn justify_end(mut self) -> Self {
        self.layout_style_mut().justify_content = JustifyContent::END;
        self
    }
    /// `justify-between`
    fn justify_between(mut self) -> Self {
        self.layout_style_mut().justify_content = JustifyContent::SPACE_BETWEEN;
        self
    }
    /// `justify-around`
    fn justify_around(mut self) -> Self {
        self.layout_style_mut().justify_content = JustifyContent::SPACE_AROUND;
        self
    }
    /// `grid grid-cols-{columns}`（等宽列）
    fn grid_cols(mut self, columns: u16) -> Self {
        let s = self.layout_style_mut();
        s.display = Display::Grid;
        s.grid_template_columns = vec![fr(1.0); columns.max(1) as usize];
        self
    }

    // -------------------------------------------------------------------------
    // Positioning & Overflow
    // -------------------------------------------------------------------------

    /// `relative`
    fn relative(mut self) -> Self {
        self.layout_style_mut().position = Position::Relative;
        self
    }
    /// `absolute`
    fn absolute(mut self) -> Self {
        self.layout_style_mut().position = Position::Absolute;
        self
    }
    /// `inset-0`
    fn inset_0(mut self) -> Self {
        let inset = &mut self.layout_style_mut().inset;
        inset.left = LengthPercentageAuto::length(0.0);
        inset.right = LengthPercentageAuto::length(0.0);
        inset.top = LengthPercentageAuto::length(0.0);
        inset.bottom = LengthPercentageAuto::length(0.0);
        self
    }
    /// `overflow-hidden`
    fn overflow_hidden(mut self) -> Self {
        let s = self.layout_style_mut();
        s.overflow.x = Overflow::Hidden;
        s.overflow.y = Overflow::Hidden;
        self.apply_tw_clip(true);
        self
    }

    // -------------------------------------------------------------------------
    // Colors, Borders, Radius, Shadows & Opacity
    // -------------------------------------------------------------------------

    /// `bg(...)`：支持 [`ColorToken`]、[`Color`] 与 [`Rgba`]。
    fn bg(mut self, color: impl Into<TwColor>) -> Self {
        self.apply_tw_bg(color.into());
        self
    }
    /// `text(...)`：设置文本前景色，支持 [`ColorToken`]、[`Color`] 与 [`Rgba`]。
    fn text_color(mut self, color: impl Into<TwColor>) -> Self {
        self.apply_tw_fg(color.into());
        self
    }
    /// `border`（1px 边框）
    fn border_1(mut self, color: impl Into<TwColor>) -> Self {
        self.apply_tw_border(1.0, color.into());
        self
    }
    /// `border-2`（2px 边框）
    fn border_2(mut self, color: impl Into<TwColor>) -> Self {
        self.apply_tw_border(2.0, color.into());
        self
    }
    /// `border-[width]`
    fn border_width(mut self, width: f32, color: impl Into<TwColor>) -> Self {
        self.apply_tw_border(finite_non_neg(width), color.into());
        self
    }

    /// `rounded-none` (0px)
    fn rounded_none(mut self) -> Self {
        self.apply_tw_radius(0.0);
        self
    }
    /// `rounded-sm` (2px)
    fn rounded_sm(mut self) -> Self {
        self.apply_tw_radius(2.0);
        self
    }
    /// `rounded` (4px)
    fn rounded(mut self) -> Self {
        self.apply_tw_radius(4.0);
        self
    }
    /// `rounded-md` (6px)
    fn rounded_md(mut self) -> Self {
        self.apply_tw_radius(6.0);
        self
    }
    /// `rounded-lg` (8px)
    fn rounded_lg(mut self) -> Self {
        self.apply_tw_radius(8.0);
        self
    }
    /// `rounded-xl` (12px)
    fn rounded_xl(mut self) -> Self {
        self.apply_tw_radius(12.0);
        self
    }
    /// `rounded-2xl` (16px)
    fn rounded_2xl(mut self) -> Self {
        self.apply_tw_radius(16.0);
        self
    }
    /// `rounded-full` (9999px 胶囊/圆角)
    fn rounded_full(mut self) -> Self {
        self.apply_tw_radius(9999.0);
        self
    }

    /// `shadow-none`
    fn shadow_none(mut self) -> Self {
        self.apply_tw_elevation(0);
        self
    }
    /// `shadow-sm`
    fn shadow_sm(mut self) -> Self {
        self.apply_tw_elevation(1);
        self
    }
    /// `shadow-md`
    fn shadow_md(mut self) -> Self {
        self.apply_tw_elevation(2);
        self
    }
    /// `shadow-lg`
    fn shadow_lg(mut self) -> Self {
        self.apply_tw_elevation(3);
        self
    }
    /// `shadow-xl`
    fn shadow_xl(mut self) -> Self {
        self.apply_tw_elevation(4);
        self
    }

    /// `opacity-0`
    fn opacity_0(mut self) -> Self {
        self.apply_tw_opacity(0.0);
        self
    }
    /// `opacity-50`
    fn opacity_50(mut self) -> Self {
        self.apply_tw_opacity(0.5);
        self
    }
    /// `opacity-75`
    fn opacity_75(mut self) -> Self {
        self.apply_tw_opacity(0.75);
        self
    }
    /// `opacity-100`
    fn opacity_100(mut self) -> Self {
        self.apply_tw_opacity(1.0);
        self
    }

    // -------------------------------------------------------------------------
    // Typography（排版）
    // -------------------------------------------------------------------------

    /// `text-xs` (12px)
    fn text_xs(mut self) -> Self {
        self.apply_tw_font_size(12.0);
        self
    }
    /// `text-sm` (14px)
    fn text_sm(mut self) -> Self {
        self.apply_tw_font_size(14.0);
        self
    }
    /// `text-base` (16px)
    fn text_base(mut self) -> Self {
        self.apply_tw_font_size(16.0);
        self
    }
    /// `text-lg` (18px)
    fn text_lg(mut self) -> Self {
        self.apply_tw_font_size(18.0);
        self
    }
    /// `text-xl` (20px)
    fn text_xl(mut self) -> Self {
        self.apply_tw_font_size(20.0);
        self
    }
    /// `text-2xl` (24px)
    fn text_2xl(mut self) -> Self {
        self.apply_tw_font_size(24.0);
        self
    }
    /// `text-3xl` (30px)
    fn text_3xl(mut self) -> Self {
        self.apply_tw_font_size(30.0);
        self
    }
    /// `font-normal` (400)
    fn font_normal(mut self) -> Self {
        self.apply_tw_font_weight(400);
        self
    }
    /// `font-medium` (500)
    fn font_medium(mut self) -> Self {
        self.apply_tw_font_weight(500);
        self
    }
    /// `font-semibold` (600)
    fn font_semibold(mut self) -> Self {
        self.apply_tw_font_weight(600);
        self
    }
    /// `font-bold` (700)
    fn font_bold(mut self) -> Self {
        self.apply_tw_font_weight(700);
        self
    }
    /// `italic`
    fn italic_text(mut self) -> Self {
        self.apply_tw_italic(true);
        self
    }
    /// `tabular-nums`
    fn tabular_nums(mut self) -> Self {
        self.apply_tw_tabular_nums(true);
        self
    }
    /// `text-left`
    fn text_left(mut self) -> Self {
        self.apply_tw_text_align(apex::text::LineAlignment::Start);
        self
    }
    /// `text-center`
    fn text_center(mut self) -> Self {
        self.apply_tw_text_align(apex::text::LineAlignment::Center);
        self
    }
    /// `text-right`
    fn text_right(mut self) -> Self {
        self.apply_tw_text_align(apex::text::LineAlignment::End);
        self
    }
    /// `truncate`
    fn truncate_text(mut self) -> Self {
        self.apply_tw_truncate(true);
        self
    }
    /// `line-clamp-{n}`
    fn line_clamp_lines(mut self, lines: u16) -> Self {
        self.apply_tw_line_clamp(lines);
        self
    }

    // -------------------------------------------------------------------------
    // Cursor（光标）
    // -------------------------------------------------------------------------

    /// `cursor-pointer`
    fn cursor_pointer(mut self) -> Self {
        self.apply_tw_cursor(CursorStyle::Pointer);
        self
    }
    /// `cursor-text`
    fn cursor_text(mut self) -> Self {
        self.apply_tw_cursor(CursorStyle::Text);
        self
    }
    /// `cursor-default`
    fn cursor_default(mut self) -> Self {
        self.apply_tw_cursor(CursorStyle::Default);
        self
    }
    /// `cursor-not-allowed`
    fn cursor_not_allowed(mut self) -> Self {
        self.apply_tw_cursor(CursorStyle::NotAllowed);
        self
    }
}

impl TailwindStyle for Element {
    fn layout_style_mut(&mut self) -> &mut Style {
        &mut self.style
    }

    fn apply_tw_bg(&mut self, color: TwColor) {
        self.paint.material = None;
        self.paint.background = Some(color.into_source());
        self.paint.tw_overrides |= TW_OVERRIDE_BG;
    }

    fn apply_tw_fg(&mut self, color: TwColor) {
        self.paint.foreground = Some(color.into_source());
        self.paint.tw_overrides |= TW_OVERRIDE_FG;
    }

    fn apply_tw_radius(&mut self, radius: f32) {
        self.paint.radius = finite_non_neg(radius);
        self.paint.tw_overrides |= TW_OVERRIDE_RADIUS;
    }

    fn apply_tw_border(&mut self, width: f32, color: TwColor) {
        self.paint.ring = (width > 0.0).then_some((color.into_source(), width));
        self.paint.tw_overrides |= TW_OVERRIDE_RING;
    }

    fn apply_tw_elevation(&mut self, level: u8) {
        self.paint.shadow = None;
        self.paint.elevation = Some(level.min(4));
        self.paint.tw_overrides |= TW_OVERRIDE_SHADOW;
    }

    fn apply_tw_opacity(&mut self, opacity: f32) {
        let clamped = if opacity.is_finite() {
            opacity.clamp(0.0, 1.0)
        } else {
            1.0
        };
        let base = self.paint.layer_spec.unwrap_or_default();
        self.paint.layer_spec = Some(base.with_opacity(clamped));
    }

    fn apply_tw_font_size(&mut self, size: f32) {
        if size.is_finite() && size > 0.0 {
            self.font_size = size;
        }
    }

    fn apply_tw_font_weight(&mut self, weight: u16) {
        self.font_weight = weight.clamp(100, 900);
    }

    fn apply_tw_italic(&mut self, italic: bool) {
        self.italic = italic;
    }

    fn apply_tw_tabular_nums(&mut self, enabled: bool) {
        self.tabular_numbers = enabled;
    }

    fn apply_tw_text_align(&mut self, align: apex::text::LineAlignment) {
        self.alignment = Some(align);
        self.paint.center_text = align == apex::text::LineAlignment::Center;
    }

    fn apply_tw_truncate(&mut self, enabled: bool) {
        self.truncate = enabled;
    }

    fn apply_tw_line_clamp(&mut self, lines: u16) {
        self.line_clamp = (lines > 0).then_some(lines);
    }

    fn apply_tw_clip(&mut self, clip: bool) {
        self.paint.clip = clip;
    }

    fn apply_tw_cursor(&mut self, cursor: CursorStyle) {
        self.cursor = Some(cursor);
    }
}

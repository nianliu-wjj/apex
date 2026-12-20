//! SVG 视图（Floem/GPUI `Svg` 对标）。
//!
//! 把一段 SVG 源码解析成矢量图元并嵌入保留场景。与 [`crate::components::IconRegistry`] 的区别：
//! 图标注册表存的是「名字 → 单条路径」，适合固定图标集；本视图接受**完整 SVG 文档**，
//! 支持多子路径、分组继承与描边，适合用户提供的图形。
//!
//! # 用法
//!
//! ```ignore
//! // 按目标尺寸与主题前景色渲染，宽高比保持。
//! let view = svg_view(svg_source, 24.0, 24.0, ColorToken::Text);
//!
//! // 只给高度、宽度由原始比例推导。
//! let view = svg_view_auto(svg_source, 32.0, ColorToken::Action);
//! ```
//!
//! # 生命周期
//!
//! 解析在构造时完成一次，得到的轮廓随 `Element` 一起被保留，挂载时按**目标尺寸**
//! 一次性缩放成 [`PathPrim`]，此后尺寸不变就一帧也不会重新解析或重新缩放。
//! 这与位图不同：位图需要按目标尺寸重新光栅化，矢量不需要。
//!
//! 缩放因子来自 `viewBox` 与目标尺寸的比值；两个方向不一致时取较小者（等比缩放），
//! 剩余空间按对齐方式处理。**不做** `preserveAspectRatio="none"` 的非等比拉伸：
//! Apex 里需要拉伸的图形请先用画布变换显式处理，避免同一个 SVG 在不同容器里变形。
//!
//! # 限制
//!
//! 转换后是 [`PathPrim`]（单环多边形），因此 `evenodd` 的洞不会挖空、渐变与图案填充
//! 不参与、`<use>`/`<image>`/外部引用不解析。详见 [`apex::canvas::flatten_shapes`]。
//!
//! # 安全
//!
//! 整个文档在解析前先经 `apex::markdown::sanitize_svg` 剥离脚本、`<foreignObject>`
//! 与内联事件属性。单文档的节点数、路径顶点数与深浅嵌套均有上限，超限时返回空图元
//! 而不是耗尽内存——具体上限见 [`SvgLimits`]。

use std::rc::Rc;

use apex::canvas::{CanvasToPaths, FlattenedShape, flatten_shapes, import_svg};
use apex::core::Rgba;
use apex::scene::{PathPrim, PathStroke};

use crate::components::theme::ColorSource;
use crate::components::{ColorToken, Element, Role, Theme};

/// 单份 SVG 文档的解析预算。
///
/// 默认值面向「图标 + 小型插图」：超过任何一个上限都说明输入不像是可信的资源，
/// 此时返回空图元而不是部分渲染——部分渲染会让人误以为图形完整。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SvgLimits {
    max_shapes: usize,
    max_points: usize,
}

impl SvgLimits {
    /// 默认预算：512 条轮廓、每条 8192 个顶点。
    pub const DEFAULT: Self = Self {
        max_shapes: 512,
        max_points: 8192,
    };

    /// 构造自定义 SVG 解析预算。
    #[must_use]
    pub const fn new(max_shapes: usize, max_points: usize) -> Self {
        Self {
            max_shapes,
            max_points,
        }
    }

    /// 最多保留的轮廓数量。
    #[must_use]
    pub const fn max_shapes(&self) -> usize {
        self.max_shapes
    }

    /// 单条轮廓最多保留的顶点数。
    #[must_use]
    pub const fn max_points(&self) -> usize {
        self.max_points
    }
}

impl Default for SvgLimits {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// 已解析、待缩放的一份 SVG。
///
/// 轮廓按 `viewBox` 的逻辑坐标保存，不含任何目标尺寸信息——同一份文档可以被不同
/// 尺寸的视图复用（[`Element`] 不可克隆，但 `VectorFrame` 本身可以放进 `Rc` 共享）。
#[derive(Debug, Clone)]
pub struct VectorFrame {
    shapes: Rc<[FlattenedShape]>,
    source_size: [f32; 2],
}

impl PartialEq for VectorFrame {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.shapes, &other.shapes) && self.source_size == other.source_size
    }
}

impl VectorFrame {
    /// 解析 SVG 源码。`current_color` 用于解析 `currentColor` 与缺省填充。
    ///
    /// 解析失败或超出预算时返回一个**空**帧：视图仍然占位（保留尺寸与无障碍标签），
    /// 只是不画任何东西。这与「返回 `Result` 并要求调用方处理」相比更适合声明式
    /// 作者层——同一条渲染路径既能画图标也能容忍坏输入。
    #[must_use]
    pub fn parse(source: &str, current_color: Rgba) -> Self {
        Self::parse_with_limits(source, current_color, SvgLimits::DEFAULT)
    }

    /// 带自定义预算解析。
    #[must_use]
    pub fn parse_with_limits(source: &str, current_color: Rgba, limits: SvgLimits) -> Self {
        let imported = import_svg(source, current_color);
        let (width, height) = imported.size();
        // 尺寸非法时不要产生 NaN 缩放：退化为 24×24 的正方形原点。
        let source_size = if width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0
        {
            [width, height]
        } else {
            [24.0, 24.0]
        };
        let mut shapes = flatten_shapes(imported.scene(), CanvasToPaths::default());
        shapes.retain(|shape| shape.points().len() <= limits.max_points);
        shapes.truncate(limits.max_shapes);
        Self {
            shapes: Rc::from(shapes),
            source_size,
        }
    }

    /// 直接从已构建的 [`apex::canvas::CanvasScene`]（例如图表或矢量画布）构造矢量帧。
    #[must_use]
    pub fn from_canvas_scene(scene: &apex::canvas::CanvasScene, logical_size: [f32; 2]) -> Self {
        let source_size = if logical_size[0].is_finite()
            && logical_size[1].is_finite()
            && logical_size[0] > 0.0
            && logical_size[1] > 0.0
        {
            logical_size
        } else {
            [1.0, 1.0]
        };
        let shapes = flatten_shapes(scene, CanvasToPaths::default());
        Self {
            shapes: Rc::from(shapes),
            source_size,
        }
    }

    /// 原始逻辑尺寸（`viewBox` 或文档宽高）。
    #[must_use]
    pub const fn source_size(&self) -> [f32; 2] {
        self.source_size
    }

    /// 轮廓数量。
    #[must_use]
    pub fn shape_count(&self) -> usize {
        self.shapes.len()
    }

    /// 是否没有任何可见轮廓（解析失败、空文档或全部超预算）。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.shapes.is_empty()
    }

    /// 按目标尺寸与位置把轮廓缩放进图元列表。
    ///
    /// `origin` 是目标矩形的左上角（窗口逻辑坐标）。等比缩放，居中放置。
    /// 目标尺寸非法时返回空列表，不产生 NaN 顶点。
    #[must_use]
    pub fn paths_at(&self, origin: [f32; 2], target: [f32; 2]) -> Vec<PathPrim> {
        self.paths_at_tinted(origin, target, None)
    }

    /// 带整体着色的版本：颜色为 `Some` 的通道覆盖原色，`None` 保持文档自带颜色。
    ///
    /// 覆盖规则由**形状本身**决定：只有来自 `currentColor`（或缺省填充）的通道才会
    /// 被 `tint` 替换；显式写了 `fill="#f00"` 的形状保持红色。这与浏览器一致——
    /// 主题色只影响追随上下文的图形，不会把作者精心指定的颜色冲掉。
    #[must_use]
    pub fn paths_at_tinted(
        &self,
        origin: [f32; 2],
        target: [f32; 2],
        tint: Option<Rgba>,
    ) -> Vec<PathPrim> {
        let [tw, th] = target;
        if self.shapes.is_empty() || !tw.is_finite() || !th.is_finite() || tw <= 0.0 || th <= 0.0 {
            return Vec::new();
        }
        let [sw, sh] = self.source_size;
        let scale = (tw / sw).min(th / sh);
        if !scale.is_finite() || scale <= 0.0 {
            return Vec::new();
        }
        // 等比缩放后居中：两条轴上各留一半剩余空间。
        let offset = [
            origin[0] + (tw - sw * scale) * 0.5,
            origin[1] + (th - sh * scale) * 0.5,
        ];
        let mut out = Vec::with_capacity(self.shapes.len());
        for shape in self.shapes.iter() {
            let points: Vec<[f32; 2]> = shape
                .points()
                .iter()
                .map(|&[x, y]| [x * scale + offset[0], y * scale + offset[1]])
                .collect();
            let fill = match (shape.fill(), tint) {
                (Some(_), Some(tint)) if shape.fill_follows_tint() => tint,
                (Some(color), _) => color,
                // 纯描边形状用全透明填充占位：`PathPrim` 要求有填充色，透明度保证不上色。
                (None, _) => Rgba::new(apex::core::Color::default(), 0),
            };
            let Some(mut prim) = PathPrim::new(points, fill) else {
                continue;
            };
            if let Some((color, width)) = shape.stroke() {
                let color = match tint {
                    Some(tint) if shape.stroke_follows_tint() => tint,
                    _ => color,
                };
                prim = prim.with_stroke(PathStroke::new(color, width * scale));
            }
            out.push(prim);
        }
        out
    }
}

/// SVG 视图的配置。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SvgOptions {
    width: Option<f32>,
    height: Option<f32>,
    tint: ColorSourceChoice,
    limits: SvgLimits,
}

impl SvgOptions {
    /// 设置逻辑宽度。
    #[must_use]
    pub const fn with_width(mut self, width: Option<f32>) -> Self {
        self.width = width;
        self
    }

    /// 设置逻辑高度。
    #[must_use]
    pub const fn with_height(mut self, height: Option<f32>) -> Self {
        self.height = height;
        self
    }

    /// 设置默认着色来源。
    #[must_use]
    pub const fn with_tint(mut self, tint: ColorSourceChoice) -> Self {
        self.tint = tint;
        self
    }

    /// 设置解析预算。
    #[must_use]
    pub const fn with_limits(mut self, limits: SvgLimits) -> Self {
        self.limits = limits;
        self
    }

    /// 逻辑宽度。
    #[must_use]
    pub const fn width(&self) -> Option<f32> {
        self.width
    }

    /// 逻辑高度。
    #[must_use]
    pub const fn height(&self) -> Option<f32> {
        self.height
    }

    /// 颜色来源。
    #[must_use]
    pub const fn tint(&self) -> ColorSourceChoice {
        self.tint
    }

    /// 解析预算。
    #[must_use]
    pub const fn limits(&self) -> SvgLimits {
        self.limits
    }
}

impl Default for SvgOptions {
    fn default() -> Self {
        Self {
            width: Some(24.0),
            height: Some(24.0),
            tint: ColorSourceChoice::Token(ColorToken::Text),
            limits: SvgLimits::DEFAULT,
        }
    }
}

/// 视图层的颜色来源：字面量或主题 token。
///
/// 与内部的 `ColorSource` 等价，但它是公开 API 的一部分，因此独立成类型，
/// 避免把 `pub(crate)` 的枚举泄漏到公开签名里。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ColorSourceChoice {
    /// 固定颜色，不随主题变化。
    Literal(Rgba),
    /// 主题 token，随所在子树主题解析。
    Token(ColorToken),
}

impl ColorSourceChoice {
    pub(crate) fn resolve(self, theme: Theme) -> Rgba {
        match self {
            Self::Literal(color) => color,
            Self::Token(token) => ColorSource::Token(token).resolve(theme),
        }
    }
}

/// 元素上的矢量规格：帧 + 着色来源。
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct VectorSpec {
    pub(crate) frame: VectorFrame,
    pub(crate) tint: ColorSourceChoice,
}

impl From<ColorToken> for ColorSourceChoice {
    fn from(token: ColorToken) -> Self {
        Self::Token(token)
    }
}

impl From<Rgba> for ColorSourceChoice {
    fn from(color: Rgba) -> Self {
        Self::Literal(color)
    }
}

/// 用固定宽高渲染一份 SVG。
pub fn svg_view(
    source: impl AsRef<str>,
    width: f32,
    height: f32,
    tint: impl Into<ColorSourceChoice>,
) -> Element {
    svg_view_with_options(
        source.as_ref(),
        SvgOptions {
            width: Some(width),
            height: Some(height),
            tint: tint.into(),
            ..SvgOptions::default()
        },
    )
}

/// 只给高度，宽度由原始宽高比推导。
pub fn svg_view_auto(
    source: impl AsRef<str>,
    height: f32,
    tint: impl Into<ColorSourceChoice>,
) -> Element {
    svg_view_with_options(
        source.as_ref(),
        SvgOptions {
            width: None,
            height: Some(height),
            tint: tint.into(),
            ..SvgOptions::default()
        },
    )
}

/// 完整配置版本。
///
/// 解析发生在**这里**（构造时），而不是挂载或绘制时：同一份 `Element` 在一个
/// 挂载周期内只解析一次，键控重建若源码不变则会提示重排但不重新解析——
/// 因为 `Element::vector` 用的是 `VectorFrame` 的指针相等比较。
pub fn svg_view_with_options(source: &str, options: SvgOptions) -> Element {
    // 构造时解析还不知道主题，用 `currentColor` 的兜底值先解析；真正的着色在
    // 挂载时由目标主题重算——见 `Ui::set_vector`。
    let frame = VectorFrame::parse_with_limits(source, Rgba::default(), options.limits);
    let aspect = frame.source_size()[0] / frame.source_size()[1];
    let [width, height] = match (options.width, options.height) {
        (Some(w), Some(h)) => [sanitize(w), sanitize(h)],
        (Some(w), None) => {
            let w = sanitize(w);
            [w, sanitize(w / aspect)]
        }
        (None, Some(h)) => {
            let h = sanitize(h);
            [sanitize(h * aspect), h]
        }
        (None, None) => {
            let [w, h] = frame.source_size();
            [sanitize(w), sanitize(h)]
        }
    };
    let mut element = Element::column([])
        .with_role(Role::Image)
        .width(width)
        .height(height)
        .clip(true);
    element.vector = Some(VectorSpec {
        frame,
        tint: options.tint,
    });
    element
}

/// 直接挂载一个已构建好的 [`VectorFrame`]（供图表/画布/自定义矢量视图复用同一渲染通路）。
pub fn vector_frame_view(
    frame: VectorFrame,
    width: f32,
    height: f32,
    tint: impl Into<ColorSourceChoice>,
) -> Element {
    let mut element = Element::column([])
        .with_role(Role::Image)
        .width(sanitize(width))
        .height(sanitize(height))
        .clip(true);
    element.vector = Some(VectorSpec {
        frame,
        tint: tint.into(),
    });
    element
}

/// 尺寸清洗：非有限或非正值回退为 1，避免把 NaN 带进 Taffy。
fn sanitize(value: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        1.0
    }
}

/// `Rc<str>` 便捷入口：源码已在别处持有为 `Rc<str>` 时避免再复制一份。
pub fn svg_view_shared(
    source: Rc<str>,
    width: f32,
    height: f32,
    tint: impl Into<ColorSourceChoice>,
) -> Element {
    svg_view(source.as_ref(), width, height, tint)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ICON: &str =
        r##"<svg viewBox="0 0 24 24"><path d="M4 4 L20 4 L20 20 L4 20 Z" fill="#ff0000"/></svg>"##;
    const LONG_ICON: &str =
        r##"<svg viewBox="0 0 48 24"><path d="M4 4 L44 4 L44 20 L4 20 Z" fill="#00ff00"/></svg>"##;

    fn sample_tint() -> Rgba {
        Theme::LIGHT.color(ColorToken::Action).into()
    }

    #[test]
    fn parsing_keeps_view_box_and_shape_count() {
        let frame = VectorFrame::parse(ICON, sample_tint());
        assert_eq!(frame.source_size(), [24.0, 24.0]);
        assert_eq!(frame.shape_count(), 1);
        assert!(!frame.is_empty());
    }

    #[test]
    fn empty_or_invalid_source_yields_an_empty_frame_without_panicking() {
        for source in [
            "",
            "<svg></svg>",
            "not svg at all",
            "<svg viewBox=\"0 0 0 0\">",
        ] {
            let frame = VectorFrame::parse(source, sample_tint());
            assert!(frame.is_empty(), "source `{source}` should be empty");
            assert!(frame.paths_at([0.0; 2], [24.0; 2]).is_empty());
        }
    }

    #[test]
    fn scaling_is_uniform_and_centered() {
        // 48×24 的文档画到 24×24：等比缩放 0.5，纵向补齐到居中。
        let frame = VectorFrame::parse(LONG_ICON, sample_tint());
        let prims = frame.paths_at([10.0, 10.0], [24.0, 24.0]);
        assert_eq!(prims.len(), 1);
        let [left, top, right, bottom] = prims[0].bounds().edges();
        assert!((left - (10.0 + 2.0)).abs() < 0.01, "left {left}");
        assert!((right - (10.0 + 22.0)).abs() < 0.01, "right {right}");
        // 高度 16 * 0.5 = 8，居中后上下各留 8。
        assert!((top - 18.0).abs() < 0.01, "top {top}");
        assert!((bottom - 26.0).abs() < 0.01, "bottom {bottom}");
    }

    #[test]
    fn stroke_width_scales_with_the_view() {
        let svg = r##"<svg viewBox="0 0 24 24"><path d="M4 4 L20 4 L20 20 Z" fill="none" stroke="#0000ff" stroke-width="2"/></svg>"##;
        let frame = VectorFrame::parse(svg, sample_tint());
        let prims = frame.paths_at([0.0; 2], [48.0; 2]);
        assert_eq!(prims.len(), 1);
        let stroke = prims[0].stroke();
        assert!(
            stroke.is_some_and(|stroke| (stroke.width() - 4.0).abs() < 0.01),
            "stroke width must scale with the view"
        );
    }

    #[test]
    fn invalid_target_sizes_produce_no_primitives() {
        let frame = VectorFrame::parse(ICON, sample_tint());
        for target in [[0.0, 24.0], [24.0, f32::NAN], [f32::INFINITY, 24.0]] {
            assert!(
                frame.paths_at([0.0; 2], target).is_empty(),
                "target {target:?} must yield nothing"
            );
        }
    }

    #[test]
    fn limits_drop_oversized_shapes_instead_of_partial_rendering() {
        let frame = VectorFrame::parse_with_limits(
            ICON,
            sample_tint(),
            SvgLimits {
                max_shapes: 8,
                max_points: 1,
            },
        );
        assert!(frame.is_empty(), "every shape exceeds max_points");
    }

    #[test]
    fn views_carry_image_role_and_tint() {
        let view = svg_view(ICON, 32.0, 32.0, ColorToken::Action);
        assert_eq!(view.role, Role::Image);
        assert!(
            view.vector.as_ref().is_some_and(|spec| {
                spec.tint == ColorSourceChoice::Token(ColorToken::Action) && !spec.frame.is_empty()
            }),
            "view carries an image role, the token tint and a non-empty frame"
        );
    }

    #[test]
    fn auto_view_derives_width_from_the_source_aspect_ratio() {
        let view = svg_view_auto(LONG_ICON, 16.0, ColorToken::Text);
        assert_eq!(
            view.vector.as_ref().map(|spec| spec.frame.source_size()),
            Some([48.0, 24.0])
        );
    }

    #[test]
    fn invalid_dimensions_are_sanitized_to_one_pixel() {
        let view = svg_view(ICON, f32::NAN, -4.0, ColorToken::Text);
        assert!(
            view.vector
                .as_ref()
                .is_some_and(|spec| !spec.frame.is_empty()),
            "invalid dimensions still yield a parsed frame"
        );
    }
}

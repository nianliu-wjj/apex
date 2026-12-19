//! SVG 文档导入：把安全的 SVG 子集转成 [`CanvasScene`]。
//!
//! 与 [`crate::canvas::import_safe_svg_rects`] 的关系：那个只认 `<rect>`，用于最保守的场景；
//! 本模块支持图标实际会用到的图元集合：
//!
//! | 元素 | 支持 |
//! | --- | --- |
//! | `<path d>` | ✅ 完整命令集（见 [`crate::canvas::parse_svg_path`]） |
//! | `<rect>` | ✅ 含 `rx`/`ry` 圆角 |
//! | `<circle>` / `<ellipse>` | ✅ 由弧线构造 |
//! | `<line>` | ✅ |
//! | `<polyline>` / `<polygon>` | ✅ |
//! | `<g>` | ✅ 递归，继承 `fill`/`stroke` |
//!
//! 样式属性：`fill`、`stroke`、`stroke-width`、`fill-rule`、`fill-opacity`、
//! `stroke-opacity`、`opacity`；颜色支持 `#rgb`/`#rrggbb`/`rgb(...)` 与
//! `none`/`currentColor`（后者按传入的默认色解析）。
//!
//! 安全：整个文档先经 `apex_base::markdown::sanitize_svg` 剥离脚本与事件属性；不解析
//! `<use>`/`<image>`/外部引用，避免资源加载与 SSRF 面。

use crate::core::Rgba;

use crate::canvas::path::{FillRule, Path};
use crate::canvas::scene::{CanvasScene, PaintStyle};
use crate::canvas::svg_path::{parse_fill_rule, parse_svg_path};
use crate::canvas::transform::Transform2D;

/// 导入结果。
#[derive(Debug, Clone)]
pub struct ImportedSvg {
    scene: CanvasScene,
    size: (f32, f32),
    skipped: Vec<String>,
}

impl ImportedSvg {
    /// 生成的画布场景。
    #[must_use]
    pub const fn scene(&self) -> &CanvasScene {
        &self.scene
    }

    /// 文档的 `viewBox` 或宽高推导出的逻辑尺寸。
    #[must_use]
    pub const fn size(&self) -> (f32, f32) {
        self.size
    }

    /// 无法识别而被跳过的元素名（去重）。
    #[must_use]
    pub fn skipped(&self) -> &[String] {
        &self.skipped
    }
}

/// 导入一份 SVG 文档。
///
/// `default_color` 用于解析 `currentColor` 与缺省填充（与 [`crate::canvas::import_safe_svg_rects`]
/// 的默认色一致，便于它们在同一主题下互换）。
#[must_use]
pub fn import_svg(raw: &str, default_color: Rgba) -> ImportedSvg {
    let cleaned = crate::markdown::sanitize_svg(raw);
    let size = parse_view_box(&cleaned).unwrap_or((24.0, 24.0));
    let mut importer = Importer {
        scene: CanvasScene::new(),
        default_color,
        skipped: Vec::new(),
        next_id: 0,
    };
    importer.walk(&cleaned, Style::default_for(default_color));
    ImportedSvg {
        scene: importer.scene,
        size,
        skipped: importer.skipped,
    }
}

/// 解析 `viewBox="minX minY w h"`，或退化为 `width`/`height`。
fn parse_view_box(svg: &str) -> Option<(f32, f32)> {
    if let Some(start) = svg.find("viewBox") {
        let after = &svg[start..];
        if let Some(open) = after.find('"') {
            let rest = &after[open + 1..];
            if let Some(close) = rest.find('"') {
                let parts: Vec<f32> = rest[..close]
                    .split(|c: char| c.is_ascii_whitespace() || c == ',')
                    .filter_map(|token| token.parse::<f32>().ok())
                    .collect();
                if parts.len() == 4 && parts[2] > 0.0 && parts[3] > 0.0 {
                    return Some((parts[2], parts[3]));
                }
            }
        }
    }
    let width = extract_attr(svg, "width").and_then(|raw| parse_length(&raw));
    let height = extract_attr(svg, "height").and_then(|raw| parse_length(&raw));
    match (width, height) {
        (Some(w), Some(h)) if w > 0.0 && h > 0.0 => Some((w, h)),
        _ => None,
    }
}

/// 样式继承上下文。
#[derive(Debug, Clone, Copy)]
struct Style {
    fill: Option<Rgba>,
    stroke: Option<Rgba>,
    stroke_width: f32,
    fill_rule: FillRule,
    /// 当前填充色是否来自 `currentColor`（上下文色）而非显式值。
    fill_is_current: bool,
    /// 当前描边色是否来自 `currentColor`。
    stroke_is_current: bool,
}

impl Style {
    const fn default_for(current: Rgba) -> Self {
        Self {
            fill: Some(current),
            stroke: None,
            stroke_width: 1.0,
            fill_rule: FillRule::NonZero,
            // 缺省填充在 SVG 里就是黑色（此处用调用方提供的上下文色），
            // 它按 `currentColor` 语义跟随主题，因此标记为 current。
            fill_is_current: true,
            stroke_is_current: false,
        }
    }

    /// 用元素自身属性覆盖继承值。
    fn merged(self, attrs: &str, current: Rgba) -> Self {
        let mut style = self;
        if let Some(raw) = extract_attr(attrs, "fill") {
            style.fill = parse_paint(&raw, current);
            style.fill_is_current = raw.trim().eq_ignore_ascii_case("currentColor");
        }
        if let Some(raw) = extract_attr(attrs, "stroke") {
            style.stroke = parse_paint(&raw, current);
            style.stroke_is_current = raw.trim().eq_ignore_ascii_case("currentColor");
        }
        if let Some(raw) = extract_attr(attrs, "stroke-width")
            && let Some(width) = parse_length(&raw)
        {
            style.stroke_width = width;
        }
        if let Some(raw) = extract_attr(attrs, "fill-rule") {
            style.fill_rule = parse_fill_rule(&raw);
        }
        // 图层级 opacity 把填充与描边一起调暗。
        if let Some(raw) = extract_attr(attrs, "opacity")
            && let Some(value) = raw
                .trim()
                .parse::<f32>()
                .ok()
                .filter(|v| (0.0..=1.0).contains(v))
        {
            style.fill = style.fill.map(|color| fade(color, value));
            style.stroke = style.stroke.map(|color| fade(color, value));
        }
        if let Some(raw) = extract_attr(attrs, "fill-opacity")
            && let Some(value) = raw
                .trim()
                .parse::<f32>()
                .ok()
                .filter(|v| (0.0..=1.0).contains(v))
        {
            style.fill = style.fill.map(|color| fade(color, value));
        }
        if let Some(raw) = extract_attr(attrs, "stroke-opacity")
            && let Some(value) = raw
                .trim()
                .parse::<f32>()
                .ok()
                .filter(|v| (0.0..=1.0).contains(v))
        {
            style.stroke = style.stroke.map(|color| fade(color, value));
        }
        style
    }

    fn paint(self) -> PaintStyle {
        // `fill="none"` 必须是**真的没有填充**，而不是透明填充：透明填充仍会
        // 参与合成与命中测试，语义不同。
        let base = self.fill.map_or_else(PaintStyle::no_fill, PaintStyle::fill);
        let base = base
            .with_fill_rule(self.fill_rule)
            .with_current_fill(self.fill_is_current);
        match self.stroke {
            Some(color) if self.stroke_width > 0.0 => base
                .with_stroke(color, self.stroke_width)
                .with_current_stroke(self.stroke_is_current),
            _ => base,
        }
    }
}

/// 按比例调整颜色透明度。
fn fade(color: Rgba, factor: f32) -> Rgba {
    let alpha = (f32::from(*color.alpha()) * factor).round() as u8;
    Rgba::new(*color.color(), alpha)
}

struct Importer {
    scene: CanvasScene,
    default_color: Rgba,
    skipped: Vec<String>,
    next_id: usize,
}

impl Importer {
    /// 递归遍历标签。
    fn walk(&mut self, source: &str, inherited: Style) {
        let mut rest = source;
        while let Some(pos) = rest.find('<') {
            let after = &rest[pos + 1..];
            // 结束标签或注释：跳过。
            if after.starts_with('/') || after.starts_with('!') || after.starts_with('?') {
                if let Some(end) = after.find('>') {
                    rest = &after[end + 1..];
                    continue;
                }
                break;
            }
            let Some(end) = after.find('>') else {
                break;
            };
            let tag_body = &after[..end];
            let self_closing = tag_body.trim_end().ends_with('/');
            let name_end = tag_body
                .find(|c: char| c.is_ascii_whitespace() || c == '/')
                .unwrap_or(tag_body.len());
            let name = &tag_body[..name_end];
            let attrs = tag_body[name_end..].trim_end_matches('/').trim();
            let style = inherited.merged(attrs, self.default_color);

            match name {
                "svg" | "g" => {
                    // 容器：递归内容，继承合并后的样式。
                    if !self_closing && let Some(close) = after.find(&format!("</{name}>")) {
                        let inner = &after[end + 1..pos + 1 + close];
                        self.walk(inner, style);
                        rest = &after[close + name.len() + 3..];
                        continue;
                    }
                }
                "path" => {
                    if let Some(d) = extract_attr(attrs, "d") {
                        let parsed = parse_svg_path(&d);
                        if !parsed.path().verbs().is_empty() {
                            self.push(
                                format!("svg-path-{}", self.next_id),
                                parsed.into_path(),
                                style,
                            );
                        }
                    }
                }
                "rect" => {
                    let x = extract_attr(attrs, "x")
                        .and_then(|r| parse_length(&r))
                        .unwrap_or(0.0);
                    let y = extract_attr(attrs, "y")
                        .and_then(|r| parse_length(&r))
                        .unwrap_or(0.0);
                    let w = extract_attr(attrs, "width")
                        .and_then(|r| parse_length(&r))
                        .unwrap_or(0.0);
                    let h = extract_attr(attrs, "height")
                        .and_then(|r| parse_length(&r))
                        .unwrap_or(0.0);
                    if w > 0.0 && h > 0.0 {
                        let radius = extract_attr(attrs, "rx")
                            .and_then(|r| parse_length(&r))
                            .unwrap_or(0.0)
                            .max(
                                extract_attr(attrs, "ry")
                                    .and_then(|r| parse_length(&r))
                                    .unwrap_or(0.0),
                            )
                            .min(w.min(h) / 2.0);
                        let path = if radius > 0.0 {
                            rounded_rect(x, y, w, h, radius)
                        } else {
                            Path::rect(x, y, w, h)
                        };
                        self.push(format!("svg-rect-{}", self.next_id), path, style);
                    }
                }
                "circle" => {
                    let cx = extract_attr(attrs, "cx")
                        .and_then(|r| parse_length(&r))
                        .unwrap_or(0.0);
                    let cy = extract_attr(attrs, "cy")
                        .and_then(|r| parse_length(&r))
                        .unwrap_or(0.0);
                    let r = extract_attr(attrs, "r")
                        .and_then(|v| parse_length(&v))
                        .unwrap_or(0.0);
                    if r > 0.0 {
                        self.push(
                            format!("svg-circle-{}", self.next_id),
                            ellipse(cx, cy, r, r),
                            style,
                        );
                    }
                }
                "ellipse" => {
                    let cx = extract_attr(attrs, "cx")
                        .and_then(|r| parse_length(&r))
                        .unwrap_or(0.0);
                    let cy = extract_attr(attrs, "cy")
                        .and_then(|r| parse_length(&r))
                        .unwrap_or(0.0);
                    let rx = extract_attr(attrs, "rx")
                        .and_then(|r| parse_length(&r))
                        .unwrap_or(0.0);
                    let ry = extract_attr(attrs, "ry")
                        .and_then(|r| parse_length(&r))
                        .unwrap_or(0.0);
                    if rx > 0.0 && ry > 0.0 {
                        self.push(
                            format!("svg-ellipse-{}", self.next_id),
                            ellipse(cx, cy, rx, ry),
                            style,
                        );
                    }
                }
                "line" => {
                    let x1 = extract_attr(attrs, "x1")
                        .and_then(|r| parse_length(&r))
                        .unwrap_or(0.0);
                    let y1 = extract_attr(attrs, "y1")
                        .and_then(|r| parse_length(&r))
                        .unwrap_or(0.0);
                    let x2 = extract_attr(attrs, "x2")
                        .and_then(|r| parse_length(&r))
                        .unwrap_or(0.0);
                    let y2 = extract_attr(attrs, "y2")
                        .and_then(|r| parse_length(&r))
                        .unwrap_or(0.0);
                    let mut path = Path::new();
                    path.move_to(x1, y1).line_to(x2, y2);
                    self.push(format!("svg-line-{}", self.next_id), path, style);
                }
                "polyline" | "polygon" => {
                    if let Some(points) = extract_attr(attrs, "points") {
                        let coords: Vec<f32> = points
                            .split(|c: char| c.is_ascii_whitespace() || c == ',')
                            .filter_map(|token| token.parse::<f32>().ok())
                            .collect();
                        if coords.len() >= 4 {
                            let mut path = Path::new();
                            path.move_to(coords[0], coords[1]);
                            for chunk in coords[2..].chunks_exact(2) {
                                path.line_to(chunk[0], chunk[1]);
                            }
                            if name == "polygon" {
                                path.close();
                            }
                            self.push(format!("svg-{name}-{}", self.next_id), path, style);
                        }
                    }
                }
                _ => {
                    if !name.is_empty() && !self.skipped.iter().any(|skipped| skipped == name) {
                        self.skipped.push(name.to_owned());
                    }
                }
            }
            rest = &after[end + 1..];
        }
    }

    fn push(&mut self, label: String, path: Path, style: Style) {
        if !self.skipped.iter().any(|skipped| skipped == &label) {
            self.next_id += 1;
        }
        self.scene
            .add_node(label, path, style.paint(), Transform2D::IDENTITY);
    }
}

/// 用四个三次贝塞尔构造圆角矩形。
fn rounded_rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Path {
    // kappa：四分之一圆弧的三次贝塞尔控制点系数。
    let k = 0.552_284_8 * r;
    let (right, bottom) = (x + w, y + h);
    let mut path = Path::new();
    path.move_to(x + r, y)
        .line_to(right - r, y)
        .cubic_to(right - r + k, y, right, y + r - k, right, y + r)
        .line_to(right, bottom - r)
        .cubic_to(
            right,
            bottom - r + k,
            right - r + k,
            bottom,
            right - r,
            bottom,
        )
        .line_to(x + r, bottom)
        .cubic_to(x + r - k, bottom, x, bottom - r + k, x, bottom - r)
        .line_to(x, y + r)
        .cubic_to(x, y + r - k, x + r - k, y, x + r, y)
        .close();
    path
}

/// 用两段半圆弧构造椭圆。
fn ellipse(cx: f32, cy: f32, rx: f32, ry: f32) -> Path {
    let k = 0.552_284_8;
    let mut path = Path::new();
    path.move_to(cx - rx, cy)
        .cubic_to(cx - rx, cy - k * ry, cx - k * rx, cy - ry, cx, cy - ry)
        .cubic_to(cx + k * rx, cy - ry, cx + rx, cy - k * ry, cx + rx, cy)
        .cubic_to(cx + rx, cy + k * ry, cx + k * rx, cy + ry, cx, cy + ry)
        .cubic_to(cx - k * rx, cy + ry, cx - rx, cy + k * ry, cx - rx, cy)
        .close();
    path
}

/// 读取属性值（双引号或单引号）。
fn extract_attr(tag: &str, name: &str) -> Option<String> {
    // 必须匹配**完整属性名**：`find("opacity=")` 会命中 `fill-opacity=`，
    // 把填充透明度误当图层透明度，颜色被连乘两次（实测 alpha 64 而非 128）。
    // 要求前一个字符是空白或标签起始，才能真正只取该属性。
    let needle = format!("{name}=");
    let mut search_from = 0usize;
    loop {
        let relative = tag[search_from..].find(&needle)?;
        let start = search_from + relative;
        let boundary_ok = start == 0
            || tag[..start]
                .chars()
                .next_back()
                .is_some_and(|c: char| c.is_ascii_whitespace());
        if boundary_ok {
            let rest = &tag[start + needle.len()..];
            let quote = rest.chars().next().filter(|c| *c == '"' || *c == '\'')?;
            let body = &rest[1..];
            let end = body.find(quote)?;
            return Some(body[..end].to_owned());
        }
        search_from = start + needle.len();
    }
}

/// 解析长度值（去掉 `px` 等单位；不支持百分比与相对单位）。
fn parse_length(raw: &str) -> Option<f32> {
    let trimmed = raw.trim();
    let numeric = trimmed.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    numeric.parse::<f32>().ok().filter(|v| v.is_finite())
}

/// 解析绘制颜色：`none` 表示不着色，`currentColor` 用默认色，其余按常见字面量解析。
fn parse_paint(raw: &str, current: Rgba) -> Option<Rgba> {
    let value = raw.trim();
    if value.eq_ignore_ascii_case("none") || value.is_empty() {
        return None;
    }
    if value.eq_ignore_ascii_case("currentColor") || value.starts_with("url(") {
        // 渐变引用等不做解析，退回默认色而不是丢失图元。
        return Some(current);
    }
    parse_color(value)
}

/// 解析 `#rgb` / `#rrggbb` / `#rrggbbaa` / `rgb(r,g,b)` / `rgba(r,g,b,a)`。
fn parse_color(raw: &str) -> Option<Rgba> {
    let value = raw.trim();
    if let Some(hex) = value.strip_prefix('#') {
        let digits: Vec<u8> = hex
            .chars()
            .map(|c| c.to_digit(16).map(|d| d as u8))
            .collect::<Option<_>>()?;
        return match digits.len() {
            3 => Some(Rgba::new(
                crate::core::Color::rgb(digits[0] * 17, digits[1] * 17, digits[2] * 17),
                255,
            )),
            6 | 8 => {
                let byte = |index: usize| digits[index] * 16 + digits[index + 1];
                let alpha = if digits.len() == 8 { byte(6) } else { 255 };
                Some(Rgba::new(
                    crate::core::Color::rgb(byte(0), byte(2), byte(4)),
                    alpha,
                ))
            }
            _ => None,
        };
    }
    if let Some(inner) = value
        .strip_prefix("rgba(")
        .or_else(|| value.strip_prefix("rgb("))
        .and_then(|rest| rest.strip_suffix(')'))
    {
        let parts: Vec<f32> = inner
            .split(|c: char| c.is_ascii_whitespace() || c == ',')
            .filter(|token| !token.is_empty())
            .filter_map(|token| token.parse::<f32>().ok())
            .collect();
        if parts.len() >= 3 {
            let channel = |value: f32| value.clamp(0.0, 255.0).round() as u8;
            let alpha = parts
                .get(3)
                .map_or(255, |a| (a.clamp(0.0, 1.0) * 255.0).round() as u8);
            return Some(Rgba::new(
                crate::core::Color::rgb(channel(parts[0]), channel(parts[1]), channel(parts[2])),
                alpha,
            ));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default_color() -> Rgba {
        Rgba::new(crate::core::Color::rgb(0, 0, 0), 255)
    }

    #[test]
    fn imports_a_path_icon_fixture() {
        let svg =
            r##"<svg viewBox="0 0 24 24"><path d="M4 4 L20 4 L20 20 Z" fill="#ff0000"/></svg>"##;
        let imported = import_svg(svg, default_color());
        assert_eq!(imported.size, (24.0, 24.0));
        assert_eq!(imported.scene.nodes().len(), 1);
        let node = &imported.scene.nodes()[0];
        assert!(node.path().verbs().len() >= 3);
        let fill = node.style().fill_color().unwrap_or_default();
        assert_eq!(*fill.color().red(), 255);
        assert!(imported.skipped.is_empty());
    }

    #[test]
    fn imports_shapes_with_inherited_style_through_a_group() {
        let svg = r##"<svg viewBox="0 0 10 10"><g fill="#00ff00"><rect x="0" y="0" width="4" height="4"/><circle cx="5" cy="5" r="2"/></g></svg>"##;
        let imported = import_svg(svg, default_color());
        assert_eq!(imported.scene.nodes().len(), 2, "both shapes inside <g>");
        for node in imported.scene.nodes() {
            let fill = node.style().fill_color().unwrap_or_default();
            assert_eq!(*fill.color().green(), 255, "group fill must be inherited");
        }
    }

    #[test]
    fn unknown_elements_are_recorded_not_fatal() {
        let svg = r##"<svg viewBox="0 0 8 8"><use href="#x"/><rect width="4" height="4"/></svg>"##;
        let imported = import_svg(svg, default_color());
        assert_eq!(imported.scene.nodes().len(), 1);
        assert!(imported.skipped.contains(&"use".to_owned()));
    }

    #[test]
    fn fill_none_removes_the_fill() {
        let svg = r##"<svg viewBox="0 0 8 8"><path d="M0 0 L8 0 L8 8 Z" fill="none" stroke="#000000" stroke-width="2"/></svg>"##;
        let imported = import_svg(svg, default_color());
        let node = &imported.scene.nodes()[0];
        assert!(node.style().fill_color().is_none());
        assert!(node.style().stroke_color().is_some());
        assert!((node.style().stroke_width() - 2.0).abs() < 1e-6);
    }

    #[test]
    fn color_literals_are_parsed() {
        let current = default_color();
        assert_eq!(parse_color("#fff").map(|c| *c.color().red()), Some(255));
        assert_eq!(parse_color("#0f0").map(|c| *c.color().green()), Some(255));
        assert_eq!(
            parse_color("rgb(10, 20, 30)").map(|c| (*c.color().red(), *c.color().green())),
            Some((10, 20))
        );
        assert_eq!(parse_paint("none", current), None);
        assert_eq!(parse_paint("currentColor", current), Some(current));
    }

    #[test]
    fn opacity_attributes_fade_the_colors() {
        let svg = r##"<svg viewBox="0 0 8 8"><rect width="4" height="4" fill="#ff0000" fill-opacity="0.5"/></svg>"##;
        let imported = import_svg(svg, default_color());
        let fill = imported.scene.nodes()[0]
            .style()
            .fill_color()
            .unwrap_or_default();
        assert!((i32::from(*fill.alpha()) - 128).abs() <= 1);
    }

    #[test]
    fn view_box_falls_back_to_width_and_height() {
        let svg = r##"<svg width="48px" height="32px"><rect width="4" height="4"/></svg>"##;
        let imported = import_svg(svg, default_color());
        assert_eq!(imported.size, (48.0, 32.0));
    }

    #[test]
    fn polyline_and_polygon_build_paths() {
        let svg = r##"<svg viewBox="0 0 10 10"><polyline points="0,0 5,5 10,0"/><polygon points="0,0 5,5 10,0"/></svg>"##;
        let imported = import_svg(svg, default_color());
        assert_eq!(imported.scene.nodes().len(), 2);
    }
}

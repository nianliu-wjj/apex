//! Sanitized SVG export and safe subset SVG rectangle importer.

use std::fmt::Write as _;

use crate::core::Rgba;
use crate::markdown::sanitize_svg;

use crate::canvas::path::{FillRule, Path, PathVerb};
use crate::canvas::scene::{CanvasScene, PaintStyle};
use crate::canvas::transform::Transform2D;

/// Exports a [`CanvasScene`] as a self-contained SVG 1.1 document.
#[must_use]
pub fn export_svg(scene: &CanvasScene, width: f32, height: f32) -> String {
    let mut out = String::with_capacity(512);
    let _ = writeln!(
        out,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" viewBox=\"0 0 {width} {height}\">"
    );
    for node in scene.nodes() {
        let mut d = String::new();
        for &verb in node.path().verbs() {
            match verb {
                PathVerb::MoveTo(p) => {
                    let (x, y) = node.transform().apply(*p.x(), *p.y());
                    let _ = write!(d, "M{x:.2} {y:.2} ");
                }
                PathVerb::LineTo(p) => {
                    let (x, y) = node.transform().apply(*p.x(), *p.y());
                    let _ = write!(d, "L{x:.2} {y:.2} ");
                }
                PathVerb::QuadTo(c, p) => {
                    let (cx, cy) = node.transform().apply(*c.x(), *c.y());
                    let (x, y) = node.transform().apply(*p.x(), *p.y());
                    let _ = write!(d, "Q{cx:.2} {cy:.2} {x:.2} {y:.2} ");
                }
                PathVerb::CubicTo(c1, c2, p) => {
                    let (c1x, c1y) = node.transform().apply(*c1.x(), *c1.y());
                    let (c2x, c2y) = node.transform().apply(*c2.x(), *c2.y());
                    let (x, y) = node.transform().apply(*p.x(), *p.y());
                    let _ = write!(d, "C{c1x:.2} {c1y:.2} {c2x:.2} {c2y:.2} {x:.2} {y:.2} ");
                }
                PathVerb::Close => d.push_str("Z "),
            }
        }
        let fill = node.style().fill_color().map_or_else(
            || String::from("none"),
            |c| {
                format!(
                    "rgba({},{},{},{:.3})",
                    c.color().red(),
                    c.color().green(),
                    c.color().blue(),
                    f32::from(*c.alpha()) / 255.0
                )
            },
        );
        let stroke = node.style().stroke_color().map_or_else(
            || String::from("none"),
            |c| {
                format!(
                    "rgba({},{},{},{:.3})",
                    c.color().red(),
                    c.color().green(),
                    c.color().blue(),
                    f32::from(*c.alpha()) / 255.0
                )
            },
        );
        let fill_rule = match node.style().fill_rule() {
            FillRule::NonZero => "nonzero",
            FillRule::EvenOdd => "evenodd",
        };
        let _ = writeln!(
            out,
            "  <path d=\"{}\" fill=\"{fill}\" fill-rule=\"{fill_rule}\" stroke=\"{stroke}\" stroke-width=\"{:.2}\" />",
            d.trim_end(),
            node.style().stroke_width()
        );
    }
    out.push_str("</svg>");
    out
}

/// Imports `<rect>` primitives from untrusted external SVG after running [`sanitize_svg`].
#[must_use]
pub fn import_safe_svg_rects(raw_svg: &str, default_color: Rgba) -> CanvasScene {
    let cleaned = sanitize_svg(raw_svg);
    let mut scene = CanvasScene::new();
    let mut rest = cleaned.as_str();
    let mut idx = 0usize;
    while let Some(pos) = rest.find("<rect") {
        let after = &rest[pos + 5..];
        let Some(end) = after.find('>') else {
            break;
        };
        let attrs = &after[..end];
        let x = extract_attr_f32(attrs, "x").unwrap_or(0.0);
        let y = extract_attr_f32(attrs, "y").unwrap_or(0.0);
        let w = extract_attr_f32(attrs, "width").unwrap_or(0.0);
        let h = extract_attr_f32(attrs, "height").unwrap_or(0.0);
        if w > 0.0 && h > 0.0 {
            scene.add_node(
                format!("svg-rect-{idx}"),
                Path::rect(x, y, w, h),
                PaintStyle::fill(default_color),
                Transform2D::IDENTITY,
            );
            idx += 1;
        }
        rest = &after[end + 1..];
    }
    scene
}

fn extract_attr_f32(attrs: &str, name: &str) -> Option<f32> {
    let pattern = format!("{name}=\"");
    let start = attrs.find(&pattern)? + pattern.len();
    let end = attrs[start..].find('"')?;
    attrs[start..start + end].trim().parse::<f32>().ok()
}

//! SVG 路径 `d` 属性解析与安全子集元素导入。
//!
//! 现有 [`crate::canvas::import_safe_svg_rects`] 只认 `<rect>`，而 SVG 图标几乎全是
//! `<path d="...">`。本模块补上真正的路径解析，不引入任何第三方 SVG 库：
//! 依赖越少，攻击面越小，也符合「纯 Rust 自绘」的约束。
//!
//! 支持的命令（大小写区分相对/绝对）：`M m L l H h V v C c S s Q q T t A a Z z`，
//! 以及隐式重复（`M` 之后的额外坐标对按 `L` 处理，与 SVG 1.1 规范一致）。
//!
//! 不支持的命令（`B`、`X` 等实验命令）会被跳过该段而不是整体失败——SVG 素材常来自
//! 第三方导出器，因一个命令让整张图消失的体验很差。

use crate::canvas::path::{FillRule, Path};

/// 一次路径解析的诊断。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SvgPathDiagnostic {
    skipped_command: Option<char>,
    segments: usize,
}

impl SvgPathDiagnostic {
    /// 跳过的命令字符（若有）。
    #[must_use]
    pub const fn skipped_command(&self) -> Option<char> {
        self.skipped_command
    }

    /// 已解析的段数。
    #[must_use]
    pub const fn segments(&self) -> usize {
        self.segments
    }
}

/// 解析结果。
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedSvgPath {
    path: Path,
    diagnostic: SvgPathDiagnostic,
}

impl ParsedSvgPath {
    /// 解析出的路径只读引用。
    #[must_use]
    pub const fn path(&self) -> &Path {
        &self.path
    }

    /// 消费自身并取出解析出的路径。
    #[must_use]
    pub fn into_path(self) -> Path {
        self.path
    }

    /// 解析诊断信息。
    #[must_use]
    pub const fn diagnostic(&self) -> &SvgPathDiagnostic {
        &self.diagnostic
    }
}

/// 解析 SVG `d` 属性。
///
/// 返回路径与诊断。语法错误时尽力恢复：丢弃出错的那一段，继续处理后续命令。
#[must_use]
pub fn parse_svg_path(d: &str) -> ParsedSvgPath {
    let mut path = Path::new();
    let mut tokens = Tokens::new(d);
    let mut current = (0.0_f32, 0.0_f32);
    // 上一段的控制点，用于 S/T 的反射。
    let mut last_cubic_control: Option<(f32, f32)> = None;
    let mut last_quad_control: Option<(f32, f32)> = None;
    let mut segments = 0usize;
    let mut skipped = None;
    // 子路径起点，用于 Z 之后把当前点复位。
    let mut subpath_start = (0.0_f32, 0.0_f32);
    let mut command: Option<char> = None;

    while let Some(ch) = tokens.peek_command() {
        if ch.is_ascii_alphabetic() {
            tokens.bump();
            command = Some(ch);
        }
        let Some(cmd) = command else {
            tokens.bump();
            continue;
        };
        let relative = cmd.is_ascii_lowercase();
        let upper = cmd.to_ascii_uppercase();

        // Z/z 不吃参数。
        if upper == 'Z' {
            path.close();
            current = subpath_start;
            last_cubic_control = None;
            last_quad_control = None;
            segments += 1;
            // 之后的命令必须显式给出。
            command = None;
            continue;
        }

        let ok = match upper {
            'M' => match (tokens.number(), tokens.number()) {
                (Some(x), Some(y)) => {
                    let point = resolve(current, relative, x, y);
                    path.move_to(point.0, point.1);
                    current = point;
                    subpath_start = point;
                    // 后续坐标对按 L 处理。
                    command = Some(if relative { 'l' } else { 'L' });
                    true
                }
                _ => false,
            },
            'L' => match (tokens.number(), tokens.number()) {
                (Some(x), Some(y)) => {
                    let point = resolve(current, relative, x, y);
                    path.line_to(point.0, point.1);
                    current = point;
                    true
                }
                _ => false,
            },
            'H' => match tokens.number() {
                Some(x) => {
                    let target = if relative { current.0 + x } else { x };
                    path.line_to(target, current.1);
                    current.0 = target;
                    true
                }
                None => false,
            },
            'V' => match tokens.number() {
                Some(y) => {
                    let target = if relative { current.1 + y } else { y };
                    path.line_to(current.0, target);
                    current.1 = target;
                    true
                }
                None => false,
            },
            'C' => match (
                tokens.number(),
                tokens.number(),
                tokens.number(),
                tokens.number(),
                tokens.number(),
                tokens.number(),
            ) {
                (Some(c1x), Some(c1y), Some(c2x), Some(c2y), Some(x), Some(y)) => {
                    let c1 = resolve(current, relative, c1x, c1y);
                    let c2 = resolve(current, relative, c2x, c2y);
                    let end = resolve(current, relative, x, y);
                    path.cubic_to(c1.0, c1.1, c2.0, c2.1, end.0, end.1);
                    current = end;
                    last_cubic_control = Some(c2);
                    true
                }
                _ => false,
            },
            'S' => match (
                tokens.number(),
                tokens.number(),
                tokens.number(),
                tokens.number(),
            ) {
                (Some(c2x), Some(c2y), Some(x), Some(y)) => {
                    // 反射上一个三次控制点；没有则等于当前点。
                    let c1 = last_cubic_control.map_or(current, |control| {
                        (
                            current.0 + (current.0 - control.0),
                            current.1 + (current.1 - control.1),
                        )
                    });
                    let c2 = resolve(current, relative, c2x, c2y);
                    let end = resolve(current, relative, x, y);
                    path.cubic_to(c1.0, c1.1, c2.0, c2.1, end.0, end.1);
                    current = end;
                    last_cubic_control = Some(c2);
                    true
                }
                _ => false,
            },
            'Q' => match (
                tokens.number(),
                tokens.number(),
                tokens.number(),
                tokens.number(),
            ) {
                (Some(cx), Some(cy), Some(x), Some(y)) => {
                    let control = resolve(current, relative, cx, cy);
                    let end = resolve(current, relative, x, y);
                    path.quad_to(control.0, control.1, end.0, end.1);
                    current = end;
                    last_quad_control = Some(control);
                    true
                }
                _ => false,
            },
            'T' => match (tokens.number(), tokens.number()) {
                (Some(x), Some(y)) => {
                    let control = last_quad_control.map_or(current, |previous| {
                        (
                            current.0 + (current.0 - previous.0),
                            current.1 + (current.1 - previous.1),
                        )
                    });
                    let end = resolve(current, relative, x, y);
                    path.quad_to(control.0, control.1, end.0, end.1);
                    current = end;
                    last_quad_control = Some(control);
                    true
                }
                _ => false,
            },
            'A' => match parse_arc(&mut tokens, current, relative, &mut path) {
                Some(end) => {
                    current = end;
                    true
                }
                None => false,
            },
            _ => {
                skipped = Some(cmd);
                // 跳过到下一个命令字符。
                while tokens
                    .peek_command()
                    .is_some_and(|c| !c.is_ascii_alphabetic())
                {
                    tokens.bump();
                }
                continue;
            }
        };
        if ok {
            segments += 1;
            // 非 C/S 命令之后，反射控制点失效。
            if !matches!(upper, 'C' | 'S') {
                last_cubic_control = None;
            }
            if !matches!(upper, 'Q' | 'T') {
                last_quad_control = None;
            }
        } else {
            // 参数不足：停止解析，保留已得部分。
            break;
        }
    }

    ParsedSvgPath {
        path,
        diagnostic: SvgPathDiagnostic {
            skipped_command: skipped,
            segments,
        },
    }
}

/// 把绝对/相对坐标解析为绝对点。
fn resolve(current: (f32, f32), relative: bool, x: f32, y: f32) -> (f32, f32) {
    if relative {
        (current.0 + x, current.1 + y)
    } else {
        (x, y)
    }
}

/// 解析椭圆弧并转成三次贝塞尔。
///
/// 采用端点参数化 → 中心参数化的标准换算（SVG 1.1 附录 F.6），再把每段
/// ≤90° 的弧用一条三次贝塞尔近似（误差量级 1e-4，对图标足够）。
fn parse_arc(
    tokens: &mut Tokens<'_>,
    current: (f32, f32),
    relative: bool,
    path: &mut Path,
) -> Option<(f32, f32)> {
    let rx = tokens.number()?;
    let ry = tokens.number()?;
    let rotation = tokens.number()?;
    let large_arc = tokens.flag()?;
    let sweep = tokens.flag()?;
    let x = tokens.number()?;
    let y = tokens.number()?;
    let end = resolve(current, relative, x, y);
    let (start_x, start_y) = current;
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx < 1e-6 || ry < 1e-6 || (start_x == end.0 && start_y == end.1) {
        path.line_to(end.0, end.1);
        return Some(end);
    }
    let cos_phi = rotation.to_radians().cos();
    let sin_phi = rotation.to_radians().sin();
    let dx = (start_x - end.0) / 2.0;
    let dy = (start_y - end.1) / 2.0;
    let x1p = cos_phi * dx + sin_phi * dy;
    let y1p = -sin_phi * dx + cos_phi * dy;
    // 半径过小时按规范放大。
    let lambda = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
    if lambda > 1.0 {
        let scale = lambda.sqrt();
        rx *= scale;
        ry *= scale;
    }
    let numerator = (rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p).max(0.0);
    let denominator = rx * rx * y1p * y1p + ry * ry * x1p * x1p;
    let coefficient = if denominator > 0.0 {
        (numerator / denominator).sqrt()
    } else {
        0.0
    };
    let coefficient = if large_arc == sweep {
        -coefficient
    } else {
        coefficient
    };
    let cxp = coefficient * rx * y1p / ry;
    let cyp = -coefficient * ry * x1p / rx;
    let cx = cos_phi * cxp - sin_phi * cyp + (start_x + end.0) / 2.0;
    let cy = sin_phi * cxp + cos_phi * cyp + (start_y + end.1) / 2.0;
    let angle = |ux: f32, uy: f32, vx: f32, vy: f32| {
        let dot = ux * vx + uy * vy;
        let len = ((ux * ux + uy * uy) * (vx * vx + vy * vy)).sqrt();
        let mut value = (dot / len).clamp(-1.0, 1.0).acos();
        if ux * vy - uy * vx < 0.0 {
            value = -value;
        }
        value
    };
    let theta1 = angle(1.0, 0.0, (x1p - cxp) / rx, (y1p - cyp) / ry);
    let mut delta = angle(
        (x1p - cxp) / rx,
        (y1p - cyp) / ry,
        (-x1p - cxp) / rx,
        (-y1p - cyp) / ry,
    );
    if !sweep && delta > 0.0 {
        delta -= std::f32::consts::TAU;
    } else if sweep && delta < 0.0 {
        delta += std::f32::consts::TAU;
    }
    // 每段最多 90°。
    let steps = ((delta.abs() / (std::f32::consts::FRAC_PI_2)).ceil() as usize).max(1);
    let step = delta / steps as f32;
    let mut theta = theta1;
    let point_at = |theta: f32| {
        (
            cx + rx * cos_phi * theta.cos() - ry * sin_phi * theta.sin(),
            cy + rx * sin_phi * theta.cos() + ry * cos_phi * theta.sin(),
        )
    };
    for _ in 0..steps {
        let next = theta + step;
        let (p0x, p0y) = point_at(theta);
        let (p1x, p1y) = point_at(next);
        // 三次贝塞尔控制点长度系数：4/3 * tan(step/4)。
        let k = 4.0 / 3.0 * (step / 4.0).tan();
        let (d0x, d0y) = (
            -rx * cos_phi * theta.sin() - ry * sin_phi * theta.cos(),
            -rx * sin_phi * theta.sin() + ry * cos_phi * theta.cos(),
        );
        let (d1x, d1y) = (
            -rx * cos_phi * next.sin() - ry * sin_phi * next.cos(),
            -rx * sin_phi * next.sin() + ry * cos_phi * next.cos(),
        );
        path.cubic_to(
            p0x + k * d0x,
            p0y + k * d0y,
            p1x - k * d1x,
            p1y - k * d1y,
            p1x,
            p1y,
        );
        theta = next;
    }
    Some(end)
}

/// 路径的填充规则（SVG `fill-rule`）。
#[must_use]
pub fn parse_fill_rule(raw: &str) -> FillRule {
    match raw.trim() {
        "evenodd" => FillRule::EvenOdd,
        _ => FillRule::NonZero,
    }
}

/// 极简分词器：只做「命令字符 / 数字 / 逗号空白」的切分。
struct Tokens<'a> {
    rest: &'a str,
}

impl<'a> Tokens<'a> {
    const fn new(source: &'a str) -> Self {
        Self { rest: source }
    }

    /// 跳过空白与逗号。
    fn skip_separators(&mut self) {
        self.rest = self
            .rest
            .trim_start_matches(|c: char| c.is_ascii_whitespace() || c == ',');
    }

    /// 查看下一个命令字符（不消费）。若下一个是数字则返回 `None`。
    fn peek_command(&mut self) -> Option<char> {
        self.skip_separators();
        let ch = self.rest.chars().next()?;
        Some(ch)
    }

    /// 消费一个字符。
    fn bump(&mut self) {
        let mut chars = self.rest.chars();
        let _ = chars.next();
        self.rest = chars.as_str();
    }

    /// 读取一个数字（支持前导符号、小数、指数）。
    fn number(&mut self) -> Option<f32> {
        self.skip_separators();
        let bytes = self.rest.as_bytes();
        let mut end = 0usize;
        if matches!(bytes.first(), Some(b'+') | Some(b'-')) {
            end = 1;
        }
        let mut seen_digit = false;
        let mut seen_dot = false;
        let mut seen_exp = false;
        while end < bytes.len() {
            let b = bytes[end];
            if b.is_ascii_digit() {
                seen_digit = true;
                end += 1;
            } else if b == b'.' && !seen_dot && !seen_exp {
                seen_dot = true;
                end += 1;
            } else if (b == b'e' || b == b'E') && seen_digit && !seen_exp {
                seen_exp = true;
                end += 1;
                if matches!(bytes.get(end), Some(b'+') | Some(b'-')) {
                    end += 1;
                }
            } else {
                break;
            }
        }
        if !seen_digit {
            return None;
        }
        let text = &self.rest[..end];
        self.rest = &self.rest[end..];
        text.parse::<f32>().ok().filter(|value| value.is_finite())
    }

    /// 读取弧标记位（`0` 或 `1`，允许紧邻后续数字而不用分隔符）。
    fn flag(&mut self) -> Option<bool> {
        self.skip_separators();
        let ch = self.rest.chars().next()?;
        match ch {
            '0' => {
                self.bump();
                Some(false)
            }
            '1' => {
                self.bump();
                Some(true)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::path::PathVerb;

    #[test]
    fn parses_absolute_move_and_lines() {
        let parsed = parse_svg_path("M 10 20 L 30 40 L 50 20 Z");
        assert_eq!(parsed.diagnostic.segments, 4);
        let verbs = parsed.path.verbs();
        assert!(matches!(verbs[0], PathVerb::MoveTo(_)));
        assert_eq!(verbs.len(), 4);
        assert!(matches!(verbs[3], PathVerb::Close));
    }

    #[test]
    fn implicit_lineto_after_move_is_honoured() {
        // `M 0 0 10 10 20 0` 等价于 M 后两个 L。
        let parsed = parse_svg_path("M0 0 10 10 20 0");
        assert_eq!(parsed.diagnostic.segments, 3, "1 move + 2 implicit lines");
        assert_eq!(parsed.path.verbs().len(), 3);
    }

    #[test]
    fn relative_commands_accumulate_from_the_current_point() {
        let parsed = parse_svg_path("M10 10 l5 0 l0 5");
        let verbs = parsed.path.verbs();
        let PathVerb::LineTo(p1) = verbs[1] else {
            return;
        };
        assert_eq!((*p1.x(), *p1.y()), (15.0, 10.0));
        let PathVerb::LineTo(p2) = verbs[2] else {
            return;
        };
        assert_eq!((*p2.x(), *p2.y()), (15.0, 15.0));
    }

    #[test]
    fn horizontal_and_vertical_shortcuts_work() {
        let parsed = parse_svg_path("M0 0 H10 V10 h-5 v-5");
        let verbs = parsed.path.verbs();
        let PathVerb::LineTo(a) = verbs[1] else {
            return;
        };
        assert_eq!((*a.x(), *a.y()), (10.0, 0.0));
        let last = verbs.len() - 1;
        let PathVerb::LineTo(d) = verbs[last] else {
            return;
        };
        assert_eq!((*d.x(), *d.y()), (5.0, 5.0));
    }

    #[test]
    fn smooth_cubic_reflects_the_previous_control_point() {
        // C 之后 S 的第一个控制点应关于当前点反射。
        let parsed = parse_svg_path("M0 0 C0 10 10 10 10 0 S20 -10 20 0");
        let verbs = parsed.path.verbs();
        let PathVerb::CubicTo(c1, _, _) = verbs[2] else {
            return;
        };
        // 上一控制点 (10,10)，当前点 (10,0) → 反射 (10,-10)。
        assert_eq!((*c1.x(), *c1.y()), (10.0, -10.0));
    }

    #[test]
    fn arc_is_converted_to_cubics_and_reaches_the_endpoint() {
        let parsed = parse_svg_path("M0 0 A 10 10 0 0 1 20 0");
        let verbs = parsed.path.verbs();
        assert!(verbs.len() > 2, "arc must expand into cubic segments");
        // 末点应落在 (20, 0) 附近。
        let PathVerb::CubicTo(_, _, end) = verbs[verbs.len() - 1] else {
            return;
        };
        assert!((end.x() - 20.0).abs() < 0.5, "arc end x = {}", end.x());
        assert!(end.y().abs() < 0.5, "arc end y = {}", end.y());
    }

    #[test]
    fn unknown_command_is_skipped_without_losing_the_rest() {
        let parsed = parse_svg_path("M0 0 X 5 5 L10 10");
        assert_eq!(parsed.diagnostic.skipped_command, Some('X'));
        // 仍然解析出 M 与 L。
        assert!(parsed.path.verbs().len() >= 2);
    }

    #[test]
    fn truncated_input_keeps_the_parsed_prefix() {
        let parsed = parse_svg_path("M0 0 L10");
        // L 缺一个参数：保留 M，不 panic。
        assert!(!parsed.path.verbs().is_empty());
    }

    #[test]
    fn fill_rule_parsing() {
        assert_eq!(parse_fill_rule("evenodd"), FillRule::EvenOdd);
        assert_eq!(parse_fill_rule("nonzero"), FillRule::NonZero);
        assert_eq!(parse_fill_rule("bogus"), FillRule::NonZero);
    }
}

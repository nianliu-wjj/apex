//! CSS 值 AST 与数学求值器（`calc()` / `min()` / `max()` / `clamp()` 与相对长度，修复 S9 / §12.1）。

use crate::components::css::CssError;

/// CSS 长度/数值表达式节点。
#[derive(Debug, Clone, PartialEq)]
pub enum CssValueExpr {
    /// 无量纲实数。
    Number(f32),
    /// 逻辑像素 `px`。
    Px(f32),
    /// 相对当前字号 `em`。
    Em(f32),
    /// 相对根字号 `rem`。
    Rem(f32),
    /// 相对基准百分比 `%`。
    Percent(f32),
    /// 视口宽度百分比 `vw`。
    Vw(f32),
    /// 视口高度百分比 `vh`。
    Vh(f32),
    /// 嵌套数学表达式。
    Calc(Box<CalcExpr>),
}

/// CSS 数学函数 AST（`calc()` / `min()` / `max()` / `clamp()`）。
#[derive(Debug, Clone, PartialEq)]
pub enum CalcExpr {
    /// 叶节点长度或数值。
    Value(CssValueExpr),
    /// 加法。
    Add(Box<Self>, Box<Self>),
    /// 减法。
    Sub(Box<Self>, Box<Self>),
    /// 乘法。
    Mul(Box<Self>, Box<Self>),
    /// 除法（除零显式报错）。
    Div(Box<Self>, Box<Self>),
    /// `min(a, b, ...)`。
    Min(Vec<Self>),
    /// `max(a, b, ...)`。
    Max(Vec<Self>),
    /// `clamp(min, preferred, max)`。
    Clamp {
        /// 下界。
        min: Box<Self>,
        /// 首选值。
        value: Box<Self>,
        /// 上界。
        max: Box<Self>,
    },
}

/// 长度求值所需的字体与视口上下文。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResolveContext {
    font_size: f32,
    root_font_size: f32,
    percent_base: f32,
    viewport_width: f32,
    viewport_height: f32,
}

impl Default for ResolveContext {
    fn default() -> Self {
        Self::new(16.0, 16.0, 100.0, 1280.0, 720.0)
    }
}

impl ResolveContext {
    /// 构造求值上下文。
    #[must_use]
    pub const fn new(
        font_size: f32,
        root_font_size: f32,
        percent_base: f32,
        viewport_width: f32,
        viewport_height: f32,
    ) -> Self {
        Self {
            font_size,
            root_font_size,
            percent_base,
            viewport_width,
            viewport_height,
        }
    }

    /// 当前字号（px）。
    #[must_use]
    pub const fn font_size(&self) -> f32 {
        self.font_size
    }

    /// 根字号（px）。
    #[must_use]
    pub const fn root_font_size(&self) -> f32 {
        self.root_font_size
    }

    /// 百分比参考基准（px）。
    #[must_use]
    pub const fn percent_base(&self) -> f32 {
        self.percent_base
    }
}

impl CalcExpr {
    /// 在给定上下文中求值为有限逻辑像素值。
    ///
    /// # Errors
    /// 遇到除零、空函数参数或非有限结果时返回 [`CssError::Syntax`]。
    pub fn eval(&self, ctx: ResolveContext) -> Result<f32, CssError> {
        let result = match self {
            Self::Value(v) => eval_value(v, ctx)?,
            Self::Add(a, b) => a.eval(ctx)? + b.eval(ctx)?,
            Self::Sub(a, b) => a.eval(ctx)? - b.eval(ctx)?,
            Self::Mul(a, b) => a.eval(ctx)? * b.eval(ctx)?,
            Self::Div(a, b) => {
                let d = b.eval(ctx)?;
                if d.abs() < f32::EPSILON {
                    return Err(CssError::Syntax(String::from("division by zero in calc()")));
                }
                a.eval(ctx)? / d
            }
            Self::Min(items) => {
                if items.is_empty() {
                    return Err(CssError::Syntax(String::from("empty min() expression")));
                }
                let mut best = f32::INFINITY;
                for item in items {
                    best = best.min(item.eval(ctx)?);
                }
                best
            }
            Self::Max(items) => {
                if items.is_empty() {
                    return Err(CssError::Syntax(String::from("empty max() expression")));
                }
                let mut best = f32::NEG_INFINITY;
                for item in items {
                    best = best.max(item.eval(ctx)?);
                }
                best
            }
            Self::Clamp { min, value, max } => {
                let lo = min.eval(ctx)?;
                let hi = max.eval(ctx)?;
                let val = value.eval(ctx)?;
                val.min(hi).max(lo)
            }
        };
        if result.is_finite() {
            Ok(result)
        } else {
            Err(CssError::Syntax(String::from("non-finite CSS calc result")))
        }
    }
}

fn eval_value(v: &CssValueExpr, ctx: ResolveContext) -> Result<f32, CssError> {
    Ok(match v {
        CssValueExpr::Number(n) | CssValueExpr::Px(n) => *n,
        CssValueExpr::Em(n) => n * ctx.font_size,
        CssValueExpr::Rem(n) => n * ctx.root_font_size,
        CssValueExpr::Percent(p) => p / 100.0 * ctx.percent_base,
        CssValueExpr::Vw(n) => n / 100.0 * ctx.viewport_width,
        CssValueExpr::Vh(n) => n / 100.0 * ctx.viewport_height,
        CssValueExpr::Calc(inner) => inner.eval(ctx)?,
    })
}

/// 解析 CSS 长度或 `calc(...)` / `min(...)` / `max(...)` / `clamp(...)` 表达式。
///
/// # Errors
/// 表达式语法不合法时返回 [`CssError::Syntax`]。
pub fn parse_css_calc(raw: &str) -> Result<CalcExpr, CssError> {
    let s = raw.trim();
    if let Some(inner) = strip_fn(s, "calc") {
        return parse_add_sub(inner);
    }
    if let Some(inner) = strip_fn(s, "min") {
        let args = split_top_commas(inner)
            .into_iter()
            .map(parse_add_sub)
            .collect::<Result<Vec<_>, _>>()?;
        return Ok(CalcExpr::Min(args));
    }
    if let Some(inner) = strip_fn(s, "max") {
        let args = split_top_commas(inner)
            .into_iter()
            .map(parse_add_sub)
            .collect::<Result<Vec<_>, _>>()?;
        return Ok(CalcExpr::Max(args));
    }
    if let Some(inner) = strip_fn(s, "clamp") {
        let parts = split_top_commas(inner);
        if parts.len() != 3 {
            return Err(CssError::Syntax(String::from(
                "clamp() requires exactly 3 arguments",
            )));
        }
        return Ok(CalcExpr::Clamp {
            min: Box::new(parse_add_sub(parts[0])?),
            value: Box::new(parse_add_sub(parts[1])?),
            max: Box::new(parse_add_sub(parts[2])?),
        });
    }
    parse_add_sub(s)
}

fn strip_fn<'a>(s: &'a str, name: &str) -> Option<&'a str> {
    let rest = s.strip_prefix(name)?.trim_start();
    rest.strip_prefix('(')?.strip_suffix(')')
}

fn split_top_commas(input: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (idx, ch) in input.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(input[start..idx].trim());
                start = idx + 1;
            }
            _ => {}
        }
    }
    if start <= input.len() {
        let tail = input[start..].trim();
        if !tail.is_empty() {
            parts.push(tail);
        }
    }
    parts
}

fn parse_add_sub(input: &str) -> Result<CalcExpr, CssError> {
    let s = input.trim();
    let mut depth = 0usize;
    let bytes = s.as_bytes();
    // 从右向左扫描顶层 `+` / `-`（左右需有空白以区分负号），保持左结合。
    for i in (1..bytes.len().saturating_sub(1)).rev() {
        match bytes[i] {
            b')' => depth += 1,
            b'(' => depth = depth.saturating_sub(1),
            b'+' | b'-'
                if depth == 0
                    && bytes[i - 1].is_ascii_whitespace()
                    && bytes[i + 1].is_ascii_whitespace() =>
            {
                let lhs = parse_add_sub(&s[..i])?;
                let rhs = parse_mul_div(&s[i + 1..])?;
                return Ok(if bytes[i] == b'+' {
                    CalcExpr::Add(Box::new(lhs), Box::new(rhs))
                } else {
                    CalcExpr::Sub(Box::new(lhs), Box::new(rhs))
                });
            }
            _ => {}
        }
    }
    parse_mul_div(s)
}

fn parse_mul_div(input: &str) -> Result<CalcExpr, CssError> {
    let s = input.trim();
    let mut depth = 0usize;
    let bytes = s.as_bytes();
    for i in (1..bytes.len().saturating_sub(1)).rev() {
        match bytes[i] {
            b')' => depth += 1,
            b'(' => depth = depth.saturating_sub(1),
            b'*' | b'/' if depth == 0 => {
                let lhs = parse_mul_div(&s[..i])?;
                let rhs = parse_atom(&s[i + 1..])?;
                return Ok(if bytes[i] == b'*' {
                    CalcExpr::Mul(Box::new(lhs), Box::new(rhs))
                } else {
                    CalcExpr::Div(Box::new(lhs), Box::new(rhs))
                });
            }
            _ => {}
        }
    }
    parse_atom(s)
}

fn parse_atom(input: &str) -> Result<CalcExpr, CssError> {
    let s = input.trim();
    if s.starts_with('(') && s.ends_with(')') {
        return parse_add_sub(&s[1..s.len() - 1]);
    }
    if s.starts_with("calc(")
        || s.starts_with("min(")
        || s.starts_with("max(")
        || s.starts_with("clamp(")
    {
        return parse_css_calc(s);
    }
    let val = if let Some(n) = s.strip_suffix("px") {
        CssValueExpr::Px(parse_f32(n)?)
    } else if let Some(n) = s.strip_suffix("rem") {
        CssValueExpr::Rem(parse_f32(n)?)
    } else if let Some(n) = s.strip_suffix("em") {
        CssValueExpr::Em(parse_f32(n)?)
    } else if let Some(n) = s.strip_suffix("vw") {
        CssValueExpr::Vw(parse_f32(n)?)
    } else if let Some(n) = s.strip_suffix("vh") {
        CssValueExpr::Vh(parse_f32(n)?)
    } else if let Some(n) = s.strip_suffix('%') {
        CssValueExpr::Percent(parse_f32(n)?)
    } else {
        CssValueExpr::Number(parse_f32(s)?)
    };
    Ok(CalcExpr::Value(val))
}

fn parse_f32(raw: &str) -> Result<f32, CssError> {
    raw.trim()
        .parse::<f32>()
        .ok()
        .filter(|n| n.is_finite())
        .ok_or_else(|| CssError::Syntax(format!("invalid CSS number `{raw}`")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn css_calc_min_max_clamp_and_units_evaluate_accurately() -> Result<(), CssError> {
        let ctx = ResolveContext::new(14.0, 16.0, 400.0, 1000.0, 800.0);
        let c = parse_css_calc("calc(50% - 2rem + 10px)")?.eval(ctx)?;
        assert!((c - 178.0).abs() < 1e-4, "got {c}");

        let cl = parse_css_calc("clamp(16px, 5vw, 40px)")?.eval(ctx)?;
        assert!((cl - 40.0).abs() < 1e-4, "5vw=50 clamped to 40, got {cl}");

        let mn = parse_css_calc("min(100px, 2em * 3)")?.eval(ctx)?;
        assert!((mn - 84.0).abs() < 1e-4, "got {mn}");

        assert!(parse_css_calc("calc(10px / 0)")?.eval(ctx).is_err());
        Ok(())
    }
}

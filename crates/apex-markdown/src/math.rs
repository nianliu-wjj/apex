//! KaTeX-inspired math font metrics and vertical/horizontal box layout engine.

/// Font metric parameters for mathematical typesetting (in em units scaled by `font_size`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MathMetrics {
    font_size: f32,
    axis_height: f32,
    rule_thickness: f32,
    sup_shift: f32,
    sub_shift: f32,
}

impl MathMetrics {
    /// Creates standard Computer Modern / KaTeX-style metrics for `font_size` logical pixels.
    #[must_use]
    pub fn for_font_size(font_size: f32) -> Self {
        let size = font_size.clamp(8.0, 96.0);
        Self {
            font_size: size,
            axis_height: size * 0.25,
            rule_thickness: (size * 0.04).max(1.0),
            sup_shift: size * 0.42,
            sub_shift: size * 0.24,
        }
    }

    /// Base font size in logical pixels.
    #[must_use]
    pub const fn font_size(self) -> f32 {
        self.font_size
    }

    /// Math axis height above baseline.
    #[must_use]
    pub const fn axis_height(self) -> f32 {
        self.axis_height
    }

    /// Fraction bar rule thickness.
    #[must_use]
    pub const fn rule_thickness(self) -> f32 {
        self.rule_thickness
    }
}

/// Parsed mathematical layout atom.
#[derive(Debug, Clone, PartialEq)]
pub enum MathAtom {
    /// Ordinary symbol or identifier.
    Symbol(String),
    /// Vertical stacked fraction `\frac{num}{den}`.
    Fraction {
        /// Numerator box.
        numerator: Box<MathBox>,
        /// Denominator box.
        denominator: Box<MathBox>,
    },
    /// Superscript/subscript script attachment `base^{sup}_{sub}`.
    Script {
        /// Base expression.
        base: Box<MathBox>,
        /// Optional superscript box.
        sup: Option<Box<MathBox>>,
        /// Optional subscript box.
        sub: Option<Box<MathBox>>,
    },
}

/// Laid-out mathematical box carrying width, ascent above baseline, descent below baseline, and atoms.
#[derive(Debug, Clone, PartialEq)]
pub struct MathBox {
    width: f32,
    ascent: f32,
    descent: f32,
    atoms: Vec<MathAtom>,
}

impl MathBox {
    /// Width in logical pixels.
    #[must_use]
    pub const fn width(&self) -> f32 {
        self.width
    }

    /// Height above the mathematical baseline.
    #[must_use]
    pub const fn ascent(&self) -> f32 {
        self.ascent
    }

    /// Depth below the mathematical baseline.
    #[must_use]
    pub const fn descent(&self) -> f32 {
        self.descent
    }

    /// Total vertical box height (`ascent + descent`).
    #[must_use]
    pub const fn total_height(&self) -> f32 {
        self.ascent + self.descent
    }

    /// Laid-out atoms inside this box.
    #[must_use]
    pub fn atoms(&self) -> &[MathAtom] {
        &self.atoms
    }
}

/// Parses and lays out a TeX math expression (supporting `\frac{a}{b}`, `x^n`, `x_i`, and symbols).
#[must_use]
pub fn layout_math(expr: &str, metrics: MathMetrics) -> MathBox {
    let trimmed = expr.trim();
    if let Some(rest) = trimmed.strip_prefix("\\frac")
        && let Some((num_str, after_num)) = take_brace_group(rest)
        && let Some((den_str, _)) = take_brace_group(after_num)
    {
        let sub_metrics = MathMetrics::for_font_size(metrics.font_size * 0.8);
        let num = layout_math(num_str, sub_metrics);
        let den = layout_math(den_str, sub_metrics);
        let width = num.width.max(den.width) + metrics.font_size * 0.25;
        let ascent = metrics.axis_height + metrics.rule_thickness * 2.0 + num.total_height();
        let descent =
            (den.total_height() + metrics.rule_thickness * 2.0 - metrics.axis_height).max(0.0);
        return MathBox {
            width,
            ascent,
            descent,
            atoms: vec![MathAtom::Fraction {
                numerator: Box::new(num),
                denominator: Box::new(den),
            }],
        };
    }

    if let Some((base_str, sup_str)) = trimmed.split_once('^') {
        let base = layout_math(base_str, metrics);
        let sup_metrics = MathMetrics::for_font_size(metrics.font_size * 0.7);
        let sup = layout_math(strip_braces(sup_str), sup_metrics);
        let width = base.width + sup.width;
        let ascent = base.ascent.max(metrics.sup_shift + sup.ascent);
        let descent = base.descent;
        return MathBox {
            width,
            ascent,
            descent,
            atoms: vec![MathAtom::Script {
                base: Box::new(base),
                sup: Some(Box::new(sup)),
                sub: None,
            }],
        };
    }

    if let Some((base_str, sub_str)) = trimmed.split_once('_') {
        let base = layout_math(base_str, metrics);
        let sub_metrics = MathMetrics::for_font_size(metrics.font_size * 0.7);
        let sub = layout_math(strip_braces(sub_str), sub_metrics);
        let width = base.width + sub.width;
        let ascent = base.ascent;
        let descent = base.descent.max(metrics.sub_shift + sub.descent);
        return MathBox {
            width,
            ascent,
            descent,
            atoms: vec![MathAtom::Script {
                base: Box::new(base),
                sup: None,
                sub: Some(Box::new(sub)),
            }],
        };
    }

    let char_count = trimmed.chars().count().max(1) as f32;
    MathBox {
        width: char_count * metrics.font_size * 0.56,
        ascent: metrics.font_size * 0.72,
        descent: metrics.font_size * 0.22,
        atoms: vec![MathAtom::Symbol(trimmed.to_owned())],
    }
}

fn strip_braces(s: &str) -> &str {
    let t = s.trim();
    t.strip_prefix('{')
        .and_then(|inner| inner.strip_suffix('}'))
        .unwrap_or(t)
}

fn take_brace_group(input: &str) -> Option<(&str, &str)> {
    let trimmed = input.trim_start();
    let rest = trimmed.strip_prefix('{')?;
    let mut depth = 1usize;
    for (idx, ch) in rest.char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some((&rest[..idx], &rest[idx + 1..]));
                }
            }
            _ => {}
        }
    }
    None
}

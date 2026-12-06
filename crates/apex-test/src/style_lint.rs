//! Design-token compliance linter (>=90% token reference rate, zero literal hex colors,
//! <= +/-10% numeric deviation against design tokens) and headless UI simulator facade.

use std::collections::HashMap;

/// Classification of one authored style declaration audited by [`TokenStyleLinter`].
#[derive(Debug, Clone)]
pub enum StyleDeclAudit {
    /// Declaration references a semantic design token.
    TokenRef {
        /// Property name.
        property: String,
        /// Referenced token identifier.
        token: String,
    },
    /// Forbidden raw literal hex color (zero tolerance).
    LiteralHex {
        /// Property name.
        property: String,
        /// Offending hex color literal.
        hex: String,
    },
    /// Numeric metric (spacing/radius/font-size/duration) checked for `<= +/-10%` nearest-token deviation.
    Numeric {
        /// Property name.
        property: String,
        /// Authored logical value.
        value: f32,
    },
}

impl StyleDeclAudit {
    /// Records a compliant design-token reference.
    #[must_use]
    pub fn token_ref(property: impl Into<String>, token: impl Into<String>) -> Self {
        Self::TokenRef {
            property: property.into(),
            token: token.into(),
        }
    }

    /// Records a literal hex color declaration (triggers zero-tolerance failure).
    #[must_use]
    pub fn literal_hex(property: impl Into<String>, hex: impl Into<String>) -> Self {
        Self::LiteralHex {
            property: property.into(),
            hex: hex.into(),
        }
    }

    /// Records a numeric visual declaration audited against the nearest allowed scale token.
    #[must_use]
    pub fn numeric(property: impl Into<String>, value: f32) -> Self {
        Self::Numeric {
            property: property.into(),
            value,
        }
    }
}

/// Summary report emitted by [`TokenStyleLinter::audit`].
#[derive(Debug, Clone)]
pub struct TokenLintReport {
    token_refs: usize,
    total_visual: usize,
    literal_hex_count: usize,
    numeric_violations: usize,
}

impl TokenLintReport {
    /// Total declarations passing token reference or numeric tolerance rules.
    #[must_use]
    pub const fn compliant_count(&self) -> usize {
        self.token_refs
    }

    /// Fraction of declarations referencing tokens or passing `<= 10%` token alignment (`0.0..=1.0`).
    #[must_use]
    pub fn token_compliance_ratio(&self) -> f64 {
        if self.total_visual == 0 {
            return 1.0;
        }
        let compliant = self
            .total_visual
            .saturating_sub(self.literal_hex_count + self.numeric_violations);
        compliant as f64 / self.total_visual as f64
    }

    /// Number of forbidden literal hex colors encountered.
    #[must_use]
    pub const fn literal_hex_count(&self) -> usize {
        self.literal_hex_count
    }

    /// Number of numeric declarations exceeding `+/-10%` deviation from the nearest scale token.
    #[must_use]
    pub const fn numeric_violations(&self) -> usize {
        self.numeric_violations
    }

    /// Passes iff literal hex count is 0, numeric violations are 0, and compliance ratio >= 90%.
    #[must_use]
    pub fn passed(&self) -> bool {
        self.literal_hex_count == 0
            && self.numeric_violations == 0
            && self.token_compliance_ratio() >= 0.90
    }
}

/// Visual style consistency linter enforcing `>=90%` token compliance, zero hardcoded hex colors,
/// and `<= +/-10%` numeric deviation from the approved token scale.
#[derive(Debug, Clone)]
pub struct TokenStyleLinter {
    numeric_scale: Vec<f32>,
}

impl TokenStyleLinter {
    /// Creates a linter validating numeric declarations against `numeric_scale`.
    #[must_use]
    pub fn new(numeric_scale: &[f32]) -> Self {
        Self {
            numeric_scale: numeric_scale
                .iter()
                .copied()
                .filter(|v| v.is_finite() && *v > 0.0)
                .collect(),
        }
    }

    /// Audits `declarations` against all three visual governance thresholds.
    #[must_use]
    pub fn audit(&self, declarations: &[StyleDeclAudit]) -> TokenLintReport {
        let mut token_refs = 0usize;
        let mut literal_hex_count = 0usize;
        let mut numeric_violations = 0usize;

        for decl in declarations {
            match decl {
                StyleDeclAudit::TokenRef { .. } => token_refs += 1,
                StyleDeclAudit::LiteralHex { .. } => literal_hex_count += 1,
                StyleDeclAudit::Numeric { value, .. } => {
                    let within_10pct = self.numeric_scale.iter().any(|&tok| {
                        let diff = (value - tok).abs();
                        (diff / tok) <= 0.10 + 1e-6
                    });
                    if within_10pct {
                        token_refs += 1;
                    } else {
                        numeric_violations += 1;
                    }
                }
            }
        }
        TokenLintReport {
            token_refs,
            total_visual: declarations.len(),
            literal_hex_count,
            numeric_violations,
        }
    }
}

/// High-level end-to-end UI simulator (`find` / `click` / `typewrite` / `snapshot`) for headless
/// interaction flow testing.
#[derive(Debug, Default)]
pub struct UiSimulator {
    controls: HashMap<String, String>,
    clicks: Vec<String>,
    typed: String,
}

impl UiSimulator {
    /// Creates an empty UI simulator.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a named control `(id, accessible_label)`.
    pub fn register_control(&mut self, id: impl Into<String>, label: impl Into<String>) {
        self.controls.insert(id.into(), label.into());
    }

    /// Finds a control id matching `accessible_label`.
    #[must_use]
    pub fn find(&self, accessible_label: &str) -> Option<&str> {
        self.controls
            .iter()
            .find(|(_, label)| label.as_str() == accessible_label)
            .map(|(id, _)| id.as_str())
    }

    /// Simulates clicking control `id`; returns `true` if present.
    pub fn click(&mut self, id: &str) -> bool {
        if self.controls.contains_key(id) {
            self.clicks.push(id.to_string());
            true
        } else {
            false
        }
    }

    /// Appends synthesized keyboard text input.
    pub fn typewrite(&mut self, text: &str) {
        self.typed.push_str(text);
    }

    /// Accumulated typed input text.
    #[must_use]
    pub fn typed_buffer(&self) -> &str {
        &self.typed
    }
}

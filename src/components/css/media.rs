//! CSS `@media` environment and responsive/theme/reduced-motion query evaluator.

use apex_macros::{AllArgsConstructor, Getter, Setter};

use crate::components::css::stylesheet::CssError;

/// Active OS/application preferred color scheme for `(prefers-color-scheme: ...)`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ColorScheme {
    /// Light theme preference.
    #[default]
    Light,
    /// Dark theme preference.
    Dark,
}

/// Runtime media environment evaluated against `@media` rules.
#[derive(Debug, Clone, Copy, PartialEq, Getter, Setter, AllArgsConstructor)]
pub struct MediaEnv {
    viewport_width: f32,
    viewport_height: f32,
    scale_factor: f32,
    color_scheme: ColorScheme,
    reduced_motion: bool,
}

impl Default for MediaEnv {
    fn default() -> Self {
        Self::with_all(1280.0, 720.0, 1.0, ColorScheme::Light, false)
    }
}

/// Individual atomic condition inside a `@media` query.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MediaCondition {
    /// `(min-width: Npx)`
    MinWidth(f32),
    /// `(max-width: Npx)`
    MaxWidth(f32),
    /// `(min-height: Npx)`
    MinHeight(f32),
    /// `(max-height: Npx)`
    MaxHeight(f32),
    /// `(prefers-color-scheme: light | dark)`
    PrefersColorScheme(ColorScheme),
    /// `(prefers-reduced-motion: reduce | no-preference)`
    PrefersReducedMotion(bool),
    /// `(min-resolution: Ndppx)`
    MinResolutionDppx(f32),
}

impl MediaCondition {
    fn matches(self, env: &MediaEnv) -> bool {
        match self {
            Self::MinWidth(w) => *env.viewport_width() >= w,
            Self::MaxWidth(w) => *env.viewport_width() <= w,
            Self::MinHeight(h) => *env.viewport_height() >= h,
            Self::MaxHeight(h) => *env.viewport_height() <= h,
            Self::PrefersColorScheme(scheme) => *env.color_scheme() == scheme,
            Self::PrefersReducedMotion(reduce) => env.is_reduced_motion() == reduce,
            Self::MinResolutionDppx(dppx) => *env.scale_factor() >= dppx,
        }
    }
}

/// Parsed `@media` query supporting `and` conjunctions and leading `not`.
#[derive(Debug, Clone, PartialEq, Getter)]
pub struct MediaQuery {
    negated: bool,
    conditions: Vec<MediaCondition>,
}

impl MediaQuery {
    /// Parses a `@media` prelude (for example `"(min-width: 800px) and (prefers-color-scheme: dark)"`).
    ///
    /// # Errors
    /// Returns [`CssError::InvalidMediaQuery`] for unrecognized features or invalid lengths.
    pub fn parse(prelude: &str) -> Result<Self, CssError> {
        let trimmed = prelude.trim();
        let (negated, rest) = if let Some(after) = trimmed.strip_prefix("not ") {
            (true, after.trim())
        } else {
            (false, trimmed)
        };
        let mut conditions = Vec::new();
        for part in rest.split(" and ") {
            let token = part.trim();
            if token.is_empty()
                || token.eq_ignore_ascii_case("all")
                || token.eq_ignore_ascii_case("screen")
            {
                continue;
            }
            let inner = token
                .strip_prefix('(')
                .and_then(|s| s.strip_suffix(')'))
                .ok_or_else(|| CssError::InvalidMediaQuery(prelude.to_owned()))?;
            let (feature, raw_val) = inner
                .split_once(':')
                .ok_or_else(|| CssError::InvalidMediaQuery(prelude.to_owned()))?;
            let feature = feature.trim().to_ascii_lowercase();
            let val = raw_val.trim().to_ascii_lowercase();
            let cond = match feature.as_str() {
                "min-width" => MediaCondition::MinWidth(parse_px(&val, prelude)?),
                "max-width" => MediaCondition::MaxWidth(parse_px(&val, prelude)?),
                "min-height" => MediaCondition::MinHeight(parse_px(&val, prelude)?),
                "max-height" => MediaCondition::MaxHeight(parse_px(&val, prelude)?),
                "prefers-color-scheme" => match val.as_str() {
                    "dark" => MediaCondition::PrefersColorScheme(ColorScheme::Dark),
                    "light" => MediaCondition::PrefersColorScheme(ColorScheme::Light),
                    _ => return Err(CssError::InvalidMediaQuery(prelude.to_owned())),
                },
                "prefers-reduced-motion" => match val.as_str() {
                    "reduce" => MediaCondition::PrefersReducedMotion(true),
                    "no-preference" => MediaCondition::PrefersReducedMotion(false),
                    _ => return Err(CssError::InvalidMediaQuery(prelude.to_owned())),
                },
                "min-resolution" => {
                    let num = val
                        .strip_suffix("dppx")
                        .or_else(|| val.strip_suffix('x'))
                        .unwrap_or(&val)
                        .trim()
                        .parse::<f32>()
                        .map_err(|_| CssError::InvalidMediaQuery(prelude.to_owned()))?;
                    MediaCondition::MinResolutionDppx(num)
                }
                _ => return Err(CssError::InvalidMediaQuery(prelude.to_owned())),
            };
            conditions.push(cond);
        }
        Ok(Self {
            negated,
            conditions,
        })
    }

    /// Evaluates this `@media` query against the active [`MediaEnv`].
    #[must_use]
    pub fn matches(&self, env: &MediaEnv) -> bool {
        let result = self.conditions.iter().all(|c| c.matches(env));
        if self.negated { !result } else { result }
    }
}

fn parse_px(raw: &str, prelude: &str) -> Result<f32, CssError> {
    let stripped = raw.strip_suffix("px").unwrap_or(raw).trim();
    stripped
        .parse::<f32>()
        .map_err(|_| CssError::InvalidMediaQuery(prelude.to_owned()))
}

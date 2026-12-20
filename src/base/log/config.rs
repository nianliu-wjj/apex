//! Logger configuration, target directives, and environment parsing.

use std::str::FromStr;

use crate::log::error::LogError;
use crate::log::level::Level;

/// Default log text template containing the six supported placeholders.
pub const DEFAULT_TEMPLATE: &str = "{t} {l} {target} {trace} {span} {m}";

/// Wire serialization format produced by built-in sinks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Format {
    /// Human-readable line formatted via [`Config::template`].
    #[default]
    Text,
    /// Structured single-line JSON object suitable for log ingestion pipelines.
    Json,
}

impl FromStr for Format {
    type Err = LogError;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "text" | "compact" => Ok(Self::Text),
            "json" => Ok(Self::Json),
            other => Err(LogError::InvalidFormat(other.to_owned())),
        }
    }
}

/// Per-target verbosity override matched by prefix (for example `apex.render=debug`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetRule {
    target_prefix: String,
    level: Level,
}

impl TargetRule {
    /// Creates a new validated target filtering rule.
    ///
    /// # Errors
    /// Returns [`LogError::InvalidDirective`] when `target_prefix` is empty.
    pub fn new(target_prefix: impl Into<String>, level: Level) -> Result<Self, LogError> {
        let prefix = target_prefix.into().trim().to_owned();
        if prefix.is_empty() {
            return Err(LogError::InvalidDirective(String::from("<empty target>")));
        }
        Ok(Self {
            target_prefix: prefix,
            level,
        })
    }

    /// Returns the target prefix matched by this rule.
    #[must_use]
    pub fn target_prefix(&self) -> &str {
        &self.target_prefix
    }

    /// Returns the maximum enabled level for matching targets.
    #[must_use]
    pub const fn level(&self) -> Level {
        self.level
    }

    /// Returns true if `target` matches this prefix on a module/dot boundary.
    #[must_use]
    pub fn matches(&self, target: &str) -> bool {
        if target == self.target_prefix {
            return true;
        }
        target
            .strip_prefix(&self.target_prefix)
            .is_some_and(|rest| rest.starts_with('.') || rest.starts_with("::"))
    }
}

/// Runtime logger configuration controlling level, format, template, and spans.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    level: Level,
    format: Format,
    template: &'static str,
    color: bool,
    spans: bool,
    target_rules: Vec<TargetRule>,
}

impl Default for Config {
    fn default() -> Self {
        Self::new()
    }
}

impl Config {
    /// Creates the default production configuration (`Warn`, text output, spans disabled).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            level: Level::Warn,
            format: Format::Text,
            template: DEFAULT_TEMPLATE,
            color: false,
            spans: false,
            target_rules: Vec::new(),
        }
    }

    /// Parses configuration from `APEX_LOG`, `APEX_LOG_FORMAT`, `APEX_LOG_SPANS`, and `APEX_LOG_COLOR`.
    ///
    /// # Errors
    /// Returns [`LogError`] if any configured environment directive is invalid.
    pub fn from_env() -> Result<Self, LogError> {
        Self::from_env_with_prefix("APEX_LOG")
    }

    /// Parses configuration from `<prefix>`, `<prefix>_FORMAT`, `<prefix>_SPANS`, and `<prefix>_COLOR`.
    ///
    /// This allows reusing the logging crate in external projects with any custom environment prefix.
    ///
    /// # Errors
    /// Returns [`LogError`] if any configured environment directive is invalid.
    pub fn from_env_with_prefix(prefix: &str) -> Result<Self, LogError> {
        let mut config = Self::new();
        if let Ok(raw) = std::env::var(prefix) {
            config.apply_directive_list(&raw)?;
        }
        let format_key = format!("{prefix}_FORMAT");
        if let Ok(raw) = std::env::var(&format_key)
            && !raw.trim().is_empty()
        {
            config.format = Format::from_str(&raw)?;
        }
        let spans_key = format!("{prefix}_SPANS");
        if let Ok(raw) = std::env::var(&spans_key) {
            config.spans = parse_env_bool(&raw);
        }
        let color_key = format!("{prefix}_COLOR");
        if let Ok(raw) = std::env::var(&color_key) {
            config.color = parse_env_bool(&raw);
        }
        Ok(config)
    }

    /// Parses a comma-separated directive string (for example `warn,apex.render=debug,apex.layout=trace`).
    ///
    /// # Errors
    /// Returns [`LogError`] when any directive or level name cannot be parsed.
    pub fn apply_directive_list(&mut self, directives: &str) -> Result<(), LogError> {
        for part in directives.split(',') {
            let trimmed = part.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some((target, raw_level)) = trimmed.split_once('=') {
                let level = Level::from_str(raw_level)?;
                self.target_rules.push(TargetRule::new(target, level)?);
            } else {
                self.level = Level::from_str(trimmed)?;
            }
        }
        Ok(())
    }

    /// Sets the default global maximum level.
    #[must_use]
    pub const fn with_level(mut self, level: Level) -> Self {
        self.level = level;
        self
    }

    /// Sets the output serialization format.
    #[must_use]
    pub const fn with_format(mut self, format: Format) -> Self {
        self.format = format;
        self
    }

    /// Sets the text template supporting `{t}`, `{l}`, `{target}`, `{trace}`, `{span}`, and `{m}`.
    #[must_use]
    pub const fn with_template(mut self, template: &'static str) -> Self {
        self.template = template;
        self
    }

    /// Enables or disables ANSI color codes in text output.
    #[must_use]
    pub const fn with_color(mut self, color: bool) -> Self {
        self.color = color;
        self
    }

    /// Enables or disables span lifecycle logging and span path rendering.
    #[must_use]
    pub const fn with_spans(mut self, spans: bool) -> Self {
        self.spans = spans;
        self
    }

    /// Appends a per-target verbosity override.
    ///
    /// # Errors
    /// Returns [`LogError::InvalidDirective`] when `target_prefix` is empty.
    pub fn with_target_filter(
        mut self,
        target_prefix: impl Into<String>,
        level: Level,
    ) -> Result<Self, LogError> {
        self.target_rules
            .push(TargetRule::new(target_prefix, level)?);
        Ok(self)
    }

    /// Returns the default maximum level.
    #[must_use]
    pub const fn level(&self) -> Level {
        self.level
    }

    /// Updates the default maximum level in place.
    pub fn set_level(&mut self, level: Level) {
        self.level = level;
    }

    /// Returns the configured serialization format.
    #[must_use]
    pub const fn format(&self) -> Format {
        self.format
    }

    /// Returns the text template string.
    #[must_use]
    pub const fn template(&self) -> &'static str {
        self.template
    }

    /// Returns whether ANSI colors are enabled.
    #[must_use]
    pub const fn color(&self) -> bool {
        self.color
    }

    /// Returns whether span diagnostics are enabled.
    #[must_use]
    pub const fn spans(&self) -> bool {
        self.spans
    }

    /// Returns all configured per-target filter rules.
    #[must_use]
    pub fn target_rules(&self) -> &[TargetRule] {
        &self.target_rules
    }

    /// Computes the highest level active across the default level and all target overrides.
    #[must_use]
    pub fn max_effective_level(&self) -> Level {
        let mut max_level = self.level;
        for rule in &self.target_rules {
            if rule.level() > max_level {
                max_level = rule.level();
            }
        }
        max_level
    }

    /// Computes the effective maximum level for a specific `target`.
    ///
    /// Longest matching prefix wins; if multiple rules share the same prefix length, the last wins.
    #[must_use]
    pub fn effective_level_for(&self, target: &str) -> Level {
        let mut best: Option<(usize, Level)> = None;
        for rule in &self.target_rules {
            if rule.matches(target) {
                let len = rule.target_prefix().len();
                match best {
                    Some((best_len, _)) if len < best_len => {}
                    _ => best = Some((len, rule.level())),
                }
            }
        }
        best.map_or(self.level, |(_, level)| level)
    }
}

fn parse_env_bool(raw: &str) -> bool {
    matches!(
        raw.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}

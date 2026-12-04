//! Runtime internationalization (`I18n`), pluralization, RTL direction mirroring, and number formatting.

use std::collections::BTreeMap;

use apex_components::Direction;

/// Plural variants for a localized message key (`{n}` placeholder replaced at format time).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluralForms {
    zero: Option<String>,
    one: String,
    other: String,
}

impl PluralForms {
    /// Creates plural forms (`one` for `n == 1`, `other` otherwise).
    #[must_use]
    pub fn new(one: impl Into<String>, other: impl Into<String>) -> Self {
        Self {
            zero: None,
            one: one.into(),
            other: other.into(),
        }
    }

    /// Adds an explicit zero form (`n == 0`).
    #[must_use]
    pub fn with_zero(mut self, zero: impl Into<String>) -> Self {
        self.zero = Some(zero.into());
        self
    }

    fn format(&self, count: u64) -> String {
        let template = if count == 0
            && let Some(z) = &self.zero
        {
            z.as_str()
        } else if count == 1 {
            self.one.as_str()
        } else {
            self.other.as_str()
        };
        template.replace("{n}", &count.to_string())
    }
}

/// Message catalog for one BCP-47 locale tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocaleCatalog {
    id: String,
    direction: Direction,
    messages: BTreeMap<String, String>,
    plurals: BTreeMap<String, PluralForms>,
    thousands_sep: char,
    decimal_sep: char,
}

impl LocaleCatalog {
    /// Creates an empty locale catalog with explicit LTR/RTL direction.
    #[must_use]
    pub fn new(id: impl Into<String>, direction: Direction) -> Self {
        Self {
            id: id.into(),
            direction,
            messages: BTreeMap::new(),
            plurals: BTreeMap::new(),
            thousands_sep: ',',
            decimal_sep: '.',
        }
    }

    /// Inserts a localized message string.
    #[must_use]
    pub fn with_message(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.messages.insert(key.into(), value.into());
        self
    }

    /// Inserts a pluralized message template.
    #[must_use]
    pub fn with_plural(mut self, key: impl Into<String>, forms: PluralForms) -> Self {
        self.plurals.insert(key.into(), forms);
        self
    }

    /// Sets number formatting separators.
    #[must_use]
    pub const fn with_number_separators(mut self, thousands: char, decimal: char) -> Self {
        self.thousands_sep = thousands;
        self.decimal_sep = decimal;
        self
    }

    /// Locale tag (for example `"zh-CN"`, `"en-US"`, `"ar-SA"`).
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Associated LTR/RTL layout direction.
    #[must_use]
    pub const fn direction(&self) -> Direction {
        self.direction
    }
}

/// Runtime locale manager supporting instant language switching, fallback lookups, pluralization, and RTL.
#[derive(Debug, Clone)]
pub struct I18n {
    catalogs: BTreeMap<String, LocaleCatalog>,
    active: String,
    fallback: String,
}

impl I18n {
    /// Creates an [`I18n`] instance with a default fallback catalog.
    #[must_use]
    pub fn new(default_catalog: LocaleCatalog) -> Self {
        let id = default_catalog.id.clone();
        let mut catalogs = BTreeMap::new();
        catalogs.insert(id.clone(), default_catalog);
        Self {
            catalogs,
            active: id.clone(),
            fallback: id,
        }
    }

    /// Registers an additional locale catalog (or replaces an existing one for runtime overrides).
    pub fn register(&mut self, catalog: LocaleCatalog) {
        self.catalogs.insert(catalog.id.clone(), catalog);
    }

    /// Switches the active locale at runtime, returning `true` if registered.
    pub fn set_locale(&mut self, locale_id: &str) -> bool {
        if self.catalogs.contains_key(locale_id) {
            self.active = locale_id.to_owned();
            return true;
        }
        false
    }

    /// Returns the currently active locale tag.
    #[must_use]
    pub fn active_locale(&self) -> &str {
        &self.active
    }

    /// Returns the active layout direction (automatically flips to `Direction::Rtl` for RTL locales).
    #[must_use]
    pub fn direction(&self) -> Direction {
        self.catalogs
            .get(&self.active)
            .map_or(Direction::Ltr, LocaleCatalog::direction)
    }

    /// Translates `key` in the active locale, falling back to the default locale or `key` itself.
    #[must_use]
    pub fn tr<'a>(&'a self, key: &'a str) -> &'a str {
        if let Some(msg) = self
            .catalogs
            .get(&self.active)
            .and_then(|cat| cat.messages.get(key))
        {
            return msg.as_str();
        }
        if let Some(msg) = self
            .catalogs
            .get(&self.fallback)
            .and_then(|cat| cat.messages.get(key))
        {
            return msg.as_str();
        }
        key
    }

    /// Formats a pluralized message for `count` using the active or fallback locale.
    #[must_use]
    pub fn plural(&self, key: &str, count: u64) -> String {
        if let Some(forms) = self
            .catalogs
            .get(&self.active)
            .and_then(|cat| cat.plurals.get(key))
        {
            return forms.format(count);
        }
        if let Some(forms) = self
            .catalogs
            .get(&self.fallback)
            .and_then(|cat| cat.plurals.get(key))
        {
            return forms.format(count);
        }
        format!("{count} {key}")
    }

    /// Formats a non-negative integer with locale-specific thousands grouping.
    #[must_use]
    pub fn format_int(&self, value: u64) -> String {
        let sep = self
            .catalogs
            .get(&self.active)
            .map_or(',', |c| c.thousands_sep);
        let digits = value.to_string();
        let mut out = String::with_capacity(digits.len() + digits.len() / 3);
        for (idx, ch) in digits.chars().rev().enumerate() {
            if idx > 0 && idx % 3 == 0 {
                out.push(sep);
            }
            out.push(ch);
        }
        out.chars().rev().collect()
    }
}

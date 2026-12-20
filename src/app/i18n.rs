//! Runtime internationalization (`I18n`), strict catalog parity checking, pluralization,
//! named placeholder interpolation, RTL `U+200F` directional protection, and number formatting
//! (`docs/IMPLEMENTATION.md` §6.9, §16.6).

use std::collections::BTreeMap;

use apex::components::Direction;
use thiserror::Error;

/// Unicode Right-to-Left Mark (`U+200F`) prepended to RTL display strings so leading ASCII
/// letters/digits are not misclassified as LTR by platform shaping engines.
const RTL_MARK: char = '\u{200F}';

/// Parity mismatch reported by [`I18n::validate_catalogs`] when a locale's key set differs
/// from the primary/fallback catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct I18nParityError {
    locale: String,
    missing: Vec<String>,
    extra: Vec<String>,
}

impl I18nParityError {
    /// Locale tag that failed key-set parity.
    #[must_use]
    pub fn locale(&self) -> &str {
        &self.locale
    }

    /// Keys present in the primary catalog but missing in this locale.
    #[must_use]
    pub fn missing(&self) -> &[String] {
        &self.missing
    }

    /// Extra keys present in this locale that do not exist in the primary catalog.
    #[must_use]
    pub fn extra(&self) -> &[String] {
        &self.extra
    }
}

/// Error returned by [`I18n::tr_strict`] when a key does not exist in the active locale.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("missing i18n key '{key}' in locale '{locale}'")]
pub struct MissingKeyError {
    locale: String,
    key: String,
}

impl MissingKeyError {
    /// Active locale tag searched.
    #[must_use]
    pub fn locale(&self) -> &str {
        &self.locale
    }

    /// Missing translation key.
    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }
}

/// CLDR 六态复数模板（`zero` / `one` / `two` / `few` / `many` / `other`，§3.7 / #72）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluralForms {
    zero: Option<String>,
    one: String,
    two: Option<String>,
    few: Option<String>,
    many: Option<String>,
    other: String,
}

impl PluralForms {
    /// Creates plural forms (`one` for `n == 1`, `other` otherwise).
    #[must_use]
    pub fn new(one: impl Into<String>, other: impl Into<String>) -> Self {
        Self {
            zero: None,
            one: one.into(),
            two: None,
            few: None,
            many: None,
            other: other.into(),
        }
    }

    /// Adds an explicit zero form (`n == 0`).
    #[must_use]
    pub fn with_zero(mut self, zero: impl Into<String>) -> Self {
        self.zero = Some(zero.into());
        self
    }

    /// 添加 CLDR `two` 复数形态（阿拉伯语/希伯来语双数）。
    #[must_use]
    pub fn with_two(mut self, two: impl Into<String>) -> Self {
        self.two = Some(two.into());
        self
    }

    /// 添加 CLDR `few` 复数形态（俄语/波兰语/阿拉伯语少数）。
    #[must_use]
    pub fn with_few(mut self, few: impl Into<String>) -> Self {
        self.few = Some(few.into());
        self
    }

    /// 添加 CLDR `many` 复数形态（俄语/阿拉伯语多数）。
    #[must_use]
    pub fn with_many(mut self, many: impl Into<String>) -> Self {
        self.many = Some(many.into());
        self
    }

    /// 按 CLDR 语种复数分类规则（支持 `ar`/`ru`/`he`/`en`/`zh`/`ja` 等）选择最匹配的模板并替换 `{n}`。
    #[must_use]
    pub fn format_for_locale(&self, locale: &str, count: u64) -> String {
        let base = locale
            .trim()
            .to_ascii_lowercase()
            .split(['-', '_'])
            .next()
            .unwrap_or("en")
            .to_owned();
        let template = if count == 0
            && let Some(z) = &self.zero
        {
            z.as_str()
        } else {
            match base.as_str() {
                "ar" => {
                    let mod100 = count % 100;
                    if count == 1 {
                        self.one.as_str()
                    } else if count == 2
                        && let Some(t) = &self.two
                    {
                        t.as_str()
                    } else if (3..=10).contains(&mod100)
                        && let Some(f) = &self.few
                    {
                        f.as_str()
                    } else if (11..=99).contains(&mod100)
                        && let Some(m) = &self.many
                    {
                        m.as_str()
                    } else {
                        self.other.as_str()
                    }
                }
                "ru" => {
                    let mod10 = count % 10;
                    let mod100 = count % 100;
                    if mod10 == 1 && mod100 != 11 {
                        self.one.as_str()
                    } else if (2..=4).contains(&mod10)
                        && !(12..=14).contains(&mod100)
                        && let Some(f) = &self.few
                    {
                        f.as_str()
                    } else if let Some(m) = &self.many {
                        m.as_str()
                    } else {
                        self.other.as_str()
                    }
                }
                "he" | "iw" => {
                    if count == 1 {
                        self.one.as_str()
                    } else if count == 2
                        && let Some(t) = &self.two
                    {
                        t.as_str()
                    } else {
                        self.other.as_str()
                    }
                }
                _ => {
                    if count == 1 {
                        self.one.as_str()
                    } else {
                        self.other.as_str()
                    }
                }
            }
        };
        template.replace("{n}", &count.to_string())
    }

    fn format(&self, count: u64) -> String {
        self.format_for_locale("en", count)
    }
}

/// 紧凑数字本地化格式化（如 `1_500 -> "1.5K"` / 中文 `"1.5万"`，§3.7 / #72）。
#[must_use]
pub fn format_compact_number(locale: &str, value: f64) -> String {
    if !value.is_finite() {
        return String::from("0");
    }
    let abs = value.abs();
    let sign = if value < 0.0 { "-" } else { "" };
    let is_cjk = locale.to_ascii_lowercase().starts_with("zh")
        || locale.to_ascii_lowercase().starts_with("ja");
    if is_cjk {
        if abs >= 1e8 {
            return format!("{sign}{:.1}亿", abs / 1e8);
        }
        if abs >= 1e4 {
            return format!("{sign}{:.1}万", abs / 1e4);
        }
    } else {
        if abs >= 1e9 {
            return format!("{sign}{:.1}B", abs / 1e9);
        }
        if abs >= 1e6 {
            return format!("{sign}{:.1}M", abs / 1e6);
        }
        if abs >= 1e3 {
            return format!("{sign}{:.1}K", abs / 1e3);
        }
    }
    format!("{value:.0}")
}

/// 本地化货币金额格式化（按 ISO-4217 符号与千分位格式化，§3.7 / #72）。
#[must_use]
pub fn format_currency(locale: &str, amount: f64, currency_code: &str) -> String {
    let symbol = match currency_code.to_ascii_uppercase().as_str() {
        "USD" => "$",
        "CNY" | "JPY" => "¥",
        "EUR" => "€",
        "GBP" => "£",
        "ILS" => "₪",
        _ => currency_code,
    };
    let sign = if amount < 0.0 { "-" } else { "" };
    let abs = amount.abs();
    if locale.to_ascii_lowercase().starts_with("de") {
        let formatted = format!("{abs:.2}").replace('.', ",");
        format!("{sign}{formatted} {symbol}")
    } else {
        format!("{sign}{symbol}{abs:.2}")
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

/// Runtime locale manager supporting instant language switching, strict catalog parity,
/// fallback/strict lookups, named interpolation, pluralization, and RTL `U+200F` protection.
#[derive(Debug, Clone)]
pub struct I18n {
    catalogs: BTreeMap<String, LocaleCatalog>,
    active: String,
    fallback: String,
}

impl I18n {
    /// Creates an [`I18n`] instance with a default primary/fallback catalog.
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

    /// Verifies that every registered locale catalog matches the exact message and plural key sets
    /// of the primary catalog (`docs/IMPLEMENTATION.md` §16.6).
    ///
    /// # Errors
    /// Returns all per-locale [`I18nParityError`] reports detailing missing and extra keys.
    pub fn validate_catalogs(&self) -> Result<(), Vec<I18nParityError>> {
        let Some(base) = self.catalogs.get(&self.fallback) else {
            return Ok(());
        };
        let mut errors = Vec::new();
        for (locale, cat) in &self.catalogs {
            if locale == &self.fallback {
                continue;
            }
            let mut missing = Vec::new();
            let mut extra = Vec::new();
            for key in base.messages.keys() {
                if !cat.messages.contains_key(key) {
                    missing.push(key.clone());
                }
            }
            for key in base.plurals.keys() {
                if !cat.plurals.contains_key(key) {
                    missing.push(format!("plural:{key}"));
                }
            }
            for key in cat.messages.keys() {
                if !base.messages.contains_key(key) {
                    extra.push(key.clone());
                }
            }
            for key in cat.plurals.keys() {
                if !base.plurals.contains_key(key) {
                    extra.push(format!("plural:{key}"));
                }
            }
            if !missing.is_empty() || !extra.is_empty() {
                errors.push(I18nParityError {
                    locale: locale.clone(),
                    missing,
                    extra,
                });
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            #[cfg(feature = "logging")]
            apex::log::warn!(
                target: "apex::app::i18n",
                mismatched_locales = errors.len(),
                "i18n catalog parity check failed"
            );
            Err(errors)
        }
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

    /// Strict lookup requiring `key` to exist in the active locale with zero silent fallback.
    ///
    /// # Errors
    /// Returns [`MissingKeyError`] if `key` is absent from the active locale catalog.
    pub fn tr_strict(&self, key: &str) -> Result<&str, MissingKeyError> {
        self.catalogs
            .get(&self.active)
            .and_then(|cat| cat.messages.get(key))
            .map(String::as_str)
            .ok_or_else(|| MissingKeyError {
                locale: self.active.clone(),
                key: key.to_owned(),
            })
    }

    /// Returns a display-safe localized string, prepending `U+200F` in RTL locales so leading
    /// Latin letters or digits cannot flip paragraph direction (`docs/IMPLEMENTATION.md` §16.6).
    #[must_use]
    pub fn tr_display(&self, key: &str) -> String {
        self.apply_direction_mark(self.tr(key))
    }

    /// Translates `key`, replaces `{name}` placeholders from `args`, and applies RTL `U+200F`
    /// protection when the active locale is right-to-left.
    #[must_use]
    pub fn tr_interpolated(&self, key: &str, args: &[(&str, &str)]) -> String {
        let mut rendered = self.tr(key).to_owned();
        for (name, value) in args {
            let token = format!("{{{name}}}");
            rendered = rendered.replace(&token, value);
        }
        self.apply_direction_mark(&rendered)
    }

    /// Formats a pluralized message for `count` using the active or fallback locale.
    #[must_use]
    pub fn plural(&self, key: &str, count: u64) -> String {
        if let Some(forms) = self
            .catalogs
            .get(&self.active)
            .and_then(|cat| cat.plurals.get(key))
        {
            return self.apply_direction_mark(&forms.format(count));
        }
        if let Some(forms) = self
            .catalogs
            .get(&self.fallback)
            .and_then(|cat| cat.plurals.get(key))
        {
            return self.apply_direction_mark(&forms.format(count));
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

    fn apply_direction_mark(&self, text: &str) -> String {
        // RTL 文本前补 U+200F，避免 CoreText / Parley 将首字母或数字误判为 LTR 段落方向。
        if self.direction() == Direction::Rtl && !text.starts_with(RTL_MARK) {
            let mut out = String::with_capacity(text.len() + RTL_MARK.len_utf8());
            out.push(RTL_MARK);
            out.push_str(text);
            out
        } else {
            text.to_owned()
        }
    }
}

/// 将应用层 [`I18n`] 适配为组件层 [`apex::components::ComponentTextProvider`]，
/// 实现应用文案与 68 键组件文案的跨层统一解析（#93）。
#[derive(Debug, Clone)]
pub struct I18nTextProvider {
    i18n: I18n,
}

impl I18nTextProvider {
    /// 包装已有 [`I18n`] 实例为跨层组件文案提供者。
    #[must_use]
    pub const fn new(i18n: I18n) -> Self {
        Self { i18n }
    }
}

impl apex::components::ComponentTextProvider for I18nTextProvider {
    fn lookup(&self, locale: &str, key: &str) -> Option<String> {
        let cat = self
            .i18n
            .catalogs
            .get(locale)
            .or_else(|| self.i18n.catalogs.get(&self.i18n.active))?;
        let raw = cat.messages.get(key)?;
        Some(
            if cat.direction == Direction::Rtl && !raw.starts_with(RTL_MARK) {
                format!("{RTL_MARK}{raw}")
            } else {
                raw.clone()
            },
        )
    }
}

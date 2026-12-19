//! Inheritable UI configuration (`ConfigProvider`), design tokens, RTL direction, and density.

use std::rc::Rc;

use apex::core::Color;

use crate::components::{ColorToken, Cx, Theme, ThemePreset, WidgetSize};

/// Reading and layout flow direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Direction {
    /// Left-to-right text and flex layout flow.
    #[default]
    Ltr,
    /// Right-to-left text and mirrored flex layout flow.
    Rtl,
}

/// Visual spacing density scale applied across recipes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Density {
    /// Tighter padding and smaller control heights for dense data tools.
    Compact,
    /// Balanced default desktop spacing.
    #[default]
    Comfortable,
    /// Generous padding for touch or presentation views.
    Spacious,
}

impl Density {
    /// Returns the spacing multiplier applied to base design tokens.
    #[must_use]
    pub const fn scale(self) -> f32 {
        match self {
            Self::Compact => 0.75,
            Self::Comfortable => 1.0,
            Self::Spacious => 1.25,
        }
    }
}

/// Semantic visual tokens beyond the base color palette (spacing, radius, typography, status colors).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DesignTokens {
    spacing_unit: f32,
    radius_sm: f32,
    radius_md: f32,
    radius_lg: f32,
    font_size_sm: f32,
    font_size_md: f32,
    font_size_lg: f32,
    success: Color,
    warning: Color,
    danger: Color,
    info: Color,
}

impl Default for DesignTokens {
    fn default() -> Self {
        Self::LIGHT
    }
}

impl DesignTokens {
    /// Default light-mode design token set.
    pub const LIGHT: Self = Self::from_theme(Theme::LIGHT);

    /// Default dark-mode design token set with high-contrast status accents.
    pub const DARK: Self = Self::from_theme(Theme::DARK);

    const fn from_theme(theme: Theme) -> Self {
        let metrics = theme.metrics();
        Self {
            spacing_unit: metrics.spacing_md(),
            radius_sm: metrics.radius_sm(),
            radius_md: metrics.radius_md(),
            radius_lg: metrics.radius_lg(),
            font_size_sm: metrics.font_size_sm(),
            font_size_md: metrics.font_size_md(),
            font_size_lg: metrics.font_size_lg(),
            success: theme.color(ColorToken::Success),
            warning: theme.color(ColorToken::Warning),
            danger: theme.color(ColorToken::Danger),
            info: theme.color(ColorToken::Info),
        }
    }

    /// Returns the base spacing unit scaled by `density`.
    #[must_use]
    pub fn spacing(self, multiplier: f32, density: Density) -> f32 {
        (self.spacing_unit * multiplier * density.scale()).max(0.0)
    }

    /// Small corner radius in logical pixels.
    #[must_use]
    pub const fn radius_sm(self) -> f32 {
        self.radius_sm
    }

    /// Medium corner radius in logical pixels.
    #[must_use]
    pub const fn radius_md(self) -> f32 {
        self.radius_md
    }

    /// Large corner radius in logical pixels.
    #[must_use]
    pub const fn radius_lg(self) -> f32 {
        self.radius_lg
    }

    /// Small text size in logical pixels.
    #[must_use]
    pub const fn font_size_sm(self) -> f32 {
        self.font_size_sm
    }

    /// Body text size in logical pixels.
    #[must_use]
    pub const fn font_size_md(self) -> f32 {
        self.font_size_md
    }

    /// Heading text size in logical pixels.
    #[must_use]
    pub const fn font_size_lg(self) -> f32 {
        self.font_size_lg
    }

    /// Semantic success color.
    #[must_use]
    pub const fn success(self) -> Color {
        self.success
    }

    /// Semantic warning color.
    #[must_use]
    pub const fn warning(self) -> Color {
        self.warning
    }

    /// Semantic error / danger color.
    #[must_use]
    pub const fn danger(self) -> Color {
        self.danger
    }

    /// Semantic informational accent color.
    #[must_use]
    pub const fn info(self) -> Color {
        self.info
    }
}

/// 跨层组件文案提供者 trait（允许 `apex-app::I18n` / `FluentI18n` 统一承接 68 键组件文案，#93）。
pub trait ComponentTextProvider: Send + Sync {
    /// 按 `(locale, key)` 解析文案；返回 `None` 时继续回退到 `text_overrides` 与内置目录。
    fn lookup(&self, locale: &str, key: &str) -> Option<String>;
}

#[derive(Clone)]
struct TextProviderSlot(std::sync::Arc<dyn ComponentTextProvider>);

impl std::fmt::Debug for TextProviderSlot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TextProviderSlot(..)")
    }
}

impl PartialEq for TextProviderSlot {
    fn eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.0, &other.0)
    }
}

/// 用户级 UI 缩放策略（`SUPPLEMENT_AND_OPTIMIZATION.md` §3.5 / #82）。
///
/// 与 OS 显示器 DPI 缩放正交叠加：允许用户选择跟随系统或固定倍率（安全夹取 `[0.8, 2.0]`）。
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub enum UiScalePolicy {
    /// 跟随操作系统显示器缩放因子（倍率 `1.0`）。
    #[default]
    FollowSystem,
    /// 用户显式缩放倍率（自动夹取到 `0.8..=2.0`，覆盖 80%/100%/110%/125%/150%/200% 档位）。
    Factor(f32),
}

impl UiScalePolicy {
    /// 构造并安全夹取至 `[0.8, 2.0]` 的用户显式缩放策略（非有限数回退 `1.0`）。
    #[must_use]
    pub fn factor(scale: f32) -> Self {
        let clamped = if scale.is_finite() {
            scale.clamp(0.8, 2.0)
        } else {
            1.0
        };
        Self::Factor(clamped)
    }

    /// 返回用户缩放倍率因子（`FollowSystem` 返回 `1.0`）。
    #[must_use]
    pub fn multiplier(self) -> f32 {
        match self {
            Self::FollowSystem => 1.0,
            Self::Factor(f) if f.is_finite() => f.clamp(0.8, 2.0),
            Self::Factor(_) => 1.0,
        }
    }

    /// 计算与操作系统显示器 DPI `os_scale` 叠加后的有效逻辑缩放比。
    #[must_use]
    pub fn effective_scale(self, os_scale: f64) -> f64 {
        let base = if os_scale.is_finite() && os_scale > 0.0 {
            os_scale
        } else {
            1.0
        };
        base * f64::from(self.multiplier())
    }
}

/// Complete resolved UI configuration propagated through `ConfigProvider`.
#[derive(Debug, Clone, PartialEq)]
pub struct UiConfig {
    theme: Theme,
    tokens: DesignTokens,
    locale: Rc<str>,
    date_locale: Rc<str>,
    namespace: Rc<str>,
    size: WidgetSize,
    direction: Direction,
    density: Density,
    scale_policy: UiScalePolicy,
    z_index_base: u32,
    reduced_motion: bool,
    reduced_transparency: bool,
    bordered: bool,
    hljs_enabled: bool,
    katex_enabled: bool,
    preflight_enabled: bool,
    version: u64,
    text_overrides: std::collections::BTreeMap<String, Rc<str>>,
    text_provider: Option<TextProviderSlot>,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self::new()
    }
}

impl UiConfig {
    /// Creates the default light LTR comfortable configuration.
    #[must_use]
    pub fn new() -> Self {
        Self {
            theme: Theme::LIGHT,
            tokens: DesignTokens::LIGHT,
            locale: Rc::from("en-US"),
            date_locale: Rc::from("en-US"),
            namespace: Rc::from("apex"),
            size: WidgetSize::Medium,
            direction: Direction::Ltr,
            density: Density::Comfortable,
            scale_policy: UiScalePolicy::FollowSystem,
            z_index_base: 1000,
            reduced_motion: false,
            reduced_transparency: false,
            bordered: true,
            hljs_enabled: true,
            katex_enabled: true,
            preflight_enabled: true,
            version: 1,
            text_overrides: std::collections::BTreeMap::new(),
            text_provider: None,
        }
    }

    /// 解析内置 68 键组件文案（优先宿主 [`Self::with_text`] 覆写，其次按 `locale` 查内置多语言目录）。
    #[must_use]
    pub fn text<'a>(&'a self, key: &'a str) -> &'a str {
        if let Some(custom) = self.text_overrides.get(key) {
            return custom;
        }
        crate::components::locale::lookup_component_text(&self.locale, key).unwrap_or(key)
    }

    /// 完整四层优先级文案解析（#93）：
    /// 1) 宿主 [`ComponentTextProvider`]（如 `apex-app::I18n` / `FluentI18n`）；
    /// 2) `text_overrides`（[`Self::with_text`] / [`Self::with_texts`]）；
    /// 3) 内置 12 语种组件目录；
    /// 4) 英文/原键兜底。
    #[must_use]
    pub fn text_resolved<'a>(&'a self, key: &'a str) -> std::borrow::Cow<'a, str> {
        if let Some(provider) = &self.text_provider
            && let Some(hit) = provider.0.lookup(&self.locale, key)
        {
            return std::borrow::Cow::Owned(hit);
        }
        std::borrow::Cow::Borrowed(self.text(key))
    }

    /// 覆写单个组件多语言文案键并递增配置版本号。
    #[must_use]
    pub fn with_text(mut self, key: impl Into<String>, value: impl Into<Rc<str>>) -> Self {
        self.text_overrides.insert(key.into(), value.into());
        self.version = self.version.saturating_add(1);
        self
    }

    /// 批量覆写一组组件多语言文案键并递增配置版本号（#93 批量 catalog 覆写）。
    #[must_use]
    pub fn with_texts(
        mut self,
        entries: impl IntoIterator<Item = (impl Into<String>, impl Into<Rc<str>>)>,
    ) -> Self {
        for (k, v) in entries {
            self.text_overrides.insert(k.into(), v.into());
        }
        self.version = self.version.saturating_add(1);
        self
    }

    /// 绑定用户级 UI 缩放策略（`FollowSystem` 或 `[0.8, 2.0]` 显式倍率，#82）。
    #[must_use]
    pub fn with_scale_policy(mut self, policy: UiScalePolicy) -> Self {
        self.scale_policy = match policy {
            UiScalePolicy::FollowSystem => UiScalePolicy::FollowSystem,
            UiScalePolicy::Factor(f) => UiScalePolicy::factor(f),
        };
        self.version = self.version.saturating_add(1);
        self
    }

    /// 返回当前用户级 UI 缩放策略。
    #[must_use]
    pub const fn scale_policy(&self) -> UiScalePolicy {
        self.scale_policy
    }

    /// 计算与操作系统显示器 DPI `os_scale` 叠加后的有效渲染缩放比。
    #[must_use]
    pub fn effective_scale(&self, os_scale: f64) -> f64 {
        self.scale_policy.effective_scale(os_scale)
    }

    /// 绑定跨层 [`ComponentTextProvider`]（优先级高于单键覆写与内置目录）。
    #[must_use]
    pub fn with_text_provider(
        mut self,
        provider: std::sync::Arc<dyn ComponentTextProvider>,
    ) -> Self {
        self.text_provider = Some(TextProviderSlot(provider));
        self.version = self.version.saturating_add(1);
        self
    }

    /// Merges a parent [`UiConfig`] with child [`ConfigOverrides`], bumping the token version on change.
    #[must_use]
    pub fn merge(parent: &Self, overrides: &ConfigOverrides) -> Self {
        let mut next = parent.clone();
        let mut changed = false;
        if let Some(theme) = overrides.theme
            && next.theme != theme
        {
            next.theme = theme;
            changed = true;
        }
        if let Some(tokens) = overrides.tokens
            && next.tokens != tokens
        {
            next.tokens = tokens;
            changed = true;
        }
        if let Some(locale) = &overrides.locale
            && next.locale != *locale
        {
            next.locale = Rc::clone(locale);
            changed = true;
        }
        if let Some(date_locale) = &overrides.date_locale
            && next.date_locale != *date_locale
        {
            next.date_locale = Rc::clone(date_locale);
            changed = true;
        }
        if let Some(ns) = &overrides.namespace
            && next.namespace != *ns
        {
            next.namespace = Rc::clone(ns);
            changed = true;
        }
        if let Some(size) = overrides.size
            && next.size != size
        {
            next.size = size;
            changed = true;
        }
        if let Some(direction) = overrides.direction
            && next.direction != direction
        {
            next.direction = direction;
            changed = true;
        }
        if let Some(density) = overrides.density
            && next.density != density
        {
            next.density = density;
            changed = true;
        }
        if let Some(z_base) = overrides.z_index_base
            && next.z_index_base != z_base
        {
            next.z_index_base = z_base;
            changed = true;
        }
        if let Some(rm) = overrides.reduced_motion
            && next.reduced_motion != rm
        {
            next.reduced_motion = rm;
            changed = true;
        }
        if let Some(rt) = overrides.reduced_transparency
            && next.reduced_transparency != rt
        {
            next.reduced_transparency = rt;
            changed = true;
        }
        changed |= Self::apply_feature_toggles(&mut next, overrides);
        if changed {
            next.version = next.version.saturating_add(1);
        }
        next
    }

    fn apply_feature_toggles(next: &mut Self, overrides: &ConfigOverrides) -> bool {
        let mut changed = false;
        if let Some(bordered) = overrides.bordered
            && next.bordered != bordered
        {
            next.bordered = bordered;
            changed = true;
        }
        if let Some(hljs) = overrides.hljs_enabled
            && next.hljs_enabled != hljs
        {
            next.hljs_enabled = hljs;
            changed = true;
        }
        if let Some(katex) = overrides.katex_enabled
            && next.katex_enabled != katex
        {
            next.katex_enabled = katex;
            changed = true;
        }
        if let Some(preflight) = overrides.preflight_enabled
            && next.preflight_enabled != preflight
        {
            next.preflight_enabled = preflight;
            changed = true;
        }
        changed
    }

    /// Returns the active color palette.
    pub const fn theme(&self) -> Theme {
        self.theme
    }

    /// Returns the active design token metrics.
    #[must_use]
    pub const fn tokens(&self) -> DesignTokens {
        self.tokens
    }

    /// Returns the active BCP-47 locale tag (for example `"zh-CN"` or `"ar-SA"`).
    #[must_use]
    pub fn locale(&self) -> &str {
        &self.locale
    }

    /// Returns the active date/calendar formatting locale tag.
    #[must_use]
    pub fn date_locale(&self) -> &str {
        &self.date_locale
    }

    /// Returns the CSS/BEM class prefix namespace (defaults to `"apex"`).
    #[must_use]
    pub fn namespace(&self) -> &str {
        &self.namespace
    }

    /// Formats a namespaced BEM class identifier (e.g. `"apex-button"` or `"apex-button--primary"`).
    #[must_use]
    pub fn bem_class(&self, block: &str, modifier: Option<&str>) -> String {
        match modifier {
            Some(m) if !m.is_empty() => format!("{}-{block}--{m}", self.namespace),
            _ => format!("{}-{block}", self.namespace),
        }
    }

    /// Returns the default control size tier inherited by widgets in this scope.
    #[must_use]
    pub const fn size(&self) -> WidgetSize {
        self.size
    }

    /// Returns the active layout direction.
    #[must_use]
    pub const fn direction(&self) -> Direction {
        self.direction
    }

    /// Returns the active spacing density.
    #[must_use]
    pub const fn density(&self) -> Density {
        self.density
    }

    /// Returns the base z-index assigned to new overlays in this scope.
    #[must_use]
    pub const fn z_index_base(&self) -> u32 {
        self.z_index_base
    }

    /// Returns whether animations should collapse to immediate transitions.
    #[must_use]
    pub const fn reduced_motion(&self) -> bool {
        self.reduced_motion
    }

    /// Returns whether translucent/vibrancy materials should degrade to solid surfaces.
    #[must_use]
    pub const fn reduced_transparency(&self) -> bool {
        self.reduced_transparency
    }

    /// Whether bordered container/card/table chrome is enabled by default.
    #[must_use]
    pub const fn bordered(&self) -> bool {
        self.bordered
    }

    /// Whether syntax highlighting (`hljs` style) is enabled for code blocks.
    #[must_use]
    pub const fn hljs_enabled(&self) -> bool {
        self.hljs_enabled
    }

    /// Whether KaTeX-compatible math rendering is enabled for equation blocks.
    #[must_use]
    pub const fn katex_enabled(&self) -> bool {
        self.katex_enabled
    }

    /// Whether base CSS preflight normalization rules are injected.
    #[must_use]
    pub const fn preflight_enabled(&self) -> bool {
        self.preflight_enabled
    }

    /// Monotonically incremented token version for fast invalidation without component rebuilds.
    #[must_use]
    pub const fn version(&self) -> u64 {
        self.version
    }
}

/// Partial overrides applied by a nested [`ConfigProvider`].
#[derive(Debug, Default, Clone, PartialEq)]
pub struct ConfigOverrides {
    theme: Option<Theme>,
    tokens: Option<DesignTokens>,
    locale: Option<Rc<str>>,
    date_locale: Option<Rc<str>>,
    namespace: Option<Rc<str>>,
    size: Option<WidgetSize>,
    direction: Option<Direction>,
    density: Option<Density>,
    z_index_base: Option<u32>,
    reduced_motion: Option<bool>,
    reduced_transparency: Option<bool>,
    bordered: Option<bool>,
    hljs_enabled: Option<bool>,
    katex_enabled: Option<bool>,
    preflight_enabled: Option<bool>,
}

impl ConfigOverrides {
    /// Creates an empty override set.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Overrides the color theme palette.
    #[must_use]
    pub const fn theme(mut self, theme: Theme) -> Self {
        self.theme = Some(theme);
        self
    }

    /// Changes the semantic palette and design tokens together without resetting other settings.
    #[must_use]
    pub const fn theme_preset(self, preset: ThemePreset) -> Self {
        let theme = preset.theme();
        self.theme(theme).tokens(DesignTokens::from_theme(theme))
    }

    /// Overrides spacing, radius, typography, and status tokens.
    #[must_use]
    pub const fn tokens(mut self, tokens: DesignTokens) -> Self {
        self.tokens = Some(tokens);
        self
    }

    /// Overrides the BCP-47 locale identifier.
    #[must_use]
    pub fn locale(mut self, locale: impl Into<Rc<str>>) -> Self {
        self.locale = Some(locale.into());
        self
    }

    /// Overrides the date/calendar formatting locale tag.
    #[must_use]
    pub fn date_locale(mut self, date_locale: impl Into<Rc<str>>) -> Self {
        self.date_locale = Some(date_locale.into());
        self
    }

    /// Overrides the CSS/BEM class namespace prefix.
    #[must_use]
    pub fn namespace(mut self, namespace: impl Into<Rc<str>>) -> Self {
        self.namespace = Some(namespace.into());
        self
    }

    /// Overrides the default widget size tier (`Sm` / `Md` / `Lg`).
    #[must_use]
    pub const fn size(mut self, size: WidgetSize) -> Self {
        self.size = Some(size);
        self
    }

    /// Overrides LTR / RTL layout direction.
    #[must_use]
    pub const fn direction(mut self, direction: Direction) -> Self {
        self.direction = Some(direction);
        self
    }

    /// Overrides component spacing density.
    #[must_use]
    pub const fn density(mut self, density: Density) -> Self {
        self.density = Some(density);
        self
    }

    /// Overrides the base z-index for overlays spawned within this scope.
    #[must_use]
    pub const fn z_index_base(mut self, z_index_base: u32) -> Self {
        self.z_index_base = Some(z_index_base);
        self
    }

    /// Overrides the reduced-motion accessibility preference.
    #[must_use]
    pub const fn reduced_motion(mut self, reduced_motion: bool) -> Self {
        self.reduced_motion = Some(reduced_motion);
        self
    }

    /// Overrides the reduced-transparency accessibility preference.
    #[must_use]
    pub const fn reduced_transparency(mut self, reduced_transparency: bool) -> Self {
        self.reduced_transparency = Some(reduced_transparency);
        self
    }

    /// Overrides default bordered chrome flag.
    #[must_use]
    pub const fn bordered(mut self, bordered: bool) -> Self {
        self.bordered = Some(bordered);
        self
    }

    /// Overrides code block syntax highlighting toggle.
    #[must_use]
    pub const fn hljs_enabled(mut self, enabled: bool) -> Self {
        self.hljs_enabled = Some(enabled);
        self
    }

    /// Overrides math/KaTeX rendering toggle.
    #[must_use]
    pub const fn katex_enabled(mut self, enabled: bool) -> Self {
        self.katex_enabled = Some(enabled);
        self
    }

    /// Overrides CSS preflight injection toggle.
    #[must_use]
    pub const fn preflight_enabled(mut self, enabled: bool) -> Self {
        self.preflight_enabled = Some(enabled);
        self
    }
}

/// Scoped provider helper that merges parent and child [`UiConfig`] via [`Cx::provide`]/[`Cx::inject`].
pub struct ConfigProvider;

impl ConfigProvider {
    /// Merges `overrides` onto the nearest ancestor [`UiConfig`] (or default) and provides it to descendants.
    pub fn provide(cx: &mut Cx<'_>, overrides: &ConfigOverrides) -> UiConfig {
        let parent = Self::current(cx);
        let merged = UiConfig::merge(&parent, overrides);
        #[cfg(feature = "logging")]
        apex::log::info!(
            target: "apex.components.config",
            version = merged.version(),
            direction = ?merged.direction(),
            density = ?merged.density(),
            "ConfigProvider scope merged"
        );
        cx.provide(merged.clone());
        merged
    }

    /// Resolves the nearest [`UiConfig`] in scope, falling back to [`UiConfig::default`].
    #[must_use]
    pub fn current(cx: &Cx<'_>) -> UiConfig {
        cx.inject::<UiConfig>()
            .map_or_else(UiConfig::default, |cfg| (*cfg).clone())
    }
}

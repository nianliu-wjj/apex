//! Fluent resources, diagnostics, source fallback, and negotiated language state.
//!
//! UI-thread bindings track a local revision signal and use weak frame requests.
//! Existing `I18n` and `NamespacedI18n` remain independent.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::{Arc, RwLock, Weak};

use fluent_bundle::FluentResource;
use fluent_bundle::concurrent::FluentBundle;
use fluent_langneg::{NegotiationStrategy, negotiate_languages};
use fluent_syntax::ast;
use unic_langid::LanguageIdentifier;

pub use fluent_bundle::{FluentArgs, FluentValue};

mod binding;
pub use binding::{FluentBinding, FluentBoundMessage, FluentObserver};

const DEFAULT_NAMESPACE: &str = "app";

/// The kind of a resource or formatting diagnostic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FluentDiagnosticKind {
    /// A language identifier is invalid.
    InvalidLocale,
    /// A namespace or resource name is empty.
    InvalidResource,
    /// A resource contains invalid Fluent syntax.
    Syntax,
    /// A later resource overrides an existing message, term, or attribute.
    Duplicate,
    /// A catalog has no valid source message or attribute.
    MissingSource,
    /// A translation lacks a source message value or attribute.
    MissingTranslation,
    /// A translation adds a message value or attribute absent from the source.
    ExtraTranslation,
    /// A translation requires a different set of external variables.
    Variables,
    /// A pattern refers to a missing message, term, value, or attribute.
    MissingReference,
    /// Message or term references form a cycle.
    ReferenceCycle,
    /// Neither the active language nor source has the requested pattern.
    MissingMessage,
    /// The Fluent runtime reported a formatting error.
    Format,
}

/// A diagnostic with the actual resource identity and optional parser position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FluentDiagnostic {
    kind: FluentDiagnosticKind,
    locale: String,
    namespace: String,
    resource: String,
    key: Option<String>,
    byte_offset: Option<usize>,
    line: Option<usize>,
    column: Option<usize>,
    detail: String,
}

impl FluentDiagnostic {
    /// Diagnostic category.
    pub fn kind(&self) -> FluentDiagnosticKind {
        self.kind
    }
    /// Normalized language identifier, or the invalid original input.
    pub fn locale(&self) -> &str {
        &self.locale
    }
    /// Resource namespace.
    pub fn namespace(&self) -> &str {
        &self.namespace
    }
    /// Caller-supplied name of the originating resource.
    pub fn resource(&self) -> &str {
        &self.resource
    }
    /// Message or term value/attribute identity when known.
    pub fn key(&self) -> Option<&str> {
        self.key.as_deref()
    }
    /// Parser byte offset when known.
    pub fn byte_offset(&self) -> Option<usize> {
        self.byte_offset
    }
    /// One-based line when a parser location exists.
    pub fn line(&self) -> Option<usize> {
        self.line
    }
    /// One-based Unicode scalar column when a parser location exists.
    pub fn column(&self) -> Option<usize> {
        self.column
    }
    /// Original parser/resolver error or a catalog check description.
    pub fn detail(&self) -> &str {
        &self.detail
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ResourceSource {
    locale: LanguageIdentifier,
    namespace: String,
    name: String,
    text: String,
}

impl ResourceSource {
    fn location(&self) -> SourceLocation {
        SourceLocation {
            locale: self.locale.to_string(),
            namespace: self.namespace.clone(),
            name: self.name.clone(),
        }
    }

    fn diagnostic(
        &self,
        kind: FluentDiagnosticKind,
        key: Option<&str>,
        detail: String,
    ) -> FluentDiagnostic {
        self.location().diagnostic(kind, key, detail)
    }
}

#[derive(Clone)]
struct SourceLocation {
    locale: String,
    namespace: String,
    name: String,
}

impl SourceLocation {
    fn diagnostic(
        &self,
        kind: FluentDiagnosticKind,
        key: Option<&str>,
        detail: String,
    ) -> FluentDiagnostic {
        FluentDiagnostic {
            kind,
            locale: self.locale.clone(),
            namespace: self.namespace.clone(),
            resource: self.name.clone(),
            key: key.map(str::to_owned),
            byte_offset: None,
            line: None,
            column: None,
            detail,
        }
    }
}

/// Ordered Fluent resource inputs; the first language is the source language.
///
/// Files belonging to one language and namespace share a bundle. Later files
/// override whole entries as in CPUI; `check` reports these overrides.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Translations {
    sources: Vec<ResourceSource>,
}

impl Translations {
    /// Creates an empty resource collection.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds an FTL file to the application namespace.
    pub fn add(
        &mut self,
        locale: &str,
        text: impl Into<String>,
    ) -> Result<(), Box<FluentDiagnostic>> {
        self.add_namespaced(DEFAULT_NAMESPACE, locale, text)
    }

    /// Adds an FTL file to an independent namespace.
    pub fn add_namespaced(
        &mut self,
        namespace: &str,
        locale: &str,
        text: impl Into<String>,
    ) -> Result<(), Box<FluentDiagnostic>> {
        let name = format!("resource-{}", self.sources.len() + 1);
        self.add_named(namespace, locale, &name, text)
    }

    /// Adds an FTL file with a name retained in parser and formatting diagnostics.
    pub fn add_named(
        &mut self,
        namespace: &str,
        locale: &str,
        name: &str,
        text: impl Into<String>,
    ) -> Result<(), Box<FluentDiagnostic>> {
        let invalid = |kind, detail: &str| {
            Box::new(FluentDiagnostic {
                kind,
                locale: locale.to_owned(),
                namespace: namespace.to_owned(),
                resource: name.to_owned(),
                key: None,
                byte_offset: None,
                line: None,
                column: None,
                detail: detail.to_owned(),
            })
        };
        let locale = locale
            .parse::<LanguageIdentifier>()
            .map_err(|error| invalid(FluentDiagnosticKind::InvalidLocale, &error.to_string()))?;
        if namespace.is_empty() || name.is_empty() {
            return Err(invalid(
                FluentDiagnosticKind::InvalidResource,
                "namespace and resource name must be nonempty",
            ));
        }
        self.sources.push(ResourceSource {
            locale,
            namespace: namespace.to_owned(),
            name: name.to_owned(),
            text: text.into(),
        });
        Ok(())
    }

    /// Reports syntax, overrides, references, and source parity without installing.
    pub fn check(&self) -> Vec<FluentDiagnostic> {
        compile(self.clone()).diagnostics
    }

    /// Builds only when every syntax and source parity check succeeds.
    pub fn build(self) -> Result<FluentCatalog, Vec<FluentDiagnostic>> {
        let compiled = compile(self);
        if !compiled.diagnostics.is_empty() {
            return Err(compiled.diagnostics);
        }
        Ok(FluentCatalog {
            inner: Arc::new(compiled),
        })
    }

    /// Builds the valid portions and retains every diagnostic, matching CPUI's
    /// partial installation. An empty or wholly invalid source with a valid
    /// language remains observable; a collection without any language is rejected.
    pub fn build_with_diagnostics(self) -> Result<FluentCatalog, Vec<FluentDiagnostic>> {
        let compiled = compile(self);
        if compiled.languages.is_empty() {
            return Err(compiled.diagnostics);
        }
        Ok(FluentCatalog {
            inner: Arc::new(compiled),
        })
    }
}

/// Immutable parsed bundles, shared by cloned language handles.
#[derive(Clone)]
pub struct FluentCatalog {
    inner: Arc<CatalogData>,
}

impl FluentCatalog {
    /// Diagnostics retained by a partial resource build.
    pub fn diagnostics(&self) -> &[FluentDiagnostic] {
        &self.inner.diagnostics
    }
    /// Normalized available languages, with the source language first.
    pub fn languages(&self) -> impl Iterator<Item = &str> {
        self.inner
            .languages
            .iter()
            .map(|language| language.tag.as_str())
    }
}

impl fmt::Debug for FluentCatalog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FluentCatalog")
            .field("languages", &self.inner.locales)
            .field("diagnostics", &self.inner.diagnostics)
            .finish_non_exhaustive()
    }
}

struct BundleData {
    bundle: FluentBundle<FluentResource>,
    locations: BTreeMap<String, SourceLocation>,
}

struct LanguageData {
    tag: String,
    namespaces: BTreeMap<String, BundleData>,
}

struct CatalogData {
    sources: Translations,
    locales: Vec<LanguageIdentifier>,
    languages: Vec<LanguageData>,
    diagnostics: Vec<FluentDiagnostic>,
}

impl CatalogData {
    fn has_source(&self) -> bool {
        self.languages.first().is_some_and(|language| {
            language
                .namespaces
                .values()
                .any(|bundle| bundle.locations.keys().any(|key| !key.starts_with('-')))
        })
    }

    fn choose(&self, requested: &[&str]) -> Option<usize> {
        let requested: Vec<LanguageIdentifier> = requested
            .iter()
            .filter_map(|tag| tag.parse().ok())
            .collect();
        negotiate_languages(&requested, &self.locales, None, NegotiationStrategy::Lookup)
            .first()
            .and_then(|chosen| self.locales.iter().position(|locale| locale == *chosen))
    }
}

struct LanguageState {
    catalog: FluentCatalog,
    current: usize,
    revision: u64,
    bindings: Vec<Weak<binding::BindingWake>>,
}

fn binding_wakes(state: &mut LanguageState) -> Vec<Arc<binding::BindingWake>> {
    let mut live = Vec::new();
    state.bindings.retain(|binding| {
        if let Some(binding) = binding.upgrade() {
            live.push(binding);
            true
        } else {
            false
        }
    });
    live
}

/// Shared language selection with source fallback and real change revisions.
///
/// Clones and `Message` handles observe subsequent language/resource changes.
/// Use [`FluentBinding`] for tracked reads and weak native UI frame requests.
#[derive(Clone)]
pub struct FluentI18n {
    state: Arc<RwLock<LanguageState>>,
}

impl FluentI18n {
    /// Negotiates explicit preferred languages; no match selects the source.
    pub fn new(catalog: FluentCatalog, requested: &[&str]) -> Self {
        let current = catalog.inner.choose(requested).unwrap_or(0);
        Self {
            state: Arc::new(RwLock::new(LanguageState {
                catalog,
                current,
                revision: 0,
                bindings: Vec::new(),
            })),
        }
    }

    /// The normalized active language.
    pub fn language(&self) -> String {
        let state = self
            .state
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.catalog.inner.languages[state.current].tag.clone()
    }

    /// Available normalized languages in source order.
    pub fn languages(&self) -> Vec<String> {
        let state = self
            .state
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state
            .catalog
            .inner
            .languages
            .iter()
            .map(|language| language.tag.clone())
            .collect()
    }

    /// Changes language by Fluent Lookup negotiation. Returns whether a match
    /// exists; equivalent or unmatched requests leave the revision unchanged.
    pub fn set_locale(&self, requested: &[&str]) -> bool {
        let mut state = self
            .state
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(current) = state.catalog.inner.choose(requested) else {
            return false;
        };
        if current == state.current {
            return true;
        }
        state.current = current;
        state.revision = state.revision.wrapping_add(1);
        let bindings = binding_wakes(&mut state);
        drop(state);
        for binding in bindings {
            binding.request_frame();
        }
        true
    }

    /// Changes the complete parsed catalog atomically, preserving the selected
    /// language when available. Identical normalized inputs do not change state.
    pub fn replace_catalog(&self, catalog: FluentCatalog) -> bool {
        let mut state = self
            .state
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let old_inputs = state
            .catalog
            .inner
            .sources
            .sources
            .iter()
            .map(|source| (&source.locale, &source.namespace, &source.text));
        let new_inputs = catalog
            .inner
            .sources
            .sources
            .iter()
            .map(|source| (&source.locale, &source.namespace, &source.text));
        if old_inputs.eq(new_inputs) {
            state.catalog = catalog;
            return false;
        }
        let previous = &state.catalog.inner.languages[state.current].tag;
        let current = catalog.inner.choose(&[previous.as_str()]).unwrap_or(0);
        state.catalog = catalog;
        state.current = current;
        state.revision = state.revision.wrapping_add(1);
        let bindings = binding_wakes(&mut state);
        drop(state);
        for binding in bindings {
            binding.request_frame();
        }
        true
    }

    /// Revision of actual language or resource changes; plain reads are not tracked.
    pub fn revision(&self) -> u64 {
        self.state
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .revision
    }

    /// Creates a message resolved at formatting time in the app namespace.
    pub fn message<'args>(&self, id: impl Into<String>) -> Message<'args> {
        self.message_namespaced(DEFAULT_NAMESPACE, id)
    }

    /// Creates a message in an independent namespace; `id.attribute` selects an
    /// FTL message attribute without interpreting the namespace as an id prefix.
    pub fn message_namespaced<'args>(
        &self,
        namespace: impl Into<String>,
        id: impl Into<String>,
    ) -> Message<'args> {
        Message {
            i18n: self.clone(),
            namespace: namespace.into(),
            id: id.into(),
            args: FluentArgs::new(),
        }
    }

    /// Formats the current message value/attribute, falling back to the source
    /// only when that pattern is absent. Resolver errors remain visible.
    pub fn format(&self, namespace: &str, id: &str, args: Option<&FluentArgs<'_>>) -> FluentFormat {
        let state = self
            .state
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let catalog = &state.catalog.inner;
        for (index, fallback) in [(state.current, false), (0, true)] {
            if fallback && state.current == 0 {
                break;
            }
            let language = &catalog.languages[index];
            let Some(bundle) = language.namespaces.get(namespace) else {
                continue;
            };
            let (message_id, attribute) = id
                .split_once('.')
                .map_or((id, None), |(message, attribute)| {
                    (message, Some(attribute))
                });
            let Some(message) = bundle.bundle.get_message(message_id) else {
                continue;
            };
            let pattern = match attribute {
                Some(attribute) => message.get_attribute(attribute).map(|value| value.value()),
                None => message.value(),
            };
            let Some(pattern) = pattern else {
                continue;
            };
            let mut errors = Vec::new();
            let value = bundle
                .bundle
                .format_pattern(pattern, args, &mut errors)
                .into_owned();
            let location = bundle.locations.get(id);
            let diagnostics = errors
                .into_iter()
                .map(|error| match location {
                    Some(source) => {
                        source.diagnostic(FluentDiagnosticKind::Format, Some(id), error.to_string())
                    }
                    None => missing_diagnostic(
                        FluentDiagnosticKind::Format,
                        &language.tag,
                        namespace,
                        id,
                        error.to_string(),
                    ),
                })
                .collect();
            return FluentFormat {
                value,
                locale: language.tag.clone(),
                used_fallback: fallback,
                diagnostics,
            };
        }
        let locale = catalog.languages[state.current].tag.clone();
        FluentFormat {
            value: id.to_owned(),
            locale: locale.clone(),
            used_fallback: false,
            diagnostics: vec![missing_diagnostic(
                FluentDiagnosticKind::MissingMessage,
                &locale,
                namespace,
                id,
                "message value or attribute is absent from active and source".into(),
            )],
        }
    }
}

impl fmt::Debug for FluentI18n {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FluentI18n")
            .field("language", &self.language())
            .field("revision", &self.revision())
            .finish_non_exhaustive()
    }
}

/// Best display text and the actual formatting diagnostics.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FluentFormat {
    value: String,
    locale: String,
    used_fallback: bool,
    diagnostics: Vec<FluentDiagnostic>,
}

impl FluentFormat {
    /// Formatted text, or the requested id if no pattern exists.
    pub fn value(&self) -> &str {
        &self.value
    }
    /// Language that supplied the formatted pattern.
    pub fn locale(&self) -> &str {
        &self.locale
    }
    /// Whether source fallback supplied the pattern.
    pub fn used_fallback(&self) -> bool {
        self.used_fallback
    }
    /// Resolver/missing-pattern diagnostics; formatting errors are not hidden.
    pub fn diagnostics(&self) -> &[FluentDiagnostic] {
        &self.diagnostics
    }
    /// Takes the best display text.
    pub fn into_value(self) -> String {
        self.value
    }
}

/// A message resolved using the shared language at each formatting call.
pub struct Message<'args> {
    i18n: FluentI18n,
    namespace: String,
    id: String,
    args: FluentArgs<'args>,
}

impl<'args> Message<'args> {
    /// Adds a real Fluent value; numbers remain numeric for select/plural rules.
    pub fn arg(
        mut self,
        key: impl Into<Cow<'args, str>>,
        value: impl Into<FluentValue<'args>>,
    ) -> Self {
        self.args.set(key, value);
        self
    }
    /// Formats without discarding diagnostics.
    pub fn format(&self) -> FluentFormat {
        self.i18n
            .format(&self.namespace, &self.id, Some(&self.args))
    }
}

impl fmt::Display for Message<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.format().value())
    }
}

impl Translations {
    /// 批量扫描目录中的 `*.ftl` 文件并按文件名（去掉 `.ftl` 后缀）作为 BCP-47 语言标签导入。
    ///
    /// # Errors
    /// 目录读取失败或任意 `.ftl` 语法非法时返回诊断列表。
    pub fn load_dir(
        &mut self,
        namespace: &str,
        dir: &std::path::Path,
    ) -> Result<usize, Vec<FluentDiagnostic>> {
        let entries = std::fs::read_dir(dir).map_err(|err| {
            vec![FluentDiagnostic {
                kind: FluentDiagnosticKind::InvalidResource,
                locale: String::new(),
                namespace: namespace.to_owned(),
                resource: dir.display().to_string(),
                key: None,
                byte_offset: None,
                line: None,
                column: None,
                detail: err.to_string(),
            }]
        })?;
        let mut files: Vec<(String, std::path::PathBuf)> = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("ftl")
                && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
            {
                files.push((stem.to_owned(), path));
            }
        }
        files.sort_by(|a, b| a.0.cmp(&b.0));
        let mut loaded = 0usize;
        for (locale, path) in files {
            let raw = std::fs::read_to_string(&path).map_err(|err| {
                vec![FluentDiagnostic {
                    kind: FluentDiagnosticKind::InvalidResource,
                    locale: locale.clone(),
                    namespace: namespace.to_owned(),
                    resource: path.display().to_string(),
                    key: None,
                    byte_offset: None,
                    line: None,
                    column: None,
                    detail: err.to_string(),
                }]
            })?;
            self.add_namespaced(namespace, &locale, &raw)
                .map_err(|diag| vec![*diag])?;
            loaded += 1;
        }
        Ok(loaded)
    }
}

impl FluentI18n {
    /// 根据当前活动语言标签推导默认排布方向（`ar` / `he` / `fa` / `ur` 为 RTL）。
    #[must_use]
    pub fn direction(&self) -> apex::components::Direction {
        apex::components::locale::locale_direction(&self.language())
    }

    /// 格式化并针对 RTL 语种自动前置 `U+200F` 双向隔离保护符，防止前导 ASCII 翻转段落方向。
    #[must_use]
    pub fn format_display(
        &self,
        namespace: &str,
        id: &str,
        args: Option<&FluentArgs<'_>>,
    ) -> String {
        let value = self.format(namespace, id, args).into_value();
        if self.direction() == apex::components::Direction::Rtl
            && !value.is_empty()
            && !value.starts_with('\u{200F}')
        {
            format!("\u{200F}{value}")
        } else {
            value
        }
    }
}

/// 将 [`FluentI18n`] 适配为 `apex::components::ComponentTextProvider`，供 `UiConfig::with_texts` 直接消费。
#[derive(Clone)]
pub struct FluentComponentTextProvider {
    i18n: FluentI18n,
    namespace: String,
}

impl FluentComponentTextProvider {
    /// 绑定指定命名空间（如 `"components"`）的 Fluent 组件文案提供者。
    #[must_use]
    pub fn new(i18n: FluentI18n, namespace: impl Into<String>) -> Self {
        Self {
            i18n,
            namespace: namespace.into(),
        }
    }
}

impl apex::components::ComponentTextProvider for FluentComponentTextProvider {
    fn lookup(&self, _locale: &str, key: &str) -> Option<String> {
        let formatted = self.i18n.format(&self.namespace, key, None);
        if formatted
            .diagnostics()
            .iter()
            .any(|d| d.kind() == FluentDiagnosticKind::MissingMessage)
        {
            None
        } else {
            Some(formatted.into_value())
        }
    }
}

fn missing_diagnostic(
    kind: FluentDiagnosticKind,
    locale: &str,
    namespace: &str,
    key: &str,
    detail: String,
) -> FluentDiagnostic {
    FluentDiagnostic {
        kind,
        locale: locale.to_owned(),
        namespace: namespace.to_owned(),
        resource: String::new(),
        key: Some(key.to_owned()),
        byte_offset: None,
        line: None,
        column: None,
        detail,
    }
}

#[derive(Clone)]
struct PatternInfo {
    source: SourceLocation,
    variables: BTreeSet<String>,
    references: Vec<(String, bool)>,
}

type PatternIndex = BTreeMap<String, PatternInfo>;
type NamespaceIndexes = BTreeMap<String, PatternIndex>;

fn compile(sources: Translations) -> CatalogData {
    let mut catalog = CatalogData {
        sources: sources.clone(),
        locales: Vec::new(),
        languages: Vec::new(),
        diagnostics: Vec::new(),
    };
    let mut indexes: Vec<NamespaceIndexes> = Vec::new();
    let mut seen_entries: BTreeSet<(usize, String, String)> = BTreeSet::new();
    for source in &sources.sources {
        let index = catalog
            .locales
            .iter()
            .position(|locale| locale == &source.locale)
            .unwrap_or_else(|| {
                catalog.locales.push(source.locale.clone());
                catalog.languages.push(LanguageData {
                    tag: source.locale.to_string(),
                    namespaces: BTreeMap::new(),
                });
                indexes.push(BTreeMap::new());
                catalog.locales.len() - 1
            });
        let bundle = catalog.languages[index]
            .namespaces
            .entry(source.namespace.clone())
            .or_insert_with(|| {
                let mut bundle = FluentBundle::new_concurrent(vec![source.locale.clone()]);
                bundle.set_use_isolating(false);
                // Concurrent construction does not automatically install NUMBER.
                if let Err(error) = bundle.add_builtins() {
                    catalog.diagnostics.push(source.diagnostic(
                        FluentDiagnosticKind::Format,
                        None,
                        error.to_string(),
                    ));
                }
                BundleData {
                    bundle,
                    locations: BTreeMap::new(),
                }
            });
        let patterns = indexes[index].entry(source.namespace.clone()).or_default();
        let resource = match FluentResource::try_new(source.text.clone()) {
            Ok(resource) => resource,
            Err((resource, errors)) => {
                for error in errors {
                    let mut diagnostic =
                        source.diagnostic(FluentDiagnosticKind::Syntax, None, error.to_string());
                    let offset = error.pos.start.min(source.text.len());
                    let prefix = source.text.get(..offset).unwrap_or_else(|| {
                        let boundary = source
                            .text
                            .char_indices()
                            .map(|(index, _)| index)
                            .take_while(|index| *index <= offset)
                            .last()
                            .unwrap_or(0);
                        &source.text[..boundary]
                    });
                    diagnostic.byte_offset = Some(error.pos.start);
                    diagnostic.line =
                        Some(prefix.bytes().filter(|byte| *byte == b'\n').count() + 1);
                    diagnostic.column =
                        Some(prefix.rsplit('\n').next().unwrap_or("").chars().count() + 1);
                    catalog.diagnostics.push(diagnostic);
                }
                resource
            }
        };
        for entry in resource.entries() {
            let (id, value, attributes) = match entry {
                ast::Entry::Message(message) => (
                    message.id.name.to_owned(),
                    message.value.as_ref(),
                    &message.attributes,
                ),
                ast::Entry::Term(term) => (
                    format!("-{}", term.id.name),
                    Some(&term.value),
                    &term.attributes,
                ),
                _ => continue,
            };
            let runtime_id = id.strip_prefix('-').unwrap_or(&id);
            if !seen_entries.insert((index, source.namespace.clone(), runtime_id.to_owned())) {
                catalog.diagnostics.push(source.diagnostic(
                    FluentDiagnosticKind::Duplicate,
                    Some(&id),
                    "later resource overrides the complete entry".into(),
                ));
                let prefix = format!("{id}.");
                // Fluent's entry map shares ids between messages and terms. A
                // colliding entry replaces the other kind as well as its attributes.
                let counterpart = if id.starts_with('-') {
                    runtime_id.to_owned()
                } else {
                    format!("-{id}")
                };
                let counterpart_prefix = format!("{counterpart}.");
                let survives = |key: &String| {
                    key != &id
                        && !key.starts_with(&prefix)
                        && key != &counterpart
                        && !key.starts_with(&counterpart_prefix)
                };
                patterns.retain(|key, _| survives(key));
                bundle.locations.retain(|key, _| survives(key));
            }
            if let Some(value) = value {
                insert_pattern(patterns, &mut bundle.locations, &id, value, source);
            }
            let mut attributes_seen = BTreeSet::new();
            for attribute in attributes {
                let key = format!("{id}.{}", attribute.id.name);
                if !attributes_seen.insert(attribute.id.name) {
                    catalog.diagnostics.push(source.diagnostic(
                        FluentDiagnosticKind::Duplicate,
                        Some(&key),
                        "duplicate attribute in one entry".into(),
                    ));
                    continue;
                }
                insert_pattern(
                    patterns,
                    &mut bundle.locations,
                    &key,
                    &attribute.value,
                    source,
                );
            }
        }
        bundle.bundle.add_resource_overriding(resource);
    }
    check_indexes(&indexes, &catalog.locales, &mut catalog.diagnostics);
    if !catalog.has_source() {
        catalog.diagnostics.push(missing_diagnostic(
            FluentDiagnosticKind::MissingSource,
            catalog
                .languages
                .first()
                .map_or("", |language| language.tag.as_str()),
            DEFAULT_NAMESPACE,
            "",
            "first language must contain a valid source pattern".into(),
        ));
    }
    catalog
}

fn insert_pattern(
    patterns: &mut PatternIndex,
    locations: &mut BTreeMap<String, SourceLocation>,
    key: &str,
    pattern: &ast::Pattern<&str>,
    source: &ResourceSource,
) {
    let mut info = PatternInfo {
        source: source.location(),
        variables: BTreeSet::new(),
        references: Vec::new(),
    };
    visit_pattern(pattern, &mut info);
    patterns.insert(key.to_owned(), info);
    locations.insert(key.to_owned(), source.location());
}

fn visit_pattern(pattern: &ast::Pattern<&str>, info: &mut PatternInfo) {
    for element in &pattern.elements {
        if let ast::PatternElement::Placeable { expression } = element {
            visit_expression(expression, info);
        }
    }
}

fn visit_expression(expression: &ast::Expression<&str>, info: &mut PatternInfo) {
    match expression {
        ast::Expression::Inline(inline) => visit_inline(inline, info),
        ast::Expression::Select { selector, variants } => {
            visit_inline(selector, info);
            for variant in variants {
                visit_pattern(&variant.value, info);
            }
        }
    }
}

fn visit_arguments(arguments: &ast::CallArguments<&str>, info: &mut PatternInfo) {
    for argument in &arguments.positional {
        visit_inline(argument, info);
    }
    for argument in &arguments.named {
        visit_inline(&argument.value, info);
    }
}

fn visit_inline(inline: &ast::InlineExpression<&str>, info: &mut PatternInfo) {
    let reference_key = |id: &str, attribute: &Option<ast::Identifier<&str>>| {
        attribute.as_ref().map_or_else(
            || id.to_owned(),
            |attribute| format!("{id}.{}", attribute.name),
        )
    };
    match inline {
        ast::InlineExpression::VariableReference { id } => {
            info.variables.insert(id.name.to_owned());
        }
        ast::InlineExpression::MessageReference { id, attribute } => {
            info.references
                .push((reference_key(id.name, attribute), false));
        }
        ast::InlineExpression::TermReference {
            id,
            attribute,
            arguments,
        } => {
            info.references
                .push((reference_key(&format!("-{}", id.name), attribute), true));
            if let Some(arguments) = arguments {
                visit_arguments(arguments, info);
            }
        }
        ast::InlineExpression::FunctionReference { arguments, .. } => {
            visit_arguments(arguments, info)
        }
        ast::InlineExpression::Placeable { expression } => visit_expression(expression, info),
        ast::InlineExpression::StringLiteral { .. }
        | ast::InlineExpression::NumberLiteral { .. } => {}
    }
}

type SignatureIdentity = (String, bool);

struct Signature {
    variables: BTreeSet<String>,
    complete: bool,
}

struct SignatureFrame {
    identity: SignatureIdentity,
    next_reference: usize,
    pending: Option<SignatureIdentity>,
    result: Signature,
}

impl SignatureFrame {
    fn new(identity: SignatureIdentity, patterns: &PatternIndex) -> Self {
        let variables = if identity.1 {
            BTreeSet::new()
        } else {
            patterns[&identity.0].variables.clone()
        };
        Self {
            identity,
            next_reference: 0,
            pending: None,
            result: Signature {
                variables,
                complete: true,
            },
        }
    }

    fn merge(&mut self, result: &Signature) {
        self.result
            .variables
            .extend(result.variables.iter().cloned());
        self.result.complete &= result.complete;
    }
}

fn pattern_signatures(
    patterns: &PatternIndex,
    diagnostics: &mut Vec<FluentDiagnostic>,
) -> BTreeMap<SignatureIdentity, Signature> {
    let mut memo: BTreeMap<SignatureIdentity, Signature> = BTreeMap::new();
    for key in patterns.keys() {
        let root = (key.clone(), key.starts_with('-'));
        if memo.contains_key(&root) {
            continue;
        }
        let mut active = BTreeSet::from([root.clone()]);
        let mut stack = vec![SignatureFrame::new(root, patterns)];
        while !stack.is_empty() {
            let last = stack.len() - 1;
            if let Some(pending) = stack[last].pending.take()
                && let Some(result) = memo.get(&pending)
            {
                stack[last].merge(result);
            }
            let (key, local) = stack[last].identity.clone();
            let info = &patterns[&key];
            if let Some((reference, term)) = info.references.get(stack[last].next_reference) {
                stack[last].next_reference += 1;
                let child = (reference.clone(), local || *term);
                if !patterns.contains_key(reference) {
                    stack[last].result.complete = false;
                    diagnostics.push(info.source.diagnostic(
                        FluentDiagnosticKind::MissingReference,
                        Some(&key),
                        format!("missing referenced pattern {reference}"),
                    ));
                } else if let Some(result) = memo.get(&child) {
                    stack[last].merge(result);
                } else if active.contains(&child) {
                    stack[last].result.complete = false;
                    diagnostics.push(info.source.diagnostic(
                        FluentDiagnosticKind::ReferenceCycle,
                        Some(&key),
                        format!("cyclic reference to {reference}"),
                    ));
                } else {
                    // Each (pattern, global/local argument scope) is traversed
                    // once. Heap frames handle arbitrarily long reference chains.
                    stack[last].pending = Some(child.clone());
                    active.insert(child.clone());
                    stack.push(SignatureFrame::new(child, patterns));
                }
                continue;
            }
            if let Some(frame) = stack.pop() {
                active.remove(&frame.identity);
                memo.insert(frame.identity, frame.result);
            }
        }
    }
    memo
}

fn check_indexes(
    indexes: &[NamespaceIndexes],
    locales: &[LanguageIdentifier],
    diagnostics: &mut Vec<FluentDiagnostic>,
) {
    let mut signatures = Vec::new();
    for namespaces in indexes {
        let mut result = BTreeMap::new();
        for (namespace, patterns) in namespaces {
            let mut memo = pattern_signatures(patterns, diagnostics);
            for key in patterns.keys() {
                if !key.starts_with('-')
                    && let Some(signature) = memo.remove(&(key.clone(), false))
                {
                    result.insert((namespace.clone(), key.clone()), signature);
                }
            }
        }
        signatures.push(result);
    }
    let Some(source) = signatures.first() else {
        return;
    };
    for (index, translated) in signatures.iter().enumerate().skip(1) {
        for ((namespace, key), signature) in source {
            match translated.get(&(namespace.clone(), key.clone())) {
                None => {
                    let source_info = &indexes[0][namespace][key].source;
                    let mut diagnostic = source_info.diagnostic(
                        FluentDiagnosticKind::MissingTranslation,
                        Some(key),
                        "translation lacks source value or attribute".into(),
                    );
                    // No translated file exists for the missing item: don't
                    // incorrectly attribute its absence to a source file.
                    diagnostic.resource.clear();
                    diagnostic.locale = locales[index].to_string();
                    diagnostics.push(diagnostic);
                }
                Some(actual)
                    if actual.complete
                        && signature.complete
                        && actual.variables != signature.variables =>
                {
                    let info = &indexes[index][namespace][key];
                    diagnostics.push(info.source.diagnostic(
                        FluentDiagnosticKind::Variables,
                        Some(key),
                        format!(
                            "source variables {:?}; translation variables {:?}",
                            signature.variables, actual.variables
                        ),
                    ));
                }
                Some(_) => {}
            }
        }
        for (namespace, key) in translated.keys() {
            if !source.contains_key(&(namespace.clone(), key.clone())) {
                let info = &indexes[index][namespace][key];
                diagnostics.push(info.source.diagnostic(
                    FluentDiagnosticKind::ExtraTranslation,
                    Some(key),
                    "translation value or attribute is absent from source".into(),
                ));
            }
        }
    }
    // Traversing shared references can discover the same error from several
    // entry points. Preserve the first source identity while deduplicating.
    let mut seen = BTreeSet::new();
    diagnostics.retain(|diagnostic| {
        seen.insert((
            format!("{:?}", diagnostic.kind),
            diagnostic.locale.clone(),
            diagnostic.namespace.clone(),
            diagnostic.resource.clone(),
            diagnostic.key.clone(),
            diagnostic.byte_offset,
            diagnostic.detail.clone(),
        ))
    });
}

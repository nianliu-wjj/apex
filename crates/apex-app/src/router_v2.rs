//! Router v2 (GAP-ANALYSIS-V2 §12.3 & §18.12): tokenized [`PathPattern`] with parameter
//! constraints, [`Query`] parsing/encoding, nested [`RouteRecord`] matching with `depth`/`matched`
//! [`OutletContext`], named views, aliases, record-level redirects, ancestor-to-child meta merge,
//! route props, lazy components, data loaders, structured [`NavigationFailureKind`], generation-token
//! async cancellation, scroll restoration, typed routes, and `aria-current` link state.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use indexmap::IndexMap;

use crate::{NavToken, RouteLinkState, ScrollBehavior};

/// Default path matching switches for records and aliases in a router.
///
/// The default is non-strict and case-insensitive, like Vue Router. [`RouterV2::new`]
/// retains Apex's original strict, case-sensitive defaults.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RouteMatchOptions {
    /// Require the declared trailing slash (or lack thereof).
    pub strict: bool,
    /// Require the declared case for literals and parameter constraints.
    pub sensitive: bool,
}

impl RouteMatchOptions {
    const EXACT: Self = Self {
        strict: true,
        sensitive: true,
    };
}

// RegExp's legacy /i uppercases one UTF-16 unit without expanding text, folding
// an astral case pair, or mapping non-ASCII letters into ASCII.
fn legacy_upper(ch: char) -> char {
    if ch.len_utf16() != 1 {
        return ch;
    }
    let mut upper = ch.to_uppercase();
    let first = upper.next().unwrap_or(ch);
    if first.len_utf16() == 1 && (ch.is_ascii() || !first.is_ascii()) && upper.next().is_none() {
        first
    } else {
        ch
    }
}

fn literal_matches(expected: &str, actual: &str, sensitive: bool) -> bool {
    if sensitive || (expected.is_ascii() && actual.is_ascii()) {
        return if sensitive {
            expected == actual
        } else {
            expected.eq_ignore_ascii_case(actual)
        };
    }
    expected == actual
        || expected
            .chars()
            .map(legacy_upper)
            .eq(actual.chars().map(legacy_upper))
}

/// Parameter validation constraint supported by tokenized [`PathPattern`] segments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParamConstraint {
    /// Accepts any non-empty segment.
    Any,
    /// Accepts ASCII decimal digits only (`\d+`).
    Digits,
    /// Accepts ASCII alphanumeric characters (`[A-Za-z0-9]+`).
    AlphaNum,
    /// Accepts URL slug characters (`[a-z0-9-]+`).
    Slug,
    /// Accepts one of a fixed enumeration of values (`a|b|c`).
    OneOf(Vec<String>),
}

impl ParamConstraint {
    fn parse(raw: &str) -> Self {
        match raw {
            r"\d+" | "[0-9]+" => Self::Digits,
            "[A-Za-z0-9]+" | "[a-zA-Z0-9]+" => Self::AlphaNum,
            "[a-z0-9-]+" => Self::Slug,
            other if other.contains('|') => {
                Self::OneOf(other.split('|').map(ToOwned::to_owned).collect())
            }
            _ => Self::Any,
        }
    }

    fn matches(&self, value: &str, sensitive: bool) -> bool {
        if value.is_empty() {
            return false;
        }
        match self {
            Self::Any => true,
            Self::Digits => value.bytes().all(|b| b.is_ascii_digit()),
            Self::AlphaNum => value.bytes().all(|b| b.is_ascii_alphanumeric()),
            Self::Slug => value.bytes().all(|b| {
                b.is_ascii_lowercase()
                    || (!sensitive && b.is_ascii_uppercase())
                    || b.is_ascii_digit()
                    || b == b'-'
            }),
            Self::OneOf(list) => list
                .iter()
                .any(|allowed| literal_matches(allowed, value, sensitive)),
        }
    }
}

/// Tokenized segment inside a [`PathPattern`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Segment {
    /// Exact literal path segment.
    Static(String),
    /// Named dynamic parameter with optional constraint (e.g. `:id(\d+)`).
    Param {
        /// Parameter capture name.
        name: String,
        /// Validation constraint applied to the captured segment.
        constraint: ParamConstraint,
    },
    /// Catch-all terminal wildcard capturing the remaining path (`*rest`).
    Wildcard(String),
}

/// Compiled tokenized route path matcher supporting static, constrained-param, and wildcard segments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathPattern {
    raw: String,
    leading_slash: bool,
    segments: Vec<Segment>,
}

impl PathPattern {
    /// Parses a path template such as `"/users/:id(\\d+)/:tab(profile|settings)"` or `"/files/*path"`.
    #[must_use]
    pub fn parse(pattern: &str) -> Self {
        let leading_slash = pattern.starts_with('/');
        let trimmed = pattern.strip_prefix('/').unwrap_or(pattern);
        let segments = if trimmed.is_empty() {
            Vec::new()
        } else {
            trimmed.split('/').map(Self::parse_segment).collect()
        };
        Self {
            raw: pattern.to_owned(),
            leading_slash,
            segments,
        }
    }

    fn parse_segment(token: &str) -> Segment {
        if let Some(rest) = token.strip_prefix('*')
            && !rest.is_empty()
        {
            return Segment::Wildcard(rest.to_owned());
        }
        if let Some(rest) = token.strip_prefix(':')
            && !rest.is_empty()
        {
            if let Some(open) = rest.find('(')
                && rest.ends_with(')')
            {
                let name = rest[..open].to_owned();
                let constraint = ParamConstraint::parse(&rest[open + 1..rest.len() - 1]);
                return Segment::Param { name, constraint };
            }
            return Segment::Param {
                name: rest.to_owned(),
                constraint: ParamConstraint::Any,
            };
        }
        Segment::Static(token.to_owned())
    }

    /// Original source pattern string.
    #[must_use]
    pub fn raw(&self) -> &str {
        &self.raw
    }

    /// Parsed pattern segments.
    #[must_use]
    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }

    /// Attempts to match `path` against this pattern, returning specificity score and captured params.
    #[must_use]
    pub fn match_path(&self, path: &str) -> Option<(Vec<u8>, BTreeMap<String, String>)> {
        let params = self.capture_params(&PathInput::new(path), RouteMatchOptions::EXACT)?;
        Some((self.specificity(true), params))
    }

    fn specificity(&self, strict: bool) -> Vec<u8> {
        let mut score = Vec::with_capacity(self.segments.len() + 1);
        for segment in &self.segments {
            let weight = match segment {
                Segment::Wildcard(_) => {
                    score.push(1);
                    return score;
                }
                Segment::Static(literal) if !strict && literal.is_empty() => 6,
                Segment::Static(_) => 4,
                Segment::Param {
                    constraint: ParamConstraint::Any,
                    ..
                } => 2,
                Segment::Param { .. } => 3,
            };
            score.push(weight);
        }
        score.push(5);
        score
    }

    fn priority(&self, options: RouteMatchOptions) -> Vec<u8> {
        let mut score = self.specificity(options.strict);
        // Preserve the segment weights; Vue adds a small case bonus per token and a
        // larger strictness bonus at the end. The public match_path scores stay unchanged.
        let last = self.segments.len().min(score.len()).saturating_sub(1);
        for (index, weight) in score.iter_mut().enumerate() {
            let has_token = self
                .segments
                .get(index)
                .is_some_and(|seg| !matches!(seg, Segment::Static(literal) if literal.is_empty()));
            *weight = *weight * 4
                + u8::from(options.sensitive && has_token)
                + 2 * u8::from(options.strict && index == last);
        }
        score
    }

    fn capture_params(
        &self,
        path: &PathInput<'_>,
        options: RouteMatchOptions,
    ) -> Option<BTreeMap<String, String>> {
        if self.leading_slash != path.raw.starts_with('/') {
            return None;
        }
        if !options.strict
            && path.raw == "//"
            && self.raw != "/"
            && self
                .segments
                .iter()
                .all(|seg| matches!(seg, Segment::Static(s) if s.is_empty()))
        {
            return None;
        }
        let parts = if options.strict {
            &path.parts[..]
        } else {
            &path.parts[..path.loose_len]
        };
        let mut params = BTreeMap::new();
        let mut idx = 0;
        for seg in &self.segments {
            match seg {
                Segment::Wildcard(name) => {
                    params.insert(name.clone(), parts[idx..].join("/"));
                    return Some(params);
                }
                Segment::Static(lit) => {
                    if !options.strict && lit.is_empty() {
                        continue;
                    }
                    if !literal_matches(lit, parts.get(idx)?, options.sensitive) {
                        return None;
                    }
                }
                Segment::Param { name, constraint } => {
                    let candidate = *parts.get(idx)?;
                    if !constraint.matches(candidate, options.sensitive) {
                        return None;
                    }
                    params.insert(name.clone(), candidate.to_owned());
                }
            }
            idx += 1;
        }
        (parts.len() == idx).then_some(params)
    }
}

struct PathInput<'a> {
    raw: &'a str,
    parts: Vec<&'a str>,
    loose_len: usize,
}

impl<'a> PathInput<'a> {
    fn new(path: &'a str) -> Self {
        let contents = path.strip_prefix('/').unwrap_or(path);
        let parts: Vec<_> = if contents.is_empty() {
            Vec::new()
        } else {
            contents.split('/').collect()
        };
        let loose_len = if contents == "/" {
            0
        } else {
            parts.len() - usize::from(contents.ends_with('/'))
        };
        Self {
            raw: path,
            parts,
            loose_len,
        }
    }
}

/// Parsed URL query with repeated values, valueless keys and stable key order.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Query {
    entries: IndexMap<String, QueryValues>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct QueryValues {
    text: Vec<String>,
    valueless: Vec<usize>,
}

impl Query {
    /// Creates an empty query map.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Parses a query string (with or without leading `?`).
    #[must_use]
    pub fn parse(raw: &str) -> Self {
        let stripped = raw.strip_prefix('?').unwrap_or(raw);
        let mut query = Self::new();
        if !stripped.is_empty() {
            for pair in stripped.split('&') {
                if let Some((key, value)) = pair.split_once('=') {
                    query.push(decode_query(key), decode_query(value));
                } else {
                    query.push_valueless(decode_query(pair));
                }
            }
        }
        query
    }

    /// Inserts or appends a `(key, value)` pair.
    pub fn push(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.entries
            .entry(key.into())
            .or_default()
            .text
            .push(value.into());
    }

    /// Appends a key without `=`, distinct from an empty string value.
    pub fn push_valueless(&mut self, key: impl Into<String>) {
        let values = self.entries.entry(key.into()).or_default();
        values.valueless.push(values.text.len());
        values.text.push(String::new());
    }

    /// Returns the first value for `key`; a valueless entry is returned as `""`.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.get(key)?.text.first().map(String::as_str)
    }

    /// Returns all values for `key`. Use [`Self::is_valueless`] to distinguish bare entries.
    #[must_use]
    pub fn get_all(&self, key: &str) -> &[String] {
        self.entries.get(key).map_or(&[], |values| &values.text)
    }

    /// Returns whether the zero-based value at `index` was supplied without `=`.
    #[must_use]
    pub fn is_valueless(&self, key: &str, index: usize) -> bool {
        self.entries
            .get(key)
            .is_some_and(|values| values.valueless.binary_search(&index).is_ok())
    }

    /// Returns whether no query parameters are present.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Serializes as a Vue Router query string, without the leading `?`.
    #[must_use]
    pub fn encode(&self) -> String {
        let mut entries: Vec<_> = self.entries.iter().collect();
        // JavaScript visits canonical array indices first, then other keys in insertion order.
        entries.sort_by_key(|(key, _)| {
            if key.starts_with('+') || (key.starts_with('0') && key.len() > 1) {
                u32::MAX
            } else {
                key.parse::<u32>().unwrap_or(u32::MAX)
            }
        });
        let mut query = String::new();
        for (key, values) in entries {
            let key = encode_url_component(key, UrlComponent::QueryKey);
            let mut valueless = values.valueless.iter().copied().peekable();
            for (index, value) in values.text.iter().enumerate() {
                if !query.is_empty() {
                    query.push('&');
                }
                query.push_str(&key);
                if valueless.next_if_eq(&index).is_none() {
                    query.push('=');
                    query.push_str(&encode_url_component(value, UrlComponent::QueryValue));
                }
            }
        }
        query
    }
}

fn decode_query(input: &str) -> String {
    let input = input.replace('+', " ");
    decode_url_component(&input).unwrap_or(input)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum UrlComponent {
    QueryKey,
    QueryValue,
    Hash,
}

fn encode_url_component(input: &str, part: UrlComponent) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        if b == b' ' && part != UrlComponent::Hash {
            out.push('+');
        } else if b.is_ascii_alphanumeric()
            || b"-_.!~*();,/?:@$|[]{}^".contains(&b)
            || match part {
                UrlComponent::QueryKey => b == b'`',
                UrlComponent::QueryValue => matches!(b, b'=' | b'`'),
                UrlComponent::Hash => b"'&=+#".contains(&b),
            }
        {
            out.push(char::from(b));
        } else {
            out.push('%');
            out.push(hex_digit(b >> 4));
            out.push(hex_digit(b & 0x0F));
        }
    }
    out
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

const fn hex_digit(n: u8) -> char {
    match n {
        0..=9 => (b'0' + n) as char,
        10..=15 => (b'A' + (n - 10)) as char,
        _ => '0',
    }
}

/// Strategy converting matched route parameters into component props.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub enum RoutePropsMode {
    /// Do not inject automatic props.
    #[default]
    Disabled,
    /// Pass captured path params directly as props.
    Params,
    /// Pass fixed static props merged with params.
    Static(BTreeMap<String, String>),
}

/// Structured navigation failure classification (vue-router §18.12).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NavigationFailureKind {
    /// A route guard explicitly aborted the navigation.
    #[error("navigation aborted: {0}")]
    Aborted(String),
    /// Superseded by a newer navigation generation token.
    #[error("navigation generation {generation} was superseded")]
    Cancelled {
        /// Superseded generation id.
        generation: u64,
    },
    /// Target URL and query are identical to the already active route.
    #[error("duplicate navigation to '{0}'")]
    Duplicated(String),
    /// Redirect loop exceeded hop budget or bounced back.
    #[error("redirect loop from '{from}' to '{to}'")]
    Redirected {
        /// Origin path.
        from: String,
        /// Final redirect path.
        to: String,
    },
    /// No route record matched the target path.
    #[error("no route matched '{0}'")]
    MatcherNotFound(String),
}

/// Data loader invoked when matching a [`RouteRecord`].
pub type RouteLoader = Rc<dyn Fn(&BTreeMap<String, String>, &Query) -> Result<String, String>>;
/// Lazy component resolver cached after first load.
pub type LazyComponentLoader = Rc<dyn Fn() -> String>;

/// Declarative route record supporting nested children, aliases, redirects, meta merging,
/// named views, props projection, data loaders, and lazy component loading.
#[derive(Clone)]
pub struct RouteRecord {
    name: Option<String>,
    path: String,
    title: String,
    aliases: Vec<String>,
    strict: Option<bool>,
    sensitive: Option<bool>,
    redirect: Option<String>,
    meta: BTreeMap<String, String>,
    named_views: BTreeMap<String, String>,
    props_mode: RoutePropsMode,
    loader: Option<RouteLoader>,
    lazy_loader: Option<LazyComponentLoader>,
    loaded_component: Rc<RefCell<Option<String>>>,
    children: Vec<RouteRecord>,
}

impl RouteRecord {
    /// Creates a route record for `path` and `title`.
    #[must_use]
    pub fn new(path: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            name: None,
            path: path.into(),
            title: title.into(),
            aliases: Vec::new(),
            strict: None,
            sensitive: None,
            redirect: None,
            meta: BTreeMap::new(),
            named_views: BTreeMap::new(),
            props_mode: RoutePropsMode::Disabled,
            loader: None,
            lazy_loader: None,
            loaded_component: Rc::new(RefCell::new(None)),
            children: Vec::new(),
        }
    }

    /// Assigns a unique logical route name.
    #[must_use]
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Registers an alias path resolving to this record and its descendants.
    /// Like a child path, a relative alias joins the matched parent path or alias.
    #[must_use]
    pub fn with_alias(mut self, alias: impl Into<String>) -> Self {
        self.aliases.push(alias.into());
        self
    }

    /// Overrides trailing-slash matching for this record and its aliases, not its children.
    #[must_use]
    pub const fn with_strict(mut self, strict: bool) -> Self {
        self.strict = Some(strict);
        self
    }

    /// Overrides case sensitivity for this record and its aliases, not its children.
    #[must_use]
    pub const fn with_sensitive(mut self, sensitive: bool) -> Self {
        self.sensitive = Some(sensitive);
        self
    }

    /// Declares a record-level redirect target path.
    #[must_use]
    pub fn with_redirect(mut self, target: impl Into<String>) -> Self {
        self.redirect = Some(target.into());
        self
    }

    /// Attaches a route metadata entry (inherited and overridden along the matched ancestor chain).
    #[must_use]
    pub fn with_meta(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.meta.insert(key.into(), value.into());
        self
    }

    /// Maps a named outlet slot (e.g. `"default"`, `"sidebar"`) to a view component identifier.
    #[must_use]
    pub fn with_named_view(
        mut self,
        slot: impl Into<String>,
        component: impl Into<String>,
    ) -> Self {
        self.named_views.insert(slot.into(), component.into());
        self
    }

    /// Configures automatic route-props extraction.
    #[must_use]
    pub fn with_props_mode(mut self, mode: RoutePropsMode) -> Self {
        self.props_mode = mode;
        self
    }

    /// Attaches a data loader executed when navigating to this route.
    #[must_use]
    pub fn with_loader(
        mut self,
        loader: impl Fn(&BTreeMap<String, String>, &Query) -> Result<String, String> + 'static,
    ) -> Self {
        self.loader = Some(Rc::new(loader));
        self
    }

    /// Registers a lazily resolved component factory evaluated once on first match.
    #[must_use]
    pub fn with_lazy_component(mut self, factory: impl Fn() -> String + 'static) -> Self {
        self.lazy_loader = Some(Rc::new(factory));
        self
    }

    /// Appends a nested child record.
    #[must_use]
    pub fn with_child(mut self, child: Self) -> Self {
        self.children.push(child);
        self
    }

    /// Whether this record's lazy component has been materialized.
    #[must_use]
    pub fn is_component_loaded(&self) -> bool {
        self.loaded_component.borrow().is_some()
    }
}

/// One resolved ancestor/leaf record in a matched route chain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteMatch {
    pattern: String,
    name: Option<String>,
    title: String,
    named_views: BTreeMap<String, String>,
    props: BTreeMap<String, String>,
    loaded_data: Option<String>,
    component_id: Option<String>,
}

impl RouteMatch {
    /// Canonical full pattern string, even when matched via an alias.
    #[must_use]
    pub fn pattern(&self) -> &str {
        &self.pattern
    }

    /// Optional logical route name.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Display title.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Named views declared on this matched record.
    #[must_use]
    pub const fn named_views(&self) -> &BTreeMap<String, String> {
        &self.named_views
    }

    /// Resolved route props for this matched level.
    #[must_use]
    pub const fn props(&self) -> &BTreeMap<String, String> {
        &self.props
    }

    /// Optional payload returned by the record's data loader.
    #[must_use]
    pub fn loaded_data(&self) -> Option<&str> {
        self.loaded_data.as_deref()
    }

    /// Resolved lazy component identifier (if configured).
    #[must_use]
    pub fn component_id(&self) -> Option<&str> {
        self.component_id.as_deref()
    }
}

/// Nested outlet injection context carrying current nesting `depth` and full `matched` chain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutletContext {
    depth: usize,
    matched: Vec<RouteMatch>,
}

impl OutletContext {
    /// Current outlet nesting depth (`0` = root outlet).
    #[must_use]
    pub const fn depth(&self) -> usize {
        self.depth
    }

    /// Matched route record corresponding to this outlet's depth.
    #[must_use]
    pub fn active_match(&self) -> Option<&RouteMatch> {
        self.matched.get(self.depth)
    }

    /// Resolves a named view inside this outlet (defaults to `"default"`).
    #[must_use]
    pub fn view_for_slot(&self, slot: &str) -> Option<&str> {
        self.active_match()?
            .named_views
            .get(slot)
            .map(String::as_str)
    }

    /// Produces the child [`OutletContext`] at `depth + 1` for nested `<RouterView>` rendering.
    #[must_use]
    pub fn child(&self) -> Self {
        Self {
            depth: self.depth.saturating_add(1),
            matched: self.matched.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RouteLocation {
    path: String,
    full_path: String,
    query: Query,
    hash: String,
}

impl RouteLocation {
    fn redirect(&mut self, target: &str, current_path: &str) {
        if target.contains(['?', '#']) {
            *self = split_url(target, current_path);
        } else {
            self.path = path_and_suffix(target, current_path).0.into_owned();
        }
        self.full_path.clone_from(&self.path);
        let query = self.query.encode();
        if !query.is_empty() {
            self.full_path.push('?');
            self.full_path.push_str(&query);
        }
        self.full_path
            .push_str(&encode_url_component(&self.hash, UrlComponent::Hash));
    }
}

/// Full active router state snapshot exposed after every committed navigation.
#[derive(Debug, Clone, PartialEq)]
pub struct RouterState {
    location: RouteLocation,
    params: BTreeMap<String, String>,
    meta: BTreeMap<String, String>,
    matched: Vec<RouteMatch>,
    scroll: (f32, f32),
}

impl RouterState {
    /// Active path without the query string or fragment.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.location.path
    }

    /// Active path with query and fragment; record redirects use canonical URL spelling.
    #[must_use]
    pub fn full_path(&self) -> &str {
        &self.location.full_path
    }

    /// Decoded fragment, including the leading `#`; empty if absent.
    /// Malformed escapes preserve the entire fragment as supplied.
    #[must_use]
    pub fn hash(&self) -> &str {
        &self.location.hash
    }

    /// Parsed query parameters.
    #[must_use]
    pub const fn query(&self) -> &Query {
        &self.location.query
    }

    /// Captured path parameters, percent-decoded after matching (literal `+` is preserved).
    /// If decoding fails, that parameter retains its original spelling.
    #[must_use]
    pub const fn params(&self) -> &BTreeMap<String, String> {
        &self.params
    }

    /// Merged metadata from outermost ancestor to leaf record (child wins on key collision).
    #[must_use]
    pub const fn meta(&self) -> &BTreeMap<String, String> {
        &self.meta
    }

    /// Full matched route chain from outermost ancestor to active leaf.
    #[must_use]
    pub fn matched(&self) -> &[RouteMatch] {
        &self.matched
    }

    /// Restored or target `(x, y)` scroll coordinates.
    #[must_use]
    pub const fn scroll(&self) -> (f32, f32) {
        self.scroll
    }

    /// Creates the root [`OutletContext`] (`depth = 0`) for nested view rendering.
    #[must_use]
    pub fn root_outlet(&self) -> OutletContext {
        OutletContext {
            depth: 0,
            matched: self.matched.clone(),
        }
    }
}

/// Trait implemented by strongly typed application route enums for compile-time safe navigation.
pub trait TypedRoute {
    /// Formats the target path (without query).
    fn to_path(&self) -> String;

    /// Optional query parameters for this typed route.
    fn to_query(&self) -> Query {
        Query::new()
    }
}

/// Decision returned by a [`RouterV2`] navigation guard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RouterV2GuardOutcome {
    /// Allow navigation to proceed.
    Allow,
    /// Abort navigation with reason.
    Abort(String),
    /// Redirect to another URL string.
    Redirect(String),
}

type RouterV2Guard = Rc<dyn Fn(&RouterState, &str, &Query) -> RouterV2GuardOutcome>;

struct CandidateMatch<'a> {
    leaf_pattern: &'a str,
    record_index: usize,
    params: BTreeMap<String, String>,
}

struct IndexedRecord {
    record: RouteRecord,
    parent: Option<usize>,
}

struct CompiledMatcher {
    pattern: PathPattern,
    options: RouteMatchOptions,
    // Preorder id shared by every alias of a canonical record.
    record_index: usize,
}

struct HistoryEntry {
    state: RouterState,
    record_indices: Vec<usize>,
    leaf_pattern: String,
}

impl HistoryEntry {
    fn active_record_index(&self, target: usize, records: &[IndexedRecord]) -> Option<usize> {
        if let Some(index) = self.record_indices.iter().position(|&id| id == target) {
            return Some(index);
        }
        // Links to a default child also describe siblings under its parent. Use the
        // current leaf's actual pattern here, not its canonical (unaliased) pattern.
        let record = &records[target];
        let parent_id = record.parent?;
        let index = self.record_indices.iter().position(|&id| id == parent_id)?;
        let parent = self.state.matched()[index].pattern();
        let path = &record.record.path;
        let repeats_parent = path.is_empty() || (path.starts_with('/') && path == parent);
        (repeats_parent && self.leaf_pattern != parent).then_some(index)
    }
}

/// Application router with in-memory navigation history.
pub struct RouterV2 {
    records: Vec<IndexedRecord>,
    matchers: Vec<CompiledMatcher>,
    guards: Vec<RouterV2Guard>,
    history: Vec<HistoryEntry>,
    cursor: usize,
    scroll: ScrollBehavior,
    generation: u64,
}

impl RouterV2 {
    /// Creates a strict, case-sensitive router initialized at `initial_url`.
    #[must_use]
    pub fn new(records: Vec<RouteRecord>, initial_url: &str) -> Self {
        Self::with_match_options(records, initial_url, RouteMatchOptions::EXACT)
    }

    /// Creates a router with path matching defaults that individual records can override.
    /// Matching never changes the spelling of the URL or the case of captured parameters.
    #[must_use]
    pub fn with_match_options(
        records: Vec<RouteRecord>,
        initial_url: &str,
        match_options: RouteMatchOptions,
    ) -> Self {
        let location = split_url(initial_url, "/");
        let mut ranked = Vec::new();
        compile_matchers(&records, match_options, None, &mut ranked, &mut 0);
        // Keep declaration order for otherwise equal candidates.
        ranked.sort_by(|(a, _), (b, _)| b.cmp(a));
        let mut indexed = Vec::new();
        index_records(records, None, &mut indexed);
        let mut router = Self {
            records: indexed,
            matchers: ranked.into_iter().map(|(_, matcher)| matcher).collect(),
            guards: Vec::new(),
            history: Vec::with_capacity(1),
            cursor: 0,
            scroll: ScrollBehavior::new(),
            generation: 1,
        };
        let candidate = router.find_match(&location.path);
        let initial = router
            .build_entry(&location, candidate)
            .unwrap_or_else(|_| HistoryEntry {
                state: RouterState {
                    location,
                    params: BTreeMap::new(),
                    meta: BTreeMap::new(),
                    matched: Vec::new(),
                    scroll: (0.0, 0.0),
                },
                record_indices: Vec::new(),
                leaf_pattern: String::new(),
            });
        router.history.push(initial);
        router
    }

    /// Registers a before-enter / before-leave navigation guard.
    pub fn add_guard(
        &mut self,
        guard: impl Fn(&RouterState, &str, &Query) -> RouterV2GuardOutcome + 'static,
    ) {
        self.guards.push(Rc::new(guard));
    }

    /// Saves `(x, y)` scroll coordinates for the currently active route path.
    pub fn save_scroll(&mut self, x: f32, y: f32) {
        let current_path = self.current().path().to_owned();
        self.scroll.save_position(current_path, x, y);
    }

    /// Starts a new generation token (superseding any earlier in-flight async navigation) in O(1).
    pub fn begin_navigation(&mut self) -> NavToken {
        self.generation = self.generation.saturating_add(1);
        NavToken::from_generation(self.generation)
    }

    /// Navigates synchronously to a typed route implementing [`TypedRoute`].
    ///
    /// # Errors
    /// Returns [`NavigationFailureKind`] on mismatch, duplication, guard abort, or redirect loop.
    pub fn navigate_typed<R: TypedRoute>(
        &mut self,
        route: &R,
    ) -> Result<RouterState, NavigationFailureKind> {
        let query = route.to_query().encode();
        let url = if query.is_empty() {
            route.to_path()
        } else {
            format!("{}?{query}", route.to_path())
        };
        self.navigate(&url)
    }

    /// Navigates synchronously to `url` (supporting `?query`, aliases, redirects, guards, loaders).
    ///
    /// # Errors
    /// Returns structured [`NavigationFailureKind`] on failure.
    pub fn navigate(&mut self, url: &str) -> Result<RouterState, NavigationFailureKind> {
        let token = self.begin_navigation();
        self.navigate_with_token(token, url)
    }

    /// Commits a navigation guarded by generation `token`. Older tokens fail with `Cancelled`.
    ///
    /// # Errors
    /// Returns structured [`NavigationFailureKind`] on cancellation, guard abort, mismatch, or loop.
    pub fn navigate_with_token(
        &mut self,
        token: NavToken,
        url: &str,
    ) -> Result<RouterState, NavigationFailureKind> {
        if token.generation() != self.generation {
            return Err(NavigationFailureKind::Cancelled {
                generation: token.generation(),
            });
        }
        let current_entry = &self.history[self.cursor];
        let current = &current_entry.state;
        let mut active_url = Cow::Borrowed(url);
        let mut location = split_url(url, current.path());
        for _hop in 0..8 {
            let candidate = self.find_match(&location.path);
            if let Some(redirect_to) = candidate.as_ref().and_then(|matched| {
                self.records[matched.record_index]
                    .record
                    .redirect
                    .as_deref()
            }) {
                location.redirect(redirect_to, current.path());
                active_url = Cow::Owned(location.full_path.clone());
                continue;
            }
            if candidate.as_ref().is_some_and(|matched| {
                Some(&matched.record_index) == current_entry.record_indices.last()
                    && matched.params == current.params
            }) && location.hash == current.hash()
                && location.query.encode() == current.query().encode()
            {
                return Err(NavigationFailureKind::Duplicated(active_url.into_owned()));
            }
            let mut guard_redirect = None;
            for guard in &self.guards {
                match guard(current, &location.path, &location.query) {
                    RouterV2GuardOutcome::Allow => {}
                    RouterV2GuardOutcome::Abort(reason) => {
                        return Err(NavigationFailureKind::Aborted(reason));
                    }
                    RouterV2GuardOutcome::Redirect(next) => {
                        guard_redirect = Some(next);
                        break;
                    }
                }
            }
            if let Some(next_url) = guard_redirect {
                location = split_url(&next_url, current.path());
                active_url = Cow::Owned(next_url);
                continue;
            }
            let entry = self.build_entry(&location, candidate)?;
            let state = entry.state.clone();
            self.history.truncate(self.cursor + 1);
            self.history.push(entry);
            self.cursor = self.history.len() - 1;
            #[cfg(feature = "logging")]
            apex_log::info!(
                target: "apex.app.router_v2",
                path = state.path(),
                matched_depth = state.matched().len(),
                "router v2 committed navigation"
            );
            return Ok(state);
        }
        Err(NavigationFailureKind::Redirected {
            from: current.path().to_owned(),
            to: active_url.into_owned(),
        })
    }

    /// Moves one step back in history, restoring the saved scroll position.
    ///
    /// # Errors
    /// Returns [`NavigationFailureKind::Aborted`] if already at the beginning of history.
    pub fn back(&mut self) -> Result<RouterState, NavigationFailureKind> {
        if self.cursor == 0 {
            return Err(NavigationFailureKind::Aborted(String::from(
                "at start of history",
            )));
        }
        self.cursor -= 1;
        let state = &mut self.history[self.cursor].state;
        state.scroll = self.scroll.resolve_target(state.path(), None);
        Ok(state.clone())
    }

    /// Moves one step forward in history, restoring the saved scroll position.
    ///
    /// # Errors
    /// Returns [`NavigationFailureKind::Aborted`] if already at the end of history.
    pub fn forward(&mut self) -> Result<RouterState, NavigationFailureKind> {
        if self.cursor + 1 >= self.history.len() {
            return Err(NavigationFailureKind::Aborted(String::from(
                "at end of history",
            )));
        }
        self.cursor += 1;
        let state = &mut self.history[self.cursor].state;
        state.scroll = self.scroll.resolve_target(state.path(), None);
        Ok(state.clone())
    }

    /// Currently active [`RouterState`].
    #[must_use]
    pub fn current(&self) -> &RouterState {
        &self.history[self.cursor].state
    }

    /// Resolves a link without navigating or following redirects. Activity compares the
    /// matched records and decoded params; query and fragment changes do not affect it.
    #[must_use]
    pub fn link_state(&self, target_path: &str, meta_key: bool, ctrl_key: bool) -> RouteLinkState {
        let current = &self.history[self.cursor];
        let (path, _) = path_and_suffix(target_path, current.state.path());
        let intercept_click = !meta_key && !ctrl_key;
        let Some(target) = self.find_match(&path) else {
            return RouteLinkState::from_activity(false, false, intercept_click);
        };
        let index = current.active_record_index(target.record_index, &self.records);
        let params = current.state.params();
        let active = index.is_some()
            && target
                .params
                .iter()
                .all(|(key, value)| params.get(key) == Some(value));
        let exact_active = active
            && target.params.len() == params.len()
            && index.is_some_and(|index| index + 1 == current.record_indices.len());
        RouteLinkState::from_activity(active, exact_active, intercept_click)
    }

    fn find_match(&self, path: &str) -> Option<CandidateMatch<'_>> {
        let input = PathInput::new(path);
        let (matcher, mut params) = self.matchers.iter().find_map(|matcher| {
            let params = matcher.pattern.capture_params(&input, matcher.options)?;
            Some((matcher, params))
        })?;
        for param in params.values_mut() {
            if param.contains('%')
                && let Some(decoded) = decode_url_component(param)
            {
                *param = decoded;
            }
        }
        Some(CandidateMatch {
            record_index: matcher.record_index,
            leaf_pattern: matcher.pattern.raw(),
            params,
        })
    }

    fn build_entry(
        &self,
        location: &RouteLocation,
        candidate: Option<CandidateMatch<'_>>,
    ) -> Result<HistoryEntry, NavigationFailureKind> {
        let RouteLocation { path, query, .. } = location;
        let Some(candidate) = candidate else {
            return Err(NavigationFailureKind::MatcherNotFound(path.clone()));
        };
        let mut merged_meta = BTreeMap::new();
        let mut record_indices = Vec::new();
        let mut next = Some(candidate.record_index);
        while let Some(id) = next {
            record_indices.push(id);
            next = self.records[id].parent;
        }
        record_indices.reverse();
        let mut matched = Vec::with_capacity(record_indices.len());
        for &id in &record_indices {
            let rec = &self.records[id].record;
            let pattern =
                nested_pattern(matched.last().map(RouteMatch::pattern), &rec.path).into_owned();
            // 祖先到子级顺序合并 meta，子路由同名字段覆盖父级。
            for (k, v) in &rec.meta {
                merged_meta.insert(k.clone(), v.clone());
            }
            let props = match &rec.props_mode {
                RoutePropsMode::Disabled => BTreeMap::new(),
                RoutePropsMode::Params => candidate.params.clone(),
                RoutePropsMode::Static(fixed) => {
                    let mut out = candidate.params.clone();
                    for (k, v) in fixed {
                        out.insert(k.clone(), v.clone());
                    }
                    out
                }
            };
            let loaded_data = match &rec.loader {
                Some(loader) => {
                    Some(loader(&candidate.params, query).map_err(NavigationFailureKind::Aborted)?)
                }
                None => None,
            };
            let component_id = if let Some(lazy) = &rec.lazy_loader {
                let mut slot = rec.loaded_component.borrow_mut();
                if slot.is_none() {
                    *slot = Some(lazy());
                }
                slot.clone()
            } else {
                None
            };
            matched.push(RouteMatch {
                pattern,
                name: rec.name.clone(),
                title: rec.title.clone(),
                named_views: rec.named_views.clone(),
                props,
                loaded_data,
                component_id,
            });
        }
        let scroll = self.scroll.resolve_target(path, None);
        Ok(HistoryEntry {
            record_indices,
            leaf_pattern: candidate.leaf_pattern.to_owned(),
            state: RouterState {
                location: location.clone(),
                params: candidate.params,
                meta: merged_meta,
                matched,
                scroll,
            },
        })
    }
}

fn path_and_suffix<'a>(url: &'a str, current_path: &'a str) -> (Cow<'a, str>, &'a str) {
    let (path, suffix) = url.split_at(url.find(['?', '#']).unwrap_or(url.len()));
    if path.is_empty() {
        return (Cow::Borrowed(current_path), suffix);
    }
    if path.starts_with('/') {
        return (Cow::Borrowed(path), suffix);
    }
    let mut parent = current_path
        .rsplit_once('/')
        .map_or("", |(parent, _)| parent);
    let mut tail = path;
    loop {
        let (head, rest) = tail.split_once('/').unwrap_or((tail, ""));
        // Vue Router only resolves leading dot segments; the remaining spelling is literal.
        match head {
            "." => {}
            ".." => parent = parent.rsplit_once('/').map_or("", |(parent, _)| parent),
            _ => break,
        }
        tail = rest;
    }
    (Cow::Owned(format!("{parent}/{tail}")), suffix)
}

fn split_url(url: &str, current_path: &str) -> RouteLocation {
    let (path, suffix) = path_and_suffix(url, current_path);
    let (query, hash) = suffix.split_at(suffix.find('#').unwrap_or(suffix.len()));
    RouteLocation {
        full_path: format!("{path}{suffix}"),
        path: path.into_owned(),
        query: Query::parse(query.strip_prefix('?').unwrap_or(query)),
        hash: decode_url_component(hash).unwrap_or_else(|| hash.to_owned()),
    }
}

fn decode_url_component(input: &str) -> Option<String> {
    if !input.contains('%') {
        return Some(input.to_owned());
    }
    let mut bytes = input.bytes();
    let mut decoded = Vec::with_capacity(input.len());
    while let Some(byte) = bytes.next() {
        decoded.push(if byte == b'%' {
            (hex_val(bytes.next()?)? << 4) | hex_val(bytes.next()?)?
        } else {
            byte
        });
    }
    String::from_utf8(decoded).ok()
}

fn nested_pattern<'a>(parent: Option<&'a str>, path: &'a str) -> Cow<'a, str> {
    match parent {
        Some(parent) if !path.starts_with('/') => {
            if path.is_empty() {
                Cow::Borrowed(parent)
            } else {
                let slash = if parent.ends_with('/') { "" } else { "/" };
                Cow::Owned(format!("{parent}{slash}{path}"))
            }
        }
        _ => Cow::Borrowed(path),
    }
}

fn compile_matchers(
    records: &[RouteRecord],
    options: RouteMatchOptions,
    parent_path: Option<&str>,
    ranked: &mut Vec<(Vec<u8>, CompiledMatcher)>,
    next_id: &mut usize,
) {
    for rec in records {
        let record_index = *next_id;
        *next_id += 1;
        let first_child = *next_id;
        let effective = RouteMatchOptions {
            strict: rec.strict.unwrap_or(options.strict),
            sensitive: rec.sensitive.unwrap_or(options.sensitive),
        };
        for path in std::iter::once(&rec.path).chain(&rec.aliases) {
            let full = nested_pattern(parent_path, path);
            // Finish each variant before trying its aliases. On equal scores, a child
            // (including the default child with an empty path) precedes its parent.
            // Reuse canonical preorder ids across variants for duplicate detection.
            *next_id = first_child;
            compile_matchers(&rec.children, options, Some(&full), ranked, next_id);
            let pattern = PathPattern::parse(&full);
            ranked.push((
                pattern.priority(effective),
                CompiledMatcher {
                    pattern,
                    options: effective,
                    record_index,
                },
            ));
        }
    }
}

fn index_records(
    records: Vec<RouteRecord>,
    parent: Option<usize>,
    indexed: &mut Vec<IndexedRecord>,
) {
    for mut record in records {
        let id = indexed.len();
        let children = std::mem::take(&mut record.children);
        indexed.push(IndexedRecord { record, parent });
        index_records(children, Some(id), indexed);
    }
}

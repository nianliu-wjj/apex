//! Router v2 (GAP-ANALYSIS-V2 §12.3 & §18.12): tokenized [`PathPattern`] with parameter
//! constraints, [`Query`] parsing/encoding, nested [`RouteRecord`] matching with `depth`/`matched`
//! [`OutletContext`], named views, aliases, record-level redirects (static, named and dynamic),
//! ancestor-to-child meta merge, route props, lazy components, data loaders, structured
//! [`NavigationFailureKind`], generation-token async cancellation, `#hash` anchor-aware scroll
//! restoration, typed routes, and `aria-current` link state.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt;
use std::rc::Rc;

use indexmap::IndexMap;

use crate::app::{NavToken, RouteLinkState, ScrollBehavior};

/// Default path matching switches for records and aliases in a router.
///
/// The default is non-strict and case-insensitive, like Vue Router. [`RouterV2::new`]
/// retains Apex's original strict, case-sensitive defaults.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RouteMatchOptions {
    strict: bool,
    sensitive: bool,
}

impl RouteMatchOptions {
    /// Whether matching requires the declared trailing slash (or lack thereof).
    #[must_use]
    pub const fn is_strict(&self) -> bool {
        self.strict
    }

    /// Whether literals and parameter constraints require the declared case.
    #[must_use]
    pub const fn is_sensitive(&self) -> bool {
        self.sensitive
    }

    /// Configures matching of the declared trailing slash.
    #[must_use]
    pub const fn with_strict(mut self, strict: bool) -> Self {
        self.strict = strict;
        self
    }

    /// Configures case matching for literals and parameter constraints.
    #[must_use]
    pub const fn with_sensitive(mut self, sensitive: bool) -> Self {
        self.sensitive = sensitive;
        self
    }

    const EXACT: Self = Self {
        strict: true,
        sensitive: true,
    };
}

/// RegExp's legacy /i uppercases one UTF-16 unit without expanding text, folding
/// an astral case pair, or mapping non-ASCII letters into ASCII.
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

/// 声明式路由链接视图组件（Vue Router `RouterLink` 对标）：自动从 [`RouterV2::link_state`]
/// 计算 `active`/`exact_active` 激活样式，并在点击时触发 `on_navigate(target_path)`。
pub fn router_link_view(
    router: &RouterV2,
    to: &str,
    label: &str,
    config: &apex::components::UiConfig,
    on_navigate: impl Fn(String) + 'static,
) -> apex::components::Element {
    let link = router.link_state(to, false, false);
    let target = to.to_owned();
    let variant = if link.is_exact_active() {
        apex::components::widgets::Variant::Primary
    } else if link.is_active() {
        apex::components::widgets::Variant::Secondary
    } else {
        apex::components::widgets::Variant::Ghost
    };
    apex::components::widgets::button_view(
        label,
        variant,
        apex::components::widgets::WidgetSize::Sm,
        apex::components::widgets::BaseState::new().with_selected(link.is_active()),
        config,
        move || on_navigate(target.clone()),
    )
    .with_role(apex::components::Role::Link)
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

    /// 按 Vue Router 4 路径优先级规则返回得分向量（静态段 > 正则约束参数 > 普通参数 > 通配符）。
    #[must_use]
    pub fn specificity_score(&self) -> Vec<u8> {
        self.specificity(true)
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
        let mut score = self.specificity(options.is_strict());
        // Preserve the segment weights; Vue adds a small case bonus per token and a
        // larger strictness bonus at the end. The public match_path scores stay unchanged.
        let last = self.segments.len().min(score.len()).saturating_sub(1);
        for (index, weight) in score.iter_mut().enumerate() {
            let has_token = self
                .segments
                .get(index)
                .is_some_and(|seg| !matches!(seg, Segment::Static(literal) if literal.is_empty()));
            *weight = *weight * 4
                + u8::from(options.is_sensitive() && has_token)
                + 2 * u8::from(options.is_strict() && index == last);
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
        if !options.is_strict()
            && path.raw == "//"
            && self.raw != "/"
            && self
                .segments
                .iter()
                .all(|seg| matches!(seg, Segment::Static(s) if s.is_empty()))
        {
            return None;
        }
        let parts = if options.is_strict() {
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
                    if !options.is_strict() && lit.is_empty() {
                        continue;
                    }
                    if !literal_matches(lit, parts.get(idx)?, options.is_sensitive()) {
                        return None;
                    }
                }
                Segment::Param { name, constraint } => {
                    let candidate = *parts.get(idx)?;
                    if !constraint.matches(candidate, options.is_sensitive()) {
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
    /// 路径段编码：不转义 `/`（Vue Router 的 `encodePathSegment`）。
    PathSegment,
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
                UrlComponent::PathSegment => false,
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

/// 函数式重定向：接收目标路径、参数与查询串，返回新的 URL 或 `None` 表示不重定向。
///
/// 对齐 Vue Router 5.7 `redirect: to => string | RouteLocation` 的动态重定向形式。
pub type RouteRedirectFn = Box<dyn Fn(&str, &BTreeMap<String, String>, &str) -> Option<String>>;

/// 重定向目标，支持静态字符串（含 `'/users/:userId'` 形式的参数插值）、
/// 命名路由跳转与函数式动态重定向。
#[derive(Clone)]
pub enum RouteRedirect {
    /// 静态或带 `:param` 占位符的目标路径。
    Path(String),
    /// 按路由名跳转；`params` 替换目标记录路径中的 `:name` 段，并可附带查询串。
    Named {
        /// 目标路由记录名称。
        name: String,
        /// 需要替换的命名参数。
        params: BTreeMap<String, String>,
        /// 需要附加的查询串（不含前导 `?`）。
        query: String,
    },
    /// 函数式动态重定向。
    Dynamic(Rc<RouteRedirectFn>),
}

impl fmt::Debug for RouteRedirect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Path(path) => f.debug_tuple("Path").field(path).finish(),
            Self::Named {
                name,
                params,
                query,
            } => f
                .debug_struct("Named")
                .field("name", name)
                .field("params", params)
                .field("query", query)
                .finish(),
            Self::Dynamic(_) => f.write_str("Dynamic(..)"),
        }
    }
}

/// 按 Vue Router 规则把 `:name` 占位符替换为 `params` 中对应的已编码值。
/// 缺失的参数会使替换失败并返回 `None`。
fn interpolate_redirect_path(pattern: &str, params: &BTreeMap<String, String>) -> Option<String> {
    let mut out = String::with_capacity(pattern.len());
    let mut rest = pattern;
    while let Some(colon) = rest.find(':') {
        out.push_str(&rest[..colon]);
        let after = &rest[colon + 1..];
        let end = after
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(after.len());
        if end == 0 {
            out.push(':');
            rest = after;
            continue;
        }
        let name = &after[..end];
        let value = params.get(name)?;
        out.push_str(&encode_url_component(value, UrlComponent::PathSegment));
        rest = &after[end..];
    }
    out.push_str(rest);
    Some(out)
}

/// 声明式路由记录支持嵌套子路由、别名、重定向、meta 合并、
/// 命名视图、props 投影、数据加载器与惰性组件加载。
#[derive(Clone)]
pub struct RouteRecord {
    name: Option<String>,
    path: String,
    title: String,
    aliases: Vec<String>,
    strict: Option<bool>,
    sensitive: Option<bool>,
    redirect: Option<RouteRedirect>,
    meta: BTreeMap<String, String>,
    named_views: BTreeMap<String, String>,
    props_mode: RoutePropsMode,
    loader: Option<RouteLoader>,
    lazy_loader: Option<LazyComponentLoader>,
    loaded_component: Rc<RefCell<Option<String>>>,
    children: Vec<RouteRecord>,
    /// 进入本条记录前执行的守卫（Vue Router `beforeEnter` 对标）。
    before_enter: Option<RouterV2Guard>,
    /// 离开本条记录前执行的守卫（Vue Router `beforeLeave` 对标）。
    before_leave: Option<RouterV2Guard>,
}

impl RouteRecord {
    /// 注册进入守卫。守卫签名与全局守卫一致：`(state, path, query) -> outcome`。
    ///
    /// 与全局守卫的区别是只在**匹配到该记录**（或该记录的别名）时执行，
    /// 因此适合「未登录不能进 /admin」这类记录级规则。
    #[must_use]
    pub fn with_before_enter(
        mut self,
        guard: impl Fn(&RouterState, &str, &Query) -> RouterV2GuardOutcome + 'static,
    ) -> Self {
        self.before_enter = Some(Rc::new(guard));
        self
    }

    /// 注册离开守卫。在离开该记录（含沿父子链离开）时执行。
    #[must_use]
    pub fn with_before_leave(
        mut self,
        guard: impl Fn(&RouterState, &str, &Query) -> RouterV2GuardOutcome + 'static,
    ) -> Self {
        self.before_leave = Some(Rc::new(guard));
        self
    }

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
            before_enter: None,
            before_leave: None,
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

    /// 声明静态字符串重定向目标（支持 `:param` 占位符插值）。
    #[must_use]
    pub fn with_redirect(mut self, target: impl Into<String>) -> Self {
        self.redirect = Some(RouteRedirect::Path(target.into()));
        self
    }

    /// 声明按路由名跳转的重定向，可携带参数替换与查询串。
    #[must_use]
    pub fn with_named_redirect(
        mut self,
        name: impl Into<String>,
        params: BTreeMap<String, String>,
        query: impl Into<String>,
    ) -> Self {
        self.redirect = Some(RouteRedirect::Named {
            name: name.into(),
            params,
            query: query.into(),
        });
        self
    }

    /// 声明函数式动态重定向（Vue Router `redirect: to => ...`）。
    #[must_use]
    pub fn with_dynamic_redirect(
        mut self,
        redirect: impl Fn(&str, &BTreeMap<String, String>, &str) -> Option<String> + 'static,
    ) -> Self {
        self.redirect = Some(RouteRedirect::Dynamic(Rc::new(Box::new(redirect))));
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
    id: usize,
    path: String,
    record: RouteRecord,
    parent: Option<usize>,
}

struct CompiledMatcher {
    pattern: PathPattern,
    options: RouteMatchOptions,
    score: Vec<u8>,
    alias: bool,
    // Compact record index shared by every alias of a canonical record.
    record_index: usize,
}

struct HistoryEntry {
    state: RouterState,
    record_ids: Vec<usize>,
    leaf_pattern: String,
}

impl HistoryEntry {
    fn active_record_index(&self, target: usize, records: &[IndexedRecord]) -> Option<usize> {
        if let Some(index) = self
            .record_ids
            .iter()
            .position(|&id| id == records[target].id)
        {
            return Some(index);
        }
        // Links to a default child also describe siblings under its parent. Use the
        // current leaf's actual pattern here, not its canonical (unaliased) pattern.
        let record = &records[target];
        let parent_id = record.parent?;
        let index = self
            .record_ids
            .iter()
            .position(|&id| id == records[parent_id].id)?;
        let parent = self.state.matched()[index].pattern();
        let path = &record.record.path;
        let repeats_parent = path.is_empty() || (path.starts_with('/') && path == parent);
        (repeats_parent && self.leaf_pattern != parent).then_some(index)
    }
}

/// Identity of a registered route, usable repeatedly without deleting a later replacement.
/// Dropping this handle leaves the route registered.
#[derive(Debug, Clone)]
pub struct RouteRegistration {
    owner: Rc<()>,
    record_id: usize,
}

/// Borrowed normalized route information, including aliases, in matcher priority order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RouteRecordInfo<'a> {
    path: &'a str,
    name: Option<&'a str>,
    alias_of: Option<&'a str>,
}

impl<'a> RouteRecordInfo<'a> {
    /// Full normalized path, including the parent path for relative child records.
    #[must_use]
    pub const fn path(self) -> &'a str {
        self.path
    }

    /// Logical name of the canonical record, shared by its aliases.
    #[must_use]
    pub const fn name(self) -> Option<&'a str> {
        self.name
    }

    /// Canonical full path when this entry is an alias.
    #[must_use]
    pub const fn alias_of(self) -> Option<&'a str> {
        self.alias_of
    }
}

/// Invalid dynamic registration; validation happens before existing routes are removed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RouteRegistrationError {
    /// Root routes and root aliases must have an absolute path.
    #[error("root route path must start with '/': {0}")]
    RelativeRoot(String),
    /// A child cannot reuse an ancestor's name.
    #[error("child route reuses ancestor name '{0}'")]
    AncestorName(String),
    /// No new stable record identities can be allocated.
    #[error("route identity capacity exceeded")]
    Capacity,
}

/// Application router with in-memory navigation history.
pub struct RouterV2 {
    records: Vec<IndexedRecord>,
    matchers: Vec<CompiledMatcher>,
    match_options: RouteMatchOptions,
    next_record_id: usize,
    registration_owner: Rc<()>,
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
        compile_matchers(&records, match_options, None, false, &mut ranked, &mut 0);
        // Keep declaration order for otherwise equal candidates.
        ranked.sort_by(|a, b| b.score.cmp(&a.score));
        let mut indexed = Vec::new();
        let mut next_record_id = 0;
        index_records(records, None, &mut indexed, &mut next_record_id);
        let mut router = Self {
            records: indexed,
            matchers: ranked,
            match_options,
            next_record_id,
            registration_owner: Rc::new(()),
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
                record_ids: Vec::new(),
                leaf_pattern: String::new(),
            });
        router.history.push(initial);
        router
    }

    /// Registers a root route and its children, replacing any records with the same names.
    /// Registration does not change the current route or navigation generation.
    ///
    /// # Errors
    /// Returns [`RouteRegistrationError`] for relative root paths, ancestor name reuse,
    /// or exhausted identities. Invalid registrations leave the route table unchanged.
    pub fn add_route(
        &mut self,
        record: RouteRecord,
    ) -> Result<RouteRegistration, RouteRegistrationError> {
        self.register(record, None)
    }

    /// Registers under the named canonical parent, without copying the child to parent aliases.
    /// An unknown parent name registers at the root, as Vue Router's production API does.
    ///
    /// # Errors
    /// Returns [`RouteRegistrationError`] without removing existing records on invalid input.
    pub fn add_child_route(
        &mut self,
        parent_name: &str,
        record: RouteRecord,
    ) -> Result<RouteRegistration, RouteRegistrationError> {
        let parent = self
            .records
            .iter()
            .position(|entry| entry.record.name.as_deref() == Some(parent_name));
        self.register(record, parent)
    }

    /// Removes the named record, its descendants, and all aliases. The current snapshot is retained.
    pub fn remove_route(&mut self, name: &str) -> bool {
        let id = self
            .records
            .iter()
            .find(|entry| entry.record.name.as_deref() == Some(name))
            .map(|entry| entry.id);
        id.is_some_and(|id| self.remove_record(id))
    }

    /// Removes this registration's subtree. Foreign, stale, or already removed handles do nothing.
    pub fn remove_registration(&mut self, registration: &RouteRegistration) -> bool {
        Rc::ptr_eq(&registration.owner, &self.registration_owner)
            && self.remove_record(registration.record_id)
    }

    /// Whether a canonical record with this name is registered.
    #[must_use]
    pub fn has_route(&self, name: &str) -> bool {
        self.records
            .iter()
            .any(|entry| entry.record.name.as_deref() == Some(name))
    }

    /// Iterates all normalized records and aliases in matching priority order.
    pub fn get_routes(&self) -> impl Iterator<Item = RouteRecordInfo<'_>> {
        self.matchers.iter().map(|matcher| {
            let record = &self.records[matcher.record_index];
            RouteRecordInfo {
                path: matcher.pattern.raw(),
                name: record.record.name.as_deref(),
                alias_of: matcher.alias.then_some(record.path.as_str()),
            }
        })
    }

    /// Removes every route and alias, retaining current/history snapshots until navigation.
    pub fn clear_routes(&mut self) {
        self.records.clear();
        self.matchers.clear();
    }

    fn register(
        &mut self,
        record: RouteRecord,
        parent: Option<usize>,
    ) -> Result<RouteRegistration, RouteRegistrationError> {
        let mut ancestors = Vec::new();
        let mut next = parent;
        while let Some(index) = next {
            if let Some(name) = self.records[index].record.name.as_deref() {
                ancestors.push(name);
            }
            next = self.records[index].parent;
        }
        let count = validate_registration(&record, parent.is_none(), &mut ancestors)?;
        if count > usize::MAX - self.next_record_id {
            return Err(RouteRegistrationError::Capacity);
        }
        let parent_id = parent.map(|index| self.records[index].id);
        let mut names = Vec::new();
        collect_names(&record, &mut names);
        for name in &names {
            self.remove_route(name);
        }
        let parent = parent_id.and_then(|id| self.records.iter().position(|entry| entry.id == id));
        let mut ranked = Vec::new();
        let start = self.records.len();
        let mut next_index = start;
        compile_matchers(
            std::slice::from_ref(&record),
            self.match_options,
            parent.map(|index| self.records[index].path.as_str()),
            false,
            &mut ranked,
            &mut next_index,
        );
        let registration = RouteRegistration {
            owner: Rc::clone(&self.registration_owner),
            record_id: self.next_record_id,
        };
        index_records(
            vec![record],
            parent,
            &mut self.records,
            &mut self.next_record_id,
        );
        ranked.sort_by(|a, b| b.score.cmp(&a.score));
        for matcher in ranked {
            let index = self
                .matchers
                .iter()
                .position(|old| {
                    old.score < matcher.score
                        || (old.score == matcher.score
                            && !old.alias
                            && self.descends_from(matcher.record_index, old.record_index))
                })
                .unwrap_or(self.matchers.len());
            self.matchers.insert(index, matcher);
        }
        // Later siblings with the same name replace earlier siblings and their subtrees.
        let added: Vec<_> = self.records[start..]
            .iter()
            .filter_map(|entry| entry.record.name.clone().map(|name| (entry.id, name)))
            .collect();
        let mut seen = BTreeMap::new();
        for (id, name) in added {
            if self.records.iter().any(|entry| entry.id == id)
                && let Some(old) = seen.insert(name, id)
            {
                self.remove_record(old);
            }
        }
        Ok(registration)
    }

    fn descends_from(&self, child: usize, ancestor: usize) -> bool {
        let mut next = self.records[child].parent;
        while let Some(index) = next {
            if index == ancestor {
                return true;
            }
            next = self.records[index].parent;
        }
        false
    }

    fn remove_record(&mut self, id: usize) -> bool {
        if !self.records.iter().any(|record| record.id == id) {
            return false;
        }
        let mut removed = vec![false; self.records.len()];
        for (index, entry) in self.records.iter().enumerate() {
            removed[index] = entry.id == id || entry.parent.is_some_and(|parent| removed[parent]);
        }
        let mut mapping = vec![None; self.records.len()];
        let mut old = 0;
        let mut next = 0;
        self.records.retain(|_| {
            let keep = !removed[old];
            if keep {
                mapping[old] = Some(next);
                next += 1;
            }
            old += 1;
            keep
        });
        for record in &mut self.records {
            record.parent = record.parent.and_then(|parent| mapping[parent]);
        }
        self.matchers
            .retain(|matcher| !removed[matcher.record_index]);
        for matcher in &mut self.matchers {
            if let Some(index) = mapping[matcher.record_index] {
                matcher.record_index = index;
            }
        }
        true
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

    /// 为 `#id` 锚点注册滚动偏移，供 Vue Router 的 hash 定位语义使用。
    pub fn register_scroll_anchor(&mut self, anchor: impl Into<String>, x: f32, y: f32) {
        self.scroll.register_anchor(anchor, x, y);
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
            // 对齐 Vue Router 5.7：重定向支持静态路径（含 `:param` 插值）、命名路由与函数式回调。
            if let Some(redirect_to) = candidate.as_ref().and_then(|matched| {
                self.resolve_redirect(
                    &self.records[matched.record_index].record,
                    &location,
                    &matched.params,
                )
            }) {
                location.redirect(&redirect_to, current.path());
                active_url = Cow::Owned(location.full_path.clone());
                continue;
            }
            if candidate.as_ref().is_some_and(|matched| {
                Some(&self.records[matched.record_index].id) == current_entry.record_ids.last()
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
            // 记录级守卫：先跑「离开」链（当前匹配链，叶→根），再跑「进入」链（目标匹配链，根→叶）。
            // 顺序与 Vue Router 一致：leave 先于 enter。任一守卫返回 Redirect 时把 URL 换成目标
            // 并重新进入匹配循环；Abort 立即终止。用 `record_redirect` 显式携带，避免
            // `continue` 只跳出内层 `for` 而漏掉外层重匹配。
            let mut record_redirect: Option<String> = None;
            let leaving: Vec<usize> = current_entry.record_ids.clone();
            for id in leaving.iter().rev() {
                let guard = self
                    .records
                    .iter()
                    .find(|record| record.id == *id)
                    .and_then(|record| record.record.before_leave.as_ref());
                let Some(guard) = guard else { continue };
                if let Some(next) =
                    record_guard_redirect(guard, current, &location.path, &location.query)?
                {
                    record_redirect = Some(next);
                    break;
                }
            }
            if record_redirect.is_none()
                && let Some(matched) = candidate.as_ref()
            {
                for index in self.record_chain(matched.record_index) {
                    let guard = self.records[index].record.before_enter.as_ref();
                    let Some(guard) = guard else { continue };
                    if let Some(next) =
                        record_guard_redirect(guard, current, &location.path, &location.query)?
                    {
                        record_redirect = Some(next);
                        break;
                    }
                }
            }
            if let Some(next_url) = record_redirect {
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
            apex::log::info!(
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
    /// Returns [`NavigationFailureKind::Aborted`] if already at the beginning of history,
    /// or if a replacement record's loader fails while rematching the target.
    pub fn back(&mut self) -> Result<RouterState, NavigationFailureKind> {
        if self.cursor == 0 {
            return Err(NavigationFailureKind::Aborted(String::from(
                "at start of history",
            )));
        }
        self.restore_history(self.cursor - 1)
    }

    /// Moves one step forward in history, restoring the saved scroll position.
    ///
    /// # Errors
    /// Returns [`NavigationFailureKind::Aborted`] if already at the end of history,
    /// or if a replacement record's loader fails while rematching the target.
    pub fn forward(&mut self) -> Result<RouterState, NavigationFailureKind> {
        if self.cursor + 1 >= self.history.len() {
            return Err(NavigationFailureKind::Aborted(String::from(
                "at end of history",
            )));
        }
        self.restore_history(self.cursor + 1)
    }

    fn restore_history(&mut self, index: usize) -> Result<RouterState, NavigationFailureKind> {
        let location = self.history[index].state.location.clone();
        let candidate = self.find_match(&location.path);
        let id = candidate
            .as_ref()
            .map(|matched| self.records[matched.record_index].id);
        if id != self.history[index].record_ids.last().copied() {
            let entry = if candidate.is_some() {
                self.build_entry(&location, candidate)?
            } else {
                HistoryEntry {
                    state: RouterState {
                        location,
                        params: BTreeMap::new(),
                        meta: BTreeMap::new(),
                        matched: Vec::new(),
                        scroll: (0.0, 0.0),
                    },
                    record_ids: Vec::new(),
                    leaf_pattern: String::new(),
                }
            };
            self.history[index] = entry;
        }
        self.cursor = index;
        let state = &mut self.history[index].state;
        // 历史恢复时优先应用目标 hash 锚点，其次才是保存的滚动位置（Vue Router 语义）。
        let (path, hash) = (state.path().to_owned(), state.hash().to_owned());
        state.scroll = self.scroll.resolve_navigation_scroll(&path, &hash, true);
        Ok(state.clone())
    }

    /// Currently active [`RouterState`].
    #[must_use]
    pub fn current(&self) -> &RouterState {
        &self.history[self.cursor].state
    }

    /// 返回给定路径的所有匹配路由模式（按 Vue Router 4 静态/约束/参数/通配符优先级降序排列）。
    #[must_use]
    pub fn rank_matching_patterns(&self, path: &str) -> Vec<String> {
        let mut hits: Vec<(Vec<u8>, String)> = self
            .records
            .iter()
            .filter_map(|rec| {
                let pat = PathPattern::parse(&rec.path);
                let (score, _) = pat.match_path(path)?;
                Some((score, rec.path.clone()))
            })
            .collect();
        hits.sort_by(|a, b| b.0.cmp(&a.0));
        hits.into_iter().map(|(_, pat)| pat).collect()
    }

    /// 解析指定路由状态对应的目标滚动坐标（优先 `#anchor` 注册锚点，其次为路径保存位置）。
    #[must_use]
    pub fn resolve_scroll_target(&self, state: &RouterState) -> (f32, f32) {
        self.scroll
            .resolve_navigation_scroll(state.path(), state.hash(), true)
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
            && index.is_some_and(|index| index + 1 == current.record_ids.len());
        RouteLinkState::from_activity(active, exact_active, intercept_click)
    }

    /// 内部方法占位分隔。
    fn resolve_redirect(
        &self,
        record: &RouteRecord,
        location: &RouteLocation,
        params: &BTreeMap<String, String>,
    ) -> Option<String> {
        match record.redirect.as_ref()? {
            RouteRedirect::Path(pattern) => {
                Some(interpolate_redirect_path(pattern, params).unwrap_or_else(|| pattern.clone()))
            }
            RouteRedirect::Named {
                name,
                params: overrides,
                query,
            } => {
                let target = self
                    .records
                    .iter()
                    .find(|reg| reg.record.name.as_deref() == Some(name.as_str()))?;
                let mut merged = params.clone();
                merged.extend(overrides.iter().map(|(k, v)| (k.clone(), v.clone())));
                let path = interpolate_redirect_path(&target.record.path, &merged)?;
                if query.is_empty() {
                    Some(path)
                } else {
                    Some(format!("{path}?{query}"))
                }
            }
            RouteRedirect::Dynamic(callback) => {
                callback(&location.path, params, &location.query.encode())
            }
        }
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

    /// 从叶记录回溯出「根 → 叶」的记录索引链，用于按父子序执行进入守卫。
    fn record_chain(&self, leaf: usize) -> Vec<usize> {
        let mut chain = Vec::new();
        let mut cursor = Some(leaf);
        while let Some(index) = cursor {
            chain.push(index);
            cursor = self.records.get(index).and_then(|record| record.parent);
        }
        chain.reverse();
        chain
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
        let scroll = self
            .scroll
            .resolve_navigation_scroll(path, &location.hash, false);
        Ok(HistoryEntry {
            record_ids: record_indices
                .into_iter()
                .map(|index| self.records[index].id)
                .collect(),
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
    parent_alias: bool,
    ranked: &mut Vec<CompiledMatcher>,
    next_id: &mut usize,
) {
    for rec in records {
        let record_index = *next_id;
        *next_id += 1;
        let first_child = *next_id;
        let effective = options
            .with_strict(rec.strict.unwrap_or(options.is_strict()))
            .with_sensitive(rec.sensitive.unwrap_or(options.is_sensitive()));
        for (variant, path) in std::iter::once(&rec.path).chain(&rec.aliases).enumerate() {
            let full = nested_pattern(parent_path, path);
            let alias = parent_alias || variant > 0;
            // Finish each variant before trying its aliases. On equal scores, a child
            // (including the default child with an empty path) precedes its parent.
            // Reuse canonical preorder ids across variants for duplicate detection.
            *next_id = first_child;
            compile_matchers(&rec.children, options, Some(&full), alias, ranked, next_id);
            let pattern = PathPattern::parse(&full);
            let score = pattern.priority(effective);
            ranked.push(CompiledMatcher {
                pattern,
                options: effective,
                score,
                alias,
                record_index,
            });
        }
    }
}

fn index_records(
    records: Vec<RouteRecord>,
    parent: Option<usize>,
    indexed: &mut Vec<IndexedRecord>,
    next_id: &mut usize,
) {
    for mut record in records {
        let index = indexed.len();
        let id = *next_id;
        *next_id += 1;
        let path = nested_pattern(
            parent.map(|index| indexed[index].path.as_str()),
            &record.path,
        )
        .into_owned();
        let children = std::mem::take(&mut record.children);
        indexed.push(IndexedRecord {
            id,
            path,
            record,
            parent,
        });
        index_records(children, Some(index), indexed, next_id);
    }
}

fn validate_registration<'a>(
    record: &'a RouteRecord,
    root: bool,
    ancestors: &mut Vec<&'a str>,
) -> Result<usize, RouteRegistrationError> {
    if root
        && let Some(path) = std::iter::once(&record.path)
            .chain(&record.aliases)
            .find(|path| !path.starts_with('/'))
    {
        return Err(RouteRegistrationError::RelativeRoot(path.clone()));
    }
    if let Some(name) = record.name.as_deref() {
        if ancestors.contains(&name) {
            return Err(RouteRegistrationError::AncestorName(name.to_owned()));
        }
        ancestors.push(name);
    }
    let mut count = 1_usize;
    for child in &record.children {
        count = count
            .checked_add(validate_registration(child, false, ancestors)?)
            .ok_or(RouteRegistrationError::Capacity)?;
    }
    if record.name.is_some() {
        ancestors.pop();
    }
    Ok(count)
}

fn collect_names(record: &RouteRecord, names: &mut Vec<String>) {
    if let Some(name) = &record.name {
        names.push(name.clone());
    }
    for child in &record.children {
        collect_names(child, names);
    }
}

/// 执行一个记录级守卫，把 `Redirect` 归一成待继续处理的 URL。
///
/// `Abort` 直接变成导航失败；`Allow` 返回 `None` 表示继续下一条记录。
fn record_guard_redirect(
    guard: &RouterV2Guard,
    state: &RouterState,
    path: &str,
    query: &Query,
) -> Result<Option<String>, NavigationFailureKind> {
    match guard(state, path, query) {
        RouterV2GuardOutcome::Allow => Ok(None),
        RouterV2GuardOutcome::Abort(reason) => Err(NavigationFailureKind::Aborted(reason)),
        RouterV2GuardOutcome::Redirect(next) => Ok(Some(next)),
    }
}

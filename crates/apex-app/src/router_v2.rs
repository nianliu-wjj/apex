//! Router v2 (GAP-ANALYSIS-V2 §12.3 & §18.12): tokenized [`PathPattern`] with parameter
//! constraints, [`Query`] parsing/encoding, nested [`RouteRecord`] matching with `depth`/`matched`
//! [`OutletContext`], named views, aliases, record-level redirects, ancestor-to-child meta merge,
//! route props, lazy components, data loaders, structured [`NavigationFailureKind`], generation-token
//! async cancellation, scroll restoration, typed routes, and `aria-current` link state.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::{NavToken, RouteLinkState, ScrollBehavior};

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

    fn matches(&self, value: &str) -> bool {
        if value.is_empty() {
            return false;
        }
        match self {
            Self::Any => true,
            Self::Digits => value.bytes().all(|b| b.is_ascii_digit()),
            Self::AlphaNum => value.bytes().all(|b| b.is_ascii_alphanumeric()),
            Self::Slug => value
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'),
            Self::OneOf(list) => list.iter().any(|allowed| allowed == value),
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
        let trimmed = pattern.trim_start_matches('/');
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
        if self.leading_slash != path.starts_with('/') {
            return None;
        }
        let trimmed = path.trim_start_matches('/');
        let parts: Vec<&str> = if trimmed.is_empty() {
            Vec::new()
        } else {
            trimmed.split('/').collect()
        };
        let mut score = Vec::new();
        let mut params = BTreeMap::new();
        for (idx, seg) in self.segments.iter().enumerate() {
            match seg {
                Segment::Wildcard(name) => {
                    let tail = if idx < parts.len() {
                        parts[idx..].join("/")
                    } else {
                        String::new()
                    };
                    params.insert(name.clone(), tail);
                    score.push(1);
                    return Some((score, params));
                }
                Segment::Static(lit) => {
                    let candidate = *parts.get(idx)?;
                    if candidate != lit {
                        return None;
                    }
                    score.push(4);
                }
                Segment::Param { name, constraint } => {
                    let candidate = *parts.get(idx)?;
                    if !constraint.matches(candidate) {
                        return None;
                    }
                    params.insert(name.clone(), candidate.to_owned());
                    let weight = if matches!(constraint, ParamConstraint::Any) {
                        2
                    } else {
                        3
                    };
                    score.push(weight);
                }
            }
        }
        if parts.len() != self.segments.len() {
            return None;
        }
        score.push(5);
        Some((score, params))
    }
}

/// Parsed URL query parameters preserving multi-value keys and deterministic serialization.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Query {
    entries: BTreeMap<String, Vec<String>>,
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
        let mut entries: BTreeMap<String, Vec<String>> = BTreeMap::new();
        if stripped.is_empty() {
            return Self { entries };
        }
        for pair in stripped.split('&') {
            if pair.is_empty() {
                continue;
            }
            let (k, v) = match pair.split_once('=') {
                Some((key, val)) => (percent_decode(key), percent_decode(val)),
                None => (percent_decode(pair), String::new()),
            };
            entries.entry(k).or_default().push(v);
        }
        Self { entries }
    }

    /// Inserts or appends a `(key, value)` pair.
    pub fn push(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.entries
            .entry(key.into())
            .or_default()
            .push(value.into());
    }

    /// Returns the first value for `key`.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.get(key)?.first().map(String::as_str)
    }

    /// Returns all values for `key`.
    #[must_use]
    pub fn get_all(&self, key: &str) -> &[String] {
        self.entries.get(key).map_or(&[], Vec::as_slice)
    }

    /// Returns whether no query parameters are present.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Encodes all query parameters into a canonical `k=v&...` query string.
    #[must_use]
    pub fn encode(&self) -> String {
        let mut out = Vec::new();
        for (k, values) in &self.entries {
            let ek = percent_encode(k);
            for v in values {
                out.push(format!("{ek}={}", percent_encode(v)));
            }
        }
        out.join("&")
    }
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
        } else if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(b));
        } else {
            let hi = b >> 4;
            let lo = b & 0x0F;
            out.push('%');
            out.push(hex_digit(hi));
            out.push(hex_digit(lo));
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

    /// Registers an alias path resolving to this record.
    #[must_use]
    pub fn with_alias(mut self, alias: impl Into<String>) -> Self {
        self.aliases.push(alias.into());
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
    /// Compiled full pattern string.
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

    /// Active path with the query and fragment spelling from the navigation URL.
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

    /// Captured path parameters.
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
    score: Vec<u8>,
    params: BTreeMap<String, String>,
    chain: Vec<(String, &'a RouteRecord)>,
}

/// Full-featured application router implementing GAP-ANALYSIS-V2 §12.3 & §18.12.
pub struct RouterV2 {
    records: Vec<RouteRecord>,
    guards: Vec<RouterV2Guard>,
    history: Vec<RouterState>,
    cursor: usize,
    scroll: ScrollBehavior,
    generation: u64,
}

impl RouterV2 {
    /// Creates a router initialized at `initial_url` (e.g. `"/home?tab=overview#intro"`).
    #[must_use]
    pub fn new(records: Vec<RouteRecord>, initial_url: &str) -> Self {
        let location = split_url(initial_url, "/");
        let mut router = Self {
            records,
            guards: Vec::new(),
            history: Vec::with_capacity(1),
            cursor: 0,
            scroll: ScrollBehavior::new(),
            generation: 1,
        };
        let initial = router
            .build_state(&location)
            .unwrap_or_else(|_| RouterState {
                location,
                params: BTreeMap::new(),
                meta: BTreeMap::new(),
                matched: Vec::new(),
                scroll: (0.0, 0.0),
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
        let q = route.to_query();
        let url = if q.is_empty() {
            route.to_path()
        } else {
            format!("{}?{}", route.to_path(), q.encode())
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
        let origin_path = self.current().path().to_owned();
        let mut active_url = url.to_owned();
        for _hop in 0..8 {
            let current = self.current();
            let location = split_url(&active_url, current.path());
            if location.path == current.path()
                && location.query == *current.query()
                && location.hash == current.hash()
            {
                return Err(NavigationFailureKind::Duplicated(active_url));
            }
            // 先检查记录级重定向，再跑守卫。
            if let Some(redirect_to) = self.check_record_redirect(&location.path) {
                active_url = redirect_to;
                continue;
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
                active_url = next_url;
                continue;
            }
            let state = self.build_state(&location)?;
            self.history.truncate(self.cursor + 1);
            self.history.push(state.clone());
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
            from: origin_path,
            to: active_url,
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
        let path = self.history[self.cursor].path().to_owned();
        self.history[self.cursor].scroll = self.scroll.resolve_target(&path, None);
        Ok(self.history[self.cursor].clone())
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
        let path = self.history[self.cursor].path().to_owned();
        self.history[self.cursor].scroll = self.scroll.resolve_target(&path, None);
        Ok(self.history[self.cursor].clone())
    }

    /// Currently active [`RouterState`].
    #[must_use]
    pub fn current(&self) -> &RouterState {
        &self.history[self.cursor]
    }

    /// Evaluates active state, `aria-current`, and modifier-key click bypass for a router link.
    #[must_use]
    pub fn link_state(&self, target_path: &str, meta_key: bool, ctrl_key: bool) -> RouteLinkState {
        let current_path = self.current().path();
        let (target, _) = path_and_suffix(target_path, current_path);
        RouteLinkState::resolve(target.as_ref(), current_path, meta_key, ctrl_key)
    }

    fn check_record_redirect(&self, path: &str) -> Option<String> {
        let candidate = find_best_match(&self.records, path)?;
        candidate.chain.last()?.1.redirect.clone()
    }

    fn build_state(&self, location: &RouteLocation) -> Result<RouterState, NavigationFailureKind> {
        let RouteLocation { path, query, .. } = location;
        let Some(candidate) = find_best_match(&self.records, path) else {
            return Err(NavigationFailureKind::MatcherNotFound(path.clone()));
        };
        let mut merged_meta = BTreeMap::new();
        let mut matched = Vec::with_capacity(candidate.chain.len());
        for (pattern, rec) in candidate.chain {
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
        Ok(RouterState {
            location: location.clone(),
            params: candidate.params,
            meta: merged_meta,
            matched,
            scroll,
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
        query: Query::parse(query),
        hash: decode_fragment(hash).unwrap_or_else(|| hash.to_owned()),
    }
}

fn decode_fragment(input: &str) -> Option<String> {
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

fn find_best_match<'a>(records: &'a [RouteRecord], path: &str) -> Option<CandidateMatch<'a>> {
    let mut best: Option<CandidateMatch<'a>> = None;
    let mut chain: Vec<(String, &'a RouteRecord)> = Vec::new();
    walk_records(records, path, &mut chain, &mut best);
    best
}

fn walk_records<'a>(
    records: &'a [RouteRecord],
    target_path: &str,
    chain: &mut Vec<(String, &'a RouteRecord)>,
    best: &mut Option<CandidateMatch<'a>>,
) {
    for rec in records {
        let full_pattern = match chain.last() {
            Some((parent, _)) if !rec.path.starts_with('/') => {
                if rec.path.is_empty() {
                    parent.clone()
                } else {
                    format!("{}/{}", parent.trim_end_matches('/'), rec.path)
                }
            }
            _ => rec.path.clone(),
        };
        chain.push((full_pattern.clone(), rec));
        // 匹配主路径及所有声明别名。
        for candidate_pat in std::iter::once(&full_pattern).chain(rec.aliases.iter()) {
            let compiled = PathPattern::parse(candidate_pat);
            if let Some((score, params)) = compiled.match_path(target_path)
                && best.as_ref().is_none_or(|prev| score > prev.score)
            {
                *best = Some(CandidateMatch {
                    score,
                    params,
                    chain: chain.clone(),
                });
            }
        }
        walk_records(&rec.children, target_path, chain, best);
        chain.pop();
    }
}

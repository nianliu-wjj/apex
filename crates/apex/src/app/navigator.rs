//! Record-tree [`Navigator`] with generation cancellation, guard pipeline, redirects, and history.

use std::collections::BTreeMap;
use std::rc::Rc;

/// Registered route record in the navigation tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavNode {
    path: String,
    title: String,
    children: Vec<NavNode>,
    aliases: Vec<String>,
    named_views: BTreeMap<String, String>,
}

impl NavNode {
    /// Creates a route record. Patterns support literal segments, `:name` parameters and a
    /// terminal `*name` remainder. Child paths without a leading slash are parent-relative.
    /// Path segments are matched as provided, without URL decoding.
    #[must_use]
    pub fn new(path: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            title: title.into(),
            children: Vec::new(),
            aliases: Vec::new(),
            named_views: BTreeMap::new(),
        }
    }

    /// Registers an alternative alias path resolving directly to this route record.
    #[must_use]
    pub fn with_alias(mut self, alias: impl Into<String>) -> Self {
        self.aliases.push(alias.into());
        self
    }

    /// Associates a named view component identifier (e.g., `"sidebar"` -> `"SettingsNav"`).
    #[must_use]
    pub fn with_named_view(
        mut self,
        slot_name: impl Into<String>,
        view_name: impl Into<String>,
    ) -> Self {
        self.named_views.insert(slot_name.into(), view_name.into());
        self
    }

    /// Configured alias paths.
    #[must_use]
    pub fn aliases(&self) -> &[String] {
        &self.aliases
    }

    /// Configured named view slots.
    #[must_use]
    pub const fn named_views(&self) -> &BTreeMap<String, String> {
        &self.named_views
    }

    /// Appends a child route record.
    #[must_use]
    pub fn with_child(mut self, child: Self) -> Self {
        self.children.push(child);
        self
    }

    /// Route path pattern.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Display title.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Nested child records.
    #[must_use]
    pub fn children(&self) -> &[Self] {
        &self.children
    }
}

/// Destination requested in a navigation transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavTarget {
    path: String,
    params: BTreeMap<String, String>,
}

impl NavTarget {
    /// Creates a target for `path`.
    #[must_use]
    pub fn new(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            params: BTreeMap::new(),
        }
    }

    /// Attaches a route parameter.
    #[must_use]
    pub fn with_param(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.params.insert(key.into(), value.into());
        self
    }

    /// Target route path.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Route parameters map.
    #[must_use]
    pub const fn params(&self) -> &BTreeMap<String, String> {
        &self.params
    }
}

/// Committed navigation entry stored in history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavSnapshot {
    path: String,
    title: String,
    params: BTreeMap<String, String>,
    matched: Vec<String>,
}

impl NavSnapshot {
    /// Active route path.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Active route title.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Matched record patterns from outermost parent to the active route.
    #[must_use]
    pub fn matched(&self) -> &[String] {
        &self.matched
    }

    /// Active route parameters.
    #[must_use]
    pub const fn params(&self) -> &BTreeMap<String, String> {
        &self.params
    }
}

/// Generation token identifying an in-flight navigation transaction to cancel superseded navigations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NavToken {
    generation: u64,
}

impl NavToken {
    pub(crate) const fn from_generation(generation: u64) -> Self {
        Self { generation }
    }

    /// Monotonic navigation generation id.
    #[must_use]
    pub const fn generation(self) -> u64 {
        self.generation
    }
}

/// Decision returned by a route guard or navigation transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuardOutcome {
    /// Allow navigation to commit.
    Continue,
    /// Abort navigation with a reason (e.g., unsaved changes).
    Abort(String),
    /// Redirect to another target.
    Redirect(NavTarget),
    /// Cancelled because a newer navigation superseded this generation token.
    Superseded,
}

type NavGuard = dyn Fn(&NavSnapshot, &NavTarget) -> GuardOutcome;

/// Stateful application router with nested route records, guard pipeline, generation cancellation,
/// history stack, and snapshot restoration.
pub struct Navigator {
    records: Vec<NavNode>,
    redirects: BTreeMap<String, String>,
    routes_version: u64,
    history: Vec<NavSnapshot>,
    cursor: usize,
    guards: Vec<Rc<NavGuard>>,
    generation: u64,
}

impl Navigator {
    /// Creates a navigator rooted at `initial_path` over `records`.
    #[must_use]
    pub fn new(records: Vec<NavNode>, initial_path: &str) -> Self {
        let initial =
            resolve(&records, &NavTarget::new(initial_path)).unwrap_or_else(|| NavSnapshot {
                path: initial_path.to_owned(),
                title: String::from("Home"),
                params: BTreeMap::new(),
                matched: Vec::new(),
            });
        Self {
            records,
            redirects: BTreeMap::new(),
            routes_version: 1,
            history: vec![initial],
            cursor: 0,
            guards: Vec::new(),
            generation: 1,
        }
    }

    /// Dynamically registers a route record at runtime and bumps [`Self::routes_version`].
    pub fn add_route(&mut self, record: NavNode) {
        self.records.push(record);
        self.routes_version = self.routes_version.wrapping_add(1);
    }

    /// Dynamically removes any top-level route matching `path` and bumps [`Self::routes_version`].
    pub fn remove_route(&mut self, path: &str) -> bool {
        let before = self.records.len();
        self.records.retain(|r| r.path != path);
        if self.records.len() != before {
            self.routes_version = self.routes_version.wrapping_add(1);
            true
        } else {
            false
        }
    }

    /// Registers a static path redirect (`from` -> `to`) and bumps [`Self::routes_version`].
    pub fn add_redirect(&mut self, from: impl Into<String>, to: impl Into<String>) {
        self.redirects.insert(from.into(), to.into());
        self.routes_version = self.routes_version.wrapping_add(1);
    }

    /// Monotonic route-table version counter for invalidating reactive computed route lookups.
    #[must_use]
    pub const fn routes_version(&self) -> u64 {
        self.routes_version
    }

    /// Resolves a raw path string including static redirects and record aliases without side effects.
    #[must_use]
    pub fn resolve_path(&self, path: &str) -> Option<NavSnapshot> {
        let target_path = self.redirects.get(path).map_or(path, String::as_str);
        // 先检查记录级 alias 映射，再交由标准路径评分匹配器解析。
        for rec in &self.records {
            if rec.aliases.iter().any(|a| a == target_path) {
                return resolve(&self.records, &NavTarget::new(&rec.path));
            }
        }
        resolve(&self.records, &NavTarget::new(target_path))
    }

    /// Resolves a target without running guards or changing history. Path captures take
    /// precedence over explicitly supplied parameters of the same name.
    #[must_use]
    pub fn resolve(&self, target: &NavTarget) -> Option<NavSnapshot> {
        resolve(&self.records, target)
    }

    /// Registers a before-leave/before-enter navigation guard (e.g., unsaved document prompt).
    pub fn add_guard(
        &mut self,
        guard: impl Fn(&NavSnapshot, &NavTarget) -> GuardOutcome + 'static,
    ) {
        self.guards.push(Rc::new(guard));
    }

    /// Starts a new navigation transaction and returns its cancellation [`NavToken`].
    pub fn begin_navigation(&mut self) -> NavToken {
        self.generation = self.generation.saturating_add(1);
        NavToken {
            generation: self.generation,
        }
    }

    /// Commits a navigation for `target` guarded by `token` (superseding older tokens automatically).
    pub fn navigate_with_token(&mut self, token: NavToken, target: NavTarget) -> GuardOutcome {
        if token.generation != self.generation {
            return GuardOutcome::Superseded;
        }
        let mut active_target = target;
        for _redirect_hop in 0..8 {
            let Some(snap) = self.resolve(&active_target) else {
                return GuardOutcome::Abort(format!("unknown route '{}'", active_target.path));
            };
            active_target.params.clone_from(&snap.params);
            let current = self.current().clone();
            let mut redirected = None;
            for guard in &self.guards {
                match guard(&current, &active_target) {
                    GuardOutcome::Continue => {}
                    GuardOutcome::Redirect(next) => {
                        redirected = Some(next);
                        break;
                    }
                    other => return other,
                }
            }
            if let Some(next_target) = redirected {
                active_target = next_target;
                continue;
            }
            self.history.truncate(self.cursor + 1);
            self.history.push(snap);
            self.cursor = self.history.len() - 1;
            #[cfg(feature = "logging")]
            apex::log::info!(
                target: "apex.app.navigator",
                path = self.current().path(),
                generation = token.generation,
                "navigation committed"
            );
            return GuardOutcome::Continue;
        }
        GuardOutcome::Abort(String::from("redirect loop exceeded 8 hops"))
    }

    /// Convenience synchronous navigation starting a fresh token immediately.
    pub fn navigate(&mut self, target: NavTarget) -> GuardOutcome {
        let token = self.begin_navigation();
        self.navigate_with_token(token, target)
    }

    /// Navigates back one entry in history (subject to active guards).
    pub fn back(&mut self) -> GuardOutcome {
        if self.cursor == 0 {
            return GuardOutcome::Abort(String::from("at start of history"));
        }
        let target_snap = self.history[self.cursor - 1].clone();
        let target = NavTarget {
            path: target_snap.path,
            params: target_snap.params,
        };
        let current = self.current().clone();
        for guard in &self.guards {
            match guard(&current, &target) {
                GuardOutcome::Continue => {}
                other => return other,
            }
        }
        self.cursor -= 1;
        GuardOutcome::Continue
    }

    /// Navigates forward one entry in history if available.
    pub fn forward(&mut self) -> GuardOutcome {
        if self.cursor + 1 >= self.history.len() {
            return GuardOutcome::Abort(String::from("at end of history"));
        }
        self.cursor += 1;
        GuardOutcome::Continue
    }

    /// Returns the currently active [`NavSnapshot`].
    #[must_use]
    pub fn current(&self) -> &NavSnapshot {
        &self.history[self.cursor]
    }

    /// Returns the full history stack.
    #[must_use]
    pub fn history(&self) -> &[NavSnapshot] {
        &self.history
    }

    /// Restores a serialized history route list (for hot-reload / session recovery).
    pub fn restore_routes(&mut self, routes: &[String]) {
        let restored: Vec<_> = routes
            .iter()
            .filter_map(|path| self.resolve(&NavTarget::new(path)))
            .collect();
        if !restored.is_empty() {
            self.cursor = restored.len() - 1;
            self.history = restored;
        }
    }
}

fn resolve(records: &[NavNode], target: &NavTarget) -> Option<NavSnapshot> {
    let mut best = None;
    find_route(records, target, &mut Vec::new(), &mut best);
    best.map(|(_, mut snapshot)| {
        for (name, value) in &target.params {
            snapshot
                .params
                .entry(name.clone())
                .or_insert_with(|| value.clone());
        }
        snapshot
    })
}

fn find_route(
    nodes: &[NavNode],
    target: &NavTarget,
    chain: &mut Vec<String>,
    best: &mut Option<(Vec<u8>, NavSnapshot)>,
) {
    for node in nodes {
        let pattern = match chain.last() {
            Some(parent) if !node.path.starts_with('/') => {
                format!("{}/{}", parent.trim_end_matches('/'), node.path)
            }
            _ => node.path.clone(),
        };
        let candidate = match_route(&pattern, &target.path);
        chain.push(pattern);
        if let Some((score, params)) = candidate
            && best.as_ref().is_none_or(|(previous, _)| score > *previous)
        {
            *best = Some((
                score,
                NavSnapshot {
                    path: target.path.clone(),
                    title: node.title.clone(),
                    params,
                    matched: chain.clone(),
                },
            ));
        }
        find_route(&node.children, target, chain, best);
        chain.pop();
    }
}

fn match_route(pattern: &str, path: &str) -> Option<(Vec<u8>, BTreeMap<String, String>)> {
    if pattern.starts_with('/') != path.starts_with('/') {
        return None;
    }
    let mut path = path.split('/');
    let mut tokens = pattern.split('/').peekable();
    let mut score = Vec::new();
    let mut params = BTreeMap::new();
    while let Some(token) = tokens.next() {
        if let Some(name) = token.strip_prefix('*').filter(|name| !name.is_empty())
            && tokens.peek().is_none()
        {
            params.insert(name.to_owned(), path.collect::<Vec<_>>().join("/"));
            score.push(0);
            return Some((score, params));
        }
        let segment = path.next()?;
        if let Some(name) = token.strip_prefix(':').filter(|name| !name.is_empty()) {
            if segment.is_empty() {
                return None;
            }
            params.insert(name.to_owned(), segment.to_owned());
            score.push(1);
        } else if token == segment {
            score.push(2);
        } else {
            return None;
        }
    }
    // An exact ending wins when a trailing catch-all could also match the empty remainder.
    score.push(3);
    path.next().is_none().then_some((score, params))
}

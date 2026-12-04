//! Record-tree [`Navigator`] with generation cancellation, guard pipeline, redirects, and history.

use std::collections::BTreeMap;
use std::rc::Rc;

/// Registered route record in the navigation tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavNode {
    path: String,
    title: String,
    children: Vec<NavNode>,
}

impl NavNode {
    /// Creates a route record.
    #[must_use]
    pub fn new(path: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            title: title.into(),
            children: Vec::new(),
        }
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
    history: Vec<NavSnapshot>,
    cursor: usize,
    guards: Vec<Rc<NavGuard>>,
    generation: u64,
}

impl Navigator {
    /// Creates a navigator rooted at `initial_path` over `records`.
    #[must_use]
    pub fn new(records: Vec<NavNode>, initial_path: &str) -> Self {
        let title = find_title(&records, initial_path).unwrap_or_else(|| String::from("Home"));
        let initial = NavSnapshot {
            path: initial_path.to_owned(),
            title,
            params: BTreeMap::new(),
        };
        Self {
            records,
            history: vec![initial],
            cursor: 0,
            guards: Vec::new(),
            generation: 1,
        }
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
            if find_title(&self.records, &active_target.path).is_none() {
                return GuardOutcome::Abort(format!("unknown route '{}'", active_target.path));
            }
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
            let title = find_title(&self.records, &active_target.path).unwrap_or_default();
            let snap = NavSnapshot {
                path: active_target.path,
                title,
                params: active_target.params,
            };
            self.history.truncate(self.cursor + 1);
            self.history.push(snap);
            self.cursor = self.history.len() - 1;
            #[cfg(feature = "logging")]
            apex_log::info!(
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
        let mut restored = Vec::new();
        for path in routes {
            if let Some(title) = find_title(&self.records, path) {
                restored.push(NavSnapshot {
                    path: path.clone(),
                    title,
                    params: BTreeMap::new(),
                });
            }
        }
        if !restored.is_empty() {
            self.cursor = restored.len() - 1;
            self.history = restored;
        }
    }
}

fn find_title(nodes: &[NavNode], path: &str) -> Option<String> {
    for node in nodes {
        if node.path == path {
            return Some(node.title.clone());
        }
        if let Some(found) = find_title(&node.children, path) {
            return Some(found);
        }
    }
    None
}

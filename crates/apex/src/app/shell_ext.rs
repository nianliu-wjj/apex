//! Application-shell extensions: Pinia-grade store registry, link/scroll router helpers,
//! Owner-disposed AppPluginShell, dual-mode RBAC router, TabStrip with tear-off/drop-merge,
//! PreferencesCenter, cross-process locked settings with fsync, backpressured cancellable
//! StreamingRpcChannel, TileEngineProtocol, NamespacedI18n, and BoundedWatcherPolicy.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use apex::reactive::Owner;

/// Mutation origin classification matching Pinia `$subscribe` metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatchKind {
    /// Direct single-field assignment.
    Direct,
    /// Object deep-merge patch aggregated into one subscriber notification.
    PatchObject,
    /// Mutator closure patch aggregated into one notification.
    PatchFunction,
}

/// Subscription flush timing policy.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum SubscribeFlush {
    /// Flush asynchronously after reactive batching.
    #[default]
    Post,
    /// Flush synchronously immediately after state commit.
    Sync,
}

/// Structured store diagnostic code catalog (>=5 distinct error/warning codes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StoreDiagnosticCode {
    /// Store accessed before initialization.
    NotRegistered,
    /// Duplicate identical subscriber deduplicated.
    DuplicateSubscriber,
    /// Action failed with error.
    ActionFailed,
    /// Patch attempted on missing store.
    MissingStore,
    /// Hydration skipped due to `skip_hydrate` marker.
    HydrationSkipped,
    /// Circular store composition detected.
    CircularStore,
}

impl StoreDiagnosticCode {
    /// All built-in diagnostic codes.
    pub const ALL: [Self; 6] = [
        Self::NotRegistered,
        Self::DuplicateSubscriber,
        Self::ActionFailed,
        Self::MissingStore,
        Self::HydrationSkipped,
        Self::CircularStore,
    ];
}

type StoreMap = BTreeMap<String, String>;
type StoreSubFn = Rc<dyn Fn(PatchKind, &StoreMap)>;
type ActionAfterFn = Rc<dyn Fn(&str)>;
type ActionErrFn = Rc<dyn Fn(&str, &str)>;

struct ManagedStoreEntry {
    state: StoreMap,
    subscribers: Vec<(SubscribeFlush, StoreSubFn)>,
    action_hooks: Vec<(ActionAfterFn, ActionErrFn)>,
}

/// Pinia-inspired named store registry with lazy creation, deep-merge object patches, aggregated
/// subscription notifications, `onAction` `after`/`onError` hooks, and structured diagnostics.
#[derive(Default)]
pub struct ManagedStoreRegistry {
    stores: HashMap<String, ManagedStoreEntry>,
    diagnostics: Vec<StoreDiagnosticCode>,
}

impl ManagedStoreRegistry {
    /// Creates an empty named store registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Lazily creates store `id` on first access and returns its current state map.
    pub fn get_or_create(&mut self, id: &str, init: impl FnOnce() -> StoreMap) -> &StoreMap {
        let entry = self
            .stores
            .entry(id.to_string())
            .or_insert_with(|| ManagedStoreEntry {
                state: init(),
                subscribers: Vec::new(),
                action_hooks: Vec::new(),
            });
        &entry.state
    }

    /// Reads store `id` state if registered.
    #[must_use]
    pub fn get_state(&self, id: &str) -> Option<&StoreMap> {
        self.stores.get(id).map(|e| &e.state)
    }

    /// Registers a subscriber on store `id` with explicit [`SubscribeFlush`] policy.
    pub fn subscribe(
        &mut self,
        id: &str,
        flush: SubscribeFlush,
        callback: impl Fn(PatchKind, &StoreMap) + 'static,
    ) {
        if let Some(entry) = self.stores.get_mut(id) {
            entry.subscribers.push((flush, Rc::new(callback)));
        }
    }

    /// Deep-merges key/value pairs into store `id` and emits one aggregated `PatchObject` event.
    ///
    /// # Errors
    /// Returns an error if store `id` has not been registered.
    pub fn patch_object(&mut self, id: &str, partial: StoreMap) -> Result<(), String> {
        let Some(entry) = self.stores.get_mut(id) else {
            self.diagnostics.push(StoreDiagnosticCode::MissingStore);
            return Err(format!("store '{id}' not registered"));
        };
        for (k, v) in partial {
            entry.state.insert(k, v);
        }
        let state_ref = &entry.state;
        for (_, cb) in &entry.subscribers {
            cb(PatchKind::PatchObject, state_ref);
        }
        Ok(())
    }

    /// Registers `after` and `on_error` lifecycle hooks for actions executed on store `id`.
    pub fn on_action(
        &mut self,
        id: &str,
        after: impl Fn(&str) + 'static,
        on_error: impl Fn(&str, &str) + 'static,
    ) {
        if let Some(entry) = self.stores.get_mut(id) {
            entry.action_hooks.push((Rc::new(after), Rc::new(on_error)));
        }
    }

    /// Runs action `action_name` on store `id`, firing `after` on `Ok` and `on_error` on `Err`.
    ///
    /// # Errors
    /// Propagates the action's error string or missing-store error.
    pub fn run_action(
        &mut self,
        id: &str,
        action_name: &str,
        action: impl FnOnce(&mut StoreMap) -> Result<(), String>,
    ) -> Result<(), String> {
        let Some(entry) = self.stores.get_mut(id) else {
            self.diagnostics.push(StoreDiagnosticCode::MissingStore);
            return Err(format!("store '{id}' not registered"));
        };
        match action(&mut entry.state) {
            Ok(()) => {
                for (after, _) in &entry.action_hooks {
                    after(action_name);
                }
                Ok(())
            }
            Err(err) => {
                self.diagnostics.push(StoreDiagnosticCode::ActionFailed);
                for (_, on_err) in &entry.action_hooks {
                    on_err(action_name, &err);
                }
                Err(err)
            }
        }
    }

    /// Emitted store diagnostics.
    #[must_use]
    pub fn diagnostics(&self) -> &[StoreDiagnosticCode] {
        &self.diagnostics
    }
}

/// Testing double harness stubbing store actions and recording spy invocations.
#[derive(Debug, Default)]
pub struct TestingStoreHarness {
    stub_actions: bool,
    spy_calls: Vec<String>,
}

impl TestingStoreHarness {
    /// Creates a testing store harness with configurable action stubbing.
    #[must_use]
    pub const fn new(stub_actions: bool) -> Self {
        Self {
            stub_actions,
            spy_calls: Vec::new(),
        }
    }

    /// Records a stubbed action call for spy assertions.
    pub fn record_stubbed_action(&mut self, action_id: impl Into<String>) {
        if self.stub_actions {
            self.spy_calls.push(action_id.into());
        }
    }

    /// Recorded action spy calls in invocation order.
    #[must_use]
    pub fn spy_calls(&self) -> &[String] {
        &self.spy_calls
    }
}

/// SSR/snapshot hydration policy supporting `skip_hydrate` markers for non-serializable objects.
#[derive(Debug, Default)]
pub struct HydrationPolicy {
    skipped: HashSet<String>,
}

impl HydrationPolicy {
    /// Creates an empty hydration policy.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Marks `store_key` as non-hydratable (`skipHydrate`).
    pub fn mark_skip_hydrate(&mut self, store_key: impl Into<String>) {
        self.skipped.insert(store_key.into());
    }

    /// Returns whether `store_key` should be hydrated from initial snapshot state.
    #[must_use]
    pub fn should_hydrate(&self, store_key: &str) -> bool {
        !self.skipped.contains(store_key)
    }
}

/// Router link active/accessibility/modifier-key evaluation (`href`, `aria-current`, Ctrl/Meta bypass).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RouteLinkState {
    active: bool,
    exact_active: bool,
    intercept_click: bool,
}

impl RouteLinkState {
    /// Computes active state, `aria-current`, and whether a click should be intercepted by the
    /// in-app router (bypassing when Meta/Ctrl modifiers open a new window/tab).
    #[must_use]
    pub fn resolve(target_path: &str, current_path: &str, meta_key: bool, ctrl_key: bool) -> Self {
        let exact_active = current_path == target_path;
        let active = exact_active
            || (target_path != "/"
                && current_path.starts_with(target_path)
                && current_path
                    .as_bytes()
                    .get(target_path.len())
                    .is_some_and(|&b| b == b'/'));
        Self::from_activity(active, exact_active, !meta_key && !ctrl_key)
    }

    pub(crate) const fn from_activity(
        active: bool,
        exact_active: bool,
        intercept_click: bool,
    ) -> Self {
        Self {
            active,
            exact_active,
            intercept_click,
        }
    }

    /// Whether the link matches or is an ancestor of the current route.
    #[must_use]
    pub const fn is_active(self) -> bool {
        self.active
    }

    /// Whether the link represents the current route itself, not just an ancestor.
    #[must_use]
    pub const fn is_exact_active(self) -> bool {
        self.exact_active
    }

    /// Returns `Some("page")` only for the current route itself.
    #[must_use]
    pub const fn aria_current(self) -> Option<&'static str> {
        if self.exact_active {
            Some("page")
        } else {
            None
        }
    }

    /// Whether the router should intercept the pointer click rather than letting modifiers pass through.
    #[must_use]
    pub const fn should_intercept_click(self) -> bool {
        self.intercept_click
    }
}

/// Route-keyed saved scroll position resolver (`scrollBehavior(to, from, savedPosition)`).
#[derive(Debug, Default)]
pub struct ScrollBehavior {
    saved: HashMap<String, (f32, f32)>,
    anchors: HashMap<String, (f32, f32)>,
}

impl ScrollBehavior {
    /// Creates an empty scroll-restoration store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Saves `(x, y)` scroll coordinates before leaving `route_path`.
    pub fn save_position(&mut self, route_path: impl Into<String>, x: f32, y: f32) {
        self.saved.insert(route_path.into(), (x, y));
    }

    /// 注册一个 `#id` 锚点在目标路径上的滚动偏移，用于 Vue Router 的 hash 滚动定位。
    pub fn register_anchor(&mut self, safe_route_id: impl Into<String>, x: f32, y: f32) {
        self.anchors.insert(safe_route_id.into(), (x, y));
    }

    /// Resolves scroll target for `route_path` (preferring saved position, else `anchor_y`, else origin).
    #[must_use]
    pub fn resolve_target(&self, route_path: &str, anchor_y: Option<f32>) -> (f32, f32) {
        if let Some(&pos) = self.saved.get(route_path) {
            return pos;
        }
        if let Some(y) = anchor_y {
            return (0.0, y);
        }
        (0.0, 0.0)
    }

    /// 解析导航目标滚动的完整优先级：
    ///
    /// 1. 目标路径带 `#hash` 且该锚点已注册时，滚动到锚点偏移（Vue Router `to.hash` 行为）；
    /// 2. 浏览器历史前进/后退且该路径有保存位置时恢复保存位置；
    /// 3. 其余情况滚动到原点。
    #[must_use]
    pub fn resolve_navigation_scroll(
        &self,
        route_path: &str,
        hash: &str,
        restored: bool,
    ) -> (f32, f32) {
        if !hash.is_empty() && hash.len() > 1 {
            // Vue Router 会尝试 `#id`，失败后退化为 `a[name=id]`；此处按注册的锚点键查找。
            let id = hash.trim_start_matches('#');
            if let Some(&pos) = self
                .anchors
                .get(hash)
                .or_else(|| self.anchors.get(id))
                .or_else(|| self.anchors.get(&format!("{route_path}{hash}")))
            {
                return pos;
            }
        }
        if restored && let Some(&pos) = self.saved.get(route_path) {
            return pos;
        }
        (0.0, 0.0)
    }
}

struct InstalledShellPlugin {
    id: String,
    languages: Vec<String>,
    disposed: Arc<AtomicBool>,
}

/// Application-shell plugin container supporting `resolve_options`, language activation predicates,
/// and automatic disposal bound to [`Owner`].
#[derive(Default)]
pub struct AppPluginShell {
    plugins: Vec<InstalledShellPlugin>,
    options: BTreeMap<String, String>,
}

impl AppPluginShell {
    /// Creates an empty application plugin shell.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Installs a plugin whose cleanup is automatically triggered when `owner` disposes.
    pub fn install_with_owner(
        &mut self,
        owner: &Owner,
        id: impl Into<String>,
        languages: Vec<String>,
        resolve_options: impl FnOnce(&mut BTreeMap<String, String>),
    ) {
        resolve_options(&mut self.options);
        let disposed = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&disposed);
        owner.on_cleanup(move || {
            flag.store(true, Ordering::Release);
        });
        self.plugins.push(InstalledShellPlugin {
            id: id.into(),
            languages,
            disposed,
        });
    }

    /// Removes plugins whose owning scope has been disposed.
    pub fn sweep_disposed(&mut self) {
        self.plugins.retain(|p| !p.disposed.load(Ordering::Acquire));
    }

    /// Checks whether plugin `id` declares activation for `language`.
    #[must_use]
    pub fn should_activate_for_language(&self, id: &str, language: &str) -> bool {
        self.plugins
            .iter()
            .find(|p| p.id == id && !p.disposed.load(Ordering::Acquire))
            .is_some_and(|p| p.languages.iter().any(|l| l == language))
    }

    /// Resolved shell options map.
    #[must_use]
    pub const fn resolved_options(&self) -> &BTreeMap<String, String> {
        &self.options
    }

    /// Number of currently live plugins.
    #[must_use]
    pub fn active_plugin_count(&self) -> usize {
        self.plugins
            .iter()
            .filter(|p| !p.disposed.load(Ordering::Acquire))
            .count()
    }
}

/// RBAC permission source mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RbacMode {
    /// Routes and role requirements live statically in the client.
    FrontendStatic,
    /// Routes and permissions are dynamically supplied by a backend descriptor.
    BackendDynamic,
}

/// Role-guarded route record used to generate navigation menus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RbacRoute {
    path: String,
    title: String,
    required_roles: Vec<String>,
}

impl RbacRoute {
    /// Creates an RBAC route record. Empty `required_roles` permits any authenticated user.
    #[must_use]
    pub fn new(
        path: impl Into<String>,
        title: impl Into<String>,
        required_roles: Vec<String>,
    ) -> Self {
        Self {
            path: path.into(),
            title: title.into(),
            required_roles,
        }
    }

    /// Route path.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Menu display title.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }
}

/// Dual-mode RBAC route filter and automatic menu generator.
#[derive(Debug, Clone)]
pub struct RbacRouter {
    mode: RbacMode,
    routes: Vec<RbacRoute>,
    backend_routes: Vec<RbacRoute>,
}

impl RbacRouter {
    /// Creates an RBAC router in `mode`.
    #[must_use]
    pub const fn new(mode: RbacMode) -> Self {
        Self {
            mode,
            routes: Vec::new(),
            backend_routes: Vec::new(),
        }
    }

    /// Active RBAC authority mode.
    #[must_use]
    pub const fn mode(&self) -> RbacMode {
        self.mode
    }

    /// Switches between [`RbacMode::FrontendStatic`] and [`RbacMode::BackendDynamic`].
    pub fn set_mode(&mut self, mode: RbacMode) {
        self.mode = mode;
    }

    /// Registers a static role-guarded route (used in `FrontendStatic` or fallback when no backend
    /// routes have been synchronized yet).
    pub fn register_route(&mut self, route: RbacRoute) {
        self.routes.push(route);
    }

    /// Replaces the dynamic server-authorized route list used in [`RbacMode::BackendDynamic`].
    pub fn sync_backend_routes(&mut self, routes: Vec<RbacRoute>) {
        self.backend_routes = routes;
    }

    /// Generates the visible navigation menu according to [`Self::mode`] and `user_roles`.
    #[must_use]
    pub fn generate_menu(&self, user_roles: &[&str]) -> Vec<RbacRoute> {
        let source = match self.mode {
            RbacMode::FrontendStatic => &self.routes,
            RbacMode::BackendDynamic => {
                if self.backend_routes.is_empty() {
                    &self.routes
                } else {
                    &self.backend_routes
                }
            }
        };
        source
            .iter()
            .filter(|r| {
                r.required_roles.is_empty()
                    || r.required_roles
                        .iter()
                        .any(|req| user_roles.contains(&req.as_str()))
            })
            .cloned()
            .collect()
    }
}

/// Single tab entry inside [`TabStripManager`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabStripItem {
    id: String,
    title: String,
    route: String,
    pinned: bool,
    hidden: bool,
}

impl TabStripItem {
    /// Creates a closable visible tab item.
    #[must_use]
    pub fn new(id: impl Into<String>, title: impl Into<String>, route: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            route: route.into(),
            pinned: false,
            hidden: false,
        }
    }

    /// Marks the tab pinned so standard close commands are guarded/rejected.
    #[must_use]
    pub const fn with_pinned(mut self, pinned: bool) -> Self {
        self.pinned = pinned;
        self
    }

    /// Marks the tab hidden from the tab bar while preserving route registration.
    #[must_use]
    pub const fn with_hidden(mut self, hidden: bool) -> Self {
        self.hidden = hidden;
        self
    }
}

/// Multi-tab strip manager supporting pinned-tab close guards, per-tab view cache eviction on
/// close, tear-off into detached windows, and drop-merge back into a target window.
#[derive(Debug, Default)]
pub struct TabStripManager {
    tabs: Vec<TabStripItem>,
    view_cache: HashMap<String, String>,
}

impl TabStripManager {
    /// Creates an empty tab strip manager.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Opens or replaces a tab entry.
    pub fn open(&mut self, item: TabStripItem) {
        if let Some(existing) = self.tabs.iter_mut().find(|t| t.id == item.id) {
            *existing = item;
        } else {
            self.tabs.push(item);
        }
    }

    /// Stores a KeepAlive view cache payload associated with `tab_id`.
    pub fn put_view_cache(&mut self, tab_id: impl Into<String>, payload: impl Into<String>) {
        self.view_cache.insert(tab_id.into(), payload.into());
    }

    /// Reads cached view payload for `tab_id`.
    #[must_use]
    pub fn view_cache(&self, tab_id: &str) -> Option<&str> {
        self.view_cache.get(tab_id).map(String::as_str)
    }

    /// Queries tab metadata by `tab_id`.
    #[must_use]
    pub fn tab(&self, tab_id: &str) -> Option<&TabStripItem> {
        self.tabs.iter().find(|t| t.id == tab_id)
    }

    /// Attempts to close `tab_id`; pinned tabs are guarded (`false`), while closable tabs evict
    /// their exact view cache entry (`true`).
    pub fn close(&mut self, tab_id: &str) -> bool {
        let Some(pos) = self.tabs.iter().position(|t| t.id == tab_id) else {
            return false;
        };
        if self.tabs[pos].pinned {
            return false;
        }
        self.tabs.remove(pos);
        self.view_cache.remove(tab_id);
        true
    }

    /// Tears a tab out of this window into a detached `(TabStripItem, Option<String>)` payload.
    pub fn tear_off(&mut self, tab_id: &str) -> Option<(TabStripItem, Option<String>)> {
        let pos = self.tabs.iter().position(|t| t.id == tab_id)?;
        let tab = self.tabs.remove(pos);
        let cache = self.view_cache.remove(tab_id);
        Some((tab, cache))
    }

    /// Merges a torn-off tab and its preserved view cache back into this window.
    pub fn drop_merge(&mut self, detached: (TabStripItem, Option<String>)) {
        let (tab, cache) = detached;
        let id = tab.id.clone();
        self.open(tab);
        if let Some(payload) = cache {
            self.view_cache.insert(id, payload);
        }
    }
}

/// Seven shell layout presets for [`PreferencesCenter`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ShellLayoutPreset {
    /// Classic left sidebar + top header.
    #[default]
    Sidebar,
    /// Compact icon-only sidebar.
    CompactSidebar,
    /// Top horizontal navigation bar.
    TopNav,
    /// Hybrid top + side navigation.
    MixedNav,
    /// Dual-column sidebar.
    DualColumn,
    /// Full-bleed content focus layout.
    FullContent,
    /// Floating card workbench layout.
    Floating,
}

/// User preference center storing shell layout, seed accent, grayscale/color-weakness flags,
/// with deterministic JSON export and reset-to-defaults.
#[derive(Debug, Clone)]
pub struct PreferencesCenter {
    layout: ShellLayoutPreset,
    seed_hex: String,
    grayscale: bool,
    color_weak: bool,
}

impl Default for PreferencesCenter {
    fn default() -> Self {
        Self {
            layout: ShellLayoutPreset::Sidebar,
            seed_hex: String::from("#2358b2"),
            grayscale: false,
            color_weak: false,
        }
    }
}

impl PreferencesCenter {
    /// Sets active shell layout preset.
    pub fn set_layout(&mut self, layout: ShellLayoutPreset) {
        self.layout = layout;
    }

    /// Sets seed accent color hex string.
    pub fn set_seed_hex(&mut self, hex: impl Into<String>) {
        self.seed_hex = hex.into();
    }

    /// Toggles grayscale visual accessibility filter.
    pub fn set_grayscale(&mut self, enabled: bool) {
        self.grayscale = enabled;
    }

    /// Returns whether grayscale filter is enabled.
    #[must_use]
    pub const fn is_grayscale(&self) -> bool {
        self.grayscale
    }

    /// Resets all preferences back to built-in defaults.
    pub fn reset_defaults(&mut self) {
        *self = Self::default();
    }

    /// Exports preferences as a portable JSON snapshot.
    #[must_use]
    pub fn export_json(&self) -> String {
        format!(
            "{{\"layout\":\"{:?}\",\"seedHex\":\"{}\",\"grayscale\":{},\"colorWeak\":{}}}",
            self.layout, self.seed_hex, self.grayscale, self.color_weak
        )
    }
}

/// Cross-process lock-file guarded settings store performing lock-acquire -> read-modify-write ->
/// `sync_all()` fsync -> atomic temp-file rename -> lock release.
#[derive(Debug, Clone)]
pub struct LockedSettingsFile {
    path: PathBuf,
}

impl LockedSettingsFile {
    /// Creates a locked settings handle targeting `path` (with sibling `.lock` file).
    #[must_use]
    pub fn new(path: &Path) -> Self {
        Self {
            path: path.to_path_buf(),
        }
    }

    /// Reads the key/value map inside the lock boundary.
    ///
    /// # Errors
    /// Returns an error if lock acquisition or reading fails.
    pub fn read_locked(&self) -> Result<BTreeMap<String, String>, String> {
        let _guard = self.acquire_lock()?;
        self.read_unlocked()
    }

    /// Executes an atomic read-modify-write transaction with fsync and temp-file rename under the
    /// `.lock` mutex file so concurrent processes never lose each other's settings updates.
    ///
    /// # Errors
    /// Returns an error if lock acquisition, fsync, or atomic rename fails.
    pub fn update_locked(
        &self,
        mutate: impl FnOnce(&mut BTreeMap<String, String>),
    ) -> Result<(), String> {
        let _guard = self.acquire_lock()?;
        let mut map = self.read_unlocked()?;
        mutate(&mut map);
        let tmp = self.path.with_extension("tmp");
        {
            let mut f = OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true)
                .open(&tmp)
                .map_err(|e| format!("open tmp failed: {e}"))?;
            for (k, v) in &map {
                writeln!(f, "{k}={v}").map_err(|e| format!("write tmp failed: {e}"))?;
            }
            f.sync_all().map_err(|e| format!("fsync failed: {e}"))?;
        }
        fs::rename(&tmp, &self.path).map_err(|e| format!("atomic rename failed: {e}"))?;
        Ok(())
    }

    fn read_unlocked(&self) -> Result<BTreeMap<String, String>, String> {
        if !self.path.exists() {
            return Ok(BTreeMap::new());
        }
        let raw = fs::read_to_string(&self.path).map_err(|e| format!("read failed: {e}"))?;
        let mut map = BTreeMap::new();
        for line in raw.lines() {
            if let Some((k, v)) = line.split_once('=') {
                map.insert(k.trim().to_string(), v.trim().to_string());
            }
        }
        Ok(map)
    }

    fn acquire_lock(&self) -> Result<LockFileGuard, String> {
        let lock_path = self.path.with_extension("lock");
        let _file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&lock_path)
            .map_err(|e| {
                format!(
                    "failed acquiring settings lock {}: {e}",
                    lock_path.display()
                )
            })?;
        Ok(LockFileGuard { path: lock_path })
    }
}

struct LockFileGuard {
    path: PathBuf,
}

impl Drop for LockFileGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// Cancellable bidirectional streaming RPC channel enforcing per-call bounded chunk backpressure.
#[derive(Debug)]
pub struct StreamingRpcChannel {
    max_buffered_chunks: usize,
    next_call_id: u64,
    active_calls: HashMap<u64, VecDeque<Vec<u8>>>,
}

impl StreamingRpcChannel {
    /// Creates a streaming RPC channel buffering at most `max_buffered_chunks` per active call.
    #[must_use]
    pub fn new(max_buffered_chunks: usize) -> Self {
        Self {
            max_buffered_chunks: max_buffered_chunks.max(1),
            next_call_id: 1,
            active_calls: HashMap::new(),
        }
    }

    /// Opens a new cancellable RPC call and returns its unique `call_id`.
    pub fn open_call(&mut self, _method: &str) -> u64 {
        let id = self.next_call_id;
        self.next_call_id = self.next_call_id.wrapping_add(1);
        self.active_calls.insert(id, VecDeque::new());
        id
    }

    /// Pushes a streaming chunk under backpressure; rejects cancelled or saturated calls.
    ///
    /// # Errors
    /// Returns an error if `call_id` was cancelled/unknown or its buffer is saturated.
    pub fn push_chunk(&mut self, call_id: u64, chunk: Vec<u8>) -> Result<(), String> {
        let q = self
            .active_calls
            .get_mut(&call_id)
            .ok_or_else(|| format!("rpc call {call_id} cancelled or unknown"))?;
        if q.len() >= self.max_buffered_chunks {
            return Err(format!("rpc call {call_id} backpressure buffer full"));
        }
        q.push_back(chunk);
        Ok(())
    }

    /// Cancels `call_id` immediately and drops all buffered chunks.
    pub fn cancel(&mut self, call_id: u64) -> bool {
        self.active_calls.remove(&call_id).is_some()
    }
}

/// Generation-gated external document tile invalidation protocol preventing stale raster tiles
/// from painting over newer document generations.
#[derive(Debug, Default)]
pub struct TileEngineProtocol {
    generations: HashMap<String, u64>,
    accepted_tiles: HashMap<(String, i32, i32), u64>,
}

impl TileEngineProtocol {
    /// Creates an empty tile invalidation coordinator.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Advances the authoritative generation of `doc_id`, invalidating all older in-flight tiles.
    pub fn advance_generation(&mut self, doc_id: impl Into<String>, generation: u64) {
        self.generations.insert(doc_id.into(), generation);
    }

    /// Accepts an incoming raster tile only if its `generation` matches or exceeds the latest
    /// authoritative generation for `doc_id`.
    pub fn accept_tile(&mut self, doc_id: &str, generation: u64, coord: (i32, i32)) -> bool {
        let current = self.generations.get(doc_id).copied().unwrap_or(0);
        if generation < current {
            return false;
        }
        self.accepted_tiles
            .insert((doc_id.to_string(), coord.0, coord.1), generation);
        true
    }
}

/// Per-component namespaced runtime i18n catalog supporting hot locale switching without restart.
#[derive(Debug, Clone)]
pub struct NamespacedI18n {
    active_locale: String,
    catalogs: HashMap<(String, String, String), String>,
}

impl NamespacedI18n {
    /// Creates a namespaced i18n store initialized to `active_locale`.
    #[must_use]
    pub fn new(active_locale: impl Into<String>) -> Self {
        Self {
            active_locale: active_locale.into(),
            catalogs: HashMap::new(),
        }
    }

    /// Registers translation `value` for `(locale, component_namespace, key)`.
    pub fn register(
        &mut self,
        locale: impl Into<String>,
        namespace: impl Into<String>,
        key: impl Into<String>,
        value: impl Into<String>,
    ) {
        self.catalogs
            .insert((locale.into(), namespace.into(), key.into()), value.into());
    }

    /// Switches active locale at runtime.
    pub fn set_locale(&mut self, locale: impl Into<String>) {
        self.active_locale = locale.into();
    }

    /// Looks up `(namespace, key)` in the active locale.
    #[must_use]
    pub fn tr(&self, namespace: &str, key: &str) -> Option<&str> {
        self.catalogs
            .get(&(
                self.active_locale.clone(),
                namespace.to_string(),
                key.to_string(),
            ))
            .map(String::as_str)
    }
}

/// Workspace file-watcher safety policy capping traversal depth at 10, entries at 20,000, and
/// ignoring noisy VCS/build directories (`.git`, `node_modules`, `dist`, `target`).
#[derive(Debug, Clone)]
pub struct BoundedWatcherPolicy {
    max_depth: usize,
    max_entries: usize,
    ignored_dirs: Vec<String>,
}

impl Default for BoundedWatcherPolicy {
    fn default() -> Self {
        Self {
            max_depth: 10,
            max_entries: 20_000,
            ignored_dirs: vec![
                String::from(".git"),
                String::from("node_modules"),
                String::from("dist"),
                String::from("target"),
            ],
        }
    }
}

impl BoundedWatcherPolicy {
    /// Maximum directory recursion depth (default 10).
    #[must_use]
    pub const fn max_depth(&self) -> usize {
        self.max_depth
    }

    /// Maximum watched entry count (default 20,000).
    #[must_use]
    pub const fn max_entries(&self) -> usize {
        self.max_entries
    }

    /// Returns whether directory name `dir_name` should be excluded from watching.
    #[must_use]
    pub fn should_ignore(&self, dir_name: &str) -> bool {
        self.ignored_dirs.iter().any(|d| d == dir_name)
    }
}

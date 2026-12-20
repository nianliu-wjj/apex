//! Store v2 (GAP-ANALYSIS-V2 §12.1 & §18.11): lazy store factories, Pinia-style `$patch`
//! deep merging (recursive records, replaced sets and lists) aggregated into a single
//! notification, `$reset`, `storeToRefs` (distinguishing mutable state signals from read-only
//! computed getters), `$subscribe` (sync/post, detached/owner-scoped, deduplicated),
//! `$onAction` (per-invocation hooks and lifecycle events), devtools timeline, HMR preservation, and
//! action stubbing for testing.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::ops::Bound::{Excluded, Unbounded};
use std::rc::Rc;

use apex::reactive::{Computed, Owner, Reactive, Signal};

use crate::app::{PatchKind, SubscribeFlush};

/// Lifecycle phase emitted by [`ReactiveStore::on_action`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActionPhase {
    /// Emitted immediately before the action body runs.
    Before,
    /// Emitted after the action succeeds.
    After,
    /// Emitted when the action returns an error message.
    Error(String),
}

/// Devtools timeline record capturing store mutations and action lifecycle phases for replay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreTimelineEntry {
    seq: u64,
    store_name: String,
    action: String,
    phase: Option<ActionPhase>,
    patch_kind: Option<PatchKind>,
}

impl StoreTimelineEntry {
    /// Monotonic sequence number across the store.
    #[must_use]
    pub const fn seq(&self) -> u64 {
        self.seq
    }

    /// Store name.
    #[must_use]
    pub fn store_name(&self) -> &str {
        &self.store_name
    }

    /// Action or mutation label.
    #[must_use]
    pub fn action(&self) -> &str {
        &self.action
    }

    /// Action lifecycle phase when emitted by `run_action`.
    #[must_use]
    pub const fn phase(&self) -> Option<&ActionPhase> {
        self.phase.as_ref()
    }

    /// Mutation origin kind when emitted by `$patch` or `$reset`.
    #[must_use]
    pub const fn patch_kind(&self) -> Option<PatchKind> {
        self.patch_kind
    }
}

/// Dynamic structured store field value with Pinia-style record merging.
#[derive(Debug, Clone, PartialEq)]
pub enum StoreValue {
    /// Empty / unset value.
    Null,
    /// Boolean flag.
    Bool(bool),
    /// 64-bit signed integer.
    Int(i64),
    /// 64-bit floating-point number.
    Float(f64),
    /// UTF-8 string.
    Str(String),
    /// Ordered list (replaced as a whole during `$patch`, matching Pinia semantics).
    List(Vec<StoreValue>),
    /// Unique string set (replaced as a whole during object patches).
    Set(BTreeSet<String>),
    /// Nested plain record (not a JavaScript `Map`), recursively merged during object patches.
    Map(BTreeMap<String, StoreValue>),
}

impl StoreValue {
    /// Deep-merges `incoming` into `self`:
    /// - `Map` + `Map`: recursive key-by-key merge of plain records;
    /// - lists, sets and other values: direct replacement.
    pub fn deep_merge(&mut self, incoming: Self) {
        match (self, incoming) {
            (Self::Map(target), Self::Map(patch)) => {
                for (k, v) in patch {
                    match target.get_mut(&k) {
                        Some(existing) => existing.deep_merge(v),
                        None => {
                            target.insert(k, v);
                        }
                    }
                }
            }
            (slot, replacement) => {
                *slot = replacement;
            }
        }
    }
}

/// Result of [`ReactiveStore::store_to_refs`], separating writable state [`Signal`]s from
/// derived read-only [`Computed`] getters.
#[derive(Clone)]
pub struct StoreRefs {
    state: BTreeMap<String, Signal<StoreValue>>,
    getters: BTreeMap<String, Computed<StoreValue>>,
}

impl StoreRefs {
    /// Returns the reactive writable signal for state field `key`.
    #[must_use]
    pub fn state(&self, key: &str) -> Option<Signal<StoreValue>> {
        self.state.get(key).cloned()
    }

    /// Returns the derived read-only computed getter for `key`.
    #[must_use]
    pub fn getter(&self, key: &str) -> Option<Computed<StoreValue>> {
        self.getters.get(key).cloned()
    }

    /// Names of all exposed mutable state refs.
    #[must_use]
    pub fn state_keys(&self) -> Vec<String> {
        self.state.keys().cloned().collect()
    }

    /// Names of all exposed derived getter refs.
    #[must_use]
    pub fn getter_keys(&self) -> Vec<String> {
        self.getters.keys().cloned().collect()
    }
}

/// Callback invoked by [`ReactiveStore::subscribe`].
pub type ReactiveStoreSubscriber = Rc<dyn Fn(PatchKind, &BTreeMap<String, StoreValue>)>;
/// Callback invoked by [`ReactiveStore::on_action`].
pub type ActionLifecycleListener = Rc<dyn Fn(&str, &ActionPhase)>;
/// Callback invoked before each action by [`ReactiveStore::subscribe_action`].
pub type ActionSubscriber = Rc<dyn Fn(&mut ActionContext<'_>)>;

type AfterAction = Rc<dyn Fn(&StoreValue)>;
type ActionError = Rc<dyn Fn(&str)>;

/// The action being invoked and its invocation-local completion hooks.
pub struct ActionContext<'a> {
    store: &'a ReactiveStore,
    name: &'a str,
    args: &'a [StoreValue],
    after: Vec<AfterAction>,
    on_error: Vec<ActionError>,
}

impl<'a> ActionContext<'a> {
    /// Action name.
    #[must_use]
    pub const fn name(&self) -> &'a str {
        self.name
    }

    /// Read-only action arguments in call order.
    #[must_use]
    pub const fn args(&self) -> &'a [StoreValue] {
        self.args
    }

    /// Store on which the action is invoked.
    #[must_use]
    pub const fn store(&self) -> &'a ReactiveStore {
        self.store
    }

    /// Notifies `hook` with the returned value if this invocation succeeds.
    /// Registering the same callback identity again does not add another call.
    pub fn after(&mut self, hook: Rc<dyn Fn(&StoreValue)>) {
        if !self.after.iter().any(|prior| Rc::ptr_eq(prior, &hook)) {
            self.after.push(hook);
        }
    }

    /// Notifies `hook` with the error message if this invocation returns an error.
    /// Registering the same callback identity again does not add another call.
    pub fn on_error(&mut self, hook: Rc<dyn Fn(&str)>) {
        if !self.on_error.iter().any(|prior| Rc::ptr_eq(prior, &hook)) {
            self.on_error.push(hook);
        }
    }

    fn finish(self, outcome: Result<StoreValue, String>) -> Result<StoreValue, String> {
        match &outcome {
            Ok(value) => {
                self.store.emit_action_phase(self.name, ActionPhase::After);
                for hook in self.after {
                    hook(value);
                }
            }
            Err(error) => {
                self.store
                    .emit_action_phase(self.name, ActionPhase::Error(error.clone()));
                for hook in self.on_error {
                    hook(error);
                }
            }
        }
        outcome
    }
}

struct SubscriberEntry {
    id: u64,
    flush: SubscribeFlush,
    active: Rc<RefCell<bool>>,
    callback: ReactiveStoreSubscriber,
}

struct StoreInner {
    fields: BTreeMap<String, Signal<StoreValue>>,
    initial: BTreeMap<String, StoreValue>,
    getters: BTreeMap<String, Computed<StoreValue>>,
    subscribers: Vec<SubscriberEntry>,
    action_listeners: Vec<ActionLifecycleListener>,
    action_subscribers: BTreeMap<u64, ActionSubscriber>,
    next_action_subscriber_id: u64,
    stubs: BTreeMap<String, Result<StoreValue, String>>,
    timeline: Vec<StoreTimelineEntry>,
    next_seq: u64,
    next_sub_id: u64,
    /// `$dispose` 之后为 true：所有读写变为空操作，与 Pinia 的语义一致。
    disposed: bool,
}

impl StoreInner {
    fn action_subscriber_id(&self, subscriber: &ActionSubscriber) -> Option<u64> {
        self.action_subscribers
            .iter()
            .find_map(|(&id, prior)| Rc::ptr_eq(prior, subscriber).then_some(id))
    }
}

type StateFactory = Rc<dyn Fn() -> BTreeMap<String, StoreValue>>;

/// Reactive store backed directly by `apex-reactive` signals and computeds.
pub struct ReactiveStore {
    name: String,
    graph: Reactive,
    inner: Rc<RefCell<StoreInner>>,
    state_factory: Option<StateFactory>,
}

impl ReactiveStore {
    /// Creates a reactive store initialized from `initial_fields`.
    #[must_use]
    pub fn new(
        graph: Reactive,
        name: impl Into<String>,
        initial_fields: BTreeMap<String, StoreValue>,
    ) -> Self {
        let mut fields = BTreeMap::new();
        for (k, v) in &initial_fields {
            fields.insert(k.clone(), graph.signal(v.clone()));
        }
        Self {
            name: name.into(),
            graph,
            inner: Rc::new(RefCell::new(StoreInner {
                disposed: false,
                fields,
                initial: initial_fields,
                getters: BTreeMap::new(),
                subscribers: Vec::new(),
                action_listeners: Vec::new(),
                action_subscribers: BTreeMap::new(),
                next_action_subscriber_id: 1,
                stubs: BTreeMap::new(),
                timeline: Vec::new(),
                next_seq: 1,
                next_sub_id: 1,
            })),
            state_factory: None,
        }
    }

    /// Creates an options-style store whose declared state is rebuilt on every reset.
    ///
    /// When `initial_state` is `Some`, construction uses that snapshot without invoking the
    /// factory. Otherwise the factory supplies the initial fields. Every subsequent
    /// [`Self::reset`] invokes the factory again, including after a supplied snapshot.
    /// This local snapshot does not install a shared root registry or SSR hydration.
    /// Factory calls run before borrowing store fields or starting a reactive batch.
    ///
    /// # Panics
    /// Propagates any panic raised by `state_factory` unchanged.
    #[must_use]
    pub fn new_with_state_factory(
        graph: Reactive,
        name: impl Into<String>,
        initial_state: Option<BTreeMap<String, StoreValue>>,
        state_factory: impl Fn() -> BTreeMap<String, StoreValue> + 'static,
    ) -> Self {
        let state_factory: StateFactory = Rc::new(state_factory);
        let initial_fields = initial_state.unwrap_or_else(|| state_factory());
        let mut store = Self::new(graph, name, initial_fields);
        store.state_factory = Some(state_factory);
        store
    }

    /// Store identifier name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Defines a derived reactive getter exposed as a read-only [`Computed`] via [`Self::store_to_refs`].
    pub fn define_getter(
        &self,
        name: impl Into<String>,
        compute: impl Fn(&BTreeMap<String, Signal<StoreValue>>) -> StoreValue + 'static,
    ) {
        let fields_clone = self.inner.borrow().fields.clone();
        let computed = self.graph.computed(move || compute(&fields_clone));
        self.inner
            .borrow_mut()
            .getters
            .insert(name.into(), computed);
    }

    /// Extracts reactive state signals and computed getters (`storeToRefs`).
    #[must_use]
    pub fn store_to_refs(&self) -> StoreRefs {
        let inner = self.inner.borrow();
        StoreRefs {
            state: inner.fields.clone(),
            getters: inner.getters.clone(),
        }
    }

    /// Reads the current value of state field `key`.
    #[must_use]
    pub fn field(&self, key: &str) -> Option<StoreValue> {
        let sig = self.inner.borrow().fields.get(key).cloned()?;
        Some(sig.get())
    }

    /// Reads a derived getter value by `key`.
    #[must_use]
    pub fn getter(&self, key: &str) -> Option<StoreValue> {
        let comp = self.inner.borrow().getters.get(key).cloned()?;
        comp.get().ok()
    }

    /// Captures a snapshot of all current state fields.
    #[must_use]
    pub fn snapshot(&self) -> BTreeMap<String, StoreValue> {
        let fields = self.inner.borrow().fields.clone();
        fields.into_iter().map(|(k, sig)| (k, sig.get())).collect()
    }

    /// Deep-merges `partial` into the store inside one reactive batch and emits a single
    /// [`PatchKind::PatchObject`] notification to all subscribers.
    pub fn patch_object(&self, partial: BTreeMap<String, StoreValue>) {
        // `$dispose` 之后一切写入都是空操作，与 Pinia 一致。
        if self.is_disposed() {
            return;
        }
        self.graph.batch(|| {
            let mut inner = self.inner.borrow_mut();
            for (k, incoming) in partial {
                if let Some(sig) = inner.fields.get(&k).cloned() {
                    sig.update(|current| current.deep_merge(incoming));
                } else {
                    inner.fields.insert(k, self.graph.signal(incoming));
                }
            }
        });
        self.record_and_notify("$patch(object)", PatchKind::PatchObject);
    }

    /// Applies a mutator closure over a mutable state snapshot inside one reactive batch and
    /// emits a single [`PatchKind::PatchFunction`] notification. Removing a key removes it from
    /// the store; previously extracted signals for that key are no longer connected to the store.
    pub fn patch_fn(&self, mutator: impl FnOnce(&mut BTreeMap<String, StoreValue>)) {
        if self.is_disposed() {
            return;
        }
        let mut working = self.snapshot();
        mutator(&mut working);
        self.graph.batch(|| {
            let mut inner = self.inner.borrow_mut();
            inner.fields.retain(|key, _| working.contains_key(key));
            for (k, val) in working {
                if let Some(sig) = inner.fields.get(&k).cloned() {
                    sig.set(val);
                } else {
                    inner.fields.insert(k, self.graph.signal(val));
                }
            }
        });
        self.record_and_notify("$patch(fn)", PatchKind::PatchFunction);
    }

    /// Restores declared defaults by shallow assignment in one batch, preserving additional fields.
    ///
    /// Stores created by [`Self::new_with_state_factory`] invoke their factory before borrowing
    /// state or starting the batch. [`Self::new`] retains its fixed construction defaults.
    /// Existing field signals stay connected; nested values from the factory replace old values.
    ///
    /// # Panics
    /// Propagates any factory panic unchanged, before applying reset fields or notifying subscribers.
    pub fn reset(&self) {
        if self.is_disposed() {
            return;
        }
        let initial = if let Some(state_factory) = &self.state_factory {
            state_factory()
        } else {
            self.inner.borrow().initial.clone()
        };
        self.graph.batch(|| {
            let mut inner = self.inner.borrow_mut();
            for (k, val) in initial {
                if let Some(sig) = inner.fields.get(&k).cloned() {
                    sig.set(val);
                } else {
                    inner.fields.insert(k, self.graph.signal(val));
                }
            }
        });
        self.record_and_notify("$reset", PatchKind::PatchFunction);
    }

    /// 释放 store（Pinia `$dispose` 等价）。
    ///
    /// 释放后：
    /// - 所有字段信号被显式 `dispose`，依赖它们的 `Computed`/`Effect` 收到失效通知；
    /// - 订阅者、动作监听器与时间线全部清空；
    /// - 后续 `patch_*` / `reset` / 字段读写都是空操作，不再通知任何人。
    ///
    /// 这与 Pinia 的 `$dispose` 一致：store 实例仍然存在（`Rc` 持有者不会崩溃），
    /// 但它不再代表任何状态。重复调用是幂等的。
    pub fn dispose(&self) {
        let mut inner = self.inner.borrow_mut();
        if inner.disposed {
            return;
        }
        inner.disposed = true;
        for signal in inner.fields.values() {
            signal.dispose();
        }
        inner.fields.clear();
        inner.getters.clear();
        inner.subscribers.clear();
        inner.action_listeners.clear();
        inner.action_subscribers.clear();
        inner.stubs.clear();
        inner.timeline.clear();
    }

    /// 是否已被 `$dispose` 释放。
    #[must_use]
    pub fn is_disposed(&self) -> bool {
        self.inner.borrow().disposed
    }

    /// Registers a deduplicated `$subscribe` listener. When `detached == false` and `owner` is
    /// provided, disposing `owner` automatically unsubscribes the listener.
    pub fn subscribe(
        &self,
        flush: SubscribeFlush,
        detached: bool,
        owner: Option<&Owner>,
        callback: ReactiveStoreSubscriber,
    ) -> u64 {
        let mut inner = self.inner.borrow_mut();
        // 按 Rc 指针去重，避免同一回调被重复登记导致双倍通知。
        if let Some(existing) = inner
            .subscribers
            .iter()
            .find(|s| *s.active.borrow() && Rc::ptr_eq(&s.callback, &callback))
        {
            return existing.id;
        }
        let id = inner.next_sub_id;
        inner.next_sub_id = inner.next_sub_id.saturating_add(1);
        let active = Rc::new(RefCell::new(true));
        if !detached && let Some(scope) = owner {
            let flag = Rc::clone(&active);
            scope.on_cleanup(move || {
                *flag.borrow_mut() = false;
            });
        }
        inner.subscribers.push(SubscriberEntry {
            id,
            flush,
            active,
            callback,
        });
        id
    }

    /// Registers an `$onAction` lifecycle listener notified on `Before`, `After`, and `Error`.
    pub fn on_action(&self, listener: ActionLifecycleListener) {
        self.inner.borrow_mut().action_listeners.push(listener);
    }

    /// Registers a Pinia-style `$onAction` subscriber, deduplicated by callback identity.
    ///
    /// `None` is detached; otherwise the owner removes the subscriber on disposal. The
    /// returned function also removes it explicitly; dropping the function does not unsubscribe.
    /// Removal does not cancel hooks already registered for an in-flight invocation.
    pub fn subscribe_action(
        &self,
        owner: Option<&Owner>,
        subscriber: ActionSubscriber,
    ) -> impl Fn() + use<> {
        {
            let mut inner = self.inner.borrow_mut();
            if inner.action_subscriber_id(&subscriber).is_none() {
                let id = inner.next_action_subscriber_id;
                inner.next_action_subscriber_id = id.saturating_add(1);
                inner.action_subscribers.insert(id, Rc::clone(&subscriber));
            }
        }
        let store = Rc::downgrade(&self.inner);
        let callback = Rc::downgrade(&subscriber);
        let remove = move || {
            if let (Some(store), Some(callback)) = (store.upgrade(), callback.upgrade()) {
                let id = store.borrow().action_subscriber_id(&callback);
                if let Some(id) = id {
                    store.borrow_mut().action_subscribers.remove(&id);
                }
            }
        };
        if let Some(owner) = owner {
            owner.on_cleanup(remove.clone());
        }
        remove
    }

    /// Installs a testing double stub result for `action_name` (`stub_action`).
    pub fn stub_action(&self, action_name: impl Into<String>, result: Result<StoreValue, String>) {
        self.inner
            .borrow_mut()
            .stubs
            .insert(action_name.into(), result);
    }

    /// Clears all installed action stubs.
    pub fn clear_stubs(&self) {
        self.inner.borrow_mut().stubs.clear();
    }

    /// Executes `action_name` with full `Before` -> `After`/`Error` lifecycle hooks and devtools
    /// timeline recording. If stubbed via [`Self::stub_action`], returns the stub directly.
    ///
    /// # Errors
    /// Propagates the action's or stub's error message after notifying error hooks.
    pub fn run_action(
        &self,
        action_name: &str,
        body: impl FnOnce(&Self) -> Result<StoreValue, String>,
    ) -> Result<StoreValue, String> {
        self.run_action_with_args(action_name, &[], |store, _| body(store))
    }

    /// Executes a synchronous action and supplies its arguments to action subscribers.
    ///
    /// # Errors
    /// Propagates the action's or stub's error message after notifying error hooks.
    pub fn run_action_with_args(
        &self,
        action_name: &str,
        args: &[StoreValue],
        body: impl FnOnce(&Self, &[StoreValue]) -> Result<StoreValue, String>,
    ) -> Result<StoreValue, String> {
        let context = self.begin_action(action_name, args);
        let stub = self.inner.borrow().stubs.get(action_name).cloned();
        context.finish(stub.unwrap_or_else(|| body(self, args)))
    }

    /// Executes a future-backed action. It starts when first polled and notifies completion
    /// hooks when the future returns. Dropping a pending future does not notify those hooks.
    ///
    /// # Errors
    /// Propagates the action's or stub's error message after notifying error hooks.
    pub async fn run_action_async<'a, F>(
        &'a self,
        action_name: &str,
        args: &'a [StoreValue],
        body: impl FnOnce(&'a Self, &'a [StoreValue]) -> F,
    ) -> Result<StoreValue, String>
    where
        F: Future<Output = Result<StoreValue, String>>,
    {
        let context = self.begin_action(action_name, args);
        let stub = self.inner.borrow().stubs.get(action_name).cloned();
        let outcome = match stub {
            Some(result) => result,
            None => body(self, args).await,
        };
        context.finish(outcome)
    }

    fn begin_action<'a>(&'a self, name: &'a str, args: &'a [StoreValue]) -> ActionContext<'a> {
        self.emit_action_phase(name, ActionPhase::Before);
        let mut context = ActionContext {
            store: self,
            name,
            args,
            after: Vec::new(),
            on_error: Vec::new(),
        };
        // A live cursor, not a snapshot: JS Set visits new entries and skips removed ones.
        let mut cursor = 0;
        loop {
            let next = self
                .inner
                .borrow()
                .action_subscribers
                .range((Excluded(cursor), Unbounded))
                .next()
                .map(|(&id, callback)| (id, Rc::clone(callback)));
            let Some((id, callback)) = next else { break };
            cursor = id;
            callback(&mut context);
        }
        context
    }

    /// Applies a hot-module-replacement schema update: preserves existing live state keys while
    /// adding any new default fields introduced in `next_defaults`.
    pub fn hmr_accept(&self, next_defaults: BTreeMap<String, StoreValue>) {
        self.graph.batch(|| {
            let mut inner = self.inner.borrow_mut();
            for (k, v) in next_defaults {
                inner.initial.entry(k.clone()).or_insert_with(|| v.clone());
                inner
                    .fields
                    .entry(k)
                    .or_insert_with(|| self.graph.signal(v));
            }
        });
        #[cfg(feature = "logging")]
        apex::log::info!(
            target: "apex.app.store_v2",
            store = self.name.as_str(),
            "HMR schema accepted while preserving live state"
        );
    }

    /// 用服务端/持久化快照批量注水（SSR `hydrate` 语义），与现存字段做深度合并并通知订阅者。
    pub fn hydrate(&self, payload: BTreeMap<String, StoreValue>) {
        if self.is_disposed() {
            return;
        }
        self.patch_object(payload);
    }

    /// 导出当前所有字段的平面快照（SSR `dehydrate` / 状态持久化语义）。
    #[must_use]
    pub fn dehydrate(&self) -> BTreeMap<String, StoreValue> {
        self.snapshot()
    }

    /// Returns a snapshot of the devtools timeline entries recorded for this store.
    #[must_use]
    pub fn timeline(&self) -> Vec<StoreTimelineEntry> {
        self.inner.borrow().timeline.clone()
    }

    fn emit_action_phase(&self, action: &str, phase: ActionPhase) {
        let listeners = {
            let mut inner = self.inner.borrow_mut();
            let seq = inner.next_seq;
            inner.next_seq = inner.next_seq.saturating_add(1);
            inner.timeline.push(StoreTimelineEntry {
                seq,
                store_name: self.name.clone(),
                action: action.to_owned(),
                phase: Some(phase.clone()),
                patch_kind: None,
            });
            inner.action_listeners.clone()
        };
        for listener in listeners {
            listener(action, &phase);
        }
    }

    fn record_and_notify(&self, label: &str, kind: PatchKind) {
        let snap = self.snapshot();
        let (sync_cbs, post_cbs) = {
            let mut inner = self.inner.borrow_mut();
            inner.subscribers.retain(|s| *s.active.borrow());
            let seq = inner.next_seq;
            inner.next_seq = inner.next_seq.saturating_add(1);
            inner.timeline.push(StoreTimelineEntry {
                seq,
                store_name: self.name.clone(),
                action: label.to_owned(),
                phase: None,
                patch_kind: Some(kind),
            });
            let mut sync_cbs = Vec::new();
            let mut post_cbs = Vec::new();
            for sub in &inner.subscribers {
                match sub.flush {
                    SubscribeFlush::Sync => sync_cbs.push(Rc::clone(&sub.callback)),
                    SubscribeFlush::Post => post_cbs.push(Rc::clone(&sub.callback)),
                }
            }
            (sync_cbs, post_cbs)
        };
        // 同步订阅先触发，批量提交后订阅紧随其后，保证确定性顺序。
        for cb in sync_cbs {
            cb(kind, &snap);
        }
        for cb in post_cbs {
            cb(kind, &snap);
        }
        #[cfg(feature = "logging")]
        apex::log::debug!(
            target: "apex.app.store_v2",
            store = self.name.as_str(),
            label = label,
            patch_kind = ?kind,
            "store v2 mutation committed"
        );
    }
}

type LazyStoreFactory = Rc<dyn Fn() -> Rc<ReactiveStore>>;
type FallibleSetupFactory = Rc<dyn Fn() -> Result<Rc<ReactiveStore>, String>>;

/// Registry supporting lazy store factories guaranteed to run at most once on first access,
/// fallible Setup store initialization with zero half-initialized leakage, SSR hydrate/dehydrate,
/// explicit disposal, global reset, and aggregated devtools timeline inspection.
#[derive(Default)]
pub struct LazyStoreRegistry {
    factories: RefCell<BTreeMap<String, LazyStoreFactory>>,
    fallible_setups: RefCell<BTreeMap<String, FallibleSetupFactory>>,
    instances: RefCell<BTreeMap<String, Rc<ReactiveStore>>>,
}

impl LazyStoreRegistry {
    /// Creates an empty lazy store registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a lazy store factory under `id`. The factory is not invoked until [`Self::store`].
    pub fn define_lazy(
        &self,
        id: impl Into<String>,
        factory: impl Fn() -> Rc<ReactiveStore> + 'static,
    ) {
        self.factories
            .borrow_mut()
            .insert(id.into(), Rc::new(factory));
    }

    /// 注册可失败的 Setup Store 工厂：若首次初始化返回 `Err`，保证不在缓存中残留半成品实例，
    /// 允许修复外部前提后再次调用 [`Self::try_store`] 重试成功（Pinia Setup Store 错误安全语义）。
    pub fn define_setup_fallible(
        &self,
        id: impl Into<String>,
        setup: impl Fn() -> Result<Rc<ReactiveStore>, String> + 'static,
    ) {
        self.fallible_setups
            .borrow_mut()
            .insert(id.into(), Rc::new(setup));
    }

    /// Resolves store `id`, invoking its registered factory at most once on first access.
    #[must_use]
    pub fn store(&self, id: &str) -> Option<Rc<ReactiveStore>> {
        if let Some(existing) = self.instances.borrow().get(id) {
            return Some(Rc::clone(existing));
        }
        let factory = self.factories.borrow().get(id).cloned()?;
        let created = factory();
        self.instances
            .borrow_mut()
            .insert(id.to_owned(), Rc::clone(&created));
        Some(created)
    }

    /// 解析可失败的 Setup Store 或普通懒加载 Store；setup 失败时不写入 `instances`（零半成品残留）。
    ///
    /// # Errors
    /// 当 Setup Store 工厂返回 `Err(reason)` 时透传错误且不留下缓存实例。
    pub fn try_store(&self, id: &str) -> Result<Option<Rc<ReactiveStore>>, String> {
        if let Some(existing) = self.instances.borrow().get(id) {
            return Ok(Some(Rc::clone(existing)));
        }
        if let Some(setup) = self.fallible_setups.borrow().get(id).cloned() {
            let created = setup()?;
            self.instances
                .borrow_mut()
                .insert(id.to_owned(), Rc::clone(&created));
            return Ok(Some(created));
        }
        Ok(self.store(id))
    }

    /// 销毁并从注册表中移除指定 Store 实例（`$dispose` 共享根状态清理语义）。
    pub fn dispose_store(&self, id: &str) -> bool {
        if let Some(store) = self.instances.borrow_mut().remove(id) {
            store.dispose();
            return true;
        }
        false
    }

    /// 将多 Store SSR 根状态快照批量注水到注册表中对应的已注册 Store。
    pub fn hydrate_all(&self, root_state: BTreeMap<String, BTreeMap<String, StoreValue>>) {
        for (id, payload) in root_state {
            if let Ok(Some(store)) = self.try_store(&id) {
                store.hydrate(payload);
            }
        }
    }

    /// 导出注册表中所有已初始化 Store 的共享根状态快照（SSR `dehydrate`）。
    #[must_use]
    pub fn dehydrate_all(&self) -> BTreeMap<String, BTreeMap<String, StoreValue>> {
        self.instances
            .borrow()
            .iter()
            .map(|(id, store)| (id.clone(), store.dehydrate()))
            .collect()
    }

    /// Returns whether store `id` has already been instantiated.
    #[must_use]
    pub fn is_initialized(&self, id: &str) -> bool {
        self.instances.borrow().contains_key(id)
    }

    /// Restores declared defaults on every instantiated store.
    pub fn reset_all(&self) {
        let stores: Vec<_> = self.instances.borrow().values().cloned().collect();
        for store in stores {
            store.reset();
        }
    }

    /// Collects devtools timeline entries across all initialized stores.
    #[must_use]
    pub fn timeline_snapshot(&self) -> Vec<StoreTimelineEntry> {
        self.instances
            .borrow()
            .values()
            .flat_map(|s| s.timeline())
            .collect()
    }
}

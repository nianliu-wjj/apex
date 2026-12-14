# apex-reactive

单线程响应式图（`Signal` / `Computed` / `Effect`），外加多来源属性级联、双向绑定、跨线程队列与有效性图。

## 模块作用

- **职责**：为保留式 UI 提供“状态变更 → 依赖追踪 → 调度刷新”的运行时。`Reactive` 持有 UI 线程内的依赖图，`Owner` 提供层级化生命周期作用域；`cascade` 模块解决多来源属性竞争、两个 Signal 的双向同步、后台线程安全回抛事件、跨边界对象销毁的有效性。
- **边界**：图是 `Rc<Shared>`，**不跨线程**——`Signal` / `Computed` / `Effect` 均为 `!Send`，只在 UI 线程读写。仅 `cascade` 中显式设计的 `QueuedSender`、`CrossThreadDestroyHandle` 与无内部共享状态的 `ValueStore` 可跨线程传递。
- **依赖**：`slotmap`（节点代际键）、`thiserror`（`ReactiveError` / `ValidityError`）、`apex-macros`（`Flush` 的 `Getter`/`Setter`/`AllArgsConstructor`）。
- **被依赖面**：`apex-components`（组件运行时、表单、Jalium 属性级联）、`apex-runtime`（宿主帧循环）、`apex-app`（store / pinia 状态）、`apex-test`。

## 已实现功能

### 核心图（`reactive.rs` + `graph.rs`）

- `Reactive::signal(value)`；`signal_owned(owner, value)` 在 owner 清理时自动 `dispose`；`owns_signal(&signal)` 只做弱引用指针比较与释放判定，不建依赖边。
- `Reactive::computed(read)` / `try_computed(read -> Result<T, ReactiveError>)`：惰性 `Computed<T>`，首次读取求值，依赖变化后下次读取重算。
- `effect(owner, cb)` / `effect_at(owner, priority, cb)` / `effect_with_depth(owner, priority, depth, cb)`：注册受 owner 管理的 `Effect`；同批重复失效合并为一次；同优先级内 `depth` 小者先跑。
- `batch(f)`：聚合写入，批内 `flush` 被推迟；支持嵌套并恢复上一次 batching 状态。`flush(budget)` / `flush_until(budget, should_continue)` / `flush_with_budget(max_callbacks, time_budget)`：有界、防重入、按 `(EffectPriority, depth, ticket)` 出队；返回 `Flush`（`ran()` 为执行数、`is_pending()` 表示仍有排队）。`has_pending()` 查询是否有排队效果。
- `EffectPriority`：`Input` > `Normal`（默认）> `Idle`；派生 `Ord` 使 `Input` 排最小，配合 `BTreeMap::pop_first()` 先执行。`ReactiveError`：`Closed`、`Cycle`，`#[non_exhaustive]`。

### 新增原语（2026-12-14）

- **`untrack(f)`**：在作用域内读取信号不建立依赖边；支持嵌套，内层退出后外层仍抑制。用于 effect 中的记录/上报型读取。
- **`Trigger`**（Floem 对标）：只通知变更、不携带值。`track()` 在 effect 内订阅，`notify()` 使读者失效；多次 `notify` 在 flush 前合并为一次重跑。
- **`SyncSignal` / `SyncUpdater`**（Floem 对标）：图仍然是单线程的，写端是 `Send + Sync`，可跨线程 `set`；UI 线程调用 `sync()` 才写入响应式信号。只保留最新值、写入相同值不触发下游重算。
- **`Resource` / `ResourceState`**（Floem 对标）：`Loading`（带 `reloading` 标记）/`Ready`/`Failed` 三态 + 代际号。连续加载时旧请求晚到会被 `settle` 的代际校验丢弃；`apex-runtime::ViewHost::resource` 已把它接到后台线程。

### 值句柄与所有权（`reactive.rs` / `owner.rs`）

- `Signal<T>`：`with` / `try_with`（无需 `T: Clone`，读前释放内部借用，回调内可重入 `replace`/`dispose`）；`get` / `try_get` / `set`（仅值变化才失效）/ `update` / `replace`（无条件失效）/ `dispose`（幂等）。
- `Computed<T>::get() -> Result<T, ReactiveError>`：读时先 `track`，再判断 dirty/evaluating，求值期间被重入即返回 `Cycle`。`Effect::cancel()`：幂等摘除依赖并移除待执行队列项。
- `Owner`：`default()` 根作用域；`child()` 可独立销毁子作用域（父已销毁则子立即进入销毁态）；`on_cleanup(cb)`（已销毁则立即执行）；`dispose()` 先逆序递归销毁子作用域，再逆序执行本作用域清理；`Drop` 等价 `dispose`。

### 级联与跨线程桥（`cascade.rs`）

- `ValuePriority`：`Default(0) < Theme(1) < Style(2) < Binding(3) < Local(4) < Animation(5)`。`ValueStore<T>`：`new(default)`、`set(priority, value, frame_id) -> ValueEntryId`、`remove(id)`、`clear_frame(frame_id)`、`clear_priority(priority)`、`effective() -> &T`（高优先级胜出，同级取最新插入，无条目回退默认值）。
- `link_two_way(graph, owner, left, right) -> TwoWayHandle`：两个 effect 互写，`Rc<Cell<bool>>` 防循环；`disconnect()` 或 owner 销毁即断开。
- `QueuedChannel<T>`：`new()` / `default()`、`sender() -> QueuedSender<T>`（`T: Send` 时可跨线程）、`subscribe(listener) -> QueuedSubscription<T>`（Drop 自动退订）、`drain_on_ui_thread() -> usize`（只投递进入时的快照，嵌套 drain 返回 0）、`subscriber_count()`。
- `ValidityGraph`：`new()`、`create_owned(parent)` / `create_borrowed(parent)`（父已失效则新节点出生即失效）、`has_ownership(id)`、`check_valid(id)`、`invalidate(id)`（栈式级联）、`cross_thread_destroy_handle()` / `drain_deferred_destroys()`。

## 实现原理

```mermaid
classDiagram
    direction TB
    class Reactive {
      +signal(T) Signal~T~
      +computed(Fn) Computed~T~
      +effect(owner, cb) Effect
      +batch(f)
      +flush(budget) Flush
    }
    class Shared {
      graph: RefCell~Graph~
      batching: Cell~bool~
      flushing: Cell~bool~
    }
    class Graph {
      nodes: SlotMap~Id, Node~
      effects: BTreeMap~key, Id~
    }
    class Node {
      dirty: bool
      evaluating: bool
      depth: usize
      inputs: BTreeSet
      readers: BTreeSet
      effect: Option
    }
    class Owner { scope: Rc~Scope~ }
    Reactive --> Shared
    Shared --> Graph
    Graph --> Node
    Signal --> Shared : Weak link
    Computed --> Shared : Weak link
    Owner --> Owner : child
```

1. **读写分离的依赖追踪**：`Signal::with` 先 `snapshot()` 克隆 `Rc<T>` 再释放借用，然后才 `track` 并调用用户回调——回调内可再次 `replace`/`dispose` 而不触发 `RefCell` 重入 panic。

```rust
// crates/apex-reactive/src/reactive.rs
pub fn try_with<R>(&self, read: impl FnOnce(Option<&T>) -> R) -> R {
    let value = self.snapshot();
    if value.is_some()
        && let Some(shared) = self.0.link.shared.upgrade()
    {
        shared.track(self.0.link.id);
    }
    read(value.as_deref())
}
```

2. **求值期间依赖边重建**：`begin()` 取走旧 `inputs` 并断开反向边，再把节点压入 `active` 栈；求值期间的每次读取重新建边，天然支持条件分支切换依赖。若求值中途 panic，`Evaluation::drop` 会把非 effect 节点重新标脏。

3. **按 `(priority, depth, ticket)` 调度**：effect 入队写 `pending: Option<key>`；`BTreeMap::pop_first()` 取 Ord 最小键，于是 Input 档先于 Normal、Normal 先于 Idle，同档内 depth 小者（父 effect）先执行，再按 ticket 保持 FIFO；`pending.is_none()` 实现同批合并。

```rust
// crates/apex-reactive/src/graph.rs
let key = (*priority, node.depth, self.ticket);
self.ticket = self.ticket.wrapping_add(1);
node.pending = Some(key);
self.effects.insert(key, id);
```

4. **防重入刷新**：`flush_until` 以 `flushing.replace(true)` 抢占；内层 flush 直接返回 `ran = 0`，把剩余工作留给外层，`Flush::is_pending()` 仍准确。

5. **双向绑定防环**：`link_two_way` 的两个 effect 共享 `Rc<Cell<bool>>` signalling 标志，写端先置位，对端 effect 见置位即返回；它同时依赖 `Signal::set` 的 `PartialEq` 短路。

6. **`ValueStore` 无覆盖回退**：所有写入按 `(priority, entry_id)` 线性扫描取最大者，删除/整帧清除后自然回落到次高优先级，无需重放历史。

## 使用方式

```rust
use apex_reactive::{EffectPriority, Owner, Reactive, ValuePriority, ValueStore};

fn main() {
    let graph = Reactive::default();
    let owner = Owner::default();
    let count = graph.signal(0_i32);
    let doubled = graph.computed({
        let count = count.clone();
        move || count.get() * 2
    });

    // depth 更小的父效应先于子效应执行。
    let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    graph.effect_with_depth(&owner, EffectPriority::Normal, 1, {
        let count = count.clone();
        move || { let _ = count.get(); }
    });
    graph.effect_with_depth(&owner, EffectPriority::Normal, 3, {
        let doubled = doubled.clone();
        let seen = std::rc::Rc::clone(&seen);
        move || {
            if let Ok(value) = doubled.get() {
                seen.borrow_mut().push(value);
            }
        }
    });

    let _ = graph.flush(16);
    graph.batch(|| { count.set(1); count.set(5); });
    assert_eq!(*graph.flush(16).ran(), 2);
    assert_eq!(doubled.get(), Ok(10));
    assert_eq!(&*seen.borrow(), &[0, 10]);

    // 多来源级联：Animation 覆盖 Theme，整帧清除后回退。
    let mut store = ValueStore::new(String::from("default"));
    let _theme = store.set(ValuePriority::Theme, String::from("theme"), 1);
    let _anim = store.set(ValuePriority::Animation, String::from("anim"), 2);
    assert_eq!(store.effective(), "anim");
    store.clear_frame(2);
    assert_eq!(store.effective(), "theme");

    owner.dispose();
    assert!(!graph.has_pending());
}
```

## 测试与校验

```sh
cargo test -p apex-reactive --all-targets
cargo clippy -p apex-reactive --all-targets -- -D warnings
```

测试覆盖：`tests/graph.rs`（分支切换重连依赖、菱形 computed 单次求值、优先级+FIFO+有界刷新、循环错误恢复、时间预算跨帧续跑）、`tests/lifecycle.rs`（owner 销毁后不再调度、图析构返回 `Closed`）、`tests/scoped_signal.rs`（非 Clone 值、回调内重入、owner 释放值）、`tests/owner.rs`（子作用域逆序销毁、清理中注册清理）、`tests/cascade_and_bridges.rs`（`ValueStore` 逐级回退、双向绑定断开、通道投递与嵌套 drain、有效性级联、depth 排序）。

**已知限制**：`Reactive`、`Signal`、`Computed`、`Effect` 都不能跨线程；`Signal::get` 在已释放（显式或 owner 销毁）后 panic，需降级时用 `try_get`；`Computed` 惰性求值，写入后不主动重算，只有下一次 `get` 才更新；持续高优先级工作可能让 `Idle` effect 长期得不到执行（有界 flush 只把剩余工作留给下一帧，不保证公平）；`link_two_way` 依赖 `PartialEq`，NaN 值之间的写入仍会传播。

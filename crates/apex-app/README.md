# apex-app

Apex 应用层框架与扩展生态层：提供受守卫保护的路由导航（`Navigator` / `RouterV2`）、直接基于 `apex-reactive` 的状态库（`Store` / `ReactiveStore`）、类型化事件总线（`AppBus`）、统一命令注册表（`CommandRegistry`）、多窗口多标签工作区（`WorkspaceManager`）、运行时国际化与 RTL（`I18n`）、原子且可认证加密的设置持久化（`SettingsStore`）、二进制 IPC 帧、文档崩溃恢复（`DocumentHost`）、单实例交接、最小权限插件宿主（`PluginHost`）以及宿主驱动抽象（`HostDriver`）。

## 模块作用

- **定位**：位于 `apex-components`（控件与 `Ui` 树）之上、具体应用（`markdown_studio` / `ops_console` 等）之下的一层。它不绘制像素，只负责「应用骨架」：路由、状态、事件、命令、窗口、文案、配置、进程边界与插件边界。
- **依赖**：`apex-reactive`（唯一响应式图）、`apex-runtime`（`ViewHost` / `HeadlessWindow`）、`chacha20poly1305`（设置加密）、`indexmap`（有序查询串）；可选 `logging`（`apex-log` 打点）与 `i18n-fluent`（Fluent 目录）。
- **边界**：`Navigator` / `RouterV2` 是内存路由，不做 URL 栏或浏览器 History 集成；`PluginHost` 只做能力 ACL，不负责动态库加载；`HostDriver` 用 `HeadlessWindow` 证明「不拥有 OS 事件循环也能驱动」，真实平台适配器在各自 crate。

## 实现原理

### 1. `Navigator`：带评分的记录树匹配与守卫管线

`NavNode` 组成记录树，`find_route` 深度优先遍历全部节点，`match_route` 逐段比较并产出权重向量：通配 `*rest` 记 `0`、参数 `:name` 记 `1`、静态字面量记 `2`，末尾再补 `3`（精确收尾优先于空余段通配）。只有 `score > best` 才替换候选，因此平局保留声明顺序，`Vec<u8>` 的字典序实现「静态 > 参数 > 通配」的逐段优先。

```mermaid
flowchart TD
    A["begin_navigation 产生 NavToken{gen}"] --> B{"token.gen == self.generation ?"}
    B -->|否| S["Superseded（RouterV2 为 Cancelled）"]
    B -->|是| C["find_route 全树 DFS<br/>静态=2 参数=1 通配=0 收尾=3"]
    C --> D{"命中记录?"}
    D -->|否| X["Abort unknown route / MatcherNotFound"]
    D -->|是| E["按注册顺序串行执行 guards"]
    E --> F{"GuardOutcome"}
    F -->|Continue| G["history.truncate(cursor+1)<br/>push(snapshot)"]
    F -->|Abort| X
    F -->|Redirect| H["hop += 1，上限 8"]
    H --> C
```

- **相对子路径**：子节点路径不以 `/` 开头时拼到父模式后（`find_route` 中的 `chain.last()`）；`resolve_path` 先查静态 redirect 表，再查记录级 alias，最后走评分匹配。
- **路径捕获优先**：`resolve()` 在合并显式 `NavTarget::params` 时用 `or_insert_with`，同名参数以路径捕获为准。
- **代际取消**：`begin_navigation` 对 `generation` 做 `saturating_add`；`navigate_with_token` 首行比较代际，旧 `NavToken` 直接得到 `Superseded`。守卫返回 `Redirect` 会重入匹配循环，8 跳后 `Abort("redirect loop exceeded 8 hops")`，避免活锁。
- **历史语义**：`back()` 先跑守卫再移动游标，`forward()` 只移动游标不跑守卫；两端分别返回 `Abort("at start of history")` / `Abort("at end of history")`。`restore_routes` 过滤掉无法解析的路径，只有非空结果才替换历史。

### 2. `RouterV2`：动态注册的身份稳定性

`RouterV2` 把记录扁平化为 `IndexedRecord`（`id` + 父索引 + 全路径），把每个记录与其别名编译成 `CompiledMatcher`（`PathPattern` + 段权重 `score`），按分数降序存放，`find_match` 取第一个能 `capture_params` 的匹配器。`specificity` 的段权重为：通配 `1`（命中即收尾）、受限参数 `3`、普通参数 `2`、静态 `4`，记录末尾再补 `5` 作为匹配完整性的加分；`priority` 再把每段乘 `4` 并叠加大小写与 strict 奖励，因此「静态 > 受限参数 > 普通参数 > 通配」且更长的匹配整体占优。

`add_route` / `add_child_route` 返回 `RouteRegistration { owner: Rc<()>, record_id }`：句柄的 `owner` 是路由器私有的 `Rc<()>`，`remove_registration` 先 `Rc::ptr_eq` 校验归属，再按 `record_id` 删除。因此旧句柄不会误删后来注册的同名记录，跨路由器句柄与外已删除句柄都是无害的 `false`。`register` 先做完整校验（根路径必须以 `/` 开头、子路由不得复用祖先名字、id 容量），校验失败直接返回且不改动记录表；校验通过后才移除同名旧记录。`begin_navigation` 只递增一个 `u64`，是 O(1)。

### 3. `ReactiveStore`：不引入第二套响应式

`ReactiveStore` 的每个字段都是一个 `apex_reactive::Signal<StoreValue>`，`patch_object` / `patch_fn` / `reset` 全部包在 `graph.batch(...)` 中提交，只在批末调用一次 `record_and_notify`。`StoreValue::deep_merge` 只对 `Map + Map` 递归合并，`List` / `Set` / 标量整体替换（对齐 Pinia 语义）。订阅者分 `SubscribeFlush::Sync` 与 `Post`，`record_and_notify` 先调用全部 Sync 回调、再调用全部 Post 回调，顺序确定；owner 作用域释放后由 `active` 标志惰性剔除。`new_with_state_factory` 把工厂存为 `StateFactory`：首次无快照时调用，之后每次 `reset` 再调用；工厂在借用 `StoreInner` 与开启 batch 之前执行，因此工厂内可安全读写既有 store，panic 原样传播。`LazyStoreRegistry` 用 `RefCell<BTreeMap>` 保证工厂最多执行一次。

### 4. `AppBus`：类型化分发 + RAII 退订

`AppBus<E, K>` 共享一个 `Rc<RefCell<BusInner>>`，监听器带自增 `id` 与 `ListenerKind::{Ordinary, Tagged, Observer}`。`emit` 先在借用内克隆出（普通监听 + 命中标签的监听）再追加全部观察者，随后释放借用逐个调用，因此回调中可以安全地 `clear` / 退订 / 再订阅（下一次 emit 才生效）。每个回调包在 `catch_unwind` 里，错误与 panic 都被收集为 `Vec<String>` 并累加 `error_count`，兄弟监听器不受影响。`Subscription` 只持有 `Weak`，bus 被 drop 后经 `upgrade` 失败自动成为 no-op；`subscribe_owned` 则把句柄挂到 `apex_reactive::Owner::on_cleanup`。

### 5. `SettingsStore`：原子写与 ChaCha20-Poly1305

明文格式是行式 `key=value`（`\` 与换行转义），首行 `__schema_version=<n>`。`flush` / `save_encrypted` 都走 `write_atomic`：先 `create_dir_all` 父目录，写入同目录的 `path.with_extension("tmp")`，再 `fs::rename` 覆盖目标——同文件系统内的 rename 是原子的，读者不会看到半截文件。`open_strict` 只读不写：缺失分隔符、空 key、未知 key（`deny_unknown_fields` 语义）、非法版本号都立即报错并保持磁盘文件原样；`migrate` 只允许向上迁移，版本过新直接拒绝。加密路径的密文布局为 `APEXS1`（6B 魔数）+ 12B `Nonce::generate()` 随机 nonce + AEAD 密文（含 Poly1305 标签），随后仍以原子写落盘；密钥由调用方从钥匙串/环境变量提供，crate 内不生成、不记录、不持久化密钥。

### 6. IPC 帧协议

```text
+--------+------+---------+------------------+
| u32 LE | u8   | u64 LE  | payload (len)    |
| length | tag  | req_id  | opaque bytes     |
+--------+------+---------+------------------+
```

固定 13 字节头。`write_frame` 先检查 `payload.len() > MAX_FRAME`（64 MiB）并转 `u32`，再依次 `write_all` 四段并 `flush`；`read_frame_capped` 读满 13 字节头后，用 `max_frame.min(MAX_FRAME)` 校验声明长度，**在分配 `vec![0u8; len]` 之前**拒绝超限帧，避免恶意 worker 触发主进程 OOM。`req_id == UNASKED (0)` 表示 worker 主动推送；`IpcStatus` 占用 tag 1/2/3（`Ok` / `Stale` / `Nothing`），UI 可静默忽略后两者；`check_reply` 要求请求与回复 id 严格相等，不匹配即判定协议失步，调用方应重启 worker。`StderrRelay` 是容量至少为 1 的 `VecDeque` 环形缓冲。

```mermaid
flowchart LR
    A["payload"] --> B["write_frame 写 13B 头 + payload + flush"]
    B --> C["read_frame_capped 读满 13B 头"]
    C --> D{"声明长度未超过 min(max_frame, MAX_FRAME)?"}
    D -->|否| E["InvalidData，分配前拒绝"]
    D -->|是| F["分配 len 字节 + read_exact"]
    F --> G["IpcFrame tag / req_id / payload"]
    G --> H["check_reply 严格配对"]
```

### 7. `PluginHost`：默认拒绝与事务回滚

安装时传入的 `capabilities` 被收进 `BTreeSet<PluginCapability>`，`PluginContext::require` 只认集合内的能力，未声明即 `PermissionDenied`。`install` 在调用插件前记录 themes / languages / inspector_panels 三个向量的长度，`install` 返回错误时 `truncate` 回检查点，因此失败的插件不会留下半截贡献；重复 id 在调用插件前就被 `AlreadyInstalled` 拒绝。

### 8. 其余子系统

`WorkspaceManager` 用两张 `BTreeMap` 分离窗口与常驻标签，`close_tab(dirty && !force)` 返回包含标签标题的 `Err` 字符串以保护未保存修改；`I18n` 以 active → fallback → 原 key 的顺序回退，`tr_display` / `tr_interpolated` / `plural` 在 RTL 下前置 `U+200F`；`SavedLayout` 用严格 preorder 文本（`%` 转义）序列化分屏树，`prune_missing` 剪掉目录已失效的 pane 并折叠单子节点；`RecoveryStore` 用 FNV-1a 哈希 `doc_id` 生成文件名，`u32 LE 头长 + v1 元数据 + payload`，同样 tmp + rename；`SingleInstanceGate` 用 `create_new` 锁文件区分主/次实例，次实例把启动路径经 `.tmp` → `.handoff` rename 交接；`HostDriver::tick` 在 `Suspend` 期间返回 `rendered=false`，用软件像素缓冲证明宿主驱动模型可行。

## 功能清单

- **路由**：嵌套记录树、静态/参数/通配评分、alias、静态 redirect、命名视图、守卫（含重定向与 8 跳上限）、`NavToken` 代际取消、前进/后退/历史恢复、`routes_version` 失效计数。
- **路由 v2**：`PathPattern` 段约束（数字、字母数字、slug、枚举）、`Query` 重复键与无值键、`strict` / `sensitive` 全局与记录级覆盖、`OutletContext` 嵌套、meta 祖先到子级合并、props 投影、loader、惰性组件缓存、静态/命名/函数式 redirect、`NavigationFailureKind` 结构化失败、`aria-current` 链接状态、滚动位置与 hash 锚点恢复、动态注册句柄。
- **状态**：`Store` / `StoreRegistry`（Signal 门面 + selector + 插件钩子）、`ReactiveStore`（`patch_object` / `patch_fn` / `reset` / `store_to_refs` / `$subscribe` / `$onAction` / `run_action_async` / `stub_action` / HMR 保留 / timeline）、`LazyStoreRegistry`。
- **事件**：`AppBus`（普通 + 标签 + 观察者、panic/错误隔离、RAII 退订）、`WildcardBus`（`BusEvent::Typed/Any`、有界队列与 `DropOldest/DropNewest` 背压计账）、`Mitt`（mitt 风格同步顺序派发）。
- **命令**：`CommandEntry` 单一数据源、同上下文快捷键冲突检测、`rebind` 热改键、`search` 模糊检索、`execute`。
- **窗口/文案/配置**：`WorkspaceManager`；`I18n`（复数、插值、目录 parity 校验、`tr_strict`、数字分组、RTL 保护）与可选 `FluentI18n`；`SettingsStore`（严格 schema、迁移、原子写、加密）。
- **进程与恢复**：IPC 帧与 stderr 中继、`SingleInstanceGate` / `StartupFlags`（`APEX_SMOKE` / `APEX_STALLS` / `APEX_FRAMES` / `APEX_REVEAL_BUDGET_MS`）、`SavedLayout` / `RecoveryStore` / `DocumentEngine` / `DocumentHost` / `DocumentRisk`。
- **扩展与宿主**：`PluginHost` 能力 ACL、`HostDriver`（`WebCanvas` / `IosMetal` / `AndroidSurface` / `EmbeddedSoftware`）、移动触摸与安全区、`WebRunner` / `PageBridge` 契约、`shell_ext`（RBAC 路由、TabStrip、PreferencesCenter、`LockedSettingsFile`、`StreamingRpcChannel`、`NamespacedI18n`）。

## 使用方式

```rust
use apex_app::{RouteRecord, RouterV2};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut router = RouterV2::new(
        vec![
            RouteRecord::new("/", "Home").with_name("home"),
            RouteRecord::new("/workspace", "Workspace").with_name("workspace"),
        ],
        "/",
    );
    // 动态注册子路由：未知父名字按根注册，根路径须以 '/' 开头。
    let registration = router.add_child_route(
        "workspace",
        RouteRecord::new("settings", "Settings").with_name("settings"),
    )?;
    let state = router.navigate("/workspace/settings")?;
    assert_eq!(state.matched().len(), 2);
    assert_eq!(state.matched()[1].name(), Some("settings"));
    assert!(router.has_route("settings"));
    // 句柄只能用一次：删除后再次调用是无害的 false。
    assert!(router.remove_registration(&registration));
    assert!(!router.remove_registration(&registration));
    Ok(())
}
```

```rust
use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;

use apex_app::{ReactiveStore, StoreValue};
use apex_reactive::Reactive;

fn main() {
    let calls = Rc::new(Cell::new(0_i64));
    let factory_calls = Rc::clone(&calls);
    // 第三个参数为 Some(initial_state) 时首次直接使用快照，但 reset 仍会重跑工厂。
    let store = ReactiveStore::new_with_state_factory(
        Reactive::default(),
        "counter",
        None,
        move || {
            let next = factory_calls.get() + 1;
            factory_calls.set(next);
            BTreeMap::from([("count".into(), StoreValue::Int(next))])
        },
    );
    // 对象补丁只通知一次；额外字段在 reset 时保留（reset 是浅赋值）。
    store.patch_object(BTreeMap::from([("extra".into(), StoreValue::Int(9))]));
    store.reset();
    assert_eq!(store.field("count"), Some(StoreValue::Int(2)));
    assert_eq!(store.field("extra"), Some(StoreValue::Int(9)));
}
```

```rust
use std::cell::Cell;
use std::rc::Rc;

use apex_app::{AppBus, BusHandler};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Event {
    Saved(u32),
    Closed,
}

fn main() {
    let bus = AppBus::with_tag(|event: &Event| matches!(*event, Event::Saved(_)));
    let total = Rc::new(Cell::new(0_u32));
    let sink = Rc::clone(&total);
    let handler: BusHandler<Event> = Rc::new(move |event| {
        if let Event::Saved(n) = *event {
            // AppBus 会隔离单个监听器返回的错误，这里无需短路。
            sink.set(sink.get() + n);
        }
        Ok(())
    });
    // Subscription 在 drop 时自动退订；观察者在普通监听之后触发。
    let _subscription = bus.subscribe_tag(true, handler);
    let _observer = bus.observe(|_| Ok(()));
    assert!(bus.emit(&Event::Saved(3)).is_empty());
    assert!(bus.emit(&Event::Closed).is_empty()); // 标签未命中，仅观察者收到
    assert_eq!((total.get(), bus.error_count()), (3, 0));
}
```

真实应用与冒烟示例：

```sh
cargo run -p apex-app --example markdown_studio -- --headless
cargo run -p apex-app --example markdown_studio -- --software
cargo run -p apex-app --example ops_console -- --headless
cargo run -p apex-app --example ops_console -- --software
cargo run -p apex-app --example markdown_viewer -- --headless
cargo run -p apex-app --example notes -- --headless
cargo run -p apex-app --example settings_panel -- --headless
```

## 测试验证

```sh
cargo test -p apex-app --all-targets --all-features
cargo test -p apex-app --all-features --test navigator_cases --test bus_cases --test ipc_cases
cargo test --locked -p apex-app --all-features --test vue_router_dynamic --test vue_router_matching
cargo clippy -p apex-app --all-targets --all-features -- -D warnings
```

2026-12-11 Windows 实测：apex-app 全目标/全功能 **78 通过、0 失败、1 忽略**；忽略的是 `tests/router_link_perf.rs` 中的本机计时探针 `nested_alias_link_resolution`。记录见 [`evidence/parity/pinia/state-factory-checks/verification.json`](../../evidence/parity/pinia/state-factory-checks/verification.json)。

## 已知边界

- `PluginHost` 的回滚只覆盖 themes / languages / inspector_panels 三个贡献表；插件在 `install` 内已登记进 `CommandRegistry` 的命令不会被撤回（`CommandRegistry` 也不提供注销 API），`uninstall` 只调用插件自身的清理钩子。
- `Navigator` / `RouterV2` 均不与浏览器 History 或 URL 栏对接，`restore_routes` 仅恢复内存栈。
- `SettingsStore` 的映射表固定 `String -> String`，类型化配置需上层自行编解码；`save_encrypted` 的密钥管理完全在调用方。
- `HostDriver` 与移动/Web 桥接层是平台无关契约和软件像素验证，不含真实的 `CADisplayLink` / `Choreographer` / `requestAnimationFrame` 绑定。

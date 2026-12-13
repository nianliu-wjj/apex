# apex-log

零外部依赖的结构化日志、Span 调用链追踪与可观测性底座，可脱离 Apex UI 框架改名复用到任意 Rust 项目。

## 模块作用

- **职责**：提供分级日志宏、层次化 Span、静态 Callsite 缓存、可插拔 Sink、目标前缀过滤与隐私脱敏，为帧循环、渲染、平台层提供统一诊断通道。
- **边界**：`[dependencies]` 为空，不引入第三方 crate；不做日志轮转、远程上报或加密，只负责“采集 + 格式化 + 投递到 Sink”。
- **被依赖面**：`apex-runtime`、`apex-render`、`apex-platform`、`apex-components`、`apex-cli`、`apex-test` 等十余个 crate；`apex-macros` 的 `#[business_template]` 默认以 `apex_log` 路径注入日志，也可用 `logger = ...` 换成其他兼容 crate。
- **安全约束**：工作区 lint 为 `unsafe_code = "forbid"`、`missing_docs = "deny"`、`expect_used = "deny"`，因此锁中毒路径全部降级处理而非 `unwrap`。

## 已实现功能

### 级别与配置（`level.rs` / `config.rs`）

- `Level`：`Off / Error / Warn / Info / Debug / Trace`（`#[repr(u8)]` 0–5），实现 `Display`、`FromStr`（接受 `warn`/`warning`，大小写不敏感）、`as_u8()`、`from_u8()`（非法值钳到 `Off`）、`as_str()` 与内部 `ansi_color()`。
- `STATIC_MAX_LEVEL`：由 `max_level_*` / `release_max_level_*` feature 决定，遵循 Cargo feature 可加性——多个 feature 同时开启时取最宽松者。
- `Config`：`new()`（默认 `Warn`/`Text`/无色/不记录 Span 关闭）、`from_env()`、`from_env_with_prefix(prefix)`、`apply_directive_list()`、`with_level/with_format/with_template/with_color/with_spans/with_target_filter`、各字段 getter、`max_effective_level()`、`effective_level_for(target)`。
- `Format`：`Text` / `Json`，`FromStr` 同时接受 `compact` 别名。`TargetRule`：`new`、`target_prefix()`、`level()`、`matches()`——按 `.` 或 `::` 边界匹配（`apex` 匹配 `apex.ui` 与 `apex::ui`，不匹配 `apexui`）。
- 环境变量：`<prefix>`、`<prefix>_FORMAT`、`<prefix>_SPANS`、`<prefix>_COLOR`；布尔值接受 `1/true/yes/on`。

### 记录、Callsite 与调度（`record.rs` / `callsite.rs` / `runtime.rs`）

- `FieldValue`：`Signed/Unsigned/Float/Bool/Str/Display/Debug` 七种（后两者惰性求值）；`Field::new`；`Record::new` 与 `timestamp_ms/level/target/message/fields/span_path/trace_id/file/line` 访问器；`redact(&str) -> Redacted` 只保留字节长度与 FNV-1a 指纹。
- `Callsite::new(level, target, file, line)` + `is_enabled()`：先做编译期上限与全局原子上限快速判定，再按 `filter_epoch` 校验 `Interest::{Unknown, Never, Always}` 缓存；配置变更时 epoch 自增使缓存整体失效。
- `init` / `init_from_env` / `init_from_env_with_prefix` / `init_with_sink`、`set_max_level`、`enabled`、`enabled_for`、`flush`、`dispatch_record`、`sink_error_count`；重复初始化返回 `LogError::AlreadyInitialized` 且不破坏已有全局状态。
- `with_scoped_sink(config, sink, f)`：线程本地覆盖全局 Sink 与配置，退出时恢复，供单元测试与 headless 断言使用。

### Span 与宏（`span.rs` / `macros.rs`）

- `Span::new(level, name, target, file, line)`：继承当前线程 `trace_id`，否则 `next_trace_id()` 分配；级别被禁用时返回零分配 no-op Span。`Span::with_trace_id(...)` 显式延续工作线程的 trace。
- `with_field(key, value)`、`fields()`、`name/target/level/trace_id/is_enabled`、`enter() -> SpanGuard`；`SpanGuard` Drop 时弹出线程本地栈，启用 `spans` 时派发 `span.close` 事件并附带 `span_name`、`time.busy_us` 与用户字段。`current_trace_id()`、`current_span_path()`（`parent>child`）。
- `log!` / `error!` / `warn!` / `info!` / `debug!` / `trace!`：支持 `target: "..."`；字段语法 `key = expr`（Debug）、`key = ?expr`（Debug）、`key = %expr`（Display）。宏在展开点声明 `static Callsite`，只有静态级别与运行时检查都通过才求值 `format_args!` 与字段参数。
- `span!(Level::Info, "name", k = v, ...)` 与 `span!(level, "name", trace_id = id)`。

### Sink（`sink.rs`）

- `Sink` trait：`write(&Record)` / `flush()`，契约要求 I/O 失败不 panic。
- `StderrSink`：8 KiB `BufWriter` + 线程本地格式化缓冲；写失败累计 `error_count()` 且只提示一次。
- `TestSink`：线程安全事件捕获，`snapshot()` / `clear()`；`CapturedEvent` 提供 `timestamp_ms/level/target/message/fields/span_path/trace_id/file/line/field(key)`。
- `AsyncSink::new(capacity, downstream)`：有界 `sync_channel` + 后台线程 `apex-log-async`；队列满或断开时丢弃并计入 `dropped_count()`；`Drop` 发送 Shutdown 并 join。
- `format_record(config, record) -> String`：Text 模式支持模板占位符 `{t} {l} {target} {trace} {span} {m}`（未知占位符原样保留）；Json 模式完整转义（含 `< 0x20` 的 `\uXXXX`）。

## 实现原理

```mermaid
sequenceDiagram
    participant M as info! 宏
    participant C as Callsite
    participant R as runtime
    participant S as Sink
    M->>C: is_enabled()
    alt epoch 缓存命中 Always
        C-->>M: true
    else 缓存失效
        C->>R: enabled_for(level, target)
        R-->>C: 结果，写回 epoch + Interest
    end
    M->>R: dispatch_record(level, target, args, fields)
    R->>R: 读取 span 栈 trace_id + span_path
    R->>S: write(&Record)
    S->>S: format_record_into（线程本地缓冲）
```

1. **双层过滤**：`STATIC_MAX_LEVEL` 编译期剪枝后仍保留运行时判断，因为 `Config` 可在运行期通过 `set_max_level` 收紧；热路径只做一次 `AtomicU8` relaxed load。

```rust
// crates/apex-log/src/level.rs
pub const STATIC_MAX_LEVEL: Level = {
    #[cfg(all(not(debug_assertions), feature = "release_max_level_trace"))]
    { Level::Trace }
    // ...逐级向下，较宽松的 feature 优先
};
```

2. **epoch 失效的 Callsite 缓存**：`init_with_sink`、`set_max_level`、`with_scoped_sink` 进出都会 `FILTER_EPOCH.fetch_add(1)`，因此线程本地覆盖只影响覆盖期间的判定，退出后自动回到全局结果（`span_cases.rs` 覆盖）。

```rust
// crates/apex-log/src/callsite.rs
let current_epoch = runtime::filter_epoch();
if self.cached_epoch.load(Ordering::Relaxed) == current_epoch {
    match Interest::from_u8(self.cached_interest.load(Ordering::Relaxed)) {
        Interest::Never => return false,
        Interest::Always => return true,
        Interest::Unknown => {}
    }
}
self.refresh_interest(current_epoch)
```

3. **span_path 复用缓冲**：`dispatch_with_trace` 用 `thread_local!` 的 `SPAN_PATH_BUF` 复用 `String`，避免每条日志分配；写下 `Record` 后才释放借用。

4. **异步 Sink 不阻塞**：`AsyncSink::write` 先把 `Record` 转为 `CapturedEvent`，再 `try_send`；`Flush` 通过一次性 ack channel 等后台真正 flush。

```rust
// crates/apex-log/src/sink.rs
if let Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) =
    tx.try_send(AsyncCommand::Event(owned))
{
    self.dropped_count.fetch_add(1, Ordering::Relaxed);
}
```

## 使用方式

```rust
// 生产初始化：apex_log::init(Config::new().with_level(Level::Info))?;（只允许一次）。
use std::sync::Arc;

use apex_log::{Config, Format, Level, Sink, TestSink, redact, with_scoped_sink};

fn main() -> Result<(), apex_log::LogError> {
    // 用 scoped sink 本地验证，不影响进程全局状态。
    let sink = Arc::new(TestSink::new());
    let config = Config::new()
        .with_level(Level::Debug)
        .with_format(Format::Json)
        .with_spans(true)
        .with_target_filter("apex.render", Level::Trace)?;

    with_scoped_sink(config, Arc::clone(&sink) as Arc<dyn Sink>, || {
        let frame = apex_log::span!(Level::Debug, "apex.frame", index = 7u64);
        let _guard = frame.enter();
        let token = redact("secret-api-key");
        apex_log::info!(target: "apex.render", token = %token, "frame committed");
        apex_log::flush();
    });

    let captured = sink.snapshot();
    assert!(captured.iter().any(|e| e.target() == "apex.render"));
    assert!(captured.iter().any(|e| e.message() == "span.close"));
    Ok(())
}
```

## 测试与校验

```sh
cargo test -p apex-log --all-targets
cargo clippy -p apex-log --all-targets -- -D warnings
cargo doc -p apex-log --no-deps
```

测试覆盖：`tests/config_cases.rs`（级别/格式/指令边界、最长前缀优先）、`tests/environment_cases.rs`（在子进程解析环境变量，避免全局竞态）、`tests/runtime_cases.rs`（重复初始化、`set_max_level` 触发 epoch 失效）、`tests/span_cases.rs`（嵌套 trace 继承、scoped sink 恢复、no-op Span）、`tests/p0_span_fields.rs`（`span!` 字段不丢失）、`tests/sink_cases.rs`（锁中毒不 panic、AsyncSink 满载丢弃）、`tests/logging.rs` / `record_cases.rs` / `level_cases.rs`。

**已知限制**：`redact` 只输出长度与 FNV-1a 指纹，不是加密且不能还原原文；FNV-1a 非抗碰撞哈希，仅作日志关联。`AsyncSink` 满载时丢弃事件而非阻塞（有意设计）。`with_scoped_sink` 只对当前线程生效。

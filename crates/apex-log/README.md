# apex-log

零外部依赖的通用 Rust 结构化日志、Span 调用链追踪与可观测性底座。可直接独立改名复用到任意 Rust 项目，无需绑定 Apex UI 框架。

## 模块职责

- **级别与目标前缀过滤**：支持 `Off` / `Error` / `Warn` / `Info` / `Debug` / `Trace` 及多级 `target=level` 最长前缀匹配（例如 `warn,apex.render=debug,apex.render.gpu=trace`）。
- **静态 Callsite 缓存与编译期裁剪**：每个调用点缓存当前代际的 `Interest`；禁用路径仅做原子读取，不求值参数、不分配内存；通过 `max_level_*` / `release_max_level_*` feature 可在编译期彻底消除低级别日志（遵循 Cargo 可加性 feature unification，多特性并存时取最宽松上限）。
- **层次化 Span 与跨线程 `trace_id`**：根 Span 自动分配非零 `trace_id`，子 Span 自动继承；工作线程通过 `span!(..., trace_id = parent_trace)` 显式延续调用链；离开 Span 时可选记录耗时 `time.busy_us`。
- **可替换 Sink 生态**：内置 `StderrSink`（线程本地预格式化 + `BufWriter`，写失败不 panic）、`TestSink`（线程安全事件捕获）、`AsyncSink`（有界队列异步落盘，满载丢弃计数、不阻塞主线程）。
- **隐私脱敏**：`redact()` 只输出字节长度和 FNV-1a 指纹，防止剪贴板/路径/token 泄漏。
- **跨项目通用性**：所有宏使用 `$crate::` 相对路径，并提供 `Config::from_env_with_prefix("MY_APP_LOG")` / `init_from_env_with_prefix("MY_APP_LOG")`，改名迁入任意其他项目无需修改源码。

## 快速使用

```rust
use apex_log::{Config, Format, Level};

fn main() -> Result<(), apex_log::LogError> {
    // 1. 通过环境变量（默认读取 APEX_LOG*，或使用自定义前缀）初始化
    let config = Config::new()
        .with_level(Level::Debug)
        .with_format(Format::Text)
        .with_spans(true);
    apex_log::init(config)?;

    // 2. 创建根 Span，自动分配 trace_id，子 Span 自动继承
    let frame = apex_log::span!(Level::Debug, "app.request", id = 1u64);
    let _guard = frame.enter();

    let token = apex_log::redact("secret-api-key");
    apex_log::info!(target: "app.auth", token = %token, "authenticated");
    Ok(())
}
```

### 环境变量

| 变量 | 示例 | 说明 |
| --- | --- | --- |
| `APEX_LOG` | `warn,apex.render=debug` | 全局级别与按 target 覆盖指令（可通过 `from_env_with_prefix` 替换前缀） |
| `APEX_LOG_FORMAT` | `text` / `json` | 输出格式（默认 `text`） |
| `APEX_LOG_SPANS` | `1` / `true` | 是否在 Span 关闭时输出耗时事件 |
| `APEX_LOG_COLOR` | `1` / `true` | 是否开启 ANSI 终端着色 |

## 实际效果

- Text 模式输出：`1700000000000 WARN apex.platform trace=2a [apex.frame>apex.render] fallback "soft" token=[redacted len=31 hash=...]`
- Json 模式输出：`{"ts_ms":1700000000000,"level":"WARN","target":"apex.platform","trace_id":42,"span":"apex.frame>apex.render","message":"...","fields":{...}}`
- `cargo tree -p apex-log` 零外部依赖，`#![forbid(unsafe_code)]`。

## 测试验证

```sh
cargo test -p apex-log --all-targets
cargo clippy -p apex-log --all-targets -- -D warnings
cargo doc -p apex-log --no-deps
```

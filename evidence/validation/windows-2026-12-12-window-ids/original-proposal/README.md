# 实际多窗口 ID 分配边界候选

本候选基于根代理已经应用并修复的多 ViewHost 生产代码，只修改 `apex-platform` 的四个路径。目录保持独立：没有修改生产、Cargo、正式 evidence，没有执行 Rust 类型检查、Rust 测试或原生窗口测试。

`MultiWindowControl` 的所有克隆共享一个短锁和现有 Dispatcher。锁内检查关闭状态、选择 ID、向异步队列发送命令，发送成功后才推进计数和预留身份。队列返回 Full/Closed 时，计数和预留集合均保持原样。这个顺序同时覆盖自动与显式请求的竞争；仅原子递增无法保证两类请求互不冲突。

自动 ID 从所有初始 ID 的最大值之后开始，始终非零，最多接受一次 `u64::MAX`，之后返回 `WindowIdExhausted`。显式 ID 保留原先允许零的行为；pending/live 重复从此前 Ok 后由消费者忽略，改为 `WindowIdInUse(id)`。初始列表仍按首个声明创建窗口，重复声明不产生错误。关闭一个槽位后释放该显式身份，允许重新打开；自动计数不回退。初始列表含 MAX 时自动空间已耗尽，其他可用显式身份仍可打开。

工厂、`ready`、事件、访问性回调和应用/窗口析构均不持有 ID 锁。局部关闭先移除槽位，再在短锁内释放身份，退出锁作用域后销毁旧槽位；回调中新排队的同 ID 窗口须等旧回调及析构返回后才消费。最后一个窗口、全局关闭、窗口创建/应用回调错误以及 event-loop 返回都先将控制句柄标记为关闭、清空预留，再在锁外销毁剩余槽位。根代理的弱 `FrameRequester` 和局部窗口关闭接口保持原行为。

Dispatcher 的 Permit 是原子计数，没有需要和 ID 锁反向嵌套的锁。所读取的本机 winit 0.30.13 Windows 源码用 `mpsc::Sender::send` 与 `PostMessageW` 排队，消费者在 `try_recv` 完成后调用事件处理器，发送过程中不执行 UI 回调。`reference-winit` 保存带原始行号的选段及本机完整文件哈希；Cargo.lock 包校验和另行记录。缓存没有 `.cargo-checksum.json`，这些本机选段没有被描述为重新下载并校验的官方包。macOS/Linux 开发代码共享同一事务，但本阶段不声称在这些系统实测通过。

旧 `WindowSlotTracker::allocate_id` 继续保留其饱和 API，文档明确 MAX 时重复返回 MAX；实际原生控制不依赖它。本候选没有新增另一个公共分配器或公共 fallible tracker 方法。

四个生产路径：

- `crates/apex-platform/src/multi_window.rs`：共享预留事务和槽位关闭/错误清理。
- `crates/apex-platform/src/dispatcher.rs`：两个精确错误及 Display。
- `crates/apex-platform/src/window_ids_tests.rs`：新增 12 个 Rust 用例，使用真实事务入口，不复制分配算法计算预期值。
- `crates/apex-platform/src/multi_window_tests.rs`：扩展已有 Windows 单一原生测试环中的辅助用例，覆盖重复、关闭重开、自动冲突、MAX 和锁外 factory/ready/event/Drop。

六个实际调用/原测试只读保存于 `reference-callers`。现有调用均已处理错误或有 match 兜底，不需要改运行时示例；具体清单见 `caller-review.json`。Windows 辅助用例确实调用原生 create/close 和现有 `MultiHandler` 接收处理体，但共享的是单窗口测试环，手动调用已排队命令的接收处理体；它不替代根代理真实 multi-loop 示例的动态命令路由验收。

`freeze.py` 只对候选运行 owned rustfmt、格式复核和 `git apply --check --whitespace=error`，生成补丁、身份和 artifact manifest；`prepare.py` 仅是首次复制脚本，重复执行会重置候选，不应在冻结后调用。三项静态检查通过后仍须由根代理串行执行：

```powershell
cargo test -p apex-platform --lib --all-features multi_window::id_tests -- --test-threads=1
cargo test -p apex-platform --all-targets --all-features
cargo clippy -p apex-platform --all-targets --all-features -- -D warnings
cargo test -p apex-platform --lib --all-features hidden_native_window_routes_callbacks_dispatch_tasks_and_closes_with_a_deadline -- --ignored --test-threads=1
cargo test -p apex-runtime --all-targets --all-features
cargo test -p apex-app --all-targets --all-features
```

根代理还需重新冻结并执行实际 `multi_view` GPU/software × 初始/动态两窗口以及四种失败模式，核实每个实例最终 FrameStats、窗口局部关闭、最后窗退出和弱请求器清理。候选不更改性能门禁，且不构成九框架功能或连续三次完整验收通过。

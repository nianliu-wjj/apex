# Floem scoped channel：独立静态审阅与最小修正

参考版本保持用户指定的截至 2026-12-11 稳定版 Floem 0.2.0、commit `574638db95a4cf898f6156fa1db375de7a1d49c3`。2026-12-12 只读取当前生产与冻结候选，并在这个新 target 写文件。原 `floem-scoped-channel-proposed` 63 项 artifact/manifest 精确核验，原 manifest SHA256 `53879a73ec1e63eee5189d0e063496adada776a3c3f8b7761bcfbf4ae3125a7d`；没有修改它或生产、Cargo、正式 evidence，未执行 Git、Cargo、native 或下载。

结论：原两个补丁需要先修三处，再进入根代理安排的实际类型检查/回归/原生验证。静态审阅不等于测试通过，三个功能不等于 Floem 全功能覆盖。

- `QueuedSubscription::drop` 在 `borrow_mut().retain(...)` 内销毁最后的 callback Rc。callback 捕获值的析构可能退订另一个监听器，从而重入同一 RefCell。修正先移出匹配条目，释放 borrow，再 drop，并保留原来移除所有同 ID 条目的行为。独立回归在没有进行 drain 时销毁 callback，其捕获的 Drop 实际释放另一订阅。
- `QueuedChannel` 一次移出初始批 `[1,2]` 后，callback(1) enqueue(3) 并嵌套 drain，原候选实际顺序 `[1,3,2]`。原 API 文档承诺 FIFO。最小修正增加 UI-local `Cell<bool>` 和恢复 guard，嵌套 drain 返回 0，不消费新消息；外层仍只处理入口快照，3 留到下一外层 drain。保持原有限批次，避免把持续入队变成无界单次 drain。原只有一个初始值的嵌套测试被更强的 `[1,2]→3` 用例替换。
- `ExternalEvents::has_pending` 只读取上次 drain 的缓存。Ready 空队列同步后缓存 false，随后 worker 入队请求 Frame；现有实际 `view_callback` 的 Frame 分支在默认 observer 返回 false、graph 没有 pending 时跳过 host sync，队列不会 drain。修正把通知位放进现有 Arc wake state：成功入队后 store，再请求原生帧；has_pending 同时读取该位，drain 开始前 consume。drain 中的新通知保留，Ready 前消息仍由首次同步处理。

跨图输入还有一处静默失败：writer A 传入 host B 时只 invalidate A，但交付后刷新 B，B 的 build 也无法追踪 A。原 README 写单图要求，原公开 API 没有明示或拒绝。独立 `scoped-graph-review.patch` 用必要的 `Reactive::owns_signal` 检查同图且未 dispose，公开 update API 在线程开始前返回 `io::ErrorKind::InvalidInput`。没有新增依赖、广播机制或通用订阅层。被拒绝的 receiver 正常 drop，输入 sender 返回错误；创建型已经关闭的 Owner 仍保留原 Ok/立即取消合同。

调用扫描范围为 `crates` 与 `src` 的全部 Rust 源码。旧 QueuedChannel 外部调用仅现有 reactive 测试；新三个 scoped API 尚未进入生产。复用的 `view_callback` 同时服务 run_view 和 run_views，所以 Ready 绑定改动覆盖实际多窗路径。现有 FrameRequester/FluentBinding/多窗 observer 调用点没有改签名或逻辑。审阅中首次扫描曾指定不存在的顶层 examples 路径，一次 PowerShell glob 搜索也无效；这些失败没有作为有效扫描。最终有效扫描重新使用明确存在的 crates/src 路径，raw stdout/stderr 与命令 exit 保存在 checks。

Owner 的 children.take()/cleanups.take() 在执行回调前释放借用；新 channel/action 也取出 payload/callback/writer 后释放状态借用再调用或 drop。创建型按 Value→flush observers→Closed→dispose，更新型断开保持最后 writer 值，与冻结 Floem ext_event/read/dispose 合同一致。非 Clone/Eq 的 Rc 快照读取和 always replace 不持存储 borrow 调用用户 reader，原 set 相等合并保留。Scope 析构、signal 值析构也不会在新图 remove 的 RefCell borrow 内执行。

queued 的 connected 核查保留原候选行为。基线在 callback 内退订自身/sibling 或新增订阅会 RefCell panic，因此不存在可以照搬的合法“退订后本次仍回调”成功合同。Floem 原 ext_event 的短锁入队、释放锁后 idle 通知可支持避免重入锁的方向；它没有 Apex QueuedChannel 的 RAII subscriber API，不能把候选取消语义描述成完全复刻该上游。

通知位保守保留 drain 中的请求，即使该请求的数据已经在本次 drain 消耗，也允许至多一个补偿空帧，下一 drain 清除后安静。这有助于保护 native 原子请求合并竞态；没有添加 UI 轮询或常驻 tick。直接 `ViewHost::sync` 对仍待补偿的工作可能返回既有 EffectBudget，native 使用现有预算续帧路径。当前尚未原生量化该补偿，不宣称零额外 present 或性能等价。

`candidate/` 提供最终九个路径；`combined-production.patch` 对原五个既有生产 base 和四个新增路径，包含原两个补丁及全部修正。若根已应用原补丁，则依次使用 `queued-review.patch`、`scoped-notification-review.patch`、`scoped-graph-review.patch`。两条应用方式只能选择一种。原九路径全部 canonical LF，五个既有当前生产 base 在准备时与原 frozen base 相等，原字节保存在 observed/current-source。

新增有意义的 Rust 回归尚未执行：两项 queued 边界、post-initial-idle action、drain 中新通知、host drop 后外部 Owner 仍存活的 sender 拒绝、首同步后 worker→已挂载 Ui 文本更新、两个独立 host 关闭一个后另一个继续、foreign/disposed writer 拒绝。保留原 non-Clone/Eq FIFO、Owner 取消和逐相等写值测试。两个 host 测试是 headless ViewHost 数据路由，不能代替真实双 native 窗口/HWND/弱请求器证据。

根代理后续应按单一冻结源码串行执行 reactive/runtime 全 targets/features、components/app 回归、Clippy -Dwarnings 和 owned fmt，再冻结真实 EXE 并运行原单窗 GPU/software 示例以及真实两窗的 Ready 前/后、burst、关闭一窗继续另一窗、遮挡/恢复。精确 Ready 绑定竞态、真正两窗路由、panic/线程 spawn failure、高负载队列内存、物理呈现/像素、跨平台与用户严格帧率均仍缺测试；没有放宽任何性能门槛。

只读静态验证命令：`python -B target/reference/floem-scoped-review-proposed/verify-review.py --current-source base`。它验证原锁、当前或候选源码、逐 hunk 旧行/行数、三个增量补丁与完整补丁的独立重建一致，并检查 Python AST。冻结后可加 `--manifest-sha256` 固定外部锁；不写文件，不刷新旧日志，不启动 Cargo/native。

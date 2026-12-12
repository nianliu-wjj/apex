# Floem scoped external events：静态候选

2026-12-12 准备，验收参考仍固定用户指定的截至 2026-12-11 最新稳定版 Floem 0.2.0、commit `574638db95a4cf898f6156fa1db375de7a1d49c3`。仅写本 target 目录，未改生产/Cargo/安装依赖/旧证据，未编译、未运行 native/browser，未宣称 Floem 完整覆盖或性能达标。此前 32 项 partial-present 候选保持冻结。

`scoped.patch` 为三个实际 `ViewHost` 功能 API：`create_ext_action`、`create_signal_from_channel`、`update_signal_from_channel`。一次性 sender 为 Send FnOnce，UI callback 可以捕获 Rc/非 Send Signal；payload 只经 std mpsc 过线程，原生唤醒复用已有 FrameRequester。每个 API 明确绑定所属 host 和 Owner 子作用域。入队先于读取 wake slot；Ready 先绑定，再同步 host，因此 Ready 前发送由初次同步交付，Ready 后发送走现有弱引用/原子合并唤醒。不会把 callback/Reactive 伪装成 Send。

owner cleanup 先取消，再在 UI 线程取走 receiver、pending payload 和 callback/writer，离开 RefCell borrow 后才 drop；执行用户 callback、Signal reader 和效果时不持 queue lock/RefCell borrow。一次性 action 正常完成后 dispose 子作用域。`Ok(())` 只确认 payload 入队，已经接受但尚未交付的 payload 可以被随后的 scope 关闭取消；关闭后 sender 返回携带原 payload 的 SendError。没有伪造 callback 已执行的回执。panic 路径未独立验收。

频道从 std mpsc Receiver 在工作线程接收并保留 FIFO，最后同一 sender 排入 Closed。初始 Signal 为 None，每个输入写 Some(value)，不把关闭伪造为写 None。创建型频道关闭时 dispose 自己创建的 Signal：try_get 返回外层 None，get/with 随后 panic；更新型频道只清 delivery Scope，保留传入的 writer 及其最后值。这来自冻结 ext_event.rs、reactive read.rs/write.rs 的真实合同，而非只参考函数名。

频道工作线程使用 recv_timeout(25ms) 检查 owner 取消；这是后台接收取消，UI 没有轮询或常驻帧。阻塞接收退出还受 OS 调度影响，不宣称严格 25ms 完成。参考原版同样是无界 FIFO，本候选未建立高负载队列内存/吞吐指标。Spawn OS 错误由 API 返回，真实 spawn failure 尚未注入。

`ExternalEvents` 在每次写值后先刷新 observer 再交付下一值，以保留相等值和任意非 Clone/非 PartialEq payload 的逐项观察。它共用现有 max_callbacks 与 time_budget；预算耗尽时保留未交付 payload，只有实际 pending 才续帧，原子 request 继续由现有 runtime 管理。只有一个慢用户 callback/cleanup 的耗时本身不可抢占，本候选未把预算当作已满足帧率的证明。

为真实 arbitrary-T 和关闭读契约，独立可审阅的 reactive 改动是 `signal_owned`、`Signal::{with,try_with,try_get,replace,dispose}`：always replace 不要求 Clone/PartialEq；取 Rc 快照后才进 reader，可在 callback 内 replace/dispose。普通 signal 在 graph drop 后仍能读，原 set 的相等值合并保留。新增 scope disposal 释放值并移除依赖节点，未将所有已有 signal 自动变成 scope-owned。新增数据表示与公共核心路径需要完整 reactive/components/runtime/app 回归，当前只有静态格式/patch 检查。

API 的显式单图合同与 ViewHost 现有合同一致：writer 必须属于该 host 的 Reactive。候选通过 host 绑定交付视图身份，没有实现 Floem 的 ambient current-view/current-Scope 全局接口或跨多个 host 共享 Reactive/Signal 的广播唤醒；不能据此宣称 scope/context 全部覆盖。两窗口独立 graph 的真实路由也仍待 native 验证。

`queued-cleanup.patch` 是另外两个路径的共享根因修复，便于单独回归：QueuedChannel 把 listener 用 Rc 快照取出，调用时先核是否仍连接，全程不持 subscribers borrow。listener 可销毁自己的 Owner/订阅、跳过被先销毁的 sibling，或 nested emit/drain。完整符号调用扫描保存 raw stdout；当前库中外部调用只在原 reactive 测试。这个补丁没有给旧 QueuedChannel 增加 wake/owner/close，旧 sender 在 channel drop 后仍能持 queue 排队的限制不被当作已修复；新的 scoped 功能不用它实现。

拟执行测试是 9 个 ext-event 内核、4 个 reactive signal、2 个公开 API 的真实 Ui/预算续帧测试，以及共享根因 3 个回归。所有仍未执行。原生例子 `native-example.rs` / `native-example.patch` 只准备单窗：Ready 前 action1、首呈现后工作线程 action2 与频道 3,3,4，核逐值序列、真实 backend/stats、owner disposal、late sender Err 和 closed Weak false。不应把它的 PASS 文本当作已经发生；也不把 native presentation count 当像素或 FPS。

Windows 后继最小步骤（父任务串行安排）：

1. 复核 frozen manifest 与生产 base，然后分别 apply-check 两个补丁；根审定后接入候选，运行 reactive/runtime all-targets all-features tests、受影响 components/app 回归、Clippy 与 fmt，冻结实际源码/EXE。
2. 在真实 GPU/software 运行单窗例子，按本机实际 PID/title/physical client/DPI 收集 stdout/stderr、完整 client PNG，核 Ready 前初帧 action1、post-Ready 交付、FIFO 相等重复值、关闭 sender/weak 状态。截图需要独立核像素/文字，当前未准备官方像素参考，不宣称图像等价。
3. 在已有多窗口原生 harness 加两个独立 graph/Owner，后台分别发送不同标记；核按窗口交付、关闭窗口1后窗口2继续、Weak1 false/Weak2 true、Owner1 取消后不再消费。当前单窗源码未实现这个多窗分支，不借旧多窗八组结果补造本功能证据。
4. 用真实线程 barrier 覆盖 pre-Ready、observer 收到 requester 后的发送、并发 burst、UI callback 内 cleanup、receiver disconnect 与保持 upstream sender 存活时取消，保留原生时序/队列结果。精确 Ready 绑定竞态的独立测试仍待实现；静态 enqueue/slot 顺序证明不能替代全部 Windows 实测。
5. 验证 quiet native 无事件时零额外 frame、实际 occluded/resize/retry guard 恢复、跨平台和性能，均为独立待验收项。不得设 epsilon、放宽目标帧率或用常驻 tick 隐藏 lost wake。

`initial-proposal/` 保留格式调整前 patch/source identity；`initial-source/` 从该原始 unified diff 和 frozen base 独立恢复 LF 源码，`initial-to-final.patch` 固定到最终静态版本。`checks/` 保存每次静态命令的 raw 输出与 exit。`manifest.json` 固定精确 membership/bytes/SHA；`verify.py` 默认只读，不写、不 Cargo、不重采。后续生产变化不刷新这些历史身份。

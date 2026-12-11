# Windows 原生弱帧请求

2026-12-11：`FrameRequester` 接入单窗口 runtime，后台线程可以触发 `AppEvent::Frame` 和 ViewHost 同步。每个 App 强持窗口请求状态，对外只有 Weak 句柄；原子 pending 合并请求。不可绘、遮挡及 GPU retry 时先保留 pending，恢复后的 native redraw 再消费。请求与到期 deadline 分别消费，回调前清零，回调中新请求留到下一帧。

`WindowContext::frame_requester` 提供句柄，`ViewObserver::on_frame_requester` 在 Ready 前收到它。现有 observer 默认行为不变。没有添加固定轮询，也没有修改旧 Signal 或 Dispatcher 的语义。

`cargo test --locked -j1 -p apex-runtime --all-targets --all-features` 退出 0：195 通过、0 失败、0 忽略，55 份 test reports。首次 Clippy 仅例子的嵌套 if 触发 `collapsible_if`，原始 101 输出保留；等价折叠后全目标全功能 Clippy `-D warnings` 退出 0，例子构建退出 0。最终检查期间 667 个 Rust/WGSL/manifest/lock 源文件身份保持相同；最初测试在等价格式修正前执行。原始与最终输出分别在 `initial/`、`final/`。

原生 `frame_request` 例子使用实际 Reactive Signal、ViewHost、Window 和 presenter：第一帧后 worker 等待 150ms 请求帧；UI 回调更新 Signal，并在回调内再次请求 128 次；下一次回调更新第二个值并关闭。例子检查三次呈现、实际请求后端以及 App 释放后 Weak 请求返回 false。GPU/软件各一轮退出 0，各呈现三帧；可见且 PID/HWND 属于被测程序的采样分别为 59/22。原始 stdout、stderr、结果与总表保留在 `native/`，没有替换失败记录或模拟 native 窗口。

EXE 为 17,489,920 B，SHA256 `0b0cfbcb57aabfa502ab14f4cf18cdc89947031a9bc633662f9ae2043f73de17`。固定副本保留在 `target/reference/windows-2026-12-11-frame-requester/frame_request.exe`；不提交可执行文件。构建时源码包含已接入但尚未提交的 Watermark，完整 raw 源码快照与本次五个 runtime 路径身份分别保存，不把当时 HEAD 单独称作完整产物源码身份。

从根目录重跑固定产物的原生行为与 ownership 检查：

```powershell
python -B evidence/validation/windows-2026-12-11-frame-requester/collect-native.py
```

脚本先核对固定 EXE 身份，输出到新的 `target/reference/frame-request-checks/native-retry`；目录已存在则拒绝覆盖。源码例子可用 `cargo build --locked -j1 -p apex-runtime --example frame_request` 构建，再分别运行 `--gpu`、`--software`。新产物必须另留身份和结果，不能直接替换本阶段记录。

这是弱 native frame 原语验证，尚未连接 Fluent 的 tracked revision，也未完成 Floem 的 scope、channel、当前 View 及多窗口 factory 合同。128 次请求的成功返回和三帧结果不独立证明所有 coalescing/多 worker 场景；例子在 watchdog 到期前关闭，没有验证未来 deadline 实际触发。未比较屏幕文字像素、物理 scanout、正式帧率/延迟/内存或 macOS/Linux native 行为。完整功能与性能复检仍为 0/3，后续继续实现。

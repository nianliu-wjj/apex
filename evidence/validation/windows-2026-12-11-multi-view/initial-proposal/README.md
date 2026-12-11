# 真实动态多 ViewHost 窗口候选（未应用）

本目录只包含 target 候选。生产文件、Cargo、正式 evidence 和提交均未改动。`proposal.json` 固定十个路径的生产基线、候选字节和补丁身份；`verification.json` 记录静态检查。当前没有 Rust 类型检查、Clippy、单元测试或原生运行的通过结论，完整目标连续复检仍为 0/3。

## 实现

- platform 新增 `run_multi_dynamic_with_options`，实际原生窗口工厂接收 `&WindowOptions`；旧 `run_multi_dynamic` 为兼容适配，已有 factory 签名不变。动态打开窗口保留自己的 vsync 和可访问性配置。
- runtime 抽出 `App::new` 和既有 ViewHost callback，单窗口与多窗口共用输入、布局、动画、可访问性、呈现和 deadline 处理。新增 `run_views_with_observer`，factory `(id, control) -> (ViewHost, O)` 为每次真实创建提供独立 host、输入、observer、scene 和 weak requester。
- `WindowContext::request_close` 单窗口沿用 dispatcher 全局关闭，多窗口使用 `control.close(id)`。原 `Dispatcher::request_close` 的全窗口含义保持不变。`should_close` 也在 requested/scheduled Frame 后检查，避免无变化的软件帧返回 Idle 后不能关闭。队列 Full/Closed 通过新增非穷尽 `RenderError::Dispatch` 返回既有平台首错路径。
- 每个 App 在 Drop 保存完整原始 `FrameStats`，合并最后一份 ViewHost `view_sync`，并在 observer 捕获对象释放前清空强 `frame_requests`。返回列表按 factory 顺序保留所有实例，包括提前关闭和关闭后重复使用 logical ID 的实例，避免 map 覆盖旧实例。
- 空 initial 立即成功返回空结果，不创建没有窗口、没有可交付 control 的永久 Wait 循环。平台新入口同样如此；旧入口通过 wrapper 也获得这一空列表修正。

`MultiWindowControl::with_accessibility` 的一个私有布尔配置只影响这个克隆随后打开的窗口。旧 control 默认 false 不改变旧应用；调用者已有的 options.accessibility=true 仍生效。runtime initial 会设置 bridge，同时传给 view factory 的 control 开启这一配置。仅修改 initial 无法覆盖随后用户传入的 dynamic options；原生 Adapter 在 factory 调用前创建，因此 factory 内临时修改 options 也已太晚。

## 候选检查与运行

新增两个不依赖 native 的测试：空列表不构造 EventLoop/不调用工厂、Drop 保留完整最后原始统计及同步计时。复用既有 deadline/occlusion/minimize/accessibility 单元测试。平台 Windows 现有共享 EventLoop 的原生测试 helper 增加真正 `open_slot`，检查 factory 收到 vsync=false/a11y=true、重复 live ID 不再次创建、关闭新窗口不会关闭剩余窗口。

原生例子各模式必须单独进程运行（Winit 每进程一个 EventLoop）：

```powershell
cargo run -p apex-runtime --example multi_view -- --software
cargo run -p apex-runtime --example multi_view -- --gpu
cargo run -p apex-runtime --example multi_view_failure -- --software --ready
cargo run -p apex-runtime --example multi_view_failure -- --software --frame
cargo run -p apex-runtime --example multi_view_failure -- --software --close-queue
cargo run -p apex-runtime --example multi_view_failure -- --gpu --ready
cargo run -p apex-runtime --example multi_view_failure -- --gpu --frame
cargo run -p apex-runtime --example multi_view_failure -- --gpu --close-queue
```

以上是待执行命令，尚未执行。`multi_view` 初始只有第一窗，初次呈现后动态创建第二窗，后台 wake 两窗并核对实际挂载 `Ui.find_by_key("title")/label`。两窗呈现 stage1 后仅请求第一窗关闭，第一窗没有视觉变化，覆盖 Idle 关闭；第一窗销毁后第二窗仍可 wake 并呈现 stage2，然后最后窗退出。断言各实例完整末次帧统计、实际 GPU/software 提交情况及 closed weak handle=false。只有一个故障 watchdog，无循环 UI 定时器或 idle polling。

`multi_view_failure` 对动态第二窗分别注入 Ready duplicate-key、Frame duplicate-key、关闭命令队列 Full，断言首个错误返回、两窗 observer 已 Drop、所有保留 weak requester 失效。原生 `create_window` 的 OsError 分支沿用平台实现；当前仅静态审阅，未模拟或实际注入 OS 创建失败。

## 边界与后续

- 原生暂停、遮挡、最小化及恢复仍采用现有 App 的 drawable/occluded/retry guard；请求不会在 guard 前被消费。现有单元覆盖需重新执行，两个新原生例子没有实际最小化/遮挡注入。
- 关闭请求排队成功后其他窗口继续运行；最后窗口关闭退出共享 loop。某窗 ready/event 返回错误则按既有平台契约退出整个 loop 并 Drop 所有剩余 slot，不吞掉错误。工厂 panic 保持 Rust 原生 unwind 语义，不新增 catch-unwind 框架。
- 不要求把 weak requester 当作 window control；请求器不保活窗口。control 持有 event loop proxy，可请求新窗口，但不能保活已关闭原生 slot。
- 目前使用 u64 logical ID 的原有分配器；初始 max ID 用 saturating_add 避免 debug overflow，但自动 ID 空间耗尽/与最大 live ID 冲突的明确错误仍是未解决边界，不能把此候选称为全部窗口生命周期闭合。
- Fluent binding 候选在独立 `cpui-fluent-binding-proposed`，本任务没有覆盖它。未来每个 factory 可克隆共享 FluentI18n 并为自己的 graph 建独立 binding/observer，仍需真实双窗 locale/replace/close 证据。
- macOS/Linux 未测试；九框架、完整组件生态、系统语言/框架内置文案、真实高刷与物理显示帧率均未因此达标。

`prepare.py` 从固定生产基线生成八个既有路径，拒绝生产基线漂移；两个新例子独立保留。`review.py` 只格式化候选并生成/检查补丁。`checks` 是这轮工具命令的原始 stdout/stderr 及退出码。准备过程中出现过候选转换断言、Windows 默认 GBK 读取和 rustfmt 后断言过严，均已修正；它们没有运行生产代码或 Cargo。

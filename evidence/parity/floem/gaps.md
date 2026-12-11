# Floem 0.2.0：实际缺口与后继验收

2026-12-11，固定 `574638db95a4cf898f6156fa1db375de7a1d49c3`。以下是静态源码已确认的缺口子集；没有宣称只剩这些功能，也没有整框架通过结论。Apex 实现以当前工作树为定位来源，后续修改后重新核对。

## 默认 ICO 与可选图片格式

Floem 根 `Cargo.toml:94` 的 `default-image-formats` 包含 JPEG、ICO、PNG、WebP；另有 AVIF、BMP、DDS、EXR、FF、GIF、HDR、PNM、QOI、TGA、TIFF 等 `image-*` feature。冻结 `src/views/img.rs:91` 使用 `image::load_from_memory`，所得 RGBA 通过保留 Img 状态、布局和 renderer 绘制。

Apex `crates/apex-assets/src/decode.rs:45` 的 `decode_bitmap` 先识别格式，然后在 `:50` 明确仅允许 PNG/JPEG/WebP/GIF；`DecodeError::Format` 同样明确限制。workspace `image` 当前只启用四者。因此 **默认 ICO 已有实际拒绝路径**；完整可选 codec 范围也未实现。`AssetSecurityPolicy` 的扩展名白名单、原生窗口图标或已解码 Surface 都不能替代这些输入的实际解码/布局/绘制。

下一步须复用现有 image 依赖与预算检查，逐一连接所需格式；只改 Cargo feature 仍不能绕过 `decode_bitmap` 的显式拒绝。为每个已启用格式保留官方/独立冻结输入、尺寸/完整 RGBA 差分、坏输入和预算错误；确认经保留 Image 视图在软件/GPU 的裁剪、透明度和大小变化实际显示。维持编码长度、像素/轴和分配预算，不以支持格式为理由移除边界检查。当前没有执行这项实现或 native 验收。

## 原生应用终止通知与 Reopen 的上游边界

Floem `src/app.rs:47` 暴露 `AppEvent::{WillTerminate, Reopen { has_visible_windows }}`，Application 在 `:131` 保存应用事件 callback。`:177–180` 在真实 `LoopExiting` 分支调用 `WillTerminate`；但 `:183` 对原生 `Event::Reopen` 空处理，完整仓库搜索没有 `AppEvent::Reopen` 派发点。**Reopen 是公开声明而非该稳定版已实现的原生行为**；不能把它列为上游已正常派发的差分缺口，也不能据此自动排除完整 API 覆盖目标。

Apex `crates/apex-platform/src/desktop.rs` 与 `multi_window.rs` 实现 winit `ApplicationHandler`，已有单/多窗口 ready、window event、user event、到期重绘与休眠路径；`DesktopApp` 没有应用终止 callback，两个 Handler 均未覆写 `exiting`。因此缺少与已实现的 `WillTerminate` 对应的真实全局退出通知入口。退出后执行用户代码或 CloseRequested 不能单独证明原生通知时机、顺序及回调存活边界。当前也没有 Reopen/`has_visible_windows` 对应公开入口，但其原生等价验收必须明确上述上游空处理事实。

后继需连接真实 `ApplicationHandler::exiting` 通知，覆盖单/多窗口、正常关闭/错误退出和应用销毁前的全局退出回调。Reopen 的公开 API/开发支持继续保留为待实现范围，不能宣称已达原生等价；若增加真实 Reopen 行为，要标明超出上游 0.2.0 的现有派发实现，macOS 实测留待之后。不得用通用字符串事件、Capability 布尔值或旧 excluded 标记计为已覆盖。

## 带作用域/视图身份的跨线程更新与统一多窗口视图

冻结 `src/ext_event.rs` 的 `create_ext_action` 将 Send payload 留在共享数据中，通过原生 Idle event 唤醒 UI；UI 线程执行绑定 Scope/当前 view 的一次性 callback，之后 dispose 子作用域。`create_signal_from_channel` / `update_signal_from_channel` 排队接收值，关闭时更新状态并清理作用域。它们不是只有一个线程安全队列的接口。

Apex 已有 `Dispatcher`、Reactive/Owner、ViewHost 和平台动态多窗口，可作为实现原语；不能据这些名字判定完整等价。`Reactive` 仍使用 Rc/RefCell，普通 Dispatcher task 只运行 Send closure，不能直接把非 Send 图传到工作线程。此快照的并行开发已增加 `FrameRequester` 弱引用/原子合并唤醒和 ViewObserver 的接收入口；它是新的共享原语，未在本 Floem 审计中编译或原生运行，也不等于带 Scope/当前 view 的 payload 交付、一次性 action 或 channel 关闭契约。原生 idle view 是否被正确同步、窗口/Owner 关闭后是否停止交付以及一次性 action 的 current-view 恢复，需要真实组合路径和反例。

Floem Application 的每窗口 factory 返回保留 View；Apex 平台 `run_multi_dynamic` 的 factory 返回 DesktopApp，而 `apex-runtime/src/view.rs` 的现有 `run_view_with_observer` 只创建一个私有 runtime App/Presenter。统一复用 ViewHost/Presenter 的真实动态多窗口入口及全窗口通知仍需补齐，不称“没有多窗口”。root 已在 CPUI Fluent 通知路线中识别同一共享缺口，后续实现可复用，仍须分别核对 Floem 的 Scope/一次性 action/channel 契约。

后继验收应包含后台到 idle GPU/软件可见更新、按窗口交付、并发/关闭、Owner disposal、消息合并、无事件时零帧。只跑队列或响应式内核测试不代替原生行为；UI wake 也不能以常驻帧/轮询掩盖。

## 尚未建立完整分母的范围

全部宏/重导出、reactive Scope/Trigger/Memo 生命周期、样式与动画状态机、所有内置视图和编辑器命令、完整 renderer 行为、菜单/剪贴板/拖放、全部官方示例与可访问行为尚待逐项建立契约。现有 apex-map 只定位共享实现；词法候选、API 同名、局部测试和旧台账的通过行都不折算为完整覆盖百分比。完整性能与三次全面复检仍为 0/3。

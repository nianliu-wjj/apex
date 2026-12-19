# apex-platform

跨平台桌面窗口生命周期、事件归一化、跨线程调度、系统服务契约与扩展表面契约层（Windows / Linux / macOS）。

## 模块作用

本 crate 是 `apex-runtime` 与原生窗口系统之间的唯一通道：把 `winit` 事件归一化成 `Event`，把窗口样式收敛成 `WindowStyle` / `WindowOptions`，把系统能力封装成可测试的契约类型。它**不做任何 FFI**——`crates/apex-platform/Cargo.toml` 继承 `[lints] workspace = true`（`unsafe_code = "forbid"`），平台专属调用下沉到 `apex-macos` / `apex-windows`。

- **依赖**：`apex-core`、`apex-macros`、`winit 0.30`、`accesskit` + `accesskit_winit`、`arboard`、`raw-window-handle`；可选 `rfd`（`native-dialogs`）、`muda` + `tray-icon` + `global-hotkey`（`native-shell`，仅 macOS/Windows）、`apex-log`（`logging`）。
- **被依赖**：`apex-runtime`（`Window`、`run_window`、`run_multi_dynamic_with_options`）、`apex-macos`（`ScreenInfo`、`Backdrop`、`PollCadence`）。
- **模块**：`window`、`desktop`、`multi_window`、`event`、`dispatcher`、`chrome`、`services`、`surface_ext`、`clipboard`。

## 已实现功能

### 窗口与事件循环

- `WindowOptions::{new, with_vsync, vsync, with_decorations, with_overlay_titlebar, with_style, with_position, title, style, with_accessibility}`；`with_overlay_titlebar` 仅在 macOS 且保留装饰时生效（`with_fullsize_content_view` / `with_titlebar_transparent` / `with_title_hidden`）。
- `Window`：`physical_size`、`scale_factor`、`refresh_rate_hz`、`request_redraw`、`pre_present_notify`、`set_title`、`minimize`、`toggle_maximize`、`drag_window`、`set_visible`、`set_outer_position`、`set_inner_size`、`set_cursor`、`set_mouse_passthrough`、`set_window_level`、`monitors`、`set_ime_allowed`、`set_ime_password`、`set_ime_cursor_area`；实现 `HasWindowHandle` / `HasDisplayHandle`，可直接作为 `wgpu::SurfaceTarget`。
- `DesktopApp`：`ready` / `event` / `take_accessibility_update` / `retry_redraw_at` / `hidden_logic_at` / `will_terminate` / `reopened`，以及基准钩子 `benchmark_frame_sampling` / `benchmark_wake_observed` / `benchmark_redraw_requested`。
- `run_window(options, app) -> Result<(), DesktopError<_>>`：`ControlFlow::Wait`，空闲零帧；`retry_redraw_at` 到期才 `request_redraw` 并用 `retry_requested` 去重；`hidden_logic_at` 让隐藏窗口只跑逻辑不提交绘制；`exiting` 保证 `will_terminate` 只触发一次。
- `run_multi_dynamic` / `run_multi_dynamic_with_options` + `MultiWindowControl::{open, open_with_id, close, with_accessibility}` + `WindowCommand::{Open, Close}`：运行时开关窗，最后一个窗口关闭时自动退出；空初始列表直接返回 `Ok(())`。
- `WindowSlotTracker`（`register` / `remove_by_logical` / `remove_by_native` / `earliest_deadline`）；`Dispatcher::{is_main_thread, post, on_main, request_close}`（`MAX_PENDING = 256` 有界队列，`Permit` 在 `Drop` 时归还）；`DispatchError::{Closed, Full, WindowIdExhausted, WindowIdInUse}`。

### 事件与输入

- `Event`（`#[non_exhaustive]`）：`Redraw`、`CloseRequested`、`Resized`、`Moved`、`ScaleFactorChanged`、`Focused`、`PointerMoved`、`PointerLeft`、`PointerButton`、`Touch`、`Scroll`、`FileHovered`、`FileDropped`、`FileHoverCancelled`、`Keyboard`、`Modifiers`、`Ime`、`Accessibility`、`Occluded`、`ThemeChanged`。
- `ScrollDelta::{Lines, Pixels}`、`PlatformTouchPhase::{Started, Moved, Ended, Cancelled}`、`TouchInput`（`Getter`/`Setter`/`AllArgsConstructor`）。
- `caps_lock_observation(event, modifiers) -> Option<bool>`：只用无修饰的 ASCII 字母推断 Caps Lock，Ctrl/Alt/Super 或非单字符返回 `None`；`normalize(WindowEvent, scale)` 丢弃 `is_synthetic: true` 的键盘事件。

### 表面契约与系统服务

- `WindowStyle::{standard, notch_panel, ...}` 十个开关及 getter；`WindowLevel::{Normal, Floating, Status, Modal}` 映射到 winit `AlwaysOnTop`（`Normal` 除外）。
- `ScreenInfo::{new, detect_notch_gap}`：要求 `0 < safe_area_top < frame_height/4`、左右辅助区顶部/高度差 ≤ 1pt、凹口宽度 > 0 且严格位于 `frame` 内。
- `Backdrop::{None, Vibrancy{dark}, LiquidGlass{clear}}`、`BackdropMask::{new, path, width, height, scale}`、`PollCadence::{Active, Warm, Idle}` → 16 / 40 / 90 ms。
- `SurfaceContract`（`Getter`）+ `resolve_surface_contract(candidates, probe, apply)`：严格区分探测与施用，施用失败同帧回退 `SurfaceMode::PaintedOpaque`；`allows_clear_pixels()` 仅在 `CompositedTransparent && is_platform_applied()` 时为 true。
- `TitleBarHitRegion::{new, with_minimize_button, with_maximize_button, with_close_button, with_excluded_rect, hit_test_logical, hit_test_physical}` + `ChromeHitResult`；`CutoutWindowMask::{add_region, clear, set_dragging, captures_pointer}`；`HiddenWindowHeartbeat::{set_visible, mark_dirty, has_pending_full_redraw, should_run_logic_tick}`。
- `SurroundingTextReply::from_document`（≤512 Unicode 标量、按字节对齐截断）、`ImeReplaceRequest`；`Clipboard` trait + `SystemClipboard` 支持文本 / HTML / 文件路径 / RGBA 图像读写，`write_image` 校验尺寸非零、无溢出且字节数等于 `宽×高×4`。
- `PlatformCapabilities::detect()`：`file_dialogs` 在 `native-dialogs` 下为 `Supported` 否则 `Degraded`；`native_menu` / `tray_icon` / `global_hotkeys` 在 `native-shell` 且 macOS/Windows 下为 `Supported`。
- `NativeServices`（`rfd` 对话框、`osascript` / `notify-send` / `cmd /C echo` 通知）、`NativeShell`（`muda` 菜单、`tray-icon` 托盘、`global-hotkey` 快捷键、`poll_actions`）、`HeadlessServices`（可排队结果的测试替身）；`escape_notification_text` 转义反斜杠与引号、`\n\r\t` 换空格、丢弃其余控制字符；`DragDataTransfer` + `DragEffect::negotiate_effect` 支持 `text/plain` / `text/html` / 文件 / 自定义 MIME。

## 实现原理

### 在途帧与逻辑唤醒的两条定时路径

```rust
// crates/apex-platform/src/desktop.rs
if !self.retry_requested && let Some(window) = &self.window
    && let Some(at) = self.app.retry_redraw_at()
{
    if at <= now { self.retry_requested = true; window.request_redraw(); }
    else { control = ControlFlow::WaitUntil(at); }
} else if let Some(window) = &self.window
    && let Some(at) = self.app.hidden_logic_at()
{
    // 不设置 `retry_requested`：该标志只用于「一次到期重绘」去重，而逻辑唤醒需要
    // 能被后续每次到期重新触发，否则隐藏窗口在第一次之后就会永久停摆。
    if at <= now { window.request_redraw(); } else { control = ControlFlow::WaitUntil(at); }
}
```

### 动态窗口 ID 的预留事务

`reserve_open` 在**同一把锁**内完成「检查已占用 → 发送命令 → 预留 ID」；发送失败不占用 ID、不推进自动计数器：

```rust
// crates/apex-platform/src/multi_window.rs
let mut ids = ids.lock().unwrap_or_else(|error| error.into_inner());
if ids.closed { return Err(DispatchError::Closed); }
let id = match requested { Some(id) => id, None => ids.next.ok_or(DispatchError::WindowIdExhausted)? };
if ids.reserved.contains(&id) { return Err(DispatchError::WindowIdInUse(id)); }
send(id)?;
ids.reserved.insert(id);
```

### 事件流

```mermaid
sequenceDiagram
    participant OS as 原生事件
    participant W as winit EventLoop
    participant H as Handler/MultiHandler
    participant N as normalize()
    participant A as DesktopApp
    OS->>W: WindowEvent
    W->>H: window_event(id, event)
    H->>H: accessibility.process_event()
    H->>N: normalize(event, scale)
    N-->>H: Option<Event>
    H->>A: event(&window, normalized)
    A-->>H: Result
    H->>H: 协商 retry_redraw_at / hidden_logic_at
```

## 使用方式

```rust
use std::time::{Duration, Instant};

use apex_platform::{DesktopApp, Dispatcher, Event, Window, WindowOptions, WindowStyle, run_window};

struct CounterApp { clicks: u32 }

impl DesktopApp for CounterApp {
    type Error = std::convert::Infallible;

    fn ready(&mut self, window: &Window, _dispatcher: &Dispatcher) -> Result<(), Self::Error> {
        window.set_title("Apex Counter");
        println!("refresh: {:?} Hz, scale: {}", window.refresh_rate_hz(), window.scale_factor());
        Ok(())
    }

    fn event(&mut self, _window: &Window, event: Event) -> Result<(), Self::Error> {
        if let Event::PointerButton(_button, state) = event && state.is_pressed() { self.clicks += 1; }
        Ok(())
    }

    // 动画期间按精确截止时间唤醒，其余时间完全休眠。
    fn retry_redraw_at(&self) -> Option<Instant> { Some(Instant::now() + Duration::from_millis(16)) }
}

fn main() {
    let options = WindowOptions::new("Apex", 960, 640)
        .with_vsync(true)
        .with_position(120.0, 80.0)
        .with_style(WindowStyle::notch_panel());
    assert!(options.style().transparent());
    run_window(options, &mut CounterApp { clicks: 0 }).expect("desktop loop");
}
```

多窗口（`MultiWindowControl::open` 也会走同一条 `Dispatcher` 队列）：

```rust
use apex_platform::{MultiWindowControl, WindowOptions};

fn open_second(control: &MultiWindowControl) {
    let _ = control.open(WindowOptions::new("Inspector", 480, 320));
}
```

## 已知限制

- `ChromeHitResult::ResizeBorder` 已定义，但 `TitleBarHitRegion::hit_test_logical` 目前只可能返回 `Client` / `CloseButton` / `MaximizeButton` / `MinimizeButton` / `Caption`——边框缩放分类尚未接线。
- `PlatformCapabilities::detect()` 是编译期特性推导而非运行时探测；`notifications` / `clipboard` / `accessibility` 恒为 `Supported`。Windows 通知实际走 `cmd /C echo`，不会产生系统 Toast；Linux 依赖 `notify-send`、macOS 依赖 `osascript`，命令缺失时返回 `ServiceError::Failed`。
- `parse_hotkey_code` 只识别少量键名（`a`–`h`、`k`、`n`、`o`、`p`–`t`、`w`、`space`），数字、F 键与其余字母返回 `unsupported global hotkey`。
- `MenuReservedRole`、`NotificationCategory`、`DockBadgeSpec`、`AutoLaunchPolicy`、`FileAssociationSpec`、`UrlSchemeSpec` 只是声明式规范类型，没有对应的 OS 注册实现。
- `WindowStyle` 的 `has_shadow` / `movable` / `join_all_spaces` / `full_screen_auxiliary` / `hidden_in_mission_control` / `activates_on_click` 只是描述字段，`attributes()` 只映射 decorations / transparent / resizable / level / visible / position（以及 macOS 的 overlay titlebar）。
- `DesktopApp::reopened` 只在 `#[cfg(target_os = "macos")]` 的 `reopen` 中派发；源码注释明确它属于超出上游实现的开发支持。`clipboard.rs` 未实现字符串元数据、多条目与文件写入；原生图像测试默认跳过（需设置 `APEX_CLIPBOARD_NATIVE_TEST=1` 后执行 `cargo test -p apex-platform --lib windows_native_image_roundtrip -- --ignored`）。

## 测试与校验

```sh
cargo test -p apex-platform --all-targets
cargo clippy -p apex-platform --all-targets -- -D warnings
```

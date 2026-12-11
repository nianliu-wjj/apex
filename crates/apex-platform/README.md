# apex-platform

Apex 跨平台桌面窗口生命周期、事件归一化、剪贴板、无障碍与扩展窗口表面契约层（覆盖 Windows / Linux / macOS）。

## 模块职责

- **桌面窗口与事件循环（`run_window` / `Window` / `WindowOptions`）**：封装 `winit`，按需等待（`ControlFlow::Wait`），空闲零帧；支持无边框、透明窗口、置顶层级（`WindowLevel::Status`）、运行时位置/尺寸变更与鼠标点击穿透（`set_mouse_passthrough`）。
- **跨线程调度（`Dispatcher`）**：从工作线程安全投递事件并唤醒 UI 主线程。
- **扩展表面契约（`WindowStyle` / `ScreenInfo` / `Backdrop` / `BackdropMask` / `PollCadence`）**：对齐 `../../docs/notch.md`，提供多显示器刘海凹口探测 `ScreenInfo::detect_notch_gap`、原生材质契约及 16ms/40ms/90ms 低功耗轮询节奏定义。
- **动态多窗口（`run_multi_dynamic` / `MultiWindowControl` / `WindowSlotTracker`）**：支持运行时安全动态开窗与关窗及 `vsync` 控制。
- **原生系统集成（`NativeServices` / `NativeShell` / `HeadlessServices` / `DragDataTransfer`）**：提供跨平台能力探测（`PlatformCapabilities`）、`rfd` 文件对话框（`native-dialogs`）、防注入系统通知（`escape_notification_text`）、macOS/Windows 原生菜单/托盘/全局快捷键（`native-shell`：`muda`/`tray-icon`/`global-hotkey`）以及跨应用多 MIME 拖放协商。
- **系统剪贴板与无障碍**：基于 `arboard` 提供文本/HTML/文件路径读取及 RGBA 图像读写，并集成 `accesskit_winit` 桥接三大桌面平台无障碍服务。`ClipboardImage` 沿用借用或自有像素数据，读取返回自有数据；写入先校验非零尺寸、溢出和四通道像素长度。自定义 `Clipboard` 宿主默认返回图像不支持，保留现有文本接口兼容。
- **安全边界**：本 crate 严格保持 `#![forbid(unsafe_code)]`，所有平台 FFI 隔离到独立桥接 crate（如 `apex-macos`）。

## 快速使用

```rust
use apex_platform::{WindowOptions, WindowStyle};

let notch_opts = WindowOptions::new("Notch Surface", 640, 260)
    .with_position(300.0, 0.0)
    .with_style(WindowStyle::notch_panel());
assert!(notch_opts.style().transparent());
assert!(!notch_opts.style().decorations());
```

## 测试验证

```sh
cargo test -p apex-platform --all-targets --all-features
cargo clippy -p apex-platform --all-targets --all-features -- -D warnings
```

Windows 图像剪贴板原生测试默认跳过，须先用 `cargo test --locked -p apex-platform --lib clipboard --no-run` 生成测试二进制，再在 STA PowerShell 中执行 `scripts/test-clipboard-windows.ps1 -TestBinary <target 内测试 exe 的绝对路径>`。脚本仅在全部原格式均可完整保存时运行，结束后逐字节核对恢复结果；不支持安全保存的格式会使测试停止。实测记录见 [GPUI 剪贴板证据](../../evidence/parity/gpui/clipboard-windows-2026-12-11/README.md)。macOS / Linux 使用相同 arboard 图像实现，尚未在本轮实测；字符串元数据、多条目与文件写入仍待补齐。

# apex-platform

Apex 跨平台桌面窗口生命周期、事件归一化、剪贴板、无障碍与扩展窗口表面契约层（覆盖 Windows / Linux / macOS）。

## 模块职责

- **桌面窗口与事件循环（`run_window` / `Window` / `WindowOptions`）**：封装 `winit`，按需等待（`ControlFlow::Wait`），空闲零帧；支持无边框、透明窗口、置顶层级（`WindowLevel::Status`）、运行时位置/尺寸变更与鼠标点击穿透（`set_mouse_passthrough`）。
- **跨线程调度（`Dispatcher`）**：从工作线程安全投递事件并唤醒 UI 主线程。
- **扩展表面契约（`WindowStyle` / `ScreenInfo` / `Backdrop` / `BackdropMask` / `PollCadence`）**：对齐 `../../docs/deprecated/20261204/notch.md`，提供多显示器刘海凹口探测 `ScreenInfo::detect_notch_gap`、原生材质契约及 16ms/40ms/90ms 低功耗轮询节奏定义。
- **系统剪贴板与无障碍**：基于 `arboard` 提供文本/HTML/文件路径剪贴板能力，并集成 `accesskit_winit` 桥接三大桌面平台无障碍服务。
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

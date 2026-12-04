# apex-macos

macOS 原生窗口/材质探测桥与跨平台纯函数刘海（Notch）表面引擎（对齐 `../../docs/notch.md`）。

## 模块职责

- **刘海几何与单拓扑轮廓（`compute_notch_geometry` / `NotchContour`）**：
  - 按 AppKit `safeAreaInsets` / `auxiliaryTopLeftArea` / `auxiliaryTopRightArea` 判定物理摄像头凹口，窗口中心与摄像头中心误差 ≤ 0.5pt；非刘海屏自动退化为顶部胶囊，绝不绘制假摄像头洞。
  - 一次性计算包含 3σ 阴影与 12% 弹簧超调的静态透明画布 `canvas`，动画期间不触发 OS 窗口 resize。
  - `Closed` / `Hovered` / `Open` 三态共用固定 7 段三次贝塞尔路径拓扑，确保轮廓、原生遮罩与内容严格同帧同步。
- **状态机与弹簧帧协商（`NotchController`）**：驱动悬停/展开弹簧动画、实时轮廓内点击穿透判定（`mouse_passthrough`）、减少动态直接落位，以及 16ms（悬停/动画）/ 40ms（展开）/ 90ms（空闲）低功耗轮询节奏。
- **渐进模糊几何（`compute_progressive_blur`）**：计算展开面板背后渐进模糊窗口边界与 4-stop 羽化蒙版。
- **安全材质降级链（`detect_capabilities` / `resolve_backdrop`）**：`LiquidGlass -> Vibrancy -> SolidFallback`；开启系统“减少透明度”或在非 macOS 平台自动走纯色降级。
- **安全边界**：本 crate 为独立的平台桥白名单 crate（`unsafe_code = "deny"`），严格遵循《Rust 编码规范》§13。

## 快速使用

```rust
use apex_core::{Point, Rect};
use apex_macos::{NotchController, NotchMetrics, NotchState, compute_notch_geometry};
use apex_platform::ScreenInfo;

let frame = Rect::from_xywh(0.0, 0.0, 1512.0, 982.0).expect("frame");
let screen = ScreenInfo::new(0, "Display", frame, frame, 2.0, 0.0, None, None);
let geom = compute_notch_geometry(&screen, NotchMetrics::default()).expect("geom");
let mut ctrl = NotchController::new(geom);
ctrl.set_state(NotchState::Open);
let frame_out = ctrl.tick(0.016, Some(Point { x: 756.0, y: 40.0 }));
assert!(!frame_out.mouse_passthrough());
```

## 测试验证

```sh
cargo test -p apex-macos --all-targets --all-features
cargo clippy -p apex-macos --all-targets --all-features -- -D warnings
```

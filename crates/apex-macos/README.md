# apex-macos

macOS 平台桥白名单 crate + 跨平台纯函数刘海（Notch）表面引擎：几何、单拓扑贝塞尔轮廓、弹簧状态机与安全材质降级链。

## 模块作用

两个职责被刻意放在同一 crate 内：

1. **平台桥**：`bridge.rs` 内 macOS 相关查询置于 `#[cfg(target_os = "macos")]`，其余几何 / 状态机逻辑是**纯函数**，在 macOS / Windows / Linux 上行为完全一致，可在任意 CI 环境无头验证。
2. **Notch 表面引擎**：被 `apex-app` 依赖（`crates/apex-app/Cargo.toml`），`examples/ops_console.rs` 直接使用 `NotchController` / `compute_notch_geometry`。

安全边界与 `apex-windows` 对等（`crates/apex-macos/Cargo.toml`）：`unsafe_code = "deny"` + `missing_docs = "deny"`，外加 clippy 的 `unwrap_used` / `expect_used` / `panic` / `todo` / `print_stdout` / `print_stderr` 全部 deny。与 `apex-windows` 不同：当前 `src/` **没有任何 `unsafe` 代码**——原生信息通过 `Command::new("uname")` 获取，AppKit 侧尚未落地直接 FFI；它被列为白名单 crate 是为后续接入 `NSVisualEffectView` / `NSGlassEffectView` 预留边界。

- **依赖**：`apex-canvas`（路径扁平化/命中测试）、`apex-core`（`Rect`/`Point`）、`apex-platform`（`Backdrop`/`ScreenInfo`/`PollCadence`）、可选 `apex-log`（`logging`）。

## 已实现功能

`geometry.rs`：`NotchMode::{HardwareNotch, FloatingCapsule}`（有物理摄像头凹口时顶部两翼与外壳无缝衔接；无凹口屏退化为悬浮胶囊，绝不绘制假摄像头洞）；`NotchMetrics::{new, with_zoom, ear_width, open_width, open_height, zoom}`（耳宽夹 `0..=240`、展开宽 `220..=1200`、展开高 `80..=640`、zoom `0.5..=2.5`，默认 `new(64.0, 520.0, 220.0)`）；`NotchGeometry::{mode, camera_gap, closed, hovered, open, canvas, contour_at}`（`canvas` 是固定透明窗口，含 12% 弹簧超调与 3σ 阴影可达范围 `reach = 19.5 * 3.0 * zoom`）；`compute_notch_geometry(screen, metrics)`（按 `detect_notch_gap()` 判定模式，窄屏返回 `None`）；`NotchContour::{verbs, bounds, flatten, contains}`（`contains` 以 0.5 容差扁平化后做 `NonZero` 点内判定）。

`controller.rs`：

- `NotchState::{Closed, Hovered, Open}`；`NotchFrame::{state, hover_progress, open_progress, contour, mouse_passthrough, is_animating, poll_cadence}`。
- `NotchController::{new, set_reduced_motion, set_locked, set_state, set_geometry, tick}`：双弹簧（hover 360/32、open 280/26）、`reduced_motion` 直接落位、`locked` 冻结推进、`tick` 返回同步的 `NotchFrame`。
- 轮询节奏：锁定 → `Idle`；动画中或光标在顶部 120pt 热区 → `Active`；`Open` 静止 → `Warm`；其余 → `Idle`。

`blur.rs`：`ProgressiveBlurGeometry::{window_rect, blur_radius, feather_stops}` 与 `compute_progressive_blur(open_rect, open_t, zoom)`：光环 `(36.0 * zoom).max(16.0)`、半径 `24.0 * t * zoom`、4 个 `(position, alpha)` 羽化停点。

`bridge.rs`：

- `MacCapabilities::{custom, is_macos, supports_vibrancy, supports_liquid_glass, supports_non_activating_panel, reduce_transparency, reduce_motion}`；`detect_capabilities()` 以 Darwin 内核主版本 `>= 25`（macOS 26+）判定 Liquid Glass，其余平台全 false。
- `ResolvedBackdrop::{SolidFallback, Vibrancy{dark}, LiquidGlass{clear}}` 与 `resolve_backdrop(requested, caps)` 组成降级链；`BridgeError::{UnsupportedPlatform, NoScreens}`；`screens_or_fallback()` 返回确定性的 1512×982 @2x 非刘海屏描述符。

## 实现原理

### 固定 7 段拓扑的单轮廓插值

三态动画不重建路径，而是在**同一拓扑**上插值控制点：固定生成 7 个 verb（`MoveTo` + 2×`LineTo` + 4×`CubicTo` + `Close`），保证 Closed / Hovered / Open 的命令数完全相同——轮廓、原生遮罩与 UI 严格同帧同步。

```rust
// crates/apex-macos/src/geometry.rs
// Fixed 7-verb single topology so every animation state shares identical command count.
let mut path = Path::new();
path.move_to(left - f, top)
    .cubic_to(left - f * 0.3, top, left, top + f * 0.4, left, top + f)
    .line_to(left, bottom - r)
    .cubic_to(left, bottom - r + rk, left + r - rk, bottom, left + r, bottom)
    // ... 右侧镜像 + close()
```

`corner_radius` 用 `k = 0.552_284_8` 把四分之一圆近似为三次贝塞尔；`flare` 在 `HardwareNotch` 下为 `(10.0 + 4.0 * open_t).clamp(6.0, 18.0)`，`FloatingCapsule` 恒为 0。

```mermaid
classDiagram
    class NotchGeometry {
        mode: NotchMode
        closed: Rect
        open: Rect
        canvas: Rect
        +contour_at(hover_t, open_t) NotchContour
    }
    class NotchContour {
        verbs: Vec~PathVerb~
        +flatten(tolerance) Vec~Point~
        +contains(point) bool
    }
    class NotchController {
        state: NotchState
        hover_spring: SpringScalar
        open_spring: SpringScalar
        +tick(dt, cursor) NotchFrame
    }
    class NotchFrame {
        hover_progress: f32
        open_progress: f32
        contour: NotchContour
        mouse_passthrough: bool
        poll_cadence: PollCadence
    }
    NotchGeometry --> NotchContour : contour_at
    NotchController --> NotchGeometry
    NotchController --> NotchFrame
    NotchFrame --> NotchContour
```

### 半隐式欧拉弹簧 + 稳定性钳制

```rust
fn step(&mut self, dt_secs: f32, reduced_motion: bool) -> bool {
    if reduced_motion { self.value = self.target; self.velocity = 0.0; return false; }
    let dt = dt_secs.clamp(0.0, 0.05);
    let disp = self.value - self.target;
    let accel = -self.stiffness * disp - self.damping * self.velocity;
    self.velocity += accel * dt;
    self.value += self.velocity * dt;
    // 静止判定：|value - target| < 0.001 且 |velocity| < 0.005
    // ...
}
```

`dt` 上限 0.05 防止长时间挂起后的单步爆炸；`open_progress` 允许短暂超过 `1.0`（欠阻尼超调），`canvas` 的 12% 边距正是为它预留。

### 材质降级链

`resolve_backdrop` 先判 `caps.reduce_transparency || !caps.is_macos` → 直接 `SolidFallback`；否则按请求值逐级回退：`LiquidGlass` 不可用 → `Vibrancy { dark: !clear }` → `SolidFallback`。`MacCapabilities::custom(...)` 允许测试构造任意能力组合，`tests/bridge.rs` 用四层嵌套循环穷举 2×2×2×2 矩阵。

## 使用方式

```rust
use apex_core::{Point, Rect};
use apex_macos::{NotchController, NotchMetrics, NotchState, compute_notch_geometry};
use apex_platform::ScreenInfo;

let frame = Rect::from_xywh(0.0, 0.0, 1512.0, 982.0).expect("frame");
let screen = ScreenInfo::new(0, "Display", frame, frame, 2.0, 0.0, None, None);
let geometry = compute_notch_geometry(&screen, NotchMetrics::default().with_zoom(1.25))
    .expect("geometry");
let mut controller = NotchController::new(geometry);

controller.set_state(NotchState::Open);
let frame_out = controller.tick(0.016, Some(Point::new(756.0, 40.0)));
assert!(frame_out.is_animating());
assert!(!frame_out.mouse_passthrough()); // 光标在轮廓内，捕获指针
assert!(!frame_out.contour().flatten(0.5).is_empty());

// 材质降级：非 macOS 时恒为纯色。
use apex_macos::{ResolvedBackdrop, detect_capabilities, resolve_backdrop};
use apex_platform::Backdrop;
let caps = detect_capabilities();
if !caps.is_macos() {
    assert_eq!(resolve_backdrop(Backdrop::LiquidGlass { clear: false }, caps),
        ResolvedBackdrop::SolidFallback);
}
```

## 已知限制

- `detect_capabilities()` 在 macOS 上通过 `Command::new("uname").arg("-r")` 解析内核主版本，在无 `uname` 的沙箱环境中返回 `None`（即判定不支持 Liquid Glass）；`reduce_transparency` / `reduce_motion` 恒为 `false`，尚未读取系统辅助功能设置。
- `screens_or_fallback()` 是**确定性占位**：不查询真实显示器，恒返回单个 1512×982 @2x 描述符；真正的 AppKit 屏幕枚举尚未实现。
- `bridge.rs` 没有实际调用任何 AppKit API，`ResolvedBackdrop` 只是决策结果，不含应用逻辑；`NotchContour::contains` 每次调用都重新以 0.5 容差扁平化，高频命中测试需要调用方自行缓存。
- 几何以逻辑坐标计算，HiDPI 由调用方按 `ScreenInfo::scale()` 换算。

## 测试与校验

```sh
cargo test -p apex-macos --all-targets
cargo clippy -p apex-macos --all-targets -- -D warnings
```

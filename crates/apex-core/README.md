# apex-core

Apex 框架最底层的几何、颜色、定点数学、相机投影与节点身份类型库；不依赖渲染、窗口系统与日志，是 scene / layout / render / input 共同依赖的类型基座。

## 模块作用

- **类型基座**：为上层提供无平台绑定的纯数据类型（`Point` / `Rect` / `Color` / `Fixed` / `NodeId` 等），保证同一套坐标与颜色语义在软件渲染、GPU 渲染、命中测试之间一致。
- **依赖边界**：只依赖 `slotmap`（代际键）与 `apex-macros`（`Getter` / `Setter` / `AllArgsConstructor` 派生），不依赖渲染、窗口系统或日志 crate。
- **被依赖面**：`apex-scene`、`apex-layout`、`apex-render`、`apex-software`、`apex-components`、`apex-runtime`、`apex-platform` 等直接使用本 crate。
- **安全约束**：工作区 lint 统一设置 `unsafe_code = "forbid"` 与 `missing_docs = "deny"`，本 crate 全部为安全 Rust，公开 API 均带文档。

## 已实现功能

### 几何（`geometry.rs`）

- `PhysicalSize`：`new(width, height)`、`is_drawable()`（两轴均非零），表示物理像素尺寸。
- `Point`：`ZERO`、`new(x, y)`、`from_fixed(x: Fixed, y: Fixed)`——Q24.8 转 `f64` 逻辑坐标精确无损。
- `Rect`：`from_xywh` / `from_edges` 以 `Option` 强制“有限且严格正面积”不变量（拒绝 NaN/Inf/零宽/负宽）；`edges()`、`size()`、`area()`、`union()`、`intersect()`（零面积交集返回 `None`）、`contains()`（左闭右开半开区间，NaN 不命中）。
- `RoundedRectHit`：`new(bounds, radius)` 半径钳制到短边一半，`with_rotation_radians` 绑定绕中心顺时针旋转，`signed_distance(point)` 返回精确圆角矩形 SDF，`contains()` 以 `<= 0` 判定命中；非有限查询点返回 `INFINITY`。

### 颜色（`color.rs`）

- `Color`（不透明 sRGB）：`rgb32()` 打包 `0x00RRGGBB`；`linear_rgb()` / `from_linear_rgb()` 基于 256 项 `LazyLock` 传递曲线表；`relative_luminance()`、`contrast_ratio()`、`meets_wcag_aa()`（≥4.5）、`meets_wcag_aa_large()`（≥3.0）。
- `lift_contrast(background, target)`：OKLab 亮度二分（18 轮），保持色相并随亮度收敛色度，无法达标时回退黑/白。
- `from_oklch(lightness, chroma, hue_deg)`、`mix_oklab(other, ratio)`、`derive_interactive_palette(dark_surface)` 生成 `SeedPalette { base, hover, pressed, subtle, border, on_accent }`。
- `OklabColor`：`new`、`from_color`（Ottosson 参考矩阵 + 立方根）、`lerp`、`to_color`（反向矩阵 + sRGB 编码）。
- `Rgba`（直通 alpha）：`new`、`with_alpha_fraction`（对应 Tailwind `/50` 语义）、`srgb_premultiplied()`、`linear_premultiplied()`；`From<Color>` 默认 alpha=255。

### 定点数学（`fixed.rs` / `fixed64.rs` / `fixed_math.rs`）

- `Fixed`（Q24.8，`i32` 私有存储）：`from_bits/to_bits/from_int/checked_ratio/from_ratio/to_int/trunc_to_int/round/ceil/floor/from_f32/to_f32/abs/is_integer/fract`；常量 `ZERO/HALF/ONE/MAX/MIN/PI`；实现 `Add/Sub/Mul/Div/Neg` 与 `AddAssign/SubAssign`、`Mul<i32>/Div<i32>`、`From<i32/u16/u32/f32>`、与 `i32` 的 `PartialEq/PartialOrd`。
- `Fixed64`（Q48.16，`i64`）：`from_bits/to_bits/from_int/from_ratio/to_int/abs/from_fixed/to_fixed/from_f32/to_f32/sqrt/rsqrt/mul_wide/div_wide`，与 `Fixed` 双向 `From`。
- 高级数学（`fixed_math.rs`，全部为 `const fn` 纯安全实现）：两类型共有 `saturating_abs`、`clamp_range`、`rsqrt`、`lerp`（`Fixed` 用 64 位、`Fixed64` 用 128 位中间值）与 `sin` / `cos` / `atan2`；`Fixed` 额外有 `sqrt`（基于 `isqrt_u128` 的整数平方根）、`tan`、`to_fixed64` / `from_fixed64_saturating`；`Fixed64::sqrt` 位于 `fixed64.rs`（`u128::isqrt`）。两类型都实现裁尾随零的十进制 `Display`。

### 身份、交互与投影

- `NodeId`：`slotmap::new_key_type!` 生成的代际键，删除后旧键不会被复用，供 scene / layout / input 共享同一节点身份。
- `CursorStyle`：语义光标枚举（`Default/Pointer/Text/Crosshair/Move/NotAllowed/Wait/Grab/Grabbing/ResizeHorizontal/ResizeVertical/ResizeNwse/ResizeNesw`），`Default` 为默认值，由组件声明、平台窗口负责映射为系统光标。
- `Camera3D`：`new(position, fov_y_deg, near, far)`（fov 钳制 15°–140°，NaN 回退 60°，`near ≥ 0.01`，`far ≥ near+1`）；`project(world, viewport)` 返回 `Option<([f32; 2], f32)>`，深度越界、非有限输入或非法视口返回 `None`。

## 实现原理

```mermaid
classDiagram
    direction LR
    class Color
    class OklabColor
    class Rgba
    class SeedPalette
    class Rect
    class RoundedRectHit
    class Point
    class Fixed
    class Fixed64
    Color --> OklabColor : from_color / to_color
    Color --> SeedPalette : derive_interactive_palette
    OklabColor --> Color : to_color
    Rgba --> Color : color + alpha
    RoundedRectHit --> Rect : bounds
    Rect --> Point : contains(point)
    Fixed --> Fixed64 : to_fixed64
    Fixed64 --> Fixed : to_fixed
```

1. **sRGB 传递函数表**：线性化只针对 256 个可能的字节值，`LINEAR_SRGB` 在首次使用时构建并被所有路径复用，避免逐像素 `powf`。

```rust
// crates/apex-core/src/color.rs
static LINEAR_SRGB: LazyLock<[f64; 256]> = LazyLock::new(|| {
    std::array::from_fn(|channel| {
        let encoded = channel as f64 / 255.0;
        if encoded <= 0.04045 {
            encoded / 12.92
        } else {
            ((encoded + 0.055) / 1.055).powf(2.4)
        }
    })
});
```

2. **圆角矩形精确 SDF**：先把查询点逆旋转进本地坐标系，再按 IQ 的圆角盒 SDF 计算；旋转只影响距离与命中，不改变包围盒。

```rust
// crates/apex-core/src/geometry.rs
let qx = lx.abs() - half_w + self.radius;
let qy = ly.abs() - half_h + self.radius;
qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - self.radius
```

3. **定点乘除的宽中间值**：`Fixed * Fixed` 用 `i64` 中间值后右移 8 位并保留低 32 位；`Fixed64` 的普通乘法同样以 `i64` 中间值重缩放（注释明确会丢弃高位），需要完整精度时使用 `mul_wide` / `div_wide` 的 `i128` 路径。

4. **三角函数共享 Q48.16 内核**：`Fixed::sin/cos/tan/atan2` 先左移 8 位提升到 Q48.16，交给 `sin_q16_bits` / `atan2_q16_bits` 计算后再带符号四舍五入回 Q24.8，保证两个精度层结果一致。

5. **`lift_contrast` 二分策略**：以背景相对亮度 `0.179` 为分界决定提亮或压暗方向，在 OKLab 的 `L` 轴上二分 18 次，同时按 `1 - mid*0.65` 收缩 `a/b`，减少 sRGB 裁剪造成的偏色。

## 使用方式

```rust
use apex_core::{Color, Fixed, PhysicalSize, Point, Rect, RoundedRectHit};

fn main() {
    // 严格正面积矩形：非法输入返回 None。
    let rect = Rect::from_xywh(10.0, 20.0, 120.0, 48.0).expect("positive rect");
    assert!(rect.contains(Point::new(10.0, 20.0)));
    assert!(!rect.contains(Point::new(130.0, 20.0))); // 右边界不含

    // 圆角 + 旋转命中测试：中心点必然在形状内部。
    let hit = RoundedRectHit::new(rect, 12.0).with_rotation_radians(0.25);
    assert!(hit.contains(Point::new(70.0, 44.0)));
    assert!(hit.signed_distance(Point::new(70.0, 44.0)) <= 0.0);

    let size = PhysicalSize::new(1920, 1080);
    assert!(size.is_drawable());

    // 由单一强调色派生交互态，并保证 on_accent 达到 WCAG AA。
    let accent = Color::rgb(24, 144, 255);
    let palette = accent.derive_interactive_palette(true);
    assert!(palette.on_accent().meets_wcag_aa(*palette.base()));

    // Q24.8 精确插值：0.5 + (2 - 0.5) * 0.5 = 1.25。
    let value = Fixed::from_ratio(1, 2).lerp(Fixed::from_int(2), Fixed::HALF);
    assert_eq!(value.to_f32(), 1.25);
}
```

## 测试与校验

```sh
cargo test -p apex-core --all-targets
cargo clippy -p apex-core --all-targets -- -D warnings
```

测试覆盖：`tests/geometry.rs` + `tests/geometry_boundaries.rs`（半开区间、非法轴、交集）、`tests/color.rs` + `tests/color_boundaries.rs`（线性光、预乘 alpha、OKLab 往返、WCAG 提升）、`tests/fixed_point.rs` / `tests/fixed_math.rs` / `tests/fixed64.rs` / `tests/fixed64_independent.rs`（位级边界、宽中间值、三角与开方证书）、`tests/id.rs`（`NodeId::default()` 为 null 身份、可哈希去重）。

**已知限制**：`Fixed` / `Fixed64` 的普通 `+ - * /` 与 `abs` 遵循 Rust 溢出检查（debug 下溢出 panic，release 下回绕）；`Fixed::from_ratio` 在分母为零或结果越界时 panic，需可恢复错误请用 `checked_ratio`；`Fixed64` 的普通 `Mul`/`Div` 使用 `i64` 中间值会丢弃高位，完整精度须用 `mul_wide` / `div_wide`；`Fixed64::rsqrt` 对非正输入返回 `i64::MAX` 位（与 `Fixed::rsqrt` 返回 `ZERO` 不一致）；`Rect` 只接受严格正面积，零面积矩形（例如完全贴合边缘的命中区）无法表示。

# apex-test

Apex 的无头确定性测试工具包：`Harness` 在无 GPU、无显示服务器的环境下驱动完整 UI 帧，`SceneQuery` 对保留 UI 树与场景做结构断言，`compare_golden` 提供逐通道容差与遮罩的像素回归比对，另附确定性模糊驱动、泄漏守卫与刷新率性能门禁。

## 模块作用

- **定位**：供 `apex-components` / `apex-runtime` / 各业务 crate 的集成测试共用。它不实现控件，也不实现渲染，只把 `HeadlessWindow`（软件光栅化）+ `ViewHost`（响应式视图宿主）+ `ManualClock`（可手动推进的时钟）拼成一个可断言的最小运行环境。
- **依赖**：`apex-components`（`Element` / `Ui` / `Role` / `TextCommand`）、`apex-runtime`（`HeadlessWindow` / `ViewHost` / `ManualClock`）、`apex-scene`（`Scene`）、`apex-core`（`Rect` / `Point` / `PhysicalSize`）、`apex-reactive`；可选 `logging`。
- **边界**：没有真实窗口、输入法、GPU 后端或字体系统；`advance` 只推进测试时钟，不会自行触发重绘，需要显式调用 `run_frame`。

## 实现原理

### 1. `Harness` 的组成

```mermaid
flowchart TD
    H["Harness"] --> W["HeadlessWindow<br/>Scene + Framebuffer + FrameStats"]
    H --> V["ViewHost<br/>Reactive graph + mounted Ui"]
    H --> C["ManualClock<br/>Instant 手动推进"]
    V -->|"update_scene 内调用 sync_at"| W
    W -->|"render 软件光栅化"| F["pixels: 0x00RRGGBB"]
    Q["SceneQuery"] -->|"只读借用"| V
    Q -->|"paint_items 计数"| W
```

`Harness::new` 依次构造 `HeadlessWindow::new(size, background)`、`set_scale_factor`、`ViewHost::new(graph, build)`、`ManualClock::new(Instant::now())`，然后立即跑一帧（`sync_at` + `render`）。因此构造成功即意味着初次布局与软件渲染都已通过，`pixels()` 立即可用。`run_frame` 把 `clock.now()` 作为动画时间戳传给 `sync_at`，再用 `HeadlessWindow::render()` 的返回值表示「本帧是否真的光栅化」——`HeadlessWindow` 内部维护 `pending` 脏标记，静止时返回 `false`，所以测试可以断言零空转帧。`click` 把一次点击拆成 `Move → Down → Up` 三次 `pointer_input`；`scroll` 调 `ui.scroll_by`；`edit_text` 把 `TextCommand` 交给当前焦点输入框；三者都在末尾调用 `run_frame`。`advance` 只做 `clock.advance` 并忽略其 `Result`，因此**推进时钟不会自动重绘**，动画类断言必须先 `advance` 再显式 `run_frame`。

### 2. `SceneQuery`：结构断言而非截图

`SceneQuery<'a>` 同时只读借用 `&Ui` 与 `&Scene`，不持有任何可变状态。`all_nodes` 从 `ui.view()` 出发做显式栈的先序遍历：先 `push` 根，弹出后按 `children().iter().rev()` 逆序入栈，从而保证输出顺序与视觉树顺序一致。`find_by_role` 与 `find_by_label` 都在 `all_nodes()` 上线性查找，标签匹配的是 `ui.label(id)`（可访问名或静态文本）的完整相等，而非子串。`bounds` / `role` / `hit_test` 直接转发给 `Ui`；`paint_item_count` 读 `scene.paint_items().len()`，用于断言「有没有产生绘制」。未挂载时 `Harness::query()` 返回 `HarnessError::NotMounted`，而 `SceneQuery` 本身在空树上返回空结果。

### 3. `compare_golden`：逐通道绝对差 + 半开遮罩

参数是行主序 `0x00RRGGBB` 像素切片与物理尺寸。核心循环逐像素：先判断是否落在任一遮罩矩形内（`x >= left && x < right && y >= top && y < bottom`，半开区间，因此相邻遮罩不会重复排除），跳过则 `compared` 不加；否则取 `max_rgb_delta`：分别对 R/G/B 三个 8 位通道做 `abs_diff` 后取最大值。注意比较的是**单通道最大差**而非欧氏距离，且用 `u32::abs_diff` 避免无符号回绕。差值 `> tolerance` 才计入 `mismatch_pixels`，并记录第一个 `(x, y)`。`max_channel_delta` 记录全部被比较像素中的最大通道差，即使未超容差也会更新，便于诊断。切片长度与 `width * height` 不一致时直接短路：`compared = 0`、`mismatch = total.max(1)`、`max_channel_delta = 255`、`first_mismatch = Some((0, 0))`，不会因越界读取而 panic。`GoldenDiff::default()` 采用 `3/255` 容差，`GoldenDiff::new(tolerance)` 显式指定，`with_mask` 可链式追加任意多个 `Rect` 遮罩。

### 4. 辅助组件

`FuzzDriver` 是种子化的 xorshift64*（种子为 0 时替换为固定常量），在 `run(&mut Harness, steps)` 中按 `next_u64() % 3` 选择点击、滚动或空帧，坐标由 `next_f64` 限幅到视口内；相同种子在相同构建函数下逐像素可复现。`LeakGuard` 用 `Arc<AtomicUsize>` 计数，`track()` 返回 `LeakToken`，token drop 时 `fetch_sub`，`assert_zero_leaks` 在非零时以 `HarnessError::Render` 报出剩余数量。`BenchGate::evaluate` 对样本排序后用 nearest-rank 计算 p50/p95/p99；`passed` 要求 p95 不超过硬上限，`hit_target_tier` 要求 p50 不超过拉伸目标。`RefreshTier::{Hz120, Hz144, Hz165, Hz180}` 提供 8.33 / 6.94 / 6.06 / 5.56 ms 预算与 `classify`。`TokenStyleLinter` 统计设计令牌引用率（字面量 hex 零容忍、数值偏差 ≤ ±10%），`UiSimulator` 提供 `register_control` / `find` / `click` / `typewrite` 的轻量交互模拟；`state_matrix!` 宏则按 `WidgetStateKind::ALL × ThemePreset::ALL` 校验每个控件的状态矩阵是否齐全。

## 功能清单

- **`Harness`**：`new`（构造即跑首帧）、`run_frame`（返回是否真实光栅化）、`click` / `scroll` / `edit_text`、`advance`、`clock`、`pixels`、`stats`、`size`、`query`。
- **`SceneQuery`**：`find_by_role`、`find_by_label`、`bounds`、`role`、`hit_test`、`all_nodes`（先序）、`paint_item_count`。
- **黄金图像**：`compare_golden`、`GoldenDiff::{new, with_mask, tolerance, masks}`、`GoldenReport::{passed, total_pixels, compared_pixels, mismatch_pixels, max_channel_delta, first_mismatch}`。
- **稳定性与性能**：`FuzzDriver` / `FuzzReport`、`LeakGuard` / `LeakToken`、`BenchGate` / `BenchGateReport` / `RefreshTier`。
- **风格与流程**：`TokenStyleLinter` / `StyleDeclAudit` / `TokenLintReport`、`UiSimulator`、`state_matrix!` 宏。
- **错误**：`HarnessError::{Ui(UiError), Render(String), NotMounted}`（`#[non_exhaustive]`），由 `Harness` 的 `new` / `run_frame` / `click` / `scroll` / `edit_text` / `query` 统一返回。

## 使用方式

```rust
use std::time::Duration;

use apex_components::{Element, Role};
use apex_core::{Color, PhysicalSize, Point, Rect};
use apex_reactive::Reactive;
use apex_test::{GoldenDiff, Harness, compare_golden};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let graph = Reactive::default();
    let count = graph.signal(0_u32);
    let counter = count.clone();
    let size = PhysicalSize::new(320, 160);
    let mut harness = Harness::new(size, 1.0, Color::rgb(250, 250, 250), graph, move || {
        let pressed = counter.clone();
        Element::column([
            Element::text(format!("Clicks: {}", counter.get())),
            Element::button("Tap", move || pressed.update(|v| *v += 1))
                .width(100.0)
                .height(36.0),
        ])
    })?;

    let button = harness.query()?.find_by_role(Role::Button).ok_or("no button")?;
    let [l, t, r, b] = harness.query()?.bounds(button).ok_or("no bounds")?.edges();
    let center = Point::new(f64::from((l + r) * 0.5), f64::from((t + b) * 0.5));

    let before = harness.pixels().to_vec();
    assert!(!harness.run_frame()?); // 静止帧不产生光栅化
    assert!(harness.click(center)?);
    assert_eq!(count.get(), 1);
    assert!(harness.query()?.find_by_label("Clicks: 1").is_some());

    // 未加遮罩时检测到文字区域变化；整屏遮罩后应通过。
    let unmasked = compare_golden(size, harness.pixels(), &before, &GoldenDiff::new(3));
    assert!(!unmasked.passed());
    let mask = Rect::from_xywh(0.0, 0.0, 320.0, 160.0).ok_or("mask")?;
    let masked = compare_golden(
        size,
        harness.pixels(),
        &before,
        &GoldenDiff::new(3).with_mask(mask),
    );
    assert!(masked.passed());
    harness.advance(Duration::from_millis(16));
    Ok(())
}
```

## 测试验证

```sh
cargo test -p apex-test --all-targets --all-features
cargo clippy -p apex-test --all-targets --all-features -- -D warnings
```

覆盖分布：`tests/harness.rs`（点击驱动响应式按钮、遮罩黄金差、空转帧）、`tests/golden.rs`（精确长度、容差与半开遮罩）、`tests/query.rs`（未挂载查询与先序遍历）、`tests/fuzz.rs`（种子复现、零步、泄漏与性能门禁）、`tests/perf_tiers.rs`（120/144/165/180 Hz 分层与实时帧时间）、`tests/harness_boundaries.rs`（非法缩放与无输入目标）、`tests/v6_state_matrix_macro.rs`（20 个核心控件的状态矩阵宏）。其余 `tests/*.rs` 以本工具包驱动各控件的行为断言。

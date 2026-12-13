# apex-web

WebAssembly 宿主运行时：把保留式 `Element` 树用软件光栅渲染成 RGBA 字节，供 JS 画布 `ImageData` 直接上传；指针/滚动事件按逻辑坐标转发回 `Ui`。

## 模块作用

- **定位**：浏览器作为 Apex 的另一个「宿主」，与 `apex-runtime` 的原生窗口同级。它不复用 wgpu——Web 目标是 `wasm32-unknown-unknown`，走 `apex-software` 的纯 Rust 光栅，产物是一块可上传的像素缓冲。
- **被依赖**：无。宿主应用把它编成 `cdylib` 后用 `wasm-bindgen` 或裸 C ABI 导出。
- **边界**：不含 DOM 无障碍代理（AccessKit 浏览器桥），不自带系统字体（Web 无系统字体可发现，必须由宿主 `register_font` 注入），不实现浏览器 History/URL 集成。

## 实现原理

### 渲染管线

```mermaid
flowchart LR
    A["build: Fn() -> Element"] --> B["Ui::set_view"]
    B --> C["Taffy 布局 + 场景投影"]
    C --> D["Scene"]
    D --> E["Framebuffer（软件光栅）"]
    E --> F["RGBA8 Vec"]
    F --> G["JS: ImageData → canvas.putImageData"]
```

`WebHost::render` 只在 `dirty` 时重建：`set_view` → `Framebuffer::render` → 拷贝到 `rgba`。尺寸变化、指针事件、滚动、`tick` 都会置脏。

光栅是**整帧**的，没有损伤区优化——浏览器侧本来就要整块上传 `ImageData`，局部更新省不下带宽。这与原生软件路径（有 `SoftwareDamageState`）不同，是有意的取舍。

### 逻辑时钟

WebAssembly 里没有 `Instant::now()` 这样的系统时钟可用。宿主每帧调用 `tick(delta_millis)`，`WebHost` 累计 `logical_millis` 并标记重绘。非法增量（零、负数、NaN）被忽略而不是累加，避免一次异常输入让时钟漂移。

真正的动画时间仍由 `Ui` 同步时传入的 `Instant` 决定；`logical_millis()` 只是让宿主能把累计毫秒换算成 `Instant` 再传进去。

### 输入路由

`pointer_move` / `pointer_down` / `pointer_up` / `pointer_leave` / `scroll` 全部收敛到 `Ui::pointer_input`，按逻辑坐标（除以 `scale` 得到物理像素）。命中、捕获、冒泡、悬停高亮都由 `apex-components` 的保留场景负责，宿主不做任何自定义分发。

### 字体注入

`Ui::register_font(bytes)` 把 TTF/OTF 交给 `TextSystem`，然后**清空测量缓存并标记布局脏**——字体集会改变字形度量，沿用旧宽度会让文本被截断或留白。这一步是 Web 宿主能显示文本的前提。

## 功能清单

| 能力 | 入口 | 说明 |
| --- | --- | --- |
| 创建宿主 | `WebHost::new(w, h, scale, build)` | 完成首帧布局，`scale` 为设备像素比 |
| 渲染 | `render()` | 返回 `&[u8]` RGBA8，长度 = w×h×4 |
| 尺寸变更 | `resize(w, h)` | 零尺寸夹到 1 |
| 逻辑时钟 | `tick(delta_ms)` / `logical_millis()` | WebAssembly 无系统时钟 |
| 指针 | `pointer_move/down/up/leave` | 逻辑坐标 |
| 滚动 | `scroll(x, y, dy)` | 正数向下/向右 |
| 字体 | `register_font(bytes)` | 改变度量后清缓存 |
| 访问 UI | `ui()` | 只读 `&Ui`，用于测试与检查器 |

## 使用方式

```rust,ignore
use apex_components::Element;
use apex_web::WebHost;

// 宿主创建后先注入字体，再渲染。
let mut host = WebHost::new(960, 600, 1.5, || {
    Element::column([
        Element::text("Hello from WebAssembly"),
        Element::button("Click me", || {}),
    ])
    .padding(24.0)
})?;
host.register_font(std::fs::read("Inter.ttf")?)?;

// 每帧：
host.tick(16.0);
let rgba: &[u8] = host.render()?;
// JS 侧：imageData.data.set(rgba); ctx.putImageData(imageData, 0, 0);

// 事件：逻辑坐标。
host.pointer_move(120.0, 80.0)?;
host.pointer_down(120.0, 80.0)?;
host.pointer_up(120.0, 80.0)?;
```

## 测试验证

```sh
cargo test -p apex-web
cargo clippy -p apex-web --all-targets -- -D warnings
```

5 项测试：

1. **端到端渲染与指针路由**——真实像素非全白、悬停改变像素、点击触发回调。
2. **逻辑时钟**——累计、非法增量忽略。
3. **尺寸变更**——像素数按 w×h×4 变化，零尺寸夹到 1。
4. **字体拒绝**——垃圾字节返回错误而不是 panic。
5. **滚动路由**——滚动后像素改变。

## 已知边界

- 整个 crate 在**原生目标**上也能编译与测试（测试就是这么跑的），但它的价值在 `wasm32-unknown-unknown` 产物。当前没有 Node/浏览器真机的自动验收；`evidence/` 下的 wasm 真跑记录来自更早的快照，不代表当前树。
- 没有 DOM 无障碍代理：屏幕阅读器在浏览器里读不到 Apex 的语义树。AccessKit 的浏览器桥未实现。
- 没有损伤区渲染，每帧整块上传。对高频交互页面，带宽是主要成本。
- `cdylib` + `rlib` 双产物：`rlib` 让原生测试可用，`cdylib` 供 wasm 打包。

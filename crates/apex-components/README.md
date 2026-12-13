# apex-components

Apex 的声明式作者层：保留式 `Element` 描述树、键控 reconciliation、组件作用域、纯 Rust CSS/Tailwind 样式引擎、统一浮层栈、虚拟化容器，以及按 Base + Recipe 分层的控件库。

## 模块作用

- **分层位置**：上方是 `apex-runtime`（`ViewHost`、帧循环）与 `apex-app`（应用层）；下方是 `apex-layout`（Taffy 封装）、`apex-reactive`（`Signal` / `Computed` / `Owner`）、`apex-text`（字形测量）与 `apex-core`（`NodeId` / `Rect` / 颜色）。
- **职责与边界**：把一次性的 `Element` 描述投影为保留式场景节点与 Taffy 布局节点；在节点身份稳定时复用节点、响应式作用域与测量缓存；只把脏节点的几何/绘制写回 `apex-scene`。不持有窗口、GPU 资源或事件循环，渲染后端由 `apex-runtime` 注入。

## 实现原理

### 1. 保留式 Element 树与键控 reconciliation

`Element`（`src/element.rs`）只是一次性描述：`key`、`role`、`label`、`style: apex_layout::Style`、`paint: PaintStyle`、`children`、`build: Option<Build>` 等字段。真正的身份保存在 `Ui.nodes: HashMap<NodeId, Mounted>`（`src/tree.rs`）中。

`Ui::set_view` 先调用 `validate`（深度上限 `MAX_DEPTH = 128`、同层重复 key 拒绝、文本输入值长度校验），再进入 `reconcile`。子节点匹配规则：

1. 有 `key` 的元素按 key 在上一帧同层 `by_key` 索引中查找；
2. 无 `key` 的元素按位置回退到 `previous[index]`，但要求该已挂载节点同样无 key；
3. 只有 `Mounted.role == element.role` 且 `scope.kind == build.kind`（`TypeId` 比较，`Build::PartialEq` 用 `Rc::ptr_eq`）时才执行 `update`，否则 `mount` 新节点；
4. 未复用的旧节点走 `forget`：递归 `node.owner.dispose()`、移除布局叶、移除场景节点。

顺序变化时只调用 `LayoutTree::reorder_children` 与 `Scene::reorder_children`，不重建节点。

```rust
// src/tree.rs:799-830（节选）
let by_key: HashMap<_, _> = previous.iter()
    .filter_map(|&id| Some((Rc::clone(self.nodes.get(&id)?.key.as_ref()?), id)))
    .collect();
// ……
let id = if let Some(id) = candidate
    && self.nodes.get(&id).is_some_and(|mounted| {
        mounted.role == element.role
            && mounted.scope.as_ref().map(|scope| scope.kind)
                == element.build.as_ref().map(|build| build.kind)
    }) {
    self.update(scene, id, element)?;
    id
} else {
    self.mount(scene, parent, element)?
};
```

```mermaid
sequenceDiagram
    participant Host as ViewHost / 宿主
    participant Ui as Ui::sync
    participant Tree as reconcile(tree.rs)
    participant Scope as Scope / Reactive
    participant Layout as LayoutTree(Taffy)
    participant Scene as apex-scene

    Host->>Ui: set_view(Element)
    Ui->>Tree: validate(深度 ≤ 128、重复 key)
    loop 每个子元素
        Tree->>Tree: key → by_key 查找 + role / build.kind 校验
        alt 命中且类型一致
            Tree->>Tree: update(): 复用 NodeId，仅在有差异时 set_style
        else 未命中
            Tree->>Scope: owner.child() + Scope::mount()
            Tree->>Layout: append(parent, id, style)
            Tree->>Scene: insert(parent, Node::default())
        end
    end
    Tree->>Layout: reorder_children(order)（仅顺序变化时）
    Tree->>Scene: forget + remove 未复用节点并 dispose owner
    Note over Ui,Scope: effect 失效写入 Updates 队列<br/>apply_component_updates 按 (depth, NodeId) 顺序应用
    Ui->>Layout: compute_incremental(extent, measure)
    Ui->>Scene: 仅重投影 paint_dirty / transform_dirty 节点
```

### 2. 组件作用域与 Owner 生命周期

`Element::component` 把 `Fn(Cx<'_>) -> V` 包成 `Build`；`mount` 时 `Scope::mount` 在该节点的 `Owner` 上注册一个 effect：`view: Signal<Build>` 变化即重新渲染，并把 `(version, Result<Element>)` 写入 `Updates`（`BTreeMap<(depth, NodeId), …>`），`apply_component_updates` 按祖先优先、且校验 `scope.version` 未被后续渲染覆盖。

`Cx` 提供 `use_signal` / `use_computed`，按 hook 游标顺序存储；数量或类型变化返回 `UiError::HookOrder`。`provide` / `inject` 沿 `Scope.parent` 弱引用链查找。`apex_reactive::Owner::dispose` 先逆序销毁子 `Owner`，再逆序执行各作用域的 `on_cleanup` 回调；`Mounted::owner` 由 `parent.owner.child()` 派生，因此 `on_mount` 里注册的 effect、信号与清理函数随节点身份一起存活或消亡，换序不会重跑。

### 3. 布局：Taffy 桥接

`Ui` 持有一棵 `apex_layout::LayoutTree`（内部是 Taffy，关闭取整以保留分数坐标）。`Ui::new` 以百分比尺寸的 flex column 作为根；`mount` 调 `append`，`update` 中 `node.style != element.style` 时才 `set_style`，文字内容或字体变化则 `invalidate` 并递增 `content_rev`。

`Ui::layout` 调 `LayoutTree::compute_incremental`，测量回调 `measure` 命中 `MeasurementCache`，缓存键为 `(NodeId, content_rev, known 宽高, available 宽)`，刻意忽略垂直可用空间以提高跨帧命中率。具有确定盒子的 `Role::Scroll` / `VirtualList` / `VirtualGrid` / `VirtualTree` 注册为 `LayoutDomainKind::ScrollViewport`，`Table` / `TableBody` 为 `DataGrid`，`Dialog` 为 `Overlay`，从而把重排限制在子树内。

`sync_at`（`src/paint.rs`）的帧顺序：`sync_fixed_portals` → 采样动画 → `reflow` 时 `layout()` → `layout_virtual_lists` → `refresh_geometry` → 仅遍历 `paint_dirty` 写场景。几何投影 `Projection` 统一合成滚动偏移、FLIP 缩放与物理像素吸附（`subpixel_layout` 可关闭吸附）。

```mermaid
flowchart LR
    E["Element 描述树<br/>element.rs"] --> V["validate + reconcile<br/>tree.rs"]
    V --> L["LayoutTree (Taffy)<br/>append / set_style / invalidate"]
    L --> M["measure 回调<br/>MeasurementCache"]
    M --> G["refresh_geometry<br/>Projection: 滚动 / FLIP / 吸边"]
    G --> P["paint: Quad / ShadowQuad / Text<br/>写入 Scene"]
    P --> S["apex-scene → apex-render / apex-software"]
```

### 4. 样式引擎（`src/css/`）

- **选择器与特异性**（`selector.rs`）：`Selector::parse_list` 解析类型/类/ID/属性/伪类与四种组合子；`Specificity { ids, classes, tags }` 按字段顺序派生 `Ord`，即 W3C `(a, b, c)` 字典序；`:not()` / `:is()` 取参数最大值，`:where()` 恒为 `(0,0,0)`。`StyleNode` 携带祖先链与前置兄弟供结构匹配。
- **层叠**（`stylesheet.rs`）：`StyleSheet::compute_style` 先继承 `color`/`font-size`/`font-family`/`font-weight`/`line-height`/`direction` 与自定义属性，再对全部命中声明按 `(important, specificity, source_order)` 排序，落盘 `--var` 后解析 `var()`，最后采样 `@keyframes`；结果经 `ComputedStyle::apply_to(Element)` 回到构建器。注意声明排序键把 `false < true`，因此 `!important` 最后写入而胜出。
- **运行期索引**（`runtime.rs`）：`StyleEngine::parse` 为扁平规则建 tag/class 倒排索引，`resolve_for(tag, classes, hovered, focused, disabled)` 只扫描候选规则；`resolve_node(node, ancestors, prev_sibling)` 处理 `:has()`、`:nth-child(An+B)` 等 L4 结构选择器；`mark_reason` / `dirty_nodes` 按 `StyleReason`（ClassChanged / StateChanged / ThemeChanged / MediaChanged / RuleAdded）分桶脏节点。
- **媒体与动画**：`MediaQuery` 支持 `min/max-width`、`prefers-color-scheme`、`prefers-reduced-motion`、`min-resolution`；`CssAnimationSpec::parse_shorthand` + `KeyframesRule::sample` 在 `elapsed_ms` 处插值。
- **原子类**（`utility_engine.rs`）：`UtilityCompiler::evaluate(&class_list, &StyleState)` 处理 Tailwind v4 / UnoCSS 候选（变体上限 64、快捷短语深度 5）。`Element::classes` 在构建期立刻应用布局类（`p-*`/`gap-*`/`w-*`/`text-*`），而 `hover:`/`active:`/`focus:`/`disabled:`/`dark:`/`rtl:`/`sm:`..`2xl:` 等交互与响应式变体在每次绘制时按 `Appearance` 重新求值，因此改主题/状态不会触发重排。
- **预处理器**：`compile_scss`（`$变量`、`@mixin`/`@include`、嵌套选择器展开）与 `LessCompiler`（`@import`、变量覆盖、source map、`CssLayerOrder`、`ContainerQueryRule`）。

### 5. 浮层栈与 z-index

`OverlayRoot`（`src/overlay.rs`）以单调自增的 `next_z`（默认从 `with_z_base(1000)` 起）为每次 `push` 分配 z 序号，出栈不复用，因此后弹出的浮层恒在更上层。`compute_overlay_rect` 先按 `OverlayKind` 决定锚定策略（Dialog / AlertDialog 居中、Drawer 贴右、Sheet 贴底、Toast 右下），再对 `Placement::{Top, Bottom, Left, Right}*` 做碰撞翻转——例如 Bottom 候选 `ab + gap` 放不下且翻转后不越上界时改用 `at - gap - h`——最后统一 `clamp` 到视口。`OverlayRoot` 还维护 `active_focus_trap`、`is_scroll_locked`、`handle_escape` 与 `handle_outside_click`，`relayout` 在窗口尺寸变化时重算全部矩形。

### 6. 虚拟化与窗口化

`virtual_list.rs` 的 `Rows` 只在视口区间内挂载行，`visible()` 走 `SizeTable::visible_range(offset, viewport, OVERSCAN=4)`，固定行高时退化为 `fixed_window` 除法。动态高度列表由 `SizeTable` 支撑：高度量化到 1/256 逻辑像素的 `u32`，前缀和用 `u64` 树状数组保存，`measure` 沿 `lowbit` 链更新，`offset_of` / `visible_range` 均为 `O(log n)`。每轮测量前后用 `anchor_at` / `offset_for` 保持领先行与行内偏移不跳动。`apex-virtual` 另提供 `KeyedAnchor<K>` 在数据重排后按业务键重新定位并搬迁实测高度（`remap_sizes`）。

窗口化执行是有界循环：`layout_virtual_lists` 最多 `LAYOUT_PASSES = 16` 轮「重算窗口 → 挂载 → 重排」，超限返回 `UiError::VirtualLayoutBudget`；单窗口上限 `MAX_MOUNTED = 1024` 行、`MAX_CELLS = 8192` 单元。`virtual_table_windowed` 用 `ColumnLayout`（固定前缀列 + `visible_scrollable_range`，overscan 2）实现最多 1024 列的水平窗口化，挂载的格与表头都带精确 `logical_column` 索引，供 AccessKit 与命中路由使用。

命中测试同样只服务于已挂载节点：`Ui::hit_test` 从焦点陷阱根（若有）开始，`hit_subtree` 逆序遍历子节点（后绘制者优先），裁剪子树在点外直接剪枝；`pointer_input` 按 capture → target → bubble 三阶段派发 `PointerEvent`，`focus_next` / `push_focus_trap` / `pop_focus_trap` 处理键盘焦点与模态陷阱。因此 10 万行列表的指针遍历成本与可见行数成正比。

## 功能清单

- **元素与组件运行时**：`Element`（`row` / `column` / `stack` / `scroll` / `text` / `fixed_text` / `button` / `browser_button` / `text_input` / `component` / `error_boundary`）、`Ui`、`Cx`、`IntoView`、`ComponentFailure`、`Props` / `Event<T>` / `Slot<T>`。
- **作者层宏**：`view!`（`Row`/`Column`/`Stack`/`Scroll`/`Text`/`Button`/`TextInput`，`if`/`for` 分支，`for` 强制 key）、`style!`、`#[component]`、`#[derive(Props)]`。
- **样式引擎**：`css::{StyleSheet, ComputedStyle, StyleEngine, Selector, Specificity, StyleNode, MediaQuery, KeyframesRule, UtilityCompiler, StyleState, LessCompiler, compile_scss}`。
- **主题与配置**：`Theme`（`LIGHT` / `DARK` / `CONTRAST` / `ELEMENT_PLUS_LIGHT` / `NAIVE_UI_LIGHT`）、`ColorToken`、`DesignTokens`、`UiConfig`、`ConfigOverrides`、`ConfigProvider`、`Density`、`Direction`、`SystemPreferences`、`ThemeDocument`、`import_shadcn_theme`。
- **浮层栈**：`OverlayRoot`、`OverlayRequest`、`OverlayEntry`、`OverlayKind`（10 种）、`Placement`（8 种）、`compute_overlay_rect`、`overlay_surface`。
- **表单**：`FormModel`、`FieldState`、`FieldRule`、`AsyncFieldRule`、`ValidationTrigger`、`ValidationIssue`、`FormValidationReport`、`form_item`。
- **虚拟化容器**：`Element::virtual_list`、`virtual_list_dynamic`、`virtual_grid`、`virtual_table`、`virtual_table_windowed`；`VirtualTree`、`TreeView`、`SectionList`。
- **数据模型**：`TableColumn`、`TableQuery`、`ColumnResizeState`、`TableState` / `TableSelection` / `TableSortState`、`DataGridModel`、`CellEditSession`、`DockWorkspace` / `layout_dock`、`InputMask`、`MenuBarModel`。
- **交互原语**：`PointerEvent` / `PointerInput` / `ClickTracker`、`FocusRingSpec`、`PressableState`、`RovingFocus`、`ClickOutsideDirective`、`RepeatClickDirective`、`TrapFocusDirective`、`MousewheelDirective`、`TouchSelection`、`TextInputClient`、`FileDrag`。
- **富文本与图标**：`RichTextModel` / `TextSpan` / `TextOverflow`、`IconRegistry::with_builtins`（200+ 内置矢量图标）。
- **动画**：`AnimatedContainer`、`AnimatedLayout`、`NumberAnimation`、`ParticleSystem`、`SharedElement`。
- **控件库**：`widgets/` 下 129 个顶层公有函数（其中 92 个 `*_view` 构造函数），按 Base（`BaseState` / `Variant` / `WidgetSize`）+ Recipe（`ResolvedRecipe`）分层，覆盖 `display` / `inputs` / `layout` / `navigation` / `catalog_v2` / `primitives_v2` / `views_v2` / `window` 等子模块。
- **可选日志**：启用 `logging` feature 后在主题合并、浮层弹入/关闭、组件错误边界等节点输出 `apex-log` 结构化事件。

## 使用方式

最小可编译片段（`Element` + `widgets::*`）：

```rust
use apex_components::widgets::{
    BaseState, CheckboxModel, Variant, WidgetSize, button_view, checkbox_view,
};
use apex_components::{Element, UiConfig};

fn demo() -> Element {
    let config = UiConfig::new();
    Element::column([
        checkbox_view("Enable sync", CheckboxModel::new(true), &config, || {}),
        button_view("Save", Variant::Primary, WidgetSize::Md, BaseState::new(), &config, || {}),
    ])
    .padding(12.0)
    .gap(8.0)
}
```

声明式模板与无头挂载（`view!` + `Ui`）：

```rust
use apex_components::{Ui, UiError, style, view};
use apex_core::PhysicalSize;
use apex_scene::Scene;
use apex_text::TextSystem;

fn mount() -> Result<(), UiError> {
    let view = view! {
        Column(styled: style! { padding: 24; gap: 12; }) {
            Text { "Apex" }
            Button(on_click: || {}) { "Add" }
            for row in ["One", "Two"] {
                Text(key: row) { { row } }
            }
        }
    };
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
    ui.set_view(&mut scene, view)?;
    ui.sync(&mut scene, PhysicalSize::new(320, 200), 1.0)
}
```

响应式组件（`#[component]` + hooks），结构取自 `crates/apex-runtime/examples/counter.rs`：

```rust
use apex_runtime::{
    Backend, Color, Cx, Element, Reactive, UiError, ViewHost, WindowOptions, component, run_view,
    style, view,
};

#[component]
fn Counter(mut cx: Cx<'_>) -> Result<Element, UiError> {
    let count = cx.use_signal(0_u64)?;
    let label = format!("Count: {}", count.get());
    Ok(view! {
        Column(styled: style! { padding: 24; gap: 12; }) {
            Text { { label } }
            Button(on_click: move || {
                count.update(|value| *value = value.saturating_add(1));
            }) { "Increment" }
        }
    })
}

fn main() -> anyhow::Result<()> {
    run_view(
        WindowOptions::new("Apex counter", 300, 140),
        Backend::Auto,
        Color::rgb(245, 248, 252),
        ViewHost::new(Reactive::default(), Counter),
    )
    .map(|_stats| ())
    .map_err(|error| anyhow::anyhow!("{error:#}"))
}
```

浮层与 z-index：

```rust
use apex_components::{OverlayKind, OverlayRequest, OverlayRoot, Placement};
use apex_core::Rect;

let viewport = Rect::from_xywh(0.0, 0.0, 800.0, 600.0).expect("viewport");
let anchor = Rect::from_xywh(120.0, 80.0, 40.0, 24.0).expect("anchor");
let mut overlays = OverlayRoot::with_z_base(1000);
let id = overlays.push(
    OverlayRequest::new(OverlayKind::Popover, "Filters", (240.0, 180.0))
        .anchor(anchor)
        .placement(Placement::BottomStart),
    viewport,
);
assert_eq!(overlays.get(id).map(|entry| entry.z()), Some(1000));
```

运行示例（组件目录、虚拟表格、网格、树）：

```sh
cargo run -p apex-runtime --example catalog -- --headless
cargo run -p apex-runtime --example catalog -- --software
cargo run -p apex-runtime --example virtual_table -- --measure
cargo run -p apex-runtime --example virtual_grid
cargo run -p apex-runtime --example virtual_tree
```

## 测试验证

```sh
cargo test -p apex-components --all-targets --all-features
cargo test -p apex-components --doc
cargo clippy -p apex-components --all-targets --all-features -- -D warnings
```

`crates/apex-components/tests/` 现有 52 个集成测试文件，覆盖保留式身份（`retained.rs`）、CSS 层叠与 L4 选择器、Less/SCSS、浮层摆放、表单与 IME、虚拟列表/表格/树、主题预设与 Token、模板宏与作者层等。

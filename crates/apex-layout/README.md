# apex-layout

基于 Taffy 的保留式布局引擎：在逻辑坐标中求解 Flex / Grid / Block，并提供增量重排、布局域隔离、固定定位视口求解、单帧多趟收敛与物理像素吸附。

## 模块作用

- **职责**：把 `apex-scene` 的节点身份映射为 Taffy 节点，维护样式、子节点顺序、脏标记与测量回调，输出窗口相对矩形；并向上层暴露布局域（滚动视口、浮层、数据网格）以把局部变更限制在子树内。
- **边界**：不拥有场景图——节点身份与父子关系来自调用方（`NodeId` 由 `apex-scene` 签发），布局树只镜像一份布局结构；不做绘制，不测量字形（由调用方通过 `measure` 回调注入），不做样式解析（由 `apex-components` 的 CSS/主题层完成）。
- **依赖**：`apex-core`（`NodeId`、`Rect`）、`taffy 0.16`（`std` + `taffy_tree` + `flexbox` + `grid` + `block_layout`）、`thiserror`、`apex-macros`（`Measurement` 访问器）；dev-dependency 为 `apex-scene`。
- **被依赖面**：`apex-components`（组件树、布局域管理、`compute_incremental` 驱动、固定水印容器）、`apex-runtime`（宿主帧循环）。

## 已实现功能

### 布局树（`tree.rs`）

- `LayoutTree::new(root: NodeId, style: Style)`：以场景节点为根，构造时 `TaffyTree::disable_rounding()`，保证计算阶段保留分数坐标。
- 结构变更：`append(parent, id, style)`、`remove_leaf(id)`（仅允许非根叶节点）、`reorder_children(id, &[NodeId])`（必须是当前子节点的排列，否则 `InvalidOrder`）、`set_style(id, style)`（样式相同则不失效）。
- 脏标记：`invalidate(id)` 将节点标脏，并把最近的 relayout boundary 记入待重排集合（找不到则退化为全量重排）；`set_relayout_boundary(id, enabled)` / `is_relayout_boundary(id)`；`set_fixed_root(id, enabled)` 注册视口固定根。
- 求解：`compute(space, measure)`、`compute_incremental(space, measure) -> Result<usize>`、`compute_convergent(space, max_passes, measure, should_discard) -> Result<ConvergenceReport>`、`compute_fixed(id, viewport, measure)`。
- 查询：`rect(id)`（窗口相对 border box）、`size(id)`、`content_rect(id)`（扣除 padding/border）、`snapped_rect(id, scale)`（每边 `round(edge * scale) / scale`，逻辑单位）、`last_pass_nodes()`。
- `Measurement { size, baseline }`：`with_all(size, baseline)` 构造，`size()` / `baseline()` 访问器；`baseline` 为可选首行垂直基线。`ConvergenceReport { passes, converged }`。
- `LayoutError`（`#[non_exhaustive]`）：`Missing(NodeId)`、`Duplicate(NodeId)`、`NotRemovable(NodeId)`、`InvalidOrder`、`InvalidExtent(f32)`、`Engine(TaffyError)`（`#[from]` 透传）。

### 布局域（`domains.rs`）

- `LayoutDomainKind`：`Root`、`ScrollViewport`、`Overlay`、`DataGrid`。`LayoutDomain`：`root()`、`kind()`、`is_relayout_boundary()`、`is_repaint_boundary()`、`is_dirty()`、`last_pass_nodes()`。
- `LayoutDomainManager`：`new()`、`register_domain(root, kind, relayout_boundary, repaint_boundary)`（注册即标脏）、`unregister_domain(root)`、`mark_node_dirty(node, parent_of)`（从父链向上找最近的 relayout boundary，找不到时若 `node` 自身是域则标脏自身）、`mark_domain_clean(root, pass_nodes)`、`clear_all_dirty()`、`dirty_domains()`、`domain(root)`、`len()` / `is_empty()`。
- `has_definite_box(style)`：`width` 与 `height` 均非 `auto` 时返回 `true`，用于判断节点能否成为重排边界。
- 重导出：`Size`、`style`、`AvailableSpace`、`Style`、`style_helpers`（`length` / `percent` / `fr` 等）直接转发自 Taffy。

## 实现原理

```mermaid
flowchart TD
    A["invalidate(id) / set_style(id, s)"] --> B{record_invalidation}
    B -->|根节点 / 尚未计算 / 已需全量| C[needs_full_layout = true]
    B -->|父链上存在 relayout boundary| D["dirty_boundaries.insert(boundary)"]
    C --> E["compute(space, measure)"]
    D --> F["compute_incremental(space, measure)"]
    E --> G["TaffyTree::compute_layout_with_measure(root)"]
    F --> H["以边界既定 size 作为 Definite 空间重算子树"]
    G --> I[save boundary_locations / computed_space]
    H --> I
    I --> J["compute_fixed_roots(viewport)"]
    J --> K["按深度排序，父固定根先算"]
    K --> L["rect / content_rect / snapped_rect"]
```

1. **分数坐标 + 末端吸附**：Taffy 侧关闭取整，`rect()` 返回亚像素精度；只有显式调用 `snapped_rect(id, scale)` 才把每边对齐到物理像素网格，避免相邻卡片出现 1px 缝（`retained.rs` 断言左右两卡共享 51.5 边界，并验证 1.5 倍缩放后左卡右边等于右卡左边）。

```rust
// crates/apex-layout/src/tree.rs
let [left, top, right, bottom] = self
    .rect(id)?
    .edges()
    .map(|edge| (edge * scale).round() / scale);
Rect::from_edges(left, top, right, bottom)
```

2. **重排边界隔离**：`record_invalidation` 从**父链**向上找最近的注册边界（边界自身样式变化仍可能改变父级尺寸）；找到则只把该边界加入 `dirty_boundaries`，否则退化为整树重排。

```rust
// crates/apex-layout/src/tree.rs
let mut cursor = self
    .nodes
    .get(&id)
    .copied()
    .and_then(|raw| self.tree.parent(raw));
while let Some(raw_parent) = cursor {
    if let Some(&parent_id) = self.tree.get_node_context(raw_parent)
        && self.relayout_boundaries.contains(&parent_id)
    {
        self.dirty_boundaries.insert(parent_id);
        return;
    }
    cursor = self.tree.parent(raw_parent);
}
self.needs_full_layout = true;
self.computed_space = None;
```

3. **子树增量求解**：`compute_incremental` 仅在“树已完成全量布局、可用空间未变、且存在脏边界”时走增量，否则回落 `compute`。对每个脏边界以最后一次布局的 `size` 作为 `Definite` 空间重算子树，并通过 `boundary_locations` 恢复原始偏移，保证兄弟与父级外框不受影响。

```rust
// crates/apex-layout/src/tree.rs（节选）
let prev_layout = *self.tree.layout(raw_boundary)?;
let boundary_space = Size {
    width: AvailableSpace::Definite(prev_layout.size.width),
    height: AvailableSpace::Definite(prev_layout.size.height),
};
// ...compute_layout_with_measure(raw_boundary, boundary_space, ...)
self.boundary_locations.insert(raw_boundary, saved_location);
```

4. **测量回调注入**：`measure_leaf` 包装 Taffy 的 `compute_leaf_layout`；`None` 时回退到 Taffy 已知 content 尺寸（或 `Size::ZERO`）。基线按 `measured_baseline + padding.top + border.top` 解析为 border-box 基线，支持 RTL 行内的 `AlignItems::BASELINE`。

5. **固定根与收敛**：每次 `compute` 后调用 `compute_fixed_roots`，按父链深度升序逐个以视口尺寸求解（父先子后），`rect()` 累加偏移时遇固定根即停，固定子树坐标相对视口。`compute_convergent` 则反复全量 `compute`，每趟后询问 `should_discard(&mut LayoutTree, pass)`，最多 `max(1, max_passes)` 趟，超限返回 `converged: false` 以防活锁。

6. **布局域管理器**：`mark_node_dirty` 用调用方的 `parent_of` 闭包向上查找最近 `relayout_boundary` 域，只把该域标脏；它与 `LayoutTree` 内部边界机制互补——前者做跨域路由与统计，后者做实际求解。

## 使用方式

```rust
use apex_layout::style::Display;
use apex_layout::style_helpers::{fr, length};
use apex_layout::{AvailableSpace, LayoutTree, Measurement, Size, Style};
use apex_scene::{Node, Scene};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // NodeId 由场景签发；布局树与场景共用同一身份空间。
    let mut scene = Scene::default();
    let root = scene.insert(None, Node::default())?;
    let grid = scene.insert(Some(root), Node::default())?;
    let left = scene.insert(Some(grid), Node::default())?;
    let right = scene.insert(Some(grid), Node::default())?;

    let mut tree = LayoutTree::new(root, Style {
        size: Size { width: length(104.0), height: length(44.0) },
        padding: length(2.0),
        ..Style::default()
    })?;
    tree.append(root, grid, Style {
        display: Display::Grid,
        size: Size { width: length(99.0), height: length(40.0) },
        grid_template_columns: vec![fr(1.0), fr(1.0)],
        ..Style::default()
    })?;
    tree.append(grid, left, Style::default())?;
    tree.append(grid, right, Style::default())?;
    tree.set_relayout_boundary(grid, true)?;

    let space = Size {
        width: AvailableSpace::Definite(104.0),
        height: AvailableSpace::Definite(44.0),
    };
    // 文本类叶节点通过回调提供固有尺寸与基线；None 表示尺寸由样式决定。
    tree.compute(space, |id, known, _| {
        (id == left).then(|| Measurement::with_all(
            Size { width: known.width.unwrap_or(20.0), height: 14.0 },
            Some(11.0),
        ))
    })?;
    let left_rect = tree.rect(left).expect("laid out");
    let snapped = tree.snapped_rect(left, 1.5).expect("valid scale");
    println!("left={:?} snapped={:?}", left_rect.edges(), snapped.edges());

    // 仅失效边界内部节点，增量重排不触及兄弟。
    tree.invalidate(left)?;
    println!("nodes laid out: {}", tree.compute_incremental(space, |_, _, _| None)?);
    Ok(())
}
```

## 测试与校验

```sh
cargo test -p apex-layout --all-targets
cargo clippy -p apex-layout --all-targets -- -D warnings
```

测试覆盖：`tests/tree.rs`（非法身份不改动已算结果、固定子树以视口为参照、嵌套固定根父先子后）、`tests/retained.rs`（分数网格共享吸附边界、缓存复用不重复测量、RTL 基线、可用空间变化触发重排）、`tests/relayout_and_converge.rs`（边界内增量重排不测兄弟、多趟收敛与上限截断）、`tests/v5_layout_domains.rs`（域路由只脏目标域、增量节点数显著小于全树）。

**已知限制**：`compute_incremental` 仅在“已全量布局 + 空间未变 + 有脏边界”时生效，其余情况静默回退全量；固定根需由调用方在样式上使用 `Position::Fixed` 与视口尺寸，布局树不做校验；`rect()` 在未布局、已删除或祖先不可见时返回 `None`；`snapped_rect` 只返回逻辑单位矩形，物理像素写回由渲染/软件层负责；`LayoutDomainManager` 与 `LayoutTree` 是两套独立状态，必须由上层同步调用（`apex-components` 的组件树承担）。

# apex-scene

后端无关的保留式场景图：节点身份、绘制层序、裁剪继承、图元、合批、脏区与离屏合成调度的唯一事实源。

## 模块作用

`apex-scene` 是 GPU（`apex-render`）与软件（`apex-software`）两个渲染器共享的唯一场景契约。它只描述"画什么、什么顺序、什么裁剪"，不持有窗口、GPU 或线程资源。依赖 `apex-core`（几何/颜色/`NodeId`）、`slotmap`、`apex-macros`（`Getter`/`Setter`/`AllArgsConstructor`）、`thiserror`。上游被 `apex-components`（构建树）、`apex-runtime`（帧编排）、`apex-layout`（dev 依赖）、`apex-inspector`、`apex-test` 使用；`apex-text` 与 `apex-assets` 也复用其 `Bitmap`/`ImageQuad`。

## 已实现功能

- **保留场景树（`Scene` / `Node`）**：`insert`、`remove`（不失效其他身份）、`update`（相等替换被忽略）、`move_after`、`reorder_children`、`set_quads`、`set_source_order`；`NodeId` 为 slotmap 分代键，`revision` 单调递增，`take_changes` 顺序输出 `SceneChange::{Insert,Remove,Update,Move}`。
- **绘制排序**：`paint_items` / `collect_paint_items` / `collect_paint_items_with_scratch`（无堆叠作用域且无显式源序时，稳态帧复用 `PaintScratch` 且零堆分配）/ `collect_paint_items_culled(viewport, items)`（跳过离屏子树并返回剔除计数）。普通路径按 `layer` 稳定排序；存在 `stacking_scope` 或 `source_order` 时走原子堆叠上下文收集（`collect_stacking_context`）。
- **裁剪与合成继承**：父子 `clip` 取交集，`LayerSpec`（不透明度乘算、非 Normal 混合模式优先、backdrop blur 取最大值、clip 交集）沿祖先链 `compose_layer_spec` 组合后写入 `PaintItem`。
- **图元体系（`Primitive`）**：`Quad`（`Fill::{Solid, Vertical, VerticalSrgb, LinearSrgb}`、圆角 SDF、feather、内描边）、`Shadow`（`ShadowQuad`）、`Image`（`ImageQuad`）、`Path`（`PathPrim`）、`Callback`（`CallbackPrimitive`）。
- **位图与图集区域**：`Bitmap::new` 校验 1..=4096 单轴与紧凑字节长度，`BitmapFormat::{Rgba8Srgb, Mask8}`；`ImageQuad::with_source` 裁取子区域、`tinted` 着色；相等与哈希按 `Arc` 分配身份。
- **向量路径**：`PathPrim::new`（≥3 个有限点）、`with_stroke`、`with_scale`（0.5..=4.0）、`geometry_hash`（FNV-1a 几何指纹）、`contains`（奇偶规则填充 + 描边距离）、`triangles`（耳切三角化）、`fill_aa_triangles` / `stroke_aa_triangles`（覆盖率 1→0 的解析抗锯齿裙边，描边支持 Miter/Bevel/Round 连接）。`LineCap::{Butt,Square,Round}` 目前只进入 `PathStroke` 与几何哈希，尚未参与闭合多边形描边网格的帽端生成。
- **脏区追踪（`DamageTracker`）**：`record_change(old, new, shadow_radius)` 按 3σ 阴影外扩并对齐 16×16 逻辑瓦片；最多保留 3 个矩形，溢出即 `mark_full`；`rects`、`tile_count`、`dirty_pixel_area(scale)`、`is_full_redraw`、`clear`。
- **脏标记（`DirtyFlags` / `DirtyBoundary`）**：STYLE / LAYOUT / TRANSFORM / PAINT 与 CHILD_NEEDS_LAYOUT / CHILD_NEEDS_PAINT 位掩码，`union` / `contains` / `is_empty`；双边界重排/重绘停止冒泡描述。
- **合批**：`Scene::plan_batches` 以五元组 `BatchKey(layer, kind, clip_bits, texture_id, blend)` 合并连续 `PaintItem`，`Callback` 永不跨调用合并。
- **离屏合成**：`BlendMode` 16 种模式（含 4 种非可分离 Hue/Saturation/Color/Luminosity）；`LayerEffect`（`requires_offscreen`）；`LayerSchedule` 有界中间纹理预算（`LayerLease`、`peak_count`）；`RetainedLayerCache` 子树栅格缓存（绘制成本/面积门槛、16 帧 resize 稳定窗口、`merge_adjacent_spans` 以 1.25× 面积上限合并）。
- **背景图布局**：`BackgroundImageSpec::compute_tiles` 实现 CSS `background-size`（Auto/Cover/Contain/Exact）、`background-repeat`（NoRepeat/RepeatX/RepeatY/Repeat）与 `position` 归一化对齐，瓦片上限 400。
- **V5 视级复用（`paint_cache`）**：`PaintCache::reuse_paint` 按 `(node, revision, clip_hash)` 重放 `PaintItem` 切片；`MultiBufferDamage` 以内容哈希跳过全等帧并支持 `resolve_for_age` / `resolve_with_current` 多缓冲并集；`NamedHitTree`（`hit_test`，最高 `z_order` 胜出）；`RepaintFrame`（`is_repaint_only`、`finish_frame`）；`BoundsTree` 8 槽分页空间索引，插入时自动分配遮挡顺序 `max_intersecting_order + 1`。
- **其他图元**：`ParticleSystem`（预分配、xorshift64* 确定性随机、`burst`/`step`/`quads`/`to_paint_items`）、`StripEncoder::encode_path`（4px 高稀疏覆盖率条带 IR）、`SubsurfaceHost`（原生子表面挖洞、z 序命中）、`RenderGraph`（≤8 层离屏、blur ≤32，超限自动降级并计数）。

## 实现原理

场景遍历采用显式栈而非递归，`PaintScratch` 在稳态帧复用栈容量。裁剪按父子交集传播，任一交点为空即整棵子树剪枝；`collect_paint_items_culled` 还按图元的绘制包围盒（含 feather / 描边扩张）做逐图元视口测试。

```mermaid
flowchart TB
  S[Scene] --> R[roots: Vec&lt;NodeId&gt;]
  S --> E[entries: SlotMap&lt;NodeId, Entry&gt;]
  E --> N[Node: draw/clip/layer/layer_spec/stacking_scope]
  S --> Q[quad_batches: 每节点裁剪四边形序列]
  S --> D[DamageTracker]
  R --> P[collect_paint_items_with_scratch]
  P --> I[Vec&lt;PaintItem&gt; 按 layer 稳定排序]
  I --> B[plan_batches 五元组合批]
  I --> C1[apex-render wgpu]
  I --> C2[apex-software CPU]
```

脏区记录的双保险策略（先合并、超限全量）：

```rust
// crates/apex-scene/src/damage.rs
fn push_rect(&mut self, incoming: Rect) {
    for existing in &mut self.rects {
        if existing.intersect(incoming).is_some()
            && let Some(merged) = union_rect(*existing, incoming)
        {
            *existing = merged;
            return;
        }
    }
    if self.rects.len() >= MAX_DAMAGE_RECTS {
        self.mark_full();
    } else {
        self.rects.push(incoming);
    }
}
```

堆叠上下文语义：`stacking_scope` 节点把全部后代收缩为一个原子单元，其外部 `layer` 为组序，组内后代 `layer` 保持局部有效；普通节点在地面场景中仍按 `(layer, 源序)` 排序，稳定排序保证同层同级时保持树序/"P1 遮挡顺序"。

## 使用方式

```rust
use apex_core::{Color, Point, Rect};
use apex_scene::{
    BoundsTree, DamageTracker, Fill, Node, Quad, Scene, SceneError, ShadowQuad,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let panel = scene.insert(None, Node::default())?;
    let rect = Rect::from_xywh(16.0, 16.0, 240.0, 96.0).ok_or("rect")?;

    let card = scene.insert(
        Some(panel),
        Node::default().with_draw(Some(
            Quad::new(rect, Fill::Solid(Color::rgb(28, 34, 48).into()))
                .rounded(12.0)
                .into(),
        )),
    )?;
    let shadow = scene.insert(
        Some(panel),
        Node::default().with_draw(Some(
            ShadowQuad::new(rect, Color::rgb(0, 0, 0).into())
                .with_radius(12.0)
                .with_blur(10.0)
                .into(),
        )),
    )?;
    let _ = (card, shadow);
    scene.update(card, Node::default().with_draw(None).with_layer(2))?;

    // 每帧采集：复用缓冲 + 视口剔除。
    let mut items = Vec::with_capacity(64);
    let culled = scene.collect_paint_items_culled(
        Rect::from_xywh(0.0, 0.0, 320.0, 240.0).ok_or("viewport")?,
        &mut items,
    );
    let batches = Scene::plan_batches(&items);

    // 脏区：3 个矩形为上限，第 4 个自动升格为全量重绘。
    let mut damage = DamageTracker::default();
    damage.record_change(Some(rect), None, 10.0);
    let dirty_area = damage.dirty_pixel_area(1.5);

    let mut hits = BoundsTree::new();
    let order = hits.insert(card, rect);
    let topmost = hits.hit_test(Point::new(32.0, 32.0));

    assert_eq!(hits.len(), 1);
    assert_eq!(order, 0);
    assert!(topmost.is_some());
    assert!(!batches.is_empty() && dirty_area > 0.0);
    assert_eq!(culled, 0);
    assert!(scene.insert(Some(card), Node::default()).is_ok());
    let _ = SceneError::InvalidOrder;
    Ok(())
}
```

已知限制（源码注释明示）：路径图元变更（`record_damage` 中 `Primitive::Path`）会直接触发全场景重绘，因为尚未共享描边外扩范围；`CallbackPrimitive` 的软件回调在 `apex-software` 的透明 RGBA8 通道中不执行。

## GPU 回调的边界

`GpuCallback` 提供**声明与统计**，不直接注入 render pass：

- 场景图里用 `CallbackPrimitive::with_gpu` 占位，保留画师序、层序与裁剪继承；
- `GpuSurface::draw_with_damage` 收集本帧回调，把 `draw_calls()` 计入帧统计；
- 实际绘制由应用侧在自己的 wgpu 管线里完成。

之所以不在 trait 上暴露 pass：本 crate 的 `unsafe_code = forbid` 不允许用裸指针把
`wgpu::RenderPass` 穿越 crate 边界，而让场景层依赖 wgpu 会把渲染依赖带进场景层。
要做到 egui `CallbackTrait` 那样「在 pass 内直接发 draw」，需要把回调层上移到
`apex-render`。软件回调（`with_software_draw`）不受此限制，可直接写像素。

## 测试与校验

```sh
cargo test -p apex-scene --all-targets
cargo clippy -p apex-scene --all-targets -- -D warnings
```

# apex-scene

后端无关的保留式场景图：维护节点身份、绘制层序、矩形裁剪、SDF 图元与位图图元，是 GPU 与软件双渲染后端共享的唯一场景事实源。

## 模块职责

- **保留场景树（`Scene` / `Node` / `SceneChange`）**：支持节点的增删改移、稳定 `NodeId`、非继承绘制层级 `layer` 与祖先链矩形裁剪 `clip`；每帧通过 `take_changes()` 输出增量变更。
- **图元与位图（`Primitive` / `Quad` / `Fill` / `ImageQuad` / `Bitmap`）**：
  - `Quad` 支持纯色/线性渐变填充、圆角 SDF、外阴影扩散与模糊半径。
  - `ImageQuad` 支持共享 `Bitmap`（RGBA8 颜色或 A8 字形遮罩）的图集子区域裁取与前景色着色。
- **确定性绘制列表（`Scene::paint_items`）**：按 `(layer, tree_order)` 输出带有效裁剪框的 `PaintItem` 列表，确保 GPU 与 CPU 光栅结果严格同序。

## 快速使用

```rust
use apex_core::{Color, Rect};
use apex_scene::{Node, Primitive, Quad, Scene};

let mut scene = Scene::default();
let rect = Rect::from_xywh(16.0, 16.0, 200.0, 80.0).expect("rect");
let id = scene.insert(None, Node {
    draw: Some(Primitive::Quad(Quad::solid(rect, Color::rgb(35, 108, 198).into()).with_radius(8.0))),
    clip: None,
    layer: 0,
})?;
assert_eq!(scene.paint_items().len(), 1);
# let _ = id;
# Ok::<(), apex_scene::SceneError>(())
```

## 测试验证

```sh
cargo test -p apex-scene --all-targets
cargo test -p apex-scene --doc
cargo clippy -p apex-scene --all-targets -- -D warnings
```

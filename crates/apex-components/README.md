# apex-components

Apex 的声明式作者层元素树、保留式组件运行时、主题配置、浮层管理、表单校验、虚拟化容器与 40+ 生产控件库。

## 模块职责

- **保留式元素与组件树（`Element` / `Ui` / `Cx`）**：基于键控 reconciliation 保留节点身份与响应式作用域；支持 `#[component]`、`view!`、`style!`、`Props`、`Slot<T>`、`Event<T>`、`provide`/`inject`。
- **交互与输入原语**：逆 z 序命中、pointer 捕获/冒泡、`push_focus_trap` 模态焦点陷阱与恢复、单行字素簇编辑 + IME 预编辑隔离 + 有界撤销/重做、文件拖放路由。
- **主题与 `ConfigProvider`（`UiConfig` / `ConfigOverrides` / `DesignTokens`）**：可嵌套合并的主题调色板、设计 Token（间距/圆角/字号/语义色）、RTL 方向、密度缩放（`Compact`/`Comfortable`/`Spacious`）以及减少动态/减少透明度偏好。
- **统一浮层栈（`OverlayRoot`）**：z-index 分配服务、碰撞翻转 + 视口夹取定位（`compute_overlay_rect`）、滚动锁、模态焦点陷阱、外部点击/Escape 关闭，涵盖 Popover、Dialog、Sheet、Drawer、AlertDialog、DropdownMenu、ContextMenu、MenuBar、Toast、Tooltip。
- **表单与校验（`FormModel` / `FieldState` / `form_item`）**：字段注册表、同步与多线程并发异步校验、代际防过期、IME 组合期间自动暂停 `Change` 触发、Error/Warning 两级反馈。
- **大规模虚拟化容器**：`virtual_list`、`virtual_list_dynamic`、`virtual_table`、`virtual_table_windowed`（固定左侧列 + 水平列窗口化，支持 10 万行 × 1024 列）、`VirtualTree`、`virtual_grid`。
- **40+ 生产控件库（`widgets`）**：严格按 **Base（状态/交互/键盘/校验）+ Recipe（主题视觉）** 分层，涵盖全部展示、输入控制、多行 Textarea、Select/Combobox、Calendar/DatePicker、ColorPicker、Slider/RangeSlider、Tabs、Accordion、Resizable、Card、Flow/Grid 等控件。
- **可选日志埋点（`logging` feature）**：接入 `apex-log`，在主题配置合并、浮层弹入/关闭、表单批量校验等关键节点记录结构化诊断事件。

## 快速使用

```rust
use apex_components::widgets::{BaseState, CheckboxModel, Variant, WidgetSize, button_view, checkbox_view};
use apex_components::{Element, UiConfig};

let config = UiConfig::new();
let view = Element::column([
    checkbox_view("Enable sync", CheckboxModel::new(true), &config, || {}),
    button_view("Save", Variant::Primary, WidgetSize::Md, BaseState::new(), &config, || {}),
])
.padding(12.0)
.gap(8.0);
```

运行完整组件目录示例：

```sh
cargo run -p apex-runtime --example catalog -- --headless
cargo run -p apex-runtime --example catalog -- --software
```

## 实际效果

- 仅改变颜色或主题不会触发 Taffy 重排；10 万行 × 500 列窗口化表格首屏仅构建固定列与视口可见单元格。
- 所有 40+ 控件均可在无头软件渲染路径下完成布局、像素绘制和 AccessKit 语义校验。

## 测试验证

```sh
cargo test -p apex-components --all-targets --all-features
cargo test -p apex-components --doc
cargo clippy -p apex-components --all-targets --all-features -- -D warnings
```

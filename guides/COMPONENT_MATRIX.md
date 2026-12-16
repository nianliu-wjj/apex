# Apex 组件验收矩阵（COMPONENT_MATRIX）

> 更新日期：2026-12-16 · 对应路线图 §2.4 / §6.13

组件规范清单由根目录 `components.toml` 维护（78 条 canonical，经 `--verify-tests` 与源码测试符号关联校验）。

## 核心 P0 组件五维验收覆盖

| 组件家族 | 状态机与模型 | 键盘 / 焦点 | AccessKit Role | 多主题（5 套） | 确定性像素基线 |
|---|---|---|---|---|---|
| `button-family` | `BaseState` / `Variant` / `MenuButtonModel` | Tab + Enter/Space | `Role::Button` | ✅ | ✅ `component_goldens` |
| `text-inputs` / `find-replace` | `TextInput` / `FindModel` / `MaskSpec` | IME / 选区 / 快捷键 | `Role::TextInput` | ✅ | ✅ `component_goldens` |
| `select-combobox-family` | `MultiSelectModel` / `AutoSuggestModel` | 方向键 / Esc / 筛选 | `Role::ComboBox` | ✅ | ✅ `component_goldens` |
| `form-fieldset` | `FieldsetProps` / `InputGroupProps` / `FormModel` | 错误聚焦 / 提交校验 | `Role::Group` / `Heading` | ✅ | ✅ `component_goldens` |
| `data-grid` | 排序 / 筛选 / 编辑 / 分组聚合 | 单元格导航 / F2 | `Role::Table` | ✅ | ✅ `workbench_visual` |
| `chart-view` | `ChartViewModel`（6 种图表） | 图例/焦点 | `Role::Image` | ✅ | ✅ `component_goldens` |
| `markdown-view` | `MarkdownViewModel` / KaTeX / 消毒 | 链接激活 | `Role::Document` | ✅ | ✅ `component_goldens` |
| `terminal-view` | `TerminalViewModel` / VT / Sixel / PTY | 滚回 / 查找 | `Role::Region` | ✅ | ✅ `component_goldens` |
| `svg-view` / `image-view` | `VectorFrame` / `apex-assets` | Alt 标签 | `Role::Image` | ✅ | ✅ `component_goldens` |
| `progress-ring-shimmer-meter` | `ProgressRing` / `MeterSpec` | `reduced_motion` | `Role::ProgressIndicator` | ✅ | ✅ `component_goldens` |

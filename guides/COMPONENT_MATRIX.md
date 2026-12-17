# Apex 组件验收矩阵（COMPONENT_MATRIX）

> 更新日期：2026-12-17 · 对应审计项 U4 / 路线图 §2.4 / §6.13 / §10 #8
>
> 本矩阵与根目录 `components.toml` 的 **78 条 canonical 组件** 严格一对一绑定，并由 `crates/apex-cli/tests/component_matrix_coverage.rs` 自动校验零遗漏。
> 记号说明：`✅` 已由自动化测试与像素/无障碍门禁覆盖；`⬜ (U8)` 真机读屏或手工外设验收待归档；`N/A / Roadmap / Optional` 按 `guides/SCOPE.md` 受控声明。

## 78 条 Canonical 组件八维验收矩阵

| Canonical ID | 状态机与模型 | 键盘 / 指针交互 | AccessKit Role 与无障碍 | 5 主题（含高对比 / 减动效） | RTL | DPI 1x/2x | 软件像素基线 |
|---|---|---|---|---|---|---|---|
| `stack-containers` | ✅ `Element::row/column/scroll` | ✅ 滚动与焦点传递 | ✅ `Role::GenericContainer` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `grid-flow` | ✅ `GridProps` / `FlowProps` | ✅ 响应式重排 | ✅ `Role::Group` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `split-pane` | ✅ `SplitPaneState` | ✅ 拖拽分割条 / 方向键 | ✅ `Role::Splitter` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `workbench_visual` |
| `card-divider` | ✅ `CardProps` / `Divider` | ✅ 语义容器与焦点透传 | ✅ `Role::Region` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `panel-overlay` | ✅ `OverlayHost` / 锚点 | ✅ Esc / 外部点击关闭 | ✅ `Role::Dialog` / `Region` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `gpui-layout-primitives` | ✅ `Deferred` / `Surface` / `Anchored` | ✅ 命中测试与滚轮 | ✅ `Role::GenericContainer` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `window-chrome` | ✅ `TitleBar` / `ScrollBar` | ✅ 拖动 / 最大化命中 | ✅ `Role::TitleBar` / `ScrollBar` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `workbench_visual` |
| `accordion-collapsible` | ✅ `AccordionState` | ✅ Enter/Space 折叠展开 | ✅ `Role::Button` + expanded | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `expander` | ✅ `ExpanderModel` | ✅ 键盘展开收起 | ✅ `Role::Button` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `attach` | ✅ `AttachModel` | ✅ 相对宿主锚定 | ✅ `Role::GenericContainer` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `navigation-stack` | ✅ `NavStackModel` | ✅ push / pop / Back | ✅ `Role::Navigation` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `window-drag-area` | ✅ `WindowDragArea` | ✅ 拖拽命中区排除控件 | ✅ `Role::TitleBar` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `workbench_visual` |
| `status-bar` | ✅ `StatusBarModel` | ✅ 槽位点击激活 | ✅ `Role::Status` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `workbench_visual` |
| `page-header` | ✅ `PageHeaderProps` | ✅ 返回与操作槽位 | ✅ `Role::Header` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `button-family` | ✅ `BaseState` / `Variant` | ✅ Tab + Enter/Space | ✅ `Role::Button` · ⬜ (U8) | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `menu-button` | ✅ `MenuButtonModel` | ✅ 展开菜单 / Esc 关闭 | ✅ `Role::Button` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `toggle-group` | ✅ `ToggleGroupState` | ✅ 单选 / 多选切换 | ✅ `Role::ToggleButton` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `boolean-inputs` | ✅ Checkbox / Radio / Switch | ✅ Space 切换 / 方向键 | ✅ `Role::CheckBox` / `Switch` · ⬜ (U8) | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `slider-family` | ✅ Slider / RangeSlider | ✅ 拖动 / 方向键步进 | ✅ `Role::Slider` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `color-picker` | ✅ `ColorPickerModel` | ✅ 色相/明度/HEX 输入 | ✅ `Role::ColorWell` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `number-input` | ✅ `NumberInputModel` | ✅ 步进 / 键盘上下键 | ✅ `Role::SpinButton` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `text-inputs` | ✅ TextInput / Password / Mask | ✅ IME / 选区 / 剪贴板 | ✅ `Role::TextInput` · ⬜ (U8) | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `auto-suggest-box` | ✅ `AutoSuggestModel` | ✅ 筛选 / 上下选择 / Enter | ✅ `Role::ComboBox` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `select-family` | ✅ Select / Combobox / Cascader | ✅ 方向键 / Esc / 筛选 | ✅ `Role::ComboBox` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `multi-select-combobox` | ✅ `MultiSelectModel` | ✅ 多选芯片 / Backspace 删除 | ✅ `Role::ComboBox` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `tag-input` | ✅ `TagInputModel` | ✅ 回车添加 / 退格移除 | ✅ `Role::TextInput` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `input-otp` | ✅ `InputOtpModel` | ✅ 逐格聚焦 / 粘贴分发 | ✅ `Role::Group` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `date-time-pickers` | ✅ Date / Time / Range / Calendar | ✅ 日历键盘导航 | ✅ `Role::Group` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `rating-segmented` | ✅ Rating / Segmented | ✅ 点击与方向键切换 | ✅ `Role::RadioGroup` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `shortcut-recorder` | ✅ `ShortcutRecorderModel` | ✅ 录制组合键 / 清空 | ✅ `Role::TextInput` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `file-drop-zone` | ✅ `FileDropZoneModel` | ✅ 点击选择 / OS 文件拖入 | ✅ `Role::Button` · ⬜ (U8) | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `questionnaire` | ✅ `QuestionnaireModel` | ✅ 分步作答与校验 | ✅ `Role::Form` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `form-fieldset` | ✅ `FormModel` / `FieldsetProps` | ✅ 首个错误自动聚焦 | ✅ `Role::Group` · ⬜ (U8) | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `list-table-datagrid` | ✅ `DataGrid`（排序/筛选/分组/编辑） | ✅ 单元格导航 / F2 编辑 | ✅ `Role::Table` · ⬜ (U8) | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `workbench_visual` |
| `tree-grid-view` | ✅ `TreeView` / 虚拟列表 | ✅ 方向键展开折叠 | ✅ `Role::Tree` · ⬜ (U8) | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `workbench_visual` |
| `outline` | ✅ `OutlineModel` | ✅ 大纲跳转与层级折叠 | ✅ `Role::Tree` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `data-display-family` | ✅ Pagination / Timeline / Transfer | ✅ 翻页与项选择 | ✅ `Role::Region` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `data-source` | ✅ `DataSourceModel` | ✅ 分页加载与筛选 | ✅ `Role::GenericContainer` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `pips-pager` | ✅ `PipsPagerModel` | ✅ 页点切换 / 键盘导航 | ✅ `Role::Navigation` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `carousel-flip-view` | ✅ `CarouselModel` / `FlipView` | ✅ 左右翻页与循环 | ✅ `Role::Region` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `reorder-list-grid` | ✅ `ReorderListModel` | ✅ 拖拽 / 键盘重排 | ✅ `Role::List` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `file-list-view` | ✅ `FileListModel` | ✅ 多选 / 排序 / 激活 | ✅ `Role::List` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `data-grid-toolbar` | ✅ `DataGridToolbarModel` | ✅ 列显隐 / 导出 / 筛选 | ✅ `Role::Toolbar` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `tabs-pivot-steps` | ✅ Tabs / Steps / Breadcrumbs | ✅ 方向键 / Home / End | ✅ `Role::TabList` / `Tab` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `workbench_visual` |
| `sidebar` | ✅ `SidebarModel` | ✅ 折叠展开与项激活 | ✅ `Role::Navigation` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `menu-command-family` | ✅ MenuBar / ContextMenu / Palette | ✅ 键盘漫游 / 快捷键 | ✅ `Role::Menu` / `MenuItem` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `command-bar-flyout` | ✅ `CommandBarFlyoutModel` | ✅ 快捷浮层动作 | ✅ `Role::Toolbar` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `history-buttons` | ✅ `HistoryButtonsModel` | ✅ 后退 / 前进状态联动 | ✅ `Role::Button` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `dialog-sheet-drawer` | ✅ Dialog / Drawer / Popover | ✅ 焦点陷阱 / Esc 恢复 | ✅ `Role::Dialog` · ⬜ (U8) | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `content-dialog` | ✅ `ContentDialogModel` | ✅ 主次按钮 / Esc 关闭 | ✅ `Role::Dialog` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `flyout` | ✅ `FlyoutModel` | ✅ 轻量锚定弹层 | ✅ `Role::Dialog` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `hover-card` | ✅ `HoverCardModel` | ✅ 悬停延迟显示 / 键盘聚焦 | ✅ `Role::Tooltip` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `tooltip-toast-notification` | ✅ Tooltip / Toast / Popconfirm | ✅ 自动消失 / 按钮响应 | ✅ `Role::Alert` / `Tooltip` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `teaching-tip` | ✅ `TeachingTipModel` | ✅ 引导锚定与关闭 | ✅ `Role::Dialog` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `alert-badge-avatar` | ✅ Alert / Badge / Avatar / Skeleton | ✅ 可关闭提示 / 减动效 | ✅ `Role::Alert` / `Image` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `info-badge` | ✅ `InfoBadgeModel` | ✅ 计数与状态指示 | ✅ `Role::Status` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `avatar-editor` | ✅ `AvatarEditorModel` | ✅ 裁剪缩放与重置 | ✅ `Role::Group` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `progress-ring-shimmer-meter` | ✅ `ProgressRing` / `MeterSpec` | ✅ `reduced_motion` 尊重 | ✅ `Role::ProgressIndicator` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `thought-chain` | ✅ `ThoughtChainModel` | ✅ 步骤折叠展开 | ✅ `Role::List` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `chat-list` | ✅ `ChatListModel` | ✅ 滚动锚定与消息选择 | ✅ `Role::Log` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `prompt-composer` | ✅ `PromptComposerModel` | ✅ Enter 发送 / Shift+Enter 换行 | ✅ `Role::TextInput` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `text-and-rich-text` | ✅ `RichTextSpan` / Ruby / Bidi | ✅ 选区复制 / 链接点击 | ✅ `Role::Label` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `code-editor-diff` | ✅ `EditorBuffer` / `DiffViewer` | ✅ 多光标 / LSP / 撤销栈 | ✅ `Role::MultilineTextInput` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `find-bar` | ✅ `FindModel` | ✅ 上下匹配 / 替换 / Esc | ✅ `Role::Search` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `markdown-view` | ✅ `MarkdownViewModel` / KaTeX | ✅ 链接消毒与点击 | ✅ `Role::Document` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `terminal-view` | ✅ `TerminalViewModel` / PTY | ✅ 滚回 / 搜索 / 键盘输入 | ✅ `Role::Region` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `svg-view` | ✅ `VectorFrame` | ✅ `currentColor` 着色 | ✅ `Role::Image` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `chart-view` | ✅ `ChartViewModel`（6 种图表） | ✅ 图例焦点与数据摘要 | ✅ `Role::Image` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `image-icon-canvas-shaders` | ✅ Image / IconFont / QR / Watermark | ✅ Alt 文本与缩放 | ✅ `Role::Image` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `video-player` | ✅ `VideoPlayerModel` | ✅ 播放暂停 / 进度条 | ✅ `Role::Video` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `gif-player` | ✅ `GifPlayerModel` / 动图调度 | ✅ 帧循环 / 减动效暂停 | ✅ `Role::Image` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `particle-view` | ✅ `ParticleSystem` | ✅ 固定步长仿真 / 减动效 | ✅ `Role::Canvas` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `spatial-view` | ✅ `SpatialScene` | ✅ 投影变换与命中 | ✅ `Role::Canvas` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `floem-view-primitives` | ✅ `dyn_stack` / `dyn_view` | ✅ 响应式信号挂载更新 | ✅ `Role::GenericContainer` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `qml-bridge` | N/A（决策 A6 唯一受控排除） | N/A | N/A | N/A | N/A | N/A | N/A |
| `native-container-element` | ✅ `NativeView` / `WebViewService` | ✅ 安全协议白名单与消息桥 | ✅ `Role::Region` | ✅ 5 主题 | ✅ | ✅ 1x/2x | ✅ `component_goldens` |
| `touch-select-mobile` | Roadmap（Tier-3 移动受控排除） | Roadmap | Roadmap | Roadmap | Roadmap | Roadmap | Roadmap |
| `lottie-plugin` | Optional（经 `PluginHost` 扩展） | Optional | Optional | Optional | Optional | Optional | Optional |

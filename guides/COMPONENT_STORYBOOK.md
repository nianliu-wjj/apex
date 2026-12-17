# Apex 组件故事书与可运行索引（COMPONENT_STORYBOOK）

> 更新日期：2026-12-17 · 覆盖 `components.toml` 全部 78 条 canonical 组件（75 已完成 + 1 N/A + 1 Roadmap + 1 Optional）

## 1. 快速运行入口

```bash
# 运行多组件交互目录（无头验证 / 桌面预览）
cargo run -p apex-runtime --example catalog -- --headless
cargo run -p apex-runtime --example catalog

# 运行五主题组件展示与像素基线校验
cargo run -p apex-cli -- golden --check

# 运行 3 个独立桌面参考应用（无头模式输出结构化 JSON）
cargo run -p apex-app-markdown-studio -- --headless
cargo run -p apex-app-ops-console -- --headless
cargo run -p apex-app-data-workbench -- --headless
```

## 2. 78 条 Canonical 组件索引

| # | Canonical ID | 优先级 | 状态 | 构造入口 / 验证测试模块 |
|---|---|---|---|---|
| 1 | `stack-containers` | P0 | complete | `Element::row` / `column` / `scroll` · `apex_components::widgets::shadcn_structural` |
| 2 | `grid-flow` | P0 | complete | `grid_view` / `flow_view` · `apex_components::widgets::layout` |
| 3 | `split-pane` | P1 | complete | `split_pane_view` / `aspect_ratio` · `apex_components::widgets::shadcn_structural` |
| 4 | `card-divider` | P0 | complete | `card_view` / `divider_view` · `apex_components::widgets::layout` |
| 5 | `panel-overlay` | P0 | complete | `OverlayHost` / `floating_panel` · `apex_components::overlay` |
| 6 | `gpui-layout-primitives` | P1 | complete | `deferred` / `surface` / `anchored` · `apex_components::widgets::surface` |
| 7 | `window-chrome` | P1 | complete | `title_bar_view` / `scroll_bar_view` · `apex_components::widgets::window` |
| 8 | `accordion-collapsible` | P1 | complete | `accordion_view` / `collapsible_view` · `apex_components::widgets::inputs` |
| 9 | `expander` | P1 | complete | `expander_view` · `apex_components::widgets::p1_layout_inputs` |
| 10 | `attach` | P2 | complete | `attach_view` · `apex_components::widgets::p1_layout_inputs` |
| 11 | `navigation-stack` | P1 | complete | `nav_stack_view` · `apex_components::widgets::p1_layout_inputs` |
| 12 | `window-drag-area` | P1 | complete | `window_drag_area` · `apex_components::widgets::p1_layout_inputs` |
| 13 | `status-bar` | P1 | complete | `status_bar_view` · `apex_components::widgets::p1_layout_inputs` |
| 14 | `page-header` | P2 | complete | `page_header_view` · `apex_components::widgets::navigation` |
| 15 | `button-family` | P0 | complete | `button_view` / `icon_button` / `toggle_button` · `apex_components::widgets::inputs` |
| 16 | `menu-button` | P1 | complete | `menu_button_view` / `split_button` · `apex_components::widgets::p1_layout_inputs` |
| 17 | `toggle-group` | P1 | complete | `toggle_group_view` · `apex_components::widgets::shadcn_structural` |
| 18 | `boolean-inputs` | P0 | complete | `checkbox_view` / `radio_group` / `switch_view` · `apex_components::widgets::inputs` |
| 19 | `slider-family` | P0 | complete | `slider_view` / `range_slider` · `apex_components::widgets::inputs` |
| 20 | `color-picker` | P1 | complete | `color_picker_view` · `apex_components::widgets::p1_layout_inputs` |
| 21 | `number-input` | P1 | complete | `number_input_view` · `apex_components::widgets::p1_layout_inputs` |
| 22 | `text-inputs` | P0 | complete | `text_input_view` / `password_box` / `masked_input_view` · `apex_components::tests` |
| 23 | `auto-suggest-box` | P1 | complete | `auto_suggest_view` · `apex_components::widgets::p1_layout_inputs` |
| 24 | `select-family` | P0 | complete | `select_view` / `combobox_view` / `cascader` · `apex_components::widgets::inputs` |
| 25 | `multi-select-combobox` | P0 | complete | `multi_select_combobox_view` · `apex_components::widgets::p0_views` |
| 26 | `tag-input` | P1 | complete | `tag_input_view` · `apex_components::widgets::p1_layout_inputs` |
| 27 | `input-otp` | P1 | complete | `input_otp_view` · `apex_components::widgets::catalog_v2` |
| 28 | `date-time-pickers` | P0 | complete | `date_picker_view` / `time_picker_view` / `calendar` · `apex_components::widgets::date_time` |
| 29 | `rating-segmented` | P1 | complete | `rating_view` / `segmented_view` · `apex_components::widgets::inputs` |
| 30 | `shortcut-recorder` | P1 | complete | `shortcut_recorder_view` · `apex_components::widgets::p1_layout_inputs` |
| 31 | `file-drop-zone` | P1 | complete | `file_drop_zone_view` · `apex_components::widgets::p1_layout_inputs` |
| 32 | `questionnaire` | P2 | complete | `questionnaire_view` · `apex_components::widgets::p1_layout_inputs` |
| 33 | `form-fieldset` | P0 | complete | `fieldset` / `input_group` / `FormModel` · `apex_components::form` |
| 34 | `list-table-datagrid` | P0 | complete | `DataGrid` / `table_view` · `apex_components::datagrid` |
| 35 | `tree-grid-view` | P0 | complete | `TreeView` / `virtual_list` · `apex_components::tree_view` |
| 36 | `outline` | P1 | complete | `outline_view` · `apex_components::widgets::p2_data_feedback_media` |
| 37 | `data-display-family` | P1 | complete | `json_tree` / `pagination` / `statistic` / `timeline` · `apex_components::widgets::catalog_v2` |
| 38 | `data-source` | P1 | complete | `DataSourceModel` · `apex_components::widgets::p2_data_feedback_media` |
| 39 | `pips-pager` | P2 | complete | `pips_pager_view` · `apex_components::widgets::p2_data_feedback_media` |
| 40 | `carousel-flip-view` | P1 | complete | `carousel_view` / `flip_view` · `apex_components::widgets::p2_data_feedback_media` |
| 41 | `reorder-list-grid` | P1 | complete | `reorder_list_view` · `apex_components::widgets::p2_data_feedback_media` |
| 42 | `file-list-view` | P1 | complete | `file_list_view` · `apex_components::widgets::p2_data_feedback_media` |
| 43 | `data-grid-toolbar` | P2 | complete | `data_grid_toolbar_view` · `apex_components::widgets::p2_data_feedback_media` |
| 44 | `tabs-pivot-steps` | P0 | complete | `tabs_view` / `steps_view` / `breadcrumbs` · `apex_components::widgets::navigation` |
| 45 | `sidebar` | P1 | complete | `sidebar_view` · `apex_components::widgets::p2_data_feedback_media` |
| 46 | `menu-command-family` | P0 | complete | `menu_bar` / `context_menu` / `command_palette` · `apex_components::widgets::navigation` |
| 47 | `command-bar-flyout` | P2 | complete | `command_bar_flyout_view` · `apex_components::widgets::p2_data_feedback_media` |
| 48 | `history-buttons` | P1 | complete | `history_buttons_view` · `apex_components::widgets::p2_data_feedback_media` |
| 49 | `dialog-sheet-drawer` | P0 | complete | `dialog_view` / `drawer_view` / `popover_view` · `apex_components::widgets::layout` |
| 50 | `content-dialog` | P1 | complete | `content_dialog_view` · `apex_components::widgets::p2_data_feedback_media` |
| 51 | `flyout` | P1 | complete | `flyout_view` · `apex_components::widgets::p2_data_feedback_media` |
| 52 | `hover-card` | P1 | complete | `hover_card_view` · `apex_components::widgets::shadcn_structural` |
| 53 | `tooltip-toast-notification` | P0 | complete | `tooltip_view` / `toast_view` / `popconfirm` · `apex_components::widgets::catalog_v2` |
| 54 | `teaching-tip` | P1 | complete | `teaching_tip_view` · `apex_components::widgets::p2_data_feedback_media` |
| 55 | `alert-badge-avatar` | P0 | complete | `alert_view` / `badge_view` / `avatar_view` / `skeleton` · `apex_components::widgets::display` |
| 56 | `info-badge` | P2 | complete | `info_badge_view` · `apex_components::widgets::p2_data_feedback_media` |
| 57 | `avatar-editor` | P2 | complete | `avatar_editor_view` · `apex_components::widgets::p2_data_feedback_media` |
| 58 | `progress-ring-shimmer-meter` | P1 | complete | `progress_ring_view` / `shimmer` / `meter_view` · `apex_components::widgets::p2_data_feedback_media` |
| 59 | `thought-chain` | P1 | complete | `thought_chain_view` · `apex_components::widgets::p2_data_feedback_media` |
| 60 | `chat-list` | P2 | complete | `chat_list_view` · `apex_components::widgets::p2_data_feedback_media` |
| 61 | `prompt-composer` | P2 | complete | `prompt_composer_view` · `apex_components::widgets::p2_data_feedback_media` |
| 62 | `text-and-rich-text` | P0 | complete | `Element::text` / `RichTextSpan` / `Element::ruby_text` · `apex_components::rich_text` |
| 63 | `code-editor-diff` | P0 | complete | `apex_editor::EditorBuffer` / `DiffViewer` · `apex_editor` |
| 64 | `find-bar` | P0 | complete | `find_bar_view` / `FindModel` · `apex_components::widgets::p0_views` |
| 65 | `markdown-view` | P0 | complete | `markdown_view` / `MarkdownViewModel` · `apex_components::widgets::p0_views` |
| 66 | `terminal-view` | P0 | complete | `terminal_view` / `PtySession` · `apex_components::widgets::p0_views` |
| 67 | `svg-view` | P0 | complete | `svg_view` / `VectorFrame` · `apex_components::svg_view_tests` |
| 68 | `chart-view` | P0 | complete | `chart_view` / `ChartViewModel` · `apex_components::widgets::p0_views` |
| 69 | `image-icon-canvas-shaders` | P0 | complete | `image_view` / `animated_image_view` / `qr_code` / `watermark` · `apex_components::widgets::qr_code` |
| 70 | `video-player` | P1 | complete | `video_player_view` · `apex_components::widgets::p2_data_feedback_media` |
| 71 | `gif-player` | P1 | complete | `gif_player_view` / `animated_image_from_bytes` · `apex_components::widgets::p2_data_feedback_media` |
| 72 | `particle-view` | P2 | complete | `particle_view` · `apex_components::widgets::particle_system` |
| 73 | `spatial-view` | P2 | complete | `spatial_view` · `apex_components::widgets::spatial_scene` |
| 74 | `floem-view-primitives` | P0 | complete | `dyn_stack` / `dyn_container` / `dyn_view` · `apex_components::widgets::p0_views` |
| 75 | `qml-bridge` | P2 | not_applicable | 按决策 A6 唯一受控 N/A（Apex 不引入 Qt/QML 运行时） |
| 76 | `native-container-element` | P2 | complete | `Element::native_host` / `NativeView` · `apex_runtime::native_view` |
| 77 | `touch-select-mobile` | P2 | roadmap | 桌面优先受控排除至 Tier-3 移动路线图（`guides/SCOPE.md`） |
| 78 | `lottie-plugin` | P2 | optional | 通过 `apex_app::PluginHost` 可选插件扩展 |

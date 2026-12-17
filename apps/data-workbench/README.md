# Apex Data Workbench（独立真实应用 #3）

高密度数据工作台参考应用，完整串联：
- `apex-components::datagrid`（`DataGridModel` 排序/筛选/列重排、`group_and_aggregate` 分组聚合、`DockWorkspace` 布局序列化）；
- `apex-components::widgets`（`ChartViewModel`、`FindModel`、`MultiSelectModel`）；
- `apex-app`（`PlatformRuntime`、`WindowStateStore`）与 `apex-runtime`。

## 运行与验收

```bash
# 无头冒烟（输出结构化 JSON 验收摘要）
cargo run -p apex-app-data-workbench -- --headless

# 启动桌面 GUI 窗口
cargo run -p apex-app-data-workbench -- --software
```

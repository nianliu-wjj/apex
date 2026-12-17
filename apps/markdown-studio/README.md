# Apex Markdown Studio（独立真实应用 #1）

多文档 Markdown 编辑器与实时预览工作台，完整串联：
- `apex-editor` Rope 文档编辑与查找；
- `apex-markdown` 流式 Markdown 解析与链接安全消毒；
- `apex-app`（`PlatformRuntime` / `WorkspaceManager` / `Navigator` / `CommandRegistry` / `I18n`）；
- `apex-components` 与 `apex-runtime` 声明式视图与无头像素验证。

## 运行与验收

```bash
# 无头冒烟（输出结构化 JSON 验收摘要）
cargo run -p apex-app-markdown-studio -- --headless

# 启动桌面 GUI 窗口（默认 GPU，失败自动回退软件光栅）
cargo run -p apex-app-markdown-studio -- --software
```

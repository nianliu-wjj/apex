# Apex 版本迁移指南（MIGRATION）

> 更新日期：2026-12-17 · 对应审计项 U6 / 路线图 §10 #12

## 0.1.0（初始基线版本）

本版本为 Apex 纯 Rust 桌面 UI 框架的首个完整工作区基线（28 个库/工具 crate + 根工作台）。

### 核心架构与 API 约定变更

1. **零裸 `pub` 结构体字段（M9 硬零门禁）**：
   - 工作区所有公开结构体均已消除外部可见的裸 `pub` 字段，统一通过只读 getter、链式 builder（`with_*`）或 `apex_macros::Getter` / `Setter` 访问。
   - **迁移方式**：将 `model.field` 改为 `model.field()`，将直接赋值 `model.field = v` 改为 `model.with_field(v)` 或 `model.set_field(v)`。
2. **平台能力诚实上报（U2）**：
   - `PlatformCapabilities::detect().notifications()` 在原生通知中心（`UNUserNotificationCenter` / WinRT Toast）正式接入前统一返回 `CapabilitySupport::Degraded`，非桌面平台返回 `Unsupported`。
   - **迁移方式**：应用层应检查 `matches!(caps.notifications(), CapabilitySupport::Supported | CapabilitySupport::Degraded)` 或按三态做应用内降级提示。
3. **跨平台窗口唤醒（P0-1）**：
   - 移除 winit 0.30 中不存在的 `ApplicationHandler::reopen` 方法，统一通过 `Dispatcher::request_reopen()` 与 `DesktopApp::reopened()` 驱动。
4. **像素黄金图默认门禁（T3）**：
   - `component_goldens` 与 `workbench_visual` 默认行为由缺失基线静默跳过改为显式 `check` 失败；如需在本地临时跳过，须显式设置 `APEX_COMPONENT_GOLDEN=skip` / `APEX_WORKBENCH_GOLDEN=skip`。
5. **脚手架离线构建（P0-4）**：
   - `apex init` 支持 `--apex-path <DIR>` 自动定位本地工作区并复制锁定 `Cargo.lock`，无需手改路径依赖。

---

## 后续版本迁移条目模板

```markdown
## x.y.z（YYYY-MM-DD）

### 破坏性变更
- **旧符号** → **新符号**：说明原因与替换示例。

### 弃用提醒
- `old_api`（`since = "x.y.z"`）：将在 `x.(y+2).0` 移除，请迁移至 `new_api`。
```

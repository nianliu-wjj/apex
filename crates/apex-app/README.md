# apex-app

Apex 应用层框架与扩展生态层：提供受守卫保护的路由导航（`Navigator`）、基于 `apex-reactive` 的应用状态库（`Store`）、类型化事件总线（`AppBus`）、统一命令面板（`CommandRegistry`）、多窗口多标签工作区（`WorkspaceManager`）、运行时国际化与 RTL（`I18n`）、原子设置持久化（`SettingsStore`）、最小权限插件宿主（`PluginHost`）以及移动/Web 宿主驱动抽象（`HostDriver`）。

## 模块职责

- **`Navigator`**：嵌套路由记录树、静态/参数/通配段优先级与纯路由解析、守卫管线（未保存确认拦截/重定向）、`NavToken` 代际竞态取消、历史栈前进/后退与会话恢复。
- **`Store` & `StoreRegistry`**：直接复用 `apex-reactive::Signal/Computed/batch` 作为门面，支持插件钩子与派生 selector，不引入第二套响应式系统。
- **`AppBus<E>`**：类型化窄事件总线 + RAII `Subscription` 自动退订 + 通配观察者在普通监听之后触发；`with_tag` 选择标签，支持同一回调重复注册、按身份退订首次注册、按标签或全量清除。
- **`CommandRegistry`**：快捷键/菜单栏/工具栏/命令面板单一数据源，支持热改键、同上下文冲突检测与模糊搜索。
- **`WorkspaceManager`**：多窗口状态隔离、非活跃文档标签低成本常驻、未保存修改关闭确认保护。
- **`I18n`**：运行时语言热切换、复数模板、命名插值（`tr_interpolated`）、严格目录 key 集合校验（`validate_catalogs` / `tr_strict`）、本地化数字分组以及 RTL `U+200F` 方向隔离保护（`tr_display`）。
- **`SettingsStore`**：临时文件写入 + 原子重命名、严格 `SettingsSchema`（`deny_unknown_fields` 且绝不覆写损坏文件）与版本迁移，以及 ChaCha20-Poly1305 认证加密（`save_encrypted` / `load_encrypted`，随机 12B nonce）。
- **二进制 IPC 帧协议（`write_frame` / `read_frame_capped` / `check_reply` / `IpcStatus` / `StderrRelay`）**：`u32 LE len + u8 tag + u64 LE req_id + payload`，分配前强制 64 MiB 上限、`UNASKED=0` 主动推送与有界 stderr 中继。
- **会话布局与文档崩溃恢复（`SavedLayout` / `RecoveryStore` / `DocumentEngine` / `DocumentHost`）**：递归分屏布局严格解析与失效目录裁剪、原子检查点恢复与显式 `DocumentRisk` 风险暴露。
- **单实例交接与启动观测（`SingleInstanceGate` / `StartupFlags`）**：二次启动路径原子移交主实例，支持 `APEX_SMOKE` / `APEX_STALLS` / `APEX_FRAMES` / `APEX_REVEAL_BUDGET_MS`。
- **`PluginHost`（M7）**：默认拒绝的能力 ACL（`PluginCapability`）扩展点宿主，失败自动事务回滚。
- **`HostDriver`（M7）**：外部驱动（`requestAnimationFrame` / `CADisplayLink` / `Choreographer`）嵌入抽象，验证移动端与 Web 移植可行性。

## 真实应用与冒烟示例

```sh
# 应用 1：多文档 Markdown 编辑器工作台（LiveMD 级验证）
cargo run -p apex-app --example markdown_studio -- --headless
cargo run -p apex-app --example markdown_studio -- --software

# 应用 2：多表面系统监控与终端管理台（token-monitor + motty 级验证）
cargo run -p apex-app --example ops_console -- --headless
cargo run -p apex-app --example ops_console -- --software

# 平台冒烟示例（docs/PLATFORM_SMOKE.md）
cargo run -p apex-app --example markdown_viewer -- --headless
cargo run -p apex-app --example notes -- --headless
cargo run -p apex-app --example settings_panel -- --headless
```

## 测试验证

```sh
cargo test -p apex-app --all-targets --all-features
cargo clippy -p apex-app --all-targets --all-features -- -D warnings
```

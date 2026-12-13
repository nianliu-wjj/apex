# 决策：WebView 契约的取舍（2026-12-13）

用户指示：Apex 主要参考的 UI 框架是 **cpui、gpui、floem、fluent-qt** 等原生渲染项目，**不需要引入 WebView 等冗余来拖累 UI 框架**。

本文回答「已存在的 WebView 相关代码怎么处理」，并给出可复核的证据。

## 结论

**保留契约层，WebView 实现保持 feature-gated 且默认关闭。不删除任何文件。**

| 代码 | 是否有 wry 依赖 | 默认构建是否编入 | 处理 |
| --- | --- | --- | --- |
| `crates/apex-app/src/web_bridge.rs`（514 行） | **无** | 是（纯数据/状态类型） | 保留 |
| `crates/apex-runtime/src/web_lifecycle.rs`（558 行） | **无** | 是（纯状态机） | 保留 |
| `crates/apex-runtime/src/native_view.rs` 的 `WindowsWebView` | **有**（`wry 0.58.2`） | **否**（`native-webview` feature，默认不开） | 保留，默认关闭 |
| `crates/apex-runtime/examples/native_view.rs` | 有 | 否（`required-features = ["native-webview"]`） | 保留 |

理由：

1. **契约层零成本**。`web_bridge.rs` 与 `web_lifecycle.rs` 不依赖任何浏览器引擎，只是类型与状态机：页面身份、绑定注册、导航策略、加载状态、历史栈、进程状态。它们服务于 Viva/MyGo 台账里「页面能调什么、生命周期怎么走、失败怎么报」这几行，删掉会让那几行退回 ❌，但不带来任何体积或性能收益。
2. **实现层默认不编入产物**，所以不构成「拖累」。下面的证据直接证明这一点。
3. 如果将来要真正支持嵌入网页，`native-webview` 是显式 opt-in，调用方自己承担 WebView2 运行时依赖；Apex 核心路径不需要它。

## 证据

### 1. 默认 release 产物不含 WebView2Loader.dll

解析 `target/release/apex-workbench.exe`（7,365,632 B，无 `gpu` 的默认构建）的 Import Directory，共 **26 个 DLL**：

```text
ADVAPI32  KERNEL32  USER32  VCRUNTIME140  combase  dwmapi  dwrite  gdi32
imm32  kernel32  ntdll  ole32  oleaut32  shell32  uiautomationcore  user32
uxtheme  bcryptprimitives
api-ms-win-core-synch-l1-2-0  api-ms-win-core-winrt-error-l1-1-0
api-ms-win-crt-{heap,locale,math,runtime,stdio,string}-l1-1-0
```

`WebView2Loader.dll` 与任何含 `webview` 的导入项**均不存在**。复现方式见 [`pe_sections.py`](pe_sections.py) 同目录；导入表解析用同一 PE 结构，脚本在 `evidence/performance/windows-2026-12-13-feature-gated-binary/`。

### 2. `wry` 只在 `native-webview` 下进入依赖图

```text
cargo tree -p apex-runtime                      → 311 行
cargo tree -p apex-runtime --features native-webview → 346 行（+35，全部来自 wry/WebView2）
```

`crates/apex-runtime/Cargo.toml`：

```toml
[features]
native-webview = ["dep:wry"]

[target.'cfg(windows)'.dependencies]
wry = { version = "0.58.2", default-features = false, features = ["os-webview"], optional = true }
```

### 3. 默认构建的 feature 集不含它

根 `Cargo.toml` 的 `apex-workbench` 只声明：

```toml
[features]
default = []
gpu = ["apex-runtime/gpu"]
```

`native-webview` 不在任何默认路径上。

## 对台账的影响

- MyGo **MYGO-02 / MYGO-47**（系统 WebView / 嵌入式 WebView）保持 **⛔ 非目标（不实现 WebView 内核）**。契约层存在不等于实现了 WebView 内核，台账措辞不变。
- MyGo **MYGO-33**（类型化 IPC）与 **MYGO-34**（TypeScript 客户端生成）同样保持 ⛔：它们是 WebView 进程模型的一部分。`crates/apex-app/src/ipc.rs` 的二进制帧协议是给**子进程**用的，不是给 WebView 用的，两者不能互相替代。
- Viva 台账没有 WebView 行（Viva 明确排除移动端与浏览器），无影响。

## 未做与不做

- **不**删除 `web_bridge.rs` / `web_lifecycle.rs`：删除只减少阅读面积、不减少产物体积，却会让两条已 ✅ 的能力退回 ❌。
- **不**把 `WindowsWebView` 提升为默认依赖：那才会真正拖慢体积与启动，与用户指示冲突。
- **不**在本次改动中添加任何新的 WebView 能力。

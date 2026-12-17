# Apex 平台支持范围与非目标边界（SCOPE）

> 更新日期：2026-12-16 · 对应路线图 §8.2 / §12.20 / §20.2

## 1. 平台分级支持矩阵

| 平台 | Tier | 承诺交付内容 | 当前状态与验收口径 |
|---|---|---|---|
| **Windows / macOS / Linux** | **Tier 1（核心桌面承诺）** | 原生窗口、wgpu GPU（DX12/Metal/Vulkan）+ 确定性 CPU 软件光栅、输入/IME/AccessKit 无障碍、平台服务、打包签名与基准门禁 | Windows 实机全套验证通过；macOS / Linux 编译与无头验证随 CI 矩阵持续执行 |
| **Web (`wasm32`)** | **Tier 2（实验性 / 可选）** | `apex-web` 提供软件 RGBA8 导出与 `WebHost` 模型（`apex-app` 可选 `web-host` feature）；完整浏览器 DOM/WebGPU 宿主按需推进 | 明确标为实验性，不作为 Tier 1 默认交付承诺 |
| **iOS / Android / HarmonyOS** | **Tier 3（Roadmap 预留）** | `apex-platform::PlatformTarget` / `PlatformSafeArea` / `SoftKeyboardMetrics` 保留跨端抽象契约 | 尚未提供 Swift/Kotlin 原生宿主工程，不计入 v1 已交付能力 |

## 2. 文本与平台服务诚实声明

- **文本排版（`apex-text`）**：当前核心排版、复杂脚本整形、字形图集与命中映射均由纯 Rust **Parley + Fontique + Swash** 单引擎实现；`TextBackend` / `HybridTextSystem` 预留了可插拔平台原生后端接口，Windows DirectWrite / macOS CoreText / Linux Pango 原生 FFI 适配器尚未接入。
- **macOS 专属能力（`apex-macos`）**：纯 Rust 刘海几何、弹簧状态机、渐进模糊与材质降级模型已完成；`appkit.rs` 通过 `objc2`/`objc2-app-kit` 在 `#[cfg(target_os = "macos")]` 主线程查询真实 `NSScreen`/`NSProcessInfo`/`NSWorkspace` 并提供 `NSVisualEffectView` 材质入口，非 macOS 与非主线程走确定性安全降级。
- **平台能力诚实矩阵（`apex-platform`）**：`PlatformCapabilities::detect()` 按实际编译特性与平台后端如实上报三态能力（当前通知走子进程实现，如实上报 `Degraded`，待原生 UNUserNotificationCenter / WinRT Toast 接入后升级 `Supported`）；`apex-windows` 与 `apex-macos` 均已通过 `apex-platform` / `apex-app::PlatformRuntime` 接入主链路。
- **平台文本服务（拼写/纠错，#91）**：`apex-platform::TextServices` 提供统一 trait 与无头/mock 实现及组件侧 `spellcheck` 扩展点；三平台系统拼写引擎 FFI 列为 v1 扩展点而非硬阻塞项。
- **打印 / PDF 导出（#88）**：v1 核心定位为交互式桌面 UI 渲染，系统打印对话框与原生 PDF 分页后端列为可选扩展非目标。

## 3. 清单 N/A 与受控排除重裁决（对齐决策 A1 / A5 / A6）

按冻结决策 **A6**，全仓清单仅允许 `qml-bridge` 保留 `not_applicable`：

| 清单项 | 来源框架 | 裁决状态 | 依据 |
|---|---|---|---|
| `qml-bridge` | Fluent-Qt | **`not_applicable`（唯一 N/A）** | **A6**：Apex 拒绝引入 Qt/QML 运行时；绑定能力由 `apex-reactive` 覆盖 |
| `native-container-element` | Fluent-Qt | **升级为 `complete`（平台服务承载）** | **A5**：通过 `Element::native_host` / `NativeView` 与 `WebViewService`/`VideoService` 承载，附自绘降级 |
| `touch-select-mobile` | CPUI | **受控排除 → Tier-3 `roadmap`** | **A1**：桌面优先，移动触摸选区随 Tier-3 移动宿主触发 |
| `lottie-plugin` | MyGo | **升级为 `optional` 插件** | **A6 / §6.9.1(5)**：核心不内嵌 Lottie 运行时，经 `PluginHost` SDK 扩展 |
| `ecosystem.third-party-plugins` | MyGo | **核心 API `complete` + 生态 `optional`** | **A6**：插件宿主与权限沙箱在 `apex-app` 交付，第三方插件仓库为可选生态 |

## 4. Dev-Only / 测试支持白名单模块

以下公共模块定位为开发期导入工具或测试契约支撑，列入 `api_surface_wired` 守卫显式白名单：
- `apex-components::state_matrix`（全状态矩阵测试夹具）
- `apex-components::authoring`（作者层清单导出辅助）
- `apex-components::jalium_xaml`（开发期 XAML 迁移解析工具）

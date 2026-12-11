# 冻结 Viva 到 Apex 的源码导航

本表是 `source-review.json` 的读法，不能当功能等价证书。定位采用完整固定 Viva 0.6.12 仓库和当前 Apex 的 raw dirty snapshot，行为差距见 `gaps.md`。

| 审阅组 | Viva | Apex | 当前结论 |
| --- | --- | --- | --- |
| V01 | components/dock.go：Dock、DockDropAt、DockPreview | apex-components/datagrid.rs：DockWorkspace；widgets/views_v2.rs：DockView | 模型/持久化存在；真实边缘布局、drop/preview 和 view 消费仍需实施 |
| V02 | base/table.go：TableState/SortBy/Key；base/table_check.go；ui/table_paint.go | apex-components/datagrid.rs：DataGridModel；table.rs：TableQuery；DataGridView；apex-runtime/accessibility.rs/a11y_peer.rs | 稳定键选择、多排序、窗口化、AccessKit 基础存在；统一组件输入/checkbox/sort-AT 仍未接通 |
| V03 | internal/devreload/dev.go；supervisor.go：swap/compatibleWindow | apex-runtime/hotswap.rs；apex-cli/dev_reload.rs/cli.rs | 进程内 state swap 和 restart snapshot 已有；宿主+worker 进程热重载语义不同 |
| V04 | internal/platform/web/render_gl_js.go/render_warp_js.go/accessibility_js.go | apex-app/host_driver.rs；apex-cli/packager.rs | HostDriver 提供软件像素宿主接口；完整浏览器构建/渲染/DOM 输入无实证 |
| V05 | app/secret.go/user_data.go；internal/platform/windows/user_data_windows.go | apex-app/plugin.rs，以及当前 crates 全源码关键词审阅 | 插件 capability 不提供秘密存储/DPAPI，需新增平台能力而非调整普通签包/持久化 |
| V06 | app/web.go；gfx/native_view.go | apex-runtime/native_view.rs | 已有 native slot/Windows child；Viva 导航/消息/加载/进程生命周期未完整覆盖 |
| V07 | internal/render/store.go；docs REA 第15章 | apex-render/paths.rs | 几何缓存旧缺口已不成立；增量更新/上传/idle/帧率需独立实测 |

源位置 43 处归属 29 文件。所有 anchor 必须在对应完整源文件中唯一，摘要有 LF SHA256，Apex 原始快照同时保留 raw 与 canonical LF 哈希。默认 review 复跑不重新采样、不写 hash、不改快照；如果当前文件语义变化，应保留失败，另建新的真正审阅阶段。

平台目标维度来自全仓 go.mod/go.sum、Go build tags/filename OS/arch/CGO、原生 Metal/Cocoa/D3D11/Win32/Vulkan/XCB/GTK、Web JS/wasm、CPU/fallback 和 shader 资产的完整来源清单；只做静态导航，不执行 Go 编译器或任何上游生成器。用户限定本轮只有 Windows 测试，macOS/Linux 均是开发支持目标，不能写入已验证。

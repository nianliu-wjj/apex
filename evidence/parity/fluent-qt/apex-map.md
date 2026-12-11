# Apex 实际行为差距与已有能力

以下是选定语义审阅，不是全部功能分母。源码身份、公开声明、实现、Windows 行为和实际性能分别保留边界。

## F01 — QML 会话、上下文与 GPU 纹理宿主

冻结上游包含调用者所有权、应用级 graphics API、activate/deactivate/reload、context object、纹理字节预算/失效/释放及真实输入转发合同。Apex NativeChild/ViewHost 提供原生子视图宿主，审阅范围内没有 QML 页面解释或对应会话/纹理运行时；WebView2 不能自动算作这些行为完成。旧 13 个 QML 排除不继承。

定位：`fluent-qt:docs/architecture/qml-bridge.md:163`；`fluent-qt:src/components/qmlbridge/QmlSession.h:16`；`fluent-qt:src/components/qmlbridge/QmlView.h:56`；`apex:crates/apex-runtime/src/native_view.rs:40`；`apex:crates/apex-runtime/src/view.rs:22`。

## F02 — Win11 Snap 原生消息与标题栏行为

Apex 已有 TitleBarHitRegion 及 physical/logical 几何分类；当前 WindowOptions/winit event 路径未接入该模型的 WM_NCHITTEST/HTMAXBUTTON 非客户区转发、捕获/取消与可用性规则。几何单测不证明系统 Snap flyout。Windows 原生行为仍需独立验收。

定位：`fluent-qt:docs/architecture/window-chrome.md:42`；`fluent-qt:src/compatibility/platform/WindowChromeCompat_win.cpp:242`；`fluent-qt:src/compatibility/platform/WindowChromeCompat_win.cpp:307`；`apex:crates/apex-platform/src/chrome.rs:160`；`apex:crates/apex-platform/src/window.rs:120`；`apex:crates/apex-platform/src/desktop.rs:196`。

## F03 — 七元组材质回退与真实应用语义

Apex 已有 SurfaceContract 和透明清除守卫，但 resolve_surface_contract 失败/不支持路径将 effective_effect 置为 None，Solid/None 分支 platform_applied=true。冻结上游 Window::paintedFallbackState 保留请求 Mica/Acrylic，标记 PaintedMaterial/Emulated/PaintedOpaque；默认 platformApplied=false，只在实际透明 apply 成功后标记。还需真实 DWM/Cocoa/X11 能力、绘制回退和原生材质切换提交边界；本阶段只定位，不修改生产。

定位：`fluent-qt:docs/architecture/window-chrome.md:71`；`fluent-qt:src/components/windowing/Window.cpp:281`；`fluent-qt:src/components/windowing/Window.cpp:401`；`fluent-qt:src/compatibility/WindowBackdropTypes.h:83`；`apex:crates/apex-platform/src/chrome.rs:74`；`apex:crates/apex-platform/src/chrome.rs:91`；`apex:crates/apex-platform/src/window.rs:89`。

## F04 — 全局运动策略的现有实现与接入验收

Apex MotionPolicy 已有 Full/Reduced/Disabled 和 50ms 短过渡策略，AnimationScheduler 已使用 policy；Ui 的 reduced-motion 偏好已暂停可见粒子。不能把运动策略或粒子整体重报为缺失。上游应用级 modeChanged、localAnimationEnabled 优先级及所有持续/过渡控件在运行时切换策略的统一传播仍需逐行为清点和 Windows 验证。

定位：`fluent-qt:src/components/foundation/MotionPolicy.h:19`；`fluent-qt:src/components/foundation/MotionPolicy.cpp:13`；`apex:crates/apex-runtime/src/motion.rs:24`；`apex:crates/apex-runtime/src/motion.rs:298`；`apex:crates/apex-components/src/config.rs:378`；`apex:crates/apex-components/src/widgets/particle_system.rs:155`。

## F05 — TabView 完整交互与逻辑无障碍项目

Apex TabsModel/pivot 已有选中、禁用与键盘导航，AccessKit 已映射 Tab/TabPanel 并提供 Alert/Status live 属性，LiveRegionQueue 也存在。当前 TabsModel 仅保存 tabs/active，缺上游单项 closable/accessibility name、add/close/move 请求、拖拽重排、宽度/close overlay/overflow 模式与对应逻辑 child actions。已有 live 支持和基础 tabs 不重复标为全缺失。

定位：`fluent-qt:docs/development/accessibility-contract.md:67`；`fluent-qt:src/components/navigation/TabView.h:48`；`fluent-qt:src/components/navigation/TabView.h:76`；`apex:crates/apex-components/src/widgets/inputs.rs:1404`；`apex:crates/apex-components/src/widgets/navigation.rs:19`；`apex:crates/apex-runtime/src/accessibility.rs:241`；`apex:crates/apex-runtime/src/accessibility.rs:269`；`apex:crates/apex-runtime/src/a11y_peer.rs:346`。

## F06 — 显式绑定 API 与设计器/生成器生态

官方显式 api-manifest、wheel matrix、component catalogs、onboarding blocks/starters、Qt Designer 路径已按原字节保存。Apex 插件能力与打包器是已有基础，但审阅范围内尚无这些声明的 Python/原生对象方法和 form descriptor 的功能等价验收；语言名或词法名称本身不是完成证据。需要把实际声明逐条映射到 Apex 可调用行为，区分可复用能力与未实现互操作。

定位：`fluent-qt:bindings/pyside6/README.md:29`；`fluent-qt:bindings/pyside6/api-manifest.json:3`；`apex:crates/apex-app/src/plugin.rs:11`；`apex:crates/apex-cli/src/packager.rs:107`。

## F07 — 浏览器/平台宿主的实际运行边界

冻结上游包含 opt-in WebAssembly 实际 host、显示窗口/寿命、真实浏览器输入与 smoke 合同。Apex HostDriver 有 WebCanvas/Android 等宿主模式及内存像素输出，不能以该模型宣称真实 DOM/浏览器/移动端运行完成。本轮只允许 Windows 实测，macOS/Linux 开发支持保持；其他系统测试延期不自动排除功能。

定位：`fluent-qt:docs/development/webassembly-workflow.md:558`；`fluent-qt:docs/development/webassembly-workflow.md:424`；`apex:crates/apex-app/src/host_driver.rs:76`；`apex:crates/apex-app/src/host_driver.rs:172`。

## REA — 旧 REA 图集与本次固定版本边界

REA-ATLAS 的 Fluent-QT 章节是 1.13.0，旧 COVERAGE-FLUENTQT 的 278 行及 13 个 QML 排除不能当作本次 1.13.2 全功能分母、通过率或验收范围。显式官方 catalogs/声明提供复核导航，仍需人审完整行为分母。

定位：`apex:docs/ui-docs/REA-ATLAS.md:71`。


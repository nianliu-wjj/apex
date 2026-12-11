# Apex REA 图集（53 项目）

> 生成日期：2026-12-06
> 来源：`/tmp/rea-atlas/` 的 53 个逐项目分片合并；每篇按 0–12 节模板，单篇 ≤120 行。
> 证据规则：【事实】带 `文件:行`；【推演】为架构推断；「未验证」表示未实读或未运行。
> 配套：`docs/GAP-ANALYSIS.md` §14（方法）、§15（总表）、§16（原生能力清单）、§17（100% 缺口）、§18（逐项目摘要）、§22（视觉统一）。
> 注：`docs/` 被 `.gitignore` 忽略，本图集仅本地留存。
>
> **审计状态（2026-12-06）**：本文件是 REA 分片的原始合并稿，已知存在过期 Apex 状态、计数偏差与 G 编号冲突；审计抽样发现约 70 处「Apex 已有却被写成缺口」、约 45 处事实/数量偏差。阅读或施工前请先看 本文末尾的「图集审计报告」附录；本稿正文未自动改写。

## 索引

| # | 项目 | 深度 | 行数 |
|---:|---|---|---:|
| 01 | Fluent-QT | A |      108 |
| 02 | KerneTile | A |      102 |
| 03 | EUI-NEO | A |      106 |
| 04 | Jalium.UI | A |       94 |
| 05 | Avalonia | A |      112 |
| 06 | Qt | A |       99 |
| 07 | Flutter | A |       99 |
| 08 | egui | A |       98 |
| 09 | iced | A |       93 |
| 10 | Slint | A |      101 |
| 11 | cpui | A |       93 |
| 12 | floem | A |       89 |
| 13 | zed / gpui | A |      103 |
| 14 | mygo | A |       99 |
| 15 | viva | A |      103 |
| 16 | vello | B |       77 |
| 17 | Ely-GPUI-Components | B |      100 |
| 18 | Winc | B |       99 |
| 19 | ELYTerminal | B |       96 |
| 20 | ElyOffice | B |      101 |
| 21 | Lapce | B |      102 |
| 22 | ZMark | B |       96 |
| 23 | herdr | B |       92 |
| 24 | pyside-setup | B |       94 |
| 25 | PyQt6 examples | C |       92 |
| 26 | Tauri | D |       83 |
| 27 | Wails | D |       94 |
| 28 | dnd-kit | C |       91 |
| 29 | draw.io | D |       96 |
| 30 | Mermaid | D |       89 |
| 31 | simple-mind-map | D |      105 |
| 32 | LiveMD | D |      102 |
| 33 | OpenMD | D |       98 |
| 34 | DBX | B |       92 |
| 35 | See | B |       94 |
| 36 | Pero | B |       93 |
| 37 | Token Monitor | D |       99 |
| 38 | agyrs | D |       92 |
| 39 | Motty | B |       94 |
| 40 | xterm.js | C |       99 |
| 41 | CodeMirror 5 | C |      108 |
| 42 | ProseMirror | C |       99 |
| 43 | KaTeX | C |       89 |
| 44 | Element Plus | D |      104 |
| 45 | Naive UI | D |       94 |
| 46 | Naive UI Pro | D |       91 |
| 47 | Pinia | D |       82 |
| 48 | mitt | D |       74 |
| 49 | vue-router | D |       94 |
| 50 | anime.js | C |       95 |
| 51 | Vue core | D |       89 |
| 52 | Less.js | D |       94 |
| 53 | Galaxy（视觉集合） | C |       73 |

---

# 01. Fluent-QT

> 根：`/Users/nianjiu/Worksapce/apex/rea/Fluent-QT`；只读分析，未改动仓库。

## 0 快照
- 版本 1.13.0，MIT；C++17 + Qt Widgets 5.15+/6.2+（`CMakeLists.txt:12`，`README.md:12`）。
- 文件：520 `.cpp` + 455 `.h`，C++/QML/MD/CMake 合计 1196；12 个 `.qml` 不在 `src` 内。
- 顶层：`src` `include` `app` `tests` `docs` `plugin` `bindings` `tools` `platforms` `examples` `packaging` `ports` `uilib` 等。
- 组件头 133 个（非 private 命名），16 个分类目录：basicinput/collections/navigation/layout/charts/textfields/windowing 等。
- 核心只依赖 Qt Widgets；Particles/Spatial/QmlBridge/Plugins 全部 opt-in（`CMakeLists.txt:41-53`，`README.md:54-70`）。

## 1 定位与架构
- 定位是“原生 Fluent UI 控件库”，不是渲染引擎；一套 C++17 同时供 C++、PySide6、WASM（`README.md:12,51`）。
- 分层：design token → compatibility 适配 → components → app/tools（`src/design`、`src/compatibility`、`src/components`）。
- `FluentElement` 以 mixin 集中提供主题 token 快照、主题切换与 PImpl 全局簿记（`src/components/foundation/FluentElement.h:32`）。
- 窗口 chrome 将“共享协议 / 组件 / 平台后端”三分，平台代码不包含组件头（`docs/architecture/window-chrome.md:18-36`）。
- 【推演】无场景图、无渲染线程，视觉全部走 QWidget 即时绘制；核心 2D 不存在统一帧循环。

## 2 核心数据结构
- 主题 token：Light/Dark/Contrast × Fill/Stroke/Text/System/Background/Grey/Charts（`src/design/ThemeColors.h:16-124,223-296`）。
- 强调色 Light `#005FB8`、Dark `#60CDFF`；Contrast `#1AEBFF`（`src/design/ThemeColors.cpp:5,100,186`）。
- 组件侧快照 `Colors/FontStyle/Radius/Spacing/Animation`（`FluentElement.h:43-134`）。
- 材质 token：Acrylic `{tint,tintOpacity,luminosity,blur=30}`、Mica `{base,0.90}`、Smoke `{black,0.4/0.6}`（`src/design/Material.h:25-99`）。
- 阴影 5 档 `ShadowParams`，明暗两套透明度（`src/design/Elevation.h:15-50`）；圆角 0/4/8/1.5（`src/design/CornerRadius.h:16-24`）。
- 窗口表面 7 元组 `requestedEffect/effectiveEffect/backend/fidelity/surfaceMode/platformApplied/reason`（`src/compatibility/WindowBackdropTypes.h:83-90`）。

## 3 帧循环与失效
- 核心无帧循环，状态变更调 `QWidget::update()` 由 Qt 合并到 `paintEvent`（`src/components/basicinput/Button.cpp:79-308` 多处 update）。
- 主题刷新“可见优先”：可见元素同步刷新，隐藏元素每 1ms 批 8 个（`src/components/foundation/private/FluentElement_p.h:76,88-100`）。
- 粒子背景是唯一持续时钟：`Qt::PreciseTimer`，间隔 `1000/maxFPS`，默认 30fps（`src/components/particles/ParticleBackdrop.cpp:50-51,92`）。
- 帧 delta 由 `QElapsedTimer` 提供并封顶 0.1s，防后台恢复跳帧（`ParticleBackdrop.cpp:53`）。
- 应用失活/不可见时停表（`ParticleBackdrop.cpp:88,167`）；47 个源文件用 `QVariantAnimation` 做过渡（grep 统计）。

## 4 渲染管线
- 管线 = 每控件 `paintEvent` + `QPainter`，无统一 render pass（`Button.cpp:415-428`）。
- 开 `Antialiasing`/`SmoothPixmapTransform`，内容透明度 `painter.setOpacity`（`Button.cpp:427-431`）。
- DPR 适配助手：dpr<1 时预缩放，pixmap/image 按逻辑尺寸还原（`src/compatibility/PaintCompat.h:23-95`）。
- 窗口三层 z-order：材质根 z-0 / 标题与导航 z-1 / 内容 z-2（`window-chrome.md:249-255`）。
- 表面三模式 `SolidOpaque/PaintedOpaque/CompositedTransparent`；只有后者可 Clear 像素（`window-chrome.md:166-170,313-315`）。
- 【推演】GPU 合成不由库承担；原生材质交给 DWM/Cocoa/compositor，库只保证不透明回退。

## 5 布局
- 基于 Qt `QLayout/QWidget` 原生布局；另提供 CSS Flexbox 子集 `FlexLayout`（`src/components/layout/FlexLayout.h:33-47`）。
- Flex 支持 grow/shrink/basis/order/alignSelf、direction/wrap/justify/alignContent/gap（`FlexLayout.h:13-90`）。
- 断点 640/1007/1920；最小窗 320×500；导航栏 48/320（`src/design/Breakpoints.h:22-30`）。
- 间距统一 4px 网格（4/8/12/16/24/32/48），控件高 24/32/40（`src/design/Spacing.h:16-24,71-75`）。
- 【推演】无约束求解器；失效由 Qt layout 事件触发，适合桌面而非声明式 UI。

## 6 文本
- 固定像素字号 9 档 12–68px，绝对行高（非倍率）（`src/design/Typography.h:31-40,56-67`）。
- 内置 4 款 Inter 派生字体 + 简体中文 OTF，保证跨平台字形一致（`res/fonts`；`Typography.h:9-12`）。
- 精确静态字面通过 `QFont::setStyleName` 选择（`src/compatibility/FontCompat.h:30-34`）。
- Qt 6.8+ 可注册脚本级 fallback 字体；Qt5 路径为 no-op（`FontCompat.h:64-71`，Qt5 效果未验证）。
- 图标使用内置 icon font 字形而非 QIcon，paintEvent 直接绘制（`Button.cpp:327`）。
- 提供基线/视觉居中与 DPR 度量工具（`src/compatibility/TextPaintCompat.h:20-38,170-177`）。

## 7 输入与无障碍
- 标题栏自绘拖动、排除交互控件、双击最大化（`src/components/windowing/TitleBar.h:16-72`，`TitleBar.cpp:223-271`）。
- 系统移动/缩放优先 `startSystemMove/Resize`，X11 有手动回退（`src/compatibility/WindowChromeCompat.cpp:192-203`，`Window.cpp:1220-1221`）。
- Win11 Snap Layouts：`WM_NCHITTEST` 将 `HTMAXBUTTON` 转发到 Qt 最大化按钮，并做物理/逻辑像素换算（`WindowChromeCompat_win.cpp:231-293`）。
- 无障碍契约 8 项：角色/名称/值/状态/焦点键盘/事件/动态内容/模型视图/高对比/RTL（`docs/development/accessibility-contract.md:18-31`）。
- 52 个源文件涉及 `QAccessible`，10+ 控件安装访问性工厂；80 个文件处理 `keyPressEvent`（grep 统计）。
- 播报按 Qt 6.8 `Announcement`、旧版 `Alert`，带 politeness（`src/compatibility/AccessibilityCompat.h:21-108`）；自动 accessibleName 仅在为空或仍等于上次自动值时覆盖（`accessibility-contract.md:51-57`）。

## 8 主题/材质/视觉
- 三套全量主题；Contrast 为确定性跨平台色板，不读 OS 系统色（`ThemeColors.h:220-222`）。
- 运行时切主题 + 控件级 `themeOverride` 属性 + JSON token/强调色覆盖（`src/components/foundation/FluentElement.cpp:84-157`，`UserTheme.h:19-39`）。
- 控件状态色全部走 token；Accent/Standard/Subtle 分支配 hover/pressed/disabled（`Button.cpp:440-470`）。
- 材质解析严格区分“能力探测”与“施用成功”；失败同帧回退 PaintedOpaque（`window-chrome.md:83-111`）。
- 软件材质不截屏、不 CPU 模糊：低频色场 + tint/luminosity + 96px 缓存 grain（`src/components/windowing/WindowBackdropMaterial.cpp:20-21`，`window-chrome.md:192-203`）。
- 平台矩阵覆盖 Win11 DWM、macOS NSVisualEffectView、X11 KWin blur、其余软件绘制（`window-chrome.md:209-220`）。

## 9 动画
- 时长 150/250/400/700ms，5 种语义缓动（`src/design/Animation.h:16-33`）。
- 缓动映射 InOutSine/InCubic/OutCubic/OutBack(幅度0.5)/InQuint（`Animation.h:39-51`）。
- 47 个源文件用 `QVariantAnimation`，无全局时间轴（grep 统计；【推演】逐控件独立驱动）。
- `MotionPolicy` 三档 Full/Reduced/Disabled；组件本地 `animationEnabled` 优先级更高（`src/components/foundation/MotionPolicy.h:11-58`）。
- Reduced 将过渡压到 50ms 并停持续动画，Disabled 返回 0（`MotionPolicy.h:56,66`）。
- 策略运行中变更通过 `modeChanged` 立即同步计时器（`ParticleBackdrop.cpp:69`）。

## 10 独特能力（原生相关，可验收）
- 单 C++17 代码库产出 C++/PySide6/WASM 原生控件 → 验收：三端同组件截图/行为一致。
- 跨平台窗口材质 + 7 元组状态机精确表达降级 → 验收：Solid/Mica/Acrylic 三态切换无黑底、无残影。
- Win11 Snap Layouts 原生命中区复用 Qt 按钮与 a11y 命令 → 验收：悬停弹出系统布局、单击最大化/还原各一次。
- 无截屏的确定性 Mica/Acrylic 软件回退 → 验收：VM/远程桌面下材质帧间稳定且全不透明。
- 可选 CPU 粒子、3D 透视 `SpatialView`、QmlBridge、插件生命周期 → 验收：关闭扩展时核心零额外依赖。
- 诊断 `Inspector::report()` 输出带 schema 的 JSON 控件树（`src/utils/Inspector.h:29-41`）→ 验收：报告可被 CI 断言。

## 11 对 Apex 的缺口与启示（可验收）
- [缺口] 表面契约：缺 requested/effective/backend/fidelity/surfaceMode 与“仅透明合成可清像素”硬规则 → 验收：三后端各跑材质切换测试，黑底/残影为 0。
- [缺口] 无障碍语义层：缺双环焦点 token、自动名称所有权、事件去噪、播报 politeness、逐组件清单 → 验收：清单 status=covered + `Contract_Accessibility*` 测试。
- [缺口] 动效策略：缺全局 MotionPolicy（Reduced 50ms / Disabled 0）、失焦停帧、持续动画帧率上限 → 验收：Reduced 下无连续动画且过渡 ≤50ms。
- [缺口] 帧调度公平性：隐藏子树每 tick 仅刷 8 个、可见优先 → 验收：1000 控件换主题的单帧预算测试。
- [启示] 主题第三套 Contrast + 绝对行高 + 内置 CJK 字体 → 验收：三主题 × 200% DPI 视觉基线。
- [启示] “能力探测 ≠ 施用成功”，探测返回结构化 apply result 才切换透明表面 → 验收：模拟 apply 失败必须同帧回退不透明。

## 12 证据与已读文件（12）
1. `README.md:12,51-70` — 定位与模块
2. `CMakeLists.txt:12,41-53` — 版本与 opt-in 选项
3. `src/design/ThemeColors.cpp:5-265` — 三套主题实际色值
4. `src/design/Material.h:25-105` — Acrylic/Mica/Smoke token
5. `src/design/CornerRadius.h:16-24` — 圆角档位
6. `src/design/Elevation.h:15-90` — 阴影层级
7. `src/design/Spacing.h:16-75` — 4px 网格与控件尺寸
8. `src/design/Animation.h:16-51` — 时长与缓动
9. `src/components/foundation/MotionPolicy.h:11-66` — 动效策略
10. `src/components/foundation/private/FluentElement_p.h:76-100` — 主题批处理
11. `src/compatibility/WindowBackdropTypes.h:15-90` — 表面状态机
12. `docs/architecture/window-chrome.md:18-330` — 窗口材质契约

---

# 02. KerneTile

## 0. 快照
- 仓库：rea/KerneTile，C++20 + macOS Objective-C++，MIT；project VERSION 1.5.1（CMakeLists.txt:2），内核锁 tag v1.5.1（CMakeLists.txt:183）。
- 体量：KTUI 355 个 .hpp/.cpp/.mm，include 34,740 行 + src 33,942 行；widgets 17,983 行；Gallery 50 个页面（find 统计）。
- 文档：README.md（能力/四仓）、docs/PORTING_GUIDE.md（平台矩阵）、docs/CODE_AUDIT.md（已归档整改单，CODE_AUDIT.md:3）、docs/ROADMAP.md。
- 平台：Win32+D3D12/Pure-GDI、Wayland/X11+Vulkan、macOS+Metal、Android+Vulkan、Web+WebGPU/Canvas2D、Headless；iOS/OHOS 预留（PORTING_GUIDE.md:8-17）。
- 边界：PAL 在本仓 KTUI/src/pal；文本引擎、GPU Compute、CPU 瓦片光栅与 shader 在外部 KerneTile-Core（PORTING_GUIDE.md:21；README.md:18-23）。Core 内部实现不可见，相关细节一律标【推演】。

## 1. 定位与架构
- 四仓解耦：本仓=KTUI 声明式框架+Gallery；Core=2D 内核；KTUI-Extras=终端/停靠等重型控件；OverlayExt=DX9/11/12 叠层（README.md:18-23）。
- 三层图形路径：Widget 声明式结构体 → RenderBox 保留式场景树 → PaintContext 图元录制 → Core KerneTileRenderer 的 GPU Compute/CPU 瓦片（widget.hpp:24-45；paint_context.hpp:97-104, 180-196）。
- 入口链：Application::create_window → Window::set_content → Application::run/step_frame → Window::render_frame（application.cpp:109-135, 345-366；window.cpp:944-1016）。
- 目录分层：ktui/{pal,event,tree,layout,animation,binding,theme,material,presentation,widgets}；平台实现独立在 KTUI/src/pal（仓库目录）。
- 单头总导出：ktui.hpp 依序 include PAL/绑定/动画/主题/宿主/布局/事件/绘制/全量控件（ktui.hpp:15-80）；代价是所有业务 TU 承担全量头解析（CODE_AUDIT.md:76-80 历史结论）。
- 控件文件规范：多数控件拆 *_data/_style/_logic，声明式 DSL 结构体置于 *_logic.hpp（Text 于 text_logic.hpp:122-135，Button 于 button_logic.hpp:323）。

## 2. 核心数据结构
- RenderNode：侵入式四指针双向链表（parent/first/last/next/prev）+ child_count，析构自动断链，零 shared_ptr 遍历（render_node.hpp:14-28, 45-126）。
- 脏位：m_needs_layout/m_child_needs_layout/m_needs_paint/m_child_needs_paint + relayout/repaint boundary + force boundary（render_node.hpp:198-213）。
- RenderBox：m_constraints/m_size/m_offset/FlexItemData/a11y_id；15+ Fn 输入回调、惰性 DragHandlers/A11yOverrides/SurfaceMaterial（render_box.hpp:340-409, 495-503）。
- Property<T>：值变更短路、版本号、多订阅、析构 alive_token 守卫、通知期延迟压缩监听器（property.hpp:13-59, 66-115）。
- Theme 聚合 ColorPalette/TypographyTokens/SpacingTokens/CornerRadiusTokens/ShadowTokens（theme.hpp:10-17）；SurfaceMaterial 为 5 类表面 POD（surface_material.hpp:13-43）。
- 几何基元：BoxConstraints 约束、Mat2D 仿射、Rect/PointF 平台类型；布局数值全 float（paint_context.hpp:29-95；render_box.hpp:155-183）。

## 3. 帧循环与失效
- 自建节拍：取所有窗口 refresh_rate 最大值并 clamp 30–240Hz，500µs 抖动容差，仅在有脏帧时推进（application.cpp:160-217）。
- 空闲策略：有脏=8ms（约 120FPS）、手势定时=16ms、光标闪烁按剩余毫秒、完全闲置=0 挂起（application.cpp:271-302）。
- 每帧统一推进：AnimationManager::tick_all(FrameClock::dt) → 逐窗 render_frame → OS popup dirty 渲染（application.cpp:109-135, 199-217）。
- FrameClock 单次 steady_clock 采样，dt clamp [0,0.1]；虚拟时间可 advance_virtual 供 Headless 确定性测试（frame_clock.hpp:20-64）。
- 双失效协议：layout 脏在 Relayout Boundary 停止上冒、只置祖先 child_needs_layout；paint 脏在 Repaint Boundary 同理（render_node.hpp:128-161）。
- 呈现前 clear_dirty_recursive；动效/paint 期间产生的新脏标保留到下一帧（window.cpp:721-723）。

## 4. 渲染管线
- RenderBox::paint 递归子节点；有活动 clip 时按 64px 阴影安全边跳过不可见子树（render_box.hpp:512-529）。
- PaintContext 维护 offset/Mat2D/组透明度/裁剪栈，统一像素吸附与 DPI render_scale，向下发 80B UiPrimitive（paint_context.hpp:97-177, 180-196, 789-817）。
- 图元 API：矩形/四角圆角/OKLab 渐变/方向性 rim/玻璃/亚克力/背景模糊/内阴影/metaball/pointer reveal/key+ambient 双层阴影（paint_context.hpp:199-501）。
- 16×16 脏瓦片：UICompositor 对 Old∪New 包围盒做 3σ 阴影外扩后向上取整到瓦片；测试断言 220 块与逐瓦片隔离（ui_compositor.hpp:17, 34-47, 58-91；test_ktui_dirty_and_render.cpp:258-293, 1130-1222）。
- 呈现分派：GPU present_computed_frame 成功即结束；否则 CPU render_to_rgba8 后按 get_last_dirty_bounds 调 present_rgba8_region，只有全帧才整窗提交（window.cpp:997-1015）。
- 后端矩阵：D3D12/Vulkan/Metal/WebGPU Compute + 多线程 SIMD CPU / Pure-GDI / Canvas2D（README.md:8；PORTING_GUIDE.md:11-15）；【推演】Core 内为 GPGPU 2D compute shader 与瓦片分箱。

## 5. 布局
- Flutter 式盒约束：RenderBox::layout 自顶向下传约束、perform_layout 自底向上定尺寸，约束未变且非脏则整树跳过（render_box.hpp:40-68）。
- FlexEngine 双通道：Pass1 量固定项、flex_shrink 按权重压缩、flex_grow 分配；Pass2 计算 justify/align 与反向排布（flex_engine.hpp:12-23, 228-394）。
- 子项 ≤32 用栈数组零堆分配，超出转 vector；交叉轴非紧时补第二轮 Stretch（flex_engine.hpp:28-47, 313-326）。
- 响应式自动折行：Row 固定项溢出或 grow 余量 <72px 时按行重排，逐行 justify/align（flex_engine.hpp:105-226）；该 72px 魔法阈值曾被审计点名（CODE_AUDIT.md:66）。
- 固有尺寸：compute_intrinsic_size 默认返回约束收缩结果，控件可覆写（render_box.hpp:73-76）；Measure/Arrange 分离由 layout 与 set_size/offset 完成。
- HStack/VStack/Wrap/ZStack 等容器是 DSL 结构体 + RenderFlex/专用 RenderBox 包装（render_flex.hpp；widgets.hpp）。

## 6. 文本
- 文本引擎在 Core；本仓 TextMeasure 以 kernetile::text::layout_text 取 total_width/height 与 CaretStop 数组（text_measure.hpp:24-57）。
- wrap_lines 按段落一次 layout，基于 carets 的 x 差线性贪心装行，O(N) 而非逐字符重测（text_measure.hpp:168-252）。
- 折行规则：空格/连字符/斜杠即机会点，CJK 表意字间可断；避头标点 25+ 码点、避尾标点 12+ 码点（text_measure.hpp:97-166）。
- 超长无断点串回退字符级硬切，并避开单字避尾标点（text_measure.hpp:214-221）。
- RenderText 支持 Ellipsis/换行/tabular nums/自定义字体族/TextRole；颜色哨兵 a<0 表示继承主题（text_logic.hpp:15-135）。
- FontRegistry 支持内存/文件 .ttf/.otf 注册（font_resolver.hpp:45-60）；字形图集溢出会自动预约下一帧补绘（window.cpp:828-832）。

## 7. 输入与无障碍
- 7 通道强制契约：Pointer/Keyboard/TextInput/Focus/Semantics/SystemBack/DragDrop，handle_input_message 纯虚且无默认分支，编译器强制穷举（input_contract.hpp:16-30, 36-83；render_box.hpp:219-220）。
- 命中测试对齐 Flutter：Opaque/Translucent/DeferToChild，深先序构建路径；触摸另走 44px 热区扩张版本（render_box.hpp:83-149）。
- 手势识别器按节点注册、PointerSignalResolver 处理滚轮冲突、PanZoom 独立通道（render_box.hpp:195-216, 258-294）。
- 焦点：tab_index 三态（0 树序/<0 跳过/>0 优先）、focus_next stable_sort、方向键空间导航、scroll_child_into_view（focus_tree.hpp:43-45, 169-206；render_box.hpp:297-318）。
- A11y 语义：29 个角色 + 13 个状态位 + 11 个远程 Action（semantics.hpp:10-58, 61-97）；A11yTree 惰性重建、模态只暴露顶层（a11y_tree.hpp:11-96）。
- 平台桥：Win32 动态载入 uiautomationcore 并映射 ControlType（win32_uia.cpp:16-70）、Web 注入 #ktui-a11y-root/ARIA（web_backend.cpp:371-397）、macOS NSAccessibility 通知（macos_backend.mm:442-460）。

## 8. 主题/材质/视觉
- 深浅两套 WinUI 3 Fluent 2 语义令牌（背景/表面/四级文本/状态色/控件填充/卡片/flyout），Theme::lerp 只插值 colors（theme.hpp:35-161）。
- 主题切换两种动画：0.52s EaseOutCubic 圆形 ripple 双 Pass 重绘旧/新主题；或整窗 crossfade 用 Theme::lerp（scene_transition.hpp:20-54；window.cpp:744-815）。
- Mica 自算：Windows 壁纸降采样 ≤256px → DualKawaseBlur::blur_cpu 离线强模糊 → 4×4 屏幕空间色场采样 + 聚焦权重（mica_wallpaper.cpp:228-235；mica_backdrop.hpp:16-40）。
- 实时材质：draw_backdrop_blur 下发 Core 做 Backdrop Blur，亚克力为无纹理微颗粒，玻璃为方向性 Fresnel rim（paint_context.hpp:276-357）。
- 表面材质注入：RenderBox::set_material 可覆盖控件默认外观，五类 kind 由 MaterialPainter 统一绘制（render_box.hpp:386-409；surface_material.hpp:69-133）。
- 高度拟真细节：OKLab 渐变、双层 key/ambient 高斯 elevation shadow、pointer-following reveal、metaball 融合（paint_context.hpp:251-274, 381-501）。

## 9. 动画
- SpringSolver：二阶阻尼谐振子闭式解，欠/临界/过阻尼三分支，rebind 以当前位移+速度为初值，任意打断 C¹ 连续（spring_curve.hpp:50-120）。
- 双阈值收敛（位移 0.001 + 速度 0.001）后 settled，update 直接返回，静止零 CPU（spring_curve.hpp:133-177）。
- 预设 6 组：Default/Snappy/Smooth/Bouncy/Interactive/Gentle，覆盖按钮、转场、拖拽、抽屉（spring_presets.hpp:8-23）。
- AnimatedValue<T> 属性级隐式弹簧，支持 AnimationScope 临时覆盖曲线与 snap_to 瞬移（animated_value.hpp:22-86）；AnimationController 负责显式时长时间线（animation_controller.hpp:23-135）。
- AnimationManager 全局 tickable 注册表，副本遍历避免回调注销导致迭代器失效（motion.hpp:169-213）。
- 微交互：TactilePressPhysics 用按压/力臂 X/Y 三弹簧做缩放下沉与受光倾斜（tactile_press.hpp:17-116）；HeroCoordinator 用 tag 快照跨路由衔接共享元素（hero_transition.hpp:25-99）；部分控制器仍直接 steady_clock，未完全收敛 FrameClock（CODE_AUDIT.md:146 历史项）。

## 10. 独特能力（可验收）
- 可验收：GPU Compute 与 SIMD CPU 瓦片两条渲染路径同源，仅按 16×16 脏瓦片提交；验收=window.cpp:997-1015 的 present 分支 + tests/test_ktui_dirty_and_render.cpp:1130-1222 的瓦片隔离断言。
- 可验收：无 GPU 时 Pure-GDI/Canvas 仍可用，最小应用 ~600KB、Gallery ~1MB、工作集 ~8.2MB（README.md:6-7）；验收=构建产物与进程工作集实测（自述值未独立复测）。
- 可验收：C++20 指定初始化器声明式 DSL + 双向绑定，无宏/代码生成；验收=Gallery 50 页可编译运行，Text/Button 结构体直用（text_logic.hpp:122-135；button_logic.hpp:323；property.hpp:54-76）。
- 可验收：自算 Mica/MicaAlt + 无纹理 Acrylic/Glass + Dual-Kawase 背景模糊 + metaball/pointer reveal 全内置；验收=切换主题/聚焦/移动鼠标的像素对照（mica_wallpaper.cpp:228-235；paint_context.hpp:276-423）。
- 可验收：UAX#14+Kinsoku 折行、内存字体、彩色 Emoji、亚像素文本；验收=中文标点行首禁则与 .ttf 注册用例（text_measure.hpp:59-252；font_resolver.hpp:45-60）。
- 可验收：跨平台 UIA/ARIA/NSAccessibility 语义桥 + OS 级非激活 Popup + Debug F12 脏瓦片热力图 DevTools（win32_uia.cpp:16-70；platform_backend.hpp:159-178；ui_inspector.hpp:3-14, 34-66）。

## 11. 对 Apex 缺口与启示（可验收）
- 缺口1（渲染）：缺 GPU Compute 与 CPU 瓦片的同源双后端 + 16×16 脏瓦片局部呈现闭环。启示=Renderer 同时暴露 dirty bounds/瓦片统计，并以 present_region 分支测试验收（对照 window.cpp:997-1015）。
- 缺口2（动画）：缺闭式解弹簧与统一帧时钟。启示=移植 SpringSolver 三分支闭式解+双阈值收敛，验收=零超调/打断速度保持/有限帧收敛单测（spring_curve.hpp:68-177；test_ktui_spring_physics.cpp:20-151）。
- 缺口3（主题/材质）：缺主题级材质系统与过渡。启示=OKLab 主题 lerp + SurfaceMaterial 五类 + 圆形 ripple/crossfade 双 Pass，验收=双主题截图与聚焦/失焦 Mica 渐变（theme.hpp:156-161；scene_transition.hpp:20-54）。
- 缺口4（无障碍）：缺惰性语义树与三平台桥。启示=a11y_id + describe_semantics + perform_a11y_action 三件套 + 模态隔离，验收=UIA/ARIA 读屏可遍历、模态外控件不可见（a11y_tree.hpp:35-96；semantics.hpp:84-131）。
- 缺口5（文本）：缺可单测的 UAX#14+Kinsoku 折行与内存字体注册。启示=wrap_lines 以 carets 线性扫描，验收=中文禁则样例与 .ttf/.otf 别名（text_measure.hpp:59-252；font_resolver.hpp:45-60）。
- 缺口6（契约与工程）：缺"漏输入通道即编译失败"与 Relayout/Repaint Boundary 双协议；反向启示=KTUI header-only 全量包含与巨型扁平 DSL 致膨胀（CODE_AUDIT.md:33-40, 76-84），Apex 应保留能力矩阵但按控件拆分 .cpp/按需头（input_contract.hpp:16-30；render_node.hpp:128-161）。

## 12. 证据与已读文件
- 已读（完整/近完整）：README.md、docs/PORTING_GUIDE.md、docs/CODE_AUDIT.md、ktui.hpp、widget.hpp、render_node.hpp、render_box.hpp、spring_curve.hpp、spring_presets.hpp、frame_clock.hpp、paint_context.hpp、ui_compositor.hpp、flex_engine.hpp、application.cpp、platform_backend.hpp、theme.hpp、animated_value.hpp、animation_controller.hpp、tactile_press.hpp、motion.hpp、mica_backdrop.hpp、surface_material.hpp、text_measure.hpp、semantics.hpp、property.hpp。
- 已读（分段/定向）：window.cpp（1-130/700-1040）、a11y_tree.hpp、hero_transition.hpp、text_logic.hpp、button_logic.hpp、input_contract.hpp、win32_uia.cpp（头部）、web_backend.cpp/macos_backend.mm（A11y 段）、scene_transition.hpp、scroll_view_logic.hpp、ui_inspector.hpp、mica_wallpaper.cpp（228-235）、focus_tree.hpp、CMakeLists.txt（180-204）。
- 已读（测试/样例）：tests/test_ktui_dirty_and_render.cpp、tests/test_ktui_spring_physics.cpp、examples/ktui_gallery/pages/layout/layout_flex_page.cpp（DSL 样例）。
- 统计口径：find 统计 KTUI 355 个源文件、include 34,740 行、src 33,942 行、widgets 17,983 行；Gallery pages 50 个 .cpp。
- 未取证：KerneTile-Core 源码不在本地（仅 FetchContent v1.5.1），GPU compute shader、CPU 瓦片光栅、字体引擎内部实现均为外部依赖，相关细节按【推演】标注；600KB/8.2MB 为 README 自述，未独立测量。

---

# 03. EUI-NEO

> 目标：`rea/EUI-NEO-main-extracted/EUI-NEO-main`，版本 0.6.7（`CMakeLists.txt:2`）。引用路径相对该仓根；Apex 对照路径相对 `/Users/nianjiu/Worksapce/apex`。

## 0 快照

- 跨平台 C++17 UI 框架：GLFW/SDL2 窗口 + OpenGL/Vulkan 渲染；默认 OpenGL，auto 在 Vulkan SDK 存在时优先 Vulkan（`README.md:25`；`CMakeLists.txt:26-39,186-200`）。
- 42 个组件头（`components/*.h`），`components/components.h:1-45` 汇总 40+ 控件；**无独立日历网格**，DatePicker 是年/月/日三列滚轮（`components/datepicker.h:184-243`）。
- release 以 `-Os -fno-exceptions -fno-rtti` 编译（`CMakeLists.txt:110-139`）；可选模块 keyboard/plot/FFmpeg 等默认随顶层构建（`CMakeLists.txt:482-484`；`README.md:126-146`）。

## 1 定位与架构

- 作者层是命令式构建器生成声明式 Element 树：`compose(ui, screen)` 内 `ui.column(...).content(...).build()`（`README.md:79-90`；`core/dsl.h:1942-1995`）。
- Runtime 拆为 lifecycle/update/render/input/hit_test/dirty/instances 等头文件，统一由 `Runtime` 持有（`core/dsl_runtime.h:31-60,282-315,320-323`）。
- 窗口与渲染后端均编译期选择：glfw|sdl2、opengl|vulkan；`RenderBackend` 纯虚接口隔离后端（`CMakeLists.txt:26-39`；`core/render/render_backend.h:179-346`）。
- 每帧默认重组整棵 Element 树：`Ui::begin` 清空 roots/index，`layout` 再新建 Node 树，无增量 diff【推演】（`core/dsl.h:1856-1867,1997-2009`）。
- 应用不直接依赖 `core/`，通过 `eui_neo.h` 与 `eui::neo` 目标发布（`README.md:114`；`CMakeLists.txt:266-267`）。

## 2 数据结构

- `Element` 是单一大结构体（约 300 行字段），同时承载布局、绘制、文本、图片、Shadertoy、交互回调、滚动/滑块状态与无障碍语义（`core/dsl.h:115-433`）。
- 树为 `unique_ptr` 独占子节点，`orderedChildren` 按 `subtreeMaxZIndex` 稳定排序，`stackingContext` 隔离层叠（`core/dsl.h:401-418,2269-2291`）。
- 组件状态按“作用域 id + 类型”存 `StateStore`，loader 隐藏时可整前缀释放（`core/dsl.h:438-496,2394-2412`）。
- 布局是独立 `Node` 树，measure→layout 两阶段，Element 仅回填 frame（`core/layout.h:86-235`；`core/dsl.h:2202-2251`）。
- 无障碍为值快照 `AccessibleNode`，不持有元素或回调（`core/accessibility.h:15-38`）。
- Runtime 状态集中在成员：`dirtyRects_`、`fullPaintRequested_`、`composeRequested_`、`instances_`（`core/dsl_runtime.h:282-315`；`core/runtime/runtime_dirty.h:14-19`）。

## 3 帧循环与失效

- 帧间隔取刷新率并 clamp 30..500Hz，再受 `frameRateLimit` 限制；空闲且无已渲染帧时 `nextFrameTime=now`，走零帧（`core/app/app_runner.h:116-129,370-384`）。
- 首帧、尺寸变化或平台 `updateRequested` 才重组；其余帧只跑 `Runtime::update`（`include/eui/detail/dsl_app_impl.h:341-351`）。
- 帧内出现 `composeRequested` 时立刻 `requestFullPaint`、重组、再 `update(0)`，保证状态与释放动画同帧（`include/eui/detail/dsl_app_impl.h:352-359`）。
- `onTimer` 到点、`onFrame` 每次调用都会置 `composeRequested_`，即 onFrame 等于持续请求更新（`core/runtime/runtime_update.h:381-414`）。
- 脏矩形最多保留 8 个；总面积 >65% 或合并浪费小于 4096px/次绘制开销时收敛为单矩形（`core/runtime/runtime_dirty.h:39-113`）。
- 保留层重建有阈值：几何未稳定 16 帧不重建，内容失效用更短阈值（`core/runtime/runtime_render.h:5-9`）。

## 4 渲染

- `RenderBackend` 覆盖 beginFrame/present、全屏 render cache、Layer、ShaderToy、圆角矩形、Polygon、Text、Texture 与 backdrop blur（`core/render/render_backend.h:194-341`）。
- 后端自动选择：找到 Vulkan 用 Vulkan，否则 OpenGL；Vulkan 优先 MAILBOX，缺省 FIFO（`CMakeLists.txt:186-200`；`core/render/vulkan/vulkan_backend.cpp:72-79`）。
- 文本一次提交 vertex buffer + gray/color 双图集页，批量统计 `textBatchFlushes/vertices`（`core/render/render_backend.h:26-48,50-87`）。
- 每帧统计 40+ 指标（dirty/blit/layer hit/rebuild/backend pass/barrier/submit 等），并写入窗口标题调试栏（`core/render/render_backend.h:50-87`；`core/app/app_runner.h:145-330`）。
- 子树可缓存为 retained layer：要求面积 4096px²–2048²、drawCost≥8、非动画、无依赖视觉/背景模糊/裁剪（`core/runtime/runtime_render.h:442-491`）。

## 5 布局

- Row/Column/Stack/Flow + Fixed/WrapContent/Fill + START/CENTER/END，含 margin/padding/spacing/min/max/flexGrow/flexShrink（`core/layout.h:12-54`）。
- 先按 available 测量，再解析 Fill/固定/包裹尺寸，最后 `layout(x,y)`，Stack 子项最后 remeasure fill（`core/layout.h:192-235`）。
- Row/Column 有第二遍 grow/shrink 分配，负剩余空间按 flexShrink 权重扣减（`core/layout.h:369-497`）。
- Stack 在 WrapContent 高度时先定 fill 宽度重测文本，再回填 fill 高度子项，注释明确为换行高度（`core/layout.h:559-598`）。
- Text 作为叶子注册 `measureFunction`，wrap/overflow 时用可用宽度收紧 maxWidth（`core/dsl.h:2220-2242`）。
- Flow 按行换行并用 `lineSpacing` 推进（`core/layout.h:499-534,725-759`）。

## 6 文本

- FreeType 共享库 + 全局双图集（灰/彩），引用计数归零才释放（`core/render/text.cpp:208-260`）。
- 逐 codepoint 取 glyph index 与 advance，未做 HarfBuzz 式复杂脚本整形/双向排版【推演】（`core/render/text.cpp:897-906`）。
- 字体栈按路径懒加载 fallback，逐字符找首个含该码点的 face（`core/render/text.cpp:638-690,777-810`）。
- 提供 byteIndices/caretX 光标度量，编辑器按 UTF-8 字节偏移而非字符序号（`core/render/text.h:57-73`）。
- wrap/overflow/maxLines/lineHeight 下放到 Element，由 `TextPrimitive` 测量（`core/dsl.h:197-210,2220-2242`）。

## 7 输入与无障碍

- 每窗口独立 InputQueue/PointerState；连续 Move 合并为最后一条，消费时乘 `dpiScale` 转逻辑坐标（`core/input/input_state.h:146-155,424-472`）。
- Ctrl/Cmd+V 自动读系统剪贴板进 pasteText；IME 组合文本与队列文本合流并可查询原生组合态（`core/input/input_state.h:300-302,352-388`；`core/platform/ime_bridge.h:8-16`）。
- 手势是独立事件流：`GestureEvent` 带 scale/rotation/phase，桥接层输出 pinch/rotate/pan（`core/input/input_types.h:237-259`；`core/input/input_state.h:277-286`）。
- 无障碍语义由 `AccessibleRole` + `AccessibleNode` 快照构成，遍历跳过 hidden/opacity≤0，名称可回退到子 Text（`core/accessibility.h:9-38`；`core/dsl.h:1903-1940`）。
- 焦点环在 `Ui::end` 自动生成透明 Rect 边框，复用 dirty/layer 失效路径；Tab 顺序由 `Runtime::focusOrder` 维护（`core/dsl.h:1883-1899`；`core/dsl_runtime.h:181`）。
- 仓库内未发现 AT-SPI/UIA/NSAccessibility 原生桥，快照唯一消费方是示例应用【推演】（`apps/evolution_showcase/app.cpp:99`）。

## 8 主题与材质

- 主题 token 分色板（background/primary/surface/text/border/dark）与 typography/spacing/radius/control 四组度量（`components/theme.h:9-177`）。
- 组件样式由 token 推导：`DataTableStyle` 从 surface/primary/border 生成行/表头/分隔色（`components/datatable.h:24-67`），`MarkdownStyle` 同理（`components/markdown.h:30-96`）。
- 默认深色主题：组件无 `theme()` 时 DataTable 用 `theme::dark()`，ScrollView 成员也默认 `theme::dark()`（`components/datatable.h:26`；`components/scrollview.h:228`）。
- 材质能力内建在图元：color/gradient/border/shadow/transform/radius/blur/opacity（`core/dsl.h:166-181`）；后端实现圆角矩形与 `prepareBackdropBlur`（`core/render/render_backend.h:276-277`）。
- 每个组件可再覆盖 metrics，如 `FormMetrics` 的 labelWidth/controlHeight/rowGap/padding（`components/form.h:15-25,52-63`）。

## 9 动画

- 8 条缓动曲线（Linear/Quad/Cubic/Expo/OutBack）+ `AnimProperty` 位掩码控制 frame/color/textColor/opacity/radius/border/shadow/blur/transform（`core/animation.h:13-37`）。
- `Transition` 带 duration/delay/ease/properties；全局倍率 clamp 0.05–8，便于统一降速/加速（`core/animation.h:61-138`）。
- `AnimatedValue` 仅目标变化才重启，tick 按容差收敛；`SmoothedValue` 用 `1-exp(-speed*dt)` 指数跟随 hover/pointer（`core/animation.h:313-437`）。
- Runtime 对每个元素逐属性 tick：Rect 的 frame/color/radius/blur/opacity/border/shadow/transform，Text/Image 等各自子集（`core/runtime/runtime_update.h:815-822,876-880,951-954,991-996`）。
- `isAnimating` 汇总到 AppRunner，决定是否持续排帧（`core/runtime/runtime_lifecycle.h:184-186`；`core/app/app_runner.h:112-114`）。

## 10 独特能力（可验收）

- Shadertoy 多 pass 图：每 pass 4 通道（Image/其他 pass/Self 上一帧）、16 个自定义 uniform、SPIR-V/内联源码、完整校验错误码；后端 create/render/readback（`core/render/shadertoy.h:12-77`；`core/render/render_backend.h:235-268`）。
- Shadertoy 热重载与 pass 契约测试资源通过 CMake 编译进探针（`CMakeLists.txt:738-755`）。
- 子树 retained layer：drawCost/面积/脏矩形相交筛选 + FNV 量化签名 + 16 帧 resize 稳定阈值 + 兄弟连续段合并（`core/runtime/runtime_render.h:442-491,509-597,599-633`）。
- Dirty-rect render cache：8 矩形上限、65% 面积折叠、1.25 合并启发式，配套 blit/dirty 像素统计（`core/runtime/runtime_dirty.h:39-113`；`core/render/render_backend.h:50-87`）。
- DataTable：固定行高虚拟化、typed getter 按 identity+revision 缓存成字符串行、业务 key 选择跨排序/筛选保留、列宽拖拽（`components/datatable.h:75-137,139-196,235-256`）。
- 桌面套件：MenuBar 级联+键盘导航（`components/menubar.h:41-118`）、Form 两列表单（`components/form.h:68-105`）、ScrollView 内容测量缓存（`components/scrollview.h:99-222`）、Markdown md4c→DSL 支持表格/代码/数学/WikiLink（`components/markdown.h:102-181,709-724`）。

## 11 Apex 缺口（可验收）

- **无 Shadertoy 等价物**：EUI-NEO 有多 pass + Self 反馈 + 4 输入通道 + 自定义 uniform + 热重载（`core/render/shadertoy.h:12-77`；`CMakeLists.txt:743-755`）；Apex `grep -rln "shadertoy\|ShaderToy" crates --include='*.rs'` 为空。验收：新增 ShaderToyGraph 构建器+后端执行+自反馈/热重载测试。
- **无子树级光栅缓存**：EUI-NEO 按子树签名缓存 layer 并统计 hit/miss/rebuild（`core/runtime/runtime_render.h:442-633`）；Apex 只有整帧 `RetainedTarget` + DamageTracker（`crates/apex-render/src/retained.rs:7-59`）。验收：静态大树悬停单叶，layer 命中>0 且重绘像素受限；resize 16 帧不重建。
- **无流式音频与 HTTP 下载**：EUI-NEO Player 支持 MP3/WAV/FLAC/OGG load/play/pause/seek（`core/audio/audio.h:18-66`），network 提供带 `CancelToken` 的异步下载（`core/platform/network.h:12-31`；`core/platform/async.h:23-55`）；Apex 无 audio/network crate（`ls crates | grep -i audio` 与 http 依赖检索均为空）。验收：四格式解码+seek、取消后无回调泄漏测试。
- **表格缺选择模型**：EUI-NEO 以业务 key 保存选择，排序/筛选后不丢，支持受控/非受控（`components/datatable.h:85-137,343-356`）；Apex `table.rs` 仅 filter/sort/paginate（`crates/apex-components/src/table.rs:132-194`）。验收：切换排序后选中 key 不变，删除行自动 retain。

## 12 证据与已读文件

- 静态只读审查，未构建/运行/跑测试；行号对应 0.6.7 快照（`CMakeLists.txt:2`）。标【推演】项为结构推断，未经运行时验证。
- 深读/摘读 39 个 EUI-NEO 文件：README.md、CMakeLists.txt、3rd/dependencies.cmake、core/{layout,animation,accessibility,dsl,dsl_runtime}.h、core/input/{input_state,input_types}.h、core/render/{render_backend,text,shadertoy}.h、core/render/text.cpp、core/runtime/{runtime_render,runtime_dirty,runtime_update,runtime_lifecycle}.h、core/app/app_runner.h、core/window/window_backend.h、core/platform/{platform,network,async,ime_bridge}.h、core/audio/audio.h、include/eui/detail/dsl_app_impl.h、components/{components,datatable,markdown,menubar,form,scrollview,theme,linechart,barchart,virtuallist,input_model,datepicker}.h、apps/evolution_showcase/app.cpp。
- Apex 对照文件：crates/apex-render/src/retained.rs、crates/apex-runtime/src/{accessibility,presenter}.rs、crates/apex-components/src/table.rs，以及 apex-markdown/src 与 apex-components/src/widgets 目录清单。

---

# 04. Jalium.UI

## 0. 快照
- 版本 26.11.1，.NET 10 + C# preview（Directory.Build.props:50,56）；README 同步声明 26.11.1（README.md:69）。
- 规模：审计基线 1,944 个 C# 文件、35 个托管项目、49 个 JALXAML 主题/模板、68 个 shader（AUDIT_REPORT.md:27-35）；本仓模块实测 Core 667 文件/178,124 行、Controls 954/368,766 行、Media 250/63,040 行、Xaml 46/29,259 行、Gpu 24/16,957 行、Interop 22,732 行、Input 20/5,544 行。
- 平台：Windows D3D12/软件、macOS Metal/软件、Linux Vulkan/软件、Android Vulkan/软件；iOS/tvOS 开发入口，visionOS 仅原生切片（README.md:71-79）。
- 定位：WPF 式依赖属性/路由事件/数据绑定/模板 + 自有 JALXAML（Razor 语法）+ CSS 排布，跨四端原生宿主（README.md:29-49）。
- 规模判定：超大框架，仅模块级抽查；Controls 954 文件只覆盖 Control/DataGrid/EditControl/Window/DevTools 代表文件，Core/Css 315 文件为目录级扫描 + 代表文件精读。

## 1. 定位与架构
- 分层：作者层 C#/JALXAML/CSS → Build + Roslyn 源生成 → 统一托管运行时（Core/Controls/Media/Input/Gpu）→ Interop P/Invoke → native C++（D3D12/Vulkan/Metal/software/text/media/browser）（README.md:144-168）。
- 兼容门面：Core/Media/Input/Controls 程序集转发类型，实际实现统一编译进 Jalium.UI.Managed（README.md:179-183）。
- 主渲染路径：Window.RenderFrame → RenderTargetDrawingContext → native RenderTarget（Window.cs:12509,12836-12839）；Gpu 的 UIRuntime/UIRuntimeV2 是另一条 JALXAML→RenderGraph 管线，仅 Compiler CLI 与测试构造 UICompiler（Jalium.UI.Compiler/Program.cs:122；tests/Jalium.UI.Tests/GridSyntaxTests.cs:80），未见应用接线【推演：原型/备用管线】。
- 双选择轴：GPU 后端（D3D12/Vulkan/Metal/Software）与路径引擎（Impeller/Vello）独立选择（README.md:215；RenderBackendSelector.cs:8-49）。
- 呈现宿主：CompositionTarget 单帧时钟；Window 可选渲染线程，UI 线程录制 Drawing、渲染线程 BeginDraw/Replay/EndDraw（Window.cs:11870-11894,12832）。

## 2. 核心数据结构
- DependencyObject：零分配快速路径；`_valueStore` 稀疏层存储 + `_optionalState` 惰性绑定/动画/CSS 状态（DependencyObject.cs:16-44）；GetValue:419、SetValue:587、CoerceValue:838、InvalidateProperty:1167。
- 值优先级 10 层：Local(11) > ParentTemplateTrigger(10) > ParentTemplate(9) > CssState≈StyleTrigger(7) > TemplateTrigger(6) > CssBase≈StyleSetter(5) > Current/Inherited（DependencyValueStore.cs:18-45,553-620）；CSS 两层刻意插入 WPF 层间，Local 永远最高。
- Visual/UIElement：保留可视树 + OnRender 录制缓存；首帧/脏时录制、后续 Replay，支持 bypass 与 retained layer（Visual.cs:322-360,1233,2302）；布局 Measure:2258、Arrange:2317、InvalidateVisual:1674。
- Control：ApplyTemplateCore→ExpandTemplateContent→SetTemplatedParentRecursive→OnApplyTemplate，模板 trigger 区分宿主机与 TargetName 部件（Control.cs:569,621,671）。
- CSS 状态挂元素：CssNode/CssElementState 保存自定义属性、注册属性、字体上下文、伪元素投影与伪类状态（CssEngine.cs:165-205,1118）。

## 3. 帧循环与失效模型
- 单帧时钟：CompositionTarget 的静态 Rendering 事件，自时钟线程 + UI 线程 post 合并防积压；Windows 高精度 waitable timer，Linux/Android 原生 timer；刷新率夹取 10–1000Hz，FrameIntervalMs=1000/refresh（CompositionTarget.cs:15-60,88,135,629-649）。
- 空闲：keepalive 250ms，之后线程 park 而非销毁（CompositionTarget.cs:44-52）；所有动画统一挂该帧时间戳（AnimationManager.cs:81,104-120）。
- Window 帧事务：渲染标志 + 生命周期/缩放/最小化门禁；脏集 swap 为本帧独占，finally 单出口归还；渲染线程路径全帧发布，内联路径支持 partial present 与脏历史环（Window.cs:12509-12620,12772-12839）。
- 失效：InvalidateMeasure/Arrange 向上传播到 LayoutManager，InvalidateVisual 走脏元素/脏矩形聚合；CSS 求值按 DispatcherPriority.Render 合并，LayoutManager 测量前同步 Flush（CssEvaluationScheduler.cs:13-71；LayoutManager.cs:84-108,174-179）。
- 部分呈现：D3D12/Vulkan 有 JALIUM_*_FORCE_FULL_REPLAY 开关；结构性帧为全部 back buffer seed 全窗口脏区（Window.cs:72-77,12880-12906）。

## 4. 渲染管线
- 后端选择：JALIUM_RENDER_BACKEND / JALIUM_GPU_PREFERENCE / JALIUM_RENDERING_ENGINE；Windows D3D12→Vulkan→Software，Apple Metal→Vulkan→Software，Linux/Android Vulkan→Software；Windows D3D12 默认独显优先（RenderBackendSelector.cs:8,21-49,97-121,132-158）。
- RenderTarget：非阻塞 TryBeginDraw + 忙重试/重排，TryEndDraw 提交；SetFullInvalidation、retained layer 能力探测、设备丢失恢复（RenderTarget.cs:475,536,1444,1471）。
- RenderTargetDrawingContext（6,895 行）：笔刷/TextFormat/位图缓存、native matrix、PushClipBounds 变换、文字按屏幕分辨率预栅格、SVG 路径计数、retained layer realize/composite（RenderTargetDrawingContext.cs:17,42-43,73-88,830,995-1066,1213,1602）。
- 合成与线程：清屏→可视树 OnRender/缓存 Replay→DevTools overlay→debug HUD→native OnRender；UI 线程只录制，渲染线程执行 BeginDraw/Replay/EndDraw，DComp/透明窗口保持内联（Window.cs:11594,11870-11939,12772-12906,13054-13132）。
- GPU 旁路：JALXAML→CompiledUIBundle→RenderGraph→CommandBuffer；V1 立即模式 IRenderBackend，V2 图编译 + 一次提交；80B 实例布局 + MaterialCompiler（UIRuntime.cs:24,329；UIRuntimeV2.cs:56,196-229,523）。
- Vello 0.10 重写为 19+1 个 compute stage 的逐行移植，D3D12/Vulkan 共用编码器（docs/vello-0.10-rewrite.md:3-30）。

## 5. 布局
- WPF 通道：LayoutManager 队列 Measure/Arrange，Measure 失效隐含 Arrange 失效（LayoutManager.cs:39,84-108,174-179）。
- CSS 通道叠加在原生子元素上：block flow+float（CssFlowLayout.cs:12）、flex item sizing（CssFlexItemSizing.cs:4-15）、grid tracks/subgrid（CssGridLayout.cs:5-9）、table/collapse（CssTableLayout.cs:5-9）、positioned/scroll（CssPositionedLayout.cs:10-15）、multicol（CssMultiColumnLayout.cs:9-12）。
- 匿名盒与碎片：table anonymous boxes；多栏共享源可视元素、整形文本与 automation identity（CssTableAnonymousBox.cs；CssMultiColumnLayout.cs:9-12）。
- GPU 侧 LayoutEngine 是编译期简化两遍布局（Grid/Stack/Canvas/Dock/Wrap/Text/Image），仅供 UICompiler 产物（LayoutEngine.cs:6-23,46-71），非主 UI 布局。
- 无 FOUC：CSS 求值器在测量前同步 flush pending（CssEvaluationScheduler.cs:9-12,48-57）。

## 6. 文本
- 三套原生文本：Windows DirectWrite、Apple CoreText、Linux/Android 自托管 OpenType 整形/栅格（README.md:213；src/native/jalium.native.text）。
- DrawText 把字形按屏幕分辨率预栅格，避免 zoom 下逐字抖动；TextFormat 缓存键含字号/字重等（RenderTargetDrawingContext.cs:73-88,212-232）。
- CSS 文本面：first-line/first-letter、ruby、vertical writing/upright/text-combine、bidi（Unicode 17）、hyphenation 字典、font-feature/variation、emoji/color glyph（Core/Css 文件名；docs/css-ruby-*.md、docs/css-vertical-*.md）。
- 编码：样式表内建 UTF-8/GB18030/Big5/ISO-2022-JP 解码器（CssStyleSheet.Gb18030Decoder.cs、CssStyleSheet.Big5Decoder.cs、CssStyleSheet.Iso2022JpDecoder.cs）。
- 残余缺口：审计记录 COLR 全层渲染仍 TODO；macOS Metal 文本仅有源码审查（AUDIT_REPORT.md:413-421）。

## 7. 输入与无障碍
- InputManager 分阶段管道 PreProcess/PostProcess，路由事件、命令、聚焦；Mouse/Keyboard/Touch/Pointer 静态门面（InputManager.cs:8,101-152；Mouse.cs:7；Keyboard.cs:6；Touch.cs:12）。
- 手势/操作：GestureRecognizer 支持平移/旋转/缩放及平移/旋转/缩放惯性（GestureRecognizer.cs:24-36,46,101-117）。
- 焦点与 IME：FocusManager/FocusScope/KeyboardNavigation/AccessKey/IME composition；IME 有独立 consumer fixture（FocusManager.cs:8-44；KeyboardNavigation.cs:6；tests/Jalium.UI.ImeConsumerFixture）。
- 无障碍：AutomationPeer 树 + 三平台桥 UIA（453 行）、AT-SPI2（2,274 行）、macOS AX（855 行）（UiaAccessibilityBridge.cs:49；AtSpiAccessibilityBridge.cs:14；MacOSAccessibilityBridge.cs:13）。
- 验证边界：UIA/Linux 有实跑，macOS/Android 多为源码审查（AUDIT_REPORT.md:51-70,431）。

## 8. CSS / 主题 / 视觉
- CSS 规模：Core/Css 315 文件/72,588 行 + Controls/Css 10 个 painter；覆盖层叠/容器查询/锚点定位/视图过渡/表格/多栏/ruby/竖排/计数器/字体面，文档明确“非完整一致性声明”（docs/css-conformance.md:1-5）。
- 级联：scope < specificity < document order + !important 保护；CssState/CssBase 两层接入 DP；CSS 值先过 DP 类型/metadata 校验（CssEngine.cs:12-23,209-293,1621-1652）。
- 主题：ThemeManager + ThemeLoader ModuleInitializer 注册加载器，Generic/Dark/Light .jalxaml 预构建字典；源生成器产出 prebuilt registry，兼顾 AOT/trimming（ThemeLoader.cs:15,22-32,80-107；JalxamlSourceGenerator.cs:485）。
- 视觉：backdrop blur、acrylic/mica、liquid glass、解析/模板裁剪、drop/inner shadow、自定义 HLSL→Metal 翻译（README.md:39,209-215）。
- 工具：CssTooling 调用随包 Node 执行 Sass/Less/Prettier，SHA-256 校验且 8MB/30s 限流，普通 CSS 不需要（CssTooling.cs:19-35,57-84；BundledNodeRuntime.cs:44）。

## 9. 动画
- AnimationManager 是 CompositionTarget.Rendering 的唯一订阅者，统一 Stopwatch 帧时间戳；强/弱引用订阅，支持 tick 内注销与帧尾回调（AnimationManager.cs:81,104-120,374）。
- 故事板/关键帧/From-To/Path 动画位于 Media/Animation（Storyboard.cs、KeyFrameAnimation.cs、PathAnimations.cs）。
- CSS 动画/过渡/视图过渡独立实现：CssAnimations、CssTransitions（取消未选中过渡）、CssViewTransitions（view-transition-name/class）（CssAnimations.cs:102；CssTransitions.cs:111,128；CssViewTransitions.cs:232-255）。
- 帧率上限：动画 tick 与显示刷新率对齐，避免 1ms 空转与 dispatcher 洪泛（CompositionTarget.cs:112-140）。

## 10. 独特能力（可验收）
- 可验收：改一个 .jalxaml 经命名管道热补丁，不重启保留 code-behind；补丁按 x:Class 对所有活实例就地 mirror DP/CLR、graft 子元素，删除属性可回滚（HotReloadRuntime.cs:74-176,218；HotReloadAgent.cs:11-22,179）。
- 可验收：JALXAML 源生成器产出 InitializeComponent、AOT metadata、预构建字典与编译期 Binding 拆分；编译期/运行期解析行为要求逐字一致（JalxamlSourceGenerator.cs:15-57,531；BindingMarkupLowering.cs:10-25）。
- 可验收：DevTools 9 页工作区（Inspector/Layout/Events/Bindings/Resources/Performance/Automation/Tools/Repl）+ 可视/逻辑树 + 元素拾取；高亮框随 RenderTransform/RenderOffset 正确（DevToolsWorkspace.cs:4；DevToolsWindow.cs:38-46,112；DevToolsOverlay.cs:71,194-246,317-336）。
- 可验收：DataGrid 行列虚拟化、冻结列、行明细、列重排/缩放/拖拽、编辑命令；两处编辑内部仍 NotImplemented（DataGrid.cs:50,169-176,1094-1106,5139,5156；DataGridRowsPresenter.cs:7；DataGridCellsPanel.cs:9）。
- 可验收：EditControl 语法高亮/折叠/小地图/查找/LSP 客户端（JSON-RPC、补全、Hover、折叠、语义高亮、WorkspaceEdit）（EditControl.cs:79-94,585-610,870-872；Editor/LanguageServer/Client/EditControlLspIntegration.cs:16-39,287）。
- 可验收：渲染线程录制/回放 + partial present + retained layer；D3D12/Vulkan 全回放开关；设备丢失恢复（Window.cs:11870-11939,12772-12839；RenderTarget.cs:475,536,1444-1473）。

## 11. 对 Apex 的缺口与启示
- 基线对照：Apex 已有 wgpu+软件双后端、SDF 管线、CSS 选择器/媒体/关键帧、40+ 控件、Rope 编辑器、AccessKit、HotSwap（/Users/nianjiu/Worksapce/apex/README.md:15-19）。
- 缺口 1（作者层/数据绑定/热重载）：Apex 无 XAML/JALXAML 运行时加载与源生成、无 DP/模板/资源字典、无“按 x:Class 就地补丁活可视树”的 IDE 热重载；HotSwapCoordinator 是模块状态 ABI 交接，非 markup 热补丁。可验收：外部发送 (xClass,file,content) 后活窗口节点类型/属性/子树增量变化且 code-behind 事件不断。
- 缺口 2（CSS 覆盖面）：Apex CSS 仅 5 文件（selector/media/stylesheet/animation），Jalium Core/Css 315 文件 72.6k 行；可验收对照 `:has()`、`@layer`、`@container`、`::first-line`、`writing-mode:vertical-rl`、table/multicol、`@view-transition`。
- 缺口 3（专业控件与检查器深度）：Apex 表格是虚拟化 primitive（TableColumn/TableQuery），无 DataGrid 级编辑/行明细/冻结列/列虚拟化；编辑器只有 LSP 诊断/hover 钩子，无 LSP 客户端进程/补全/WorkspaceEdit/折叠/小地图/Inlay/CodeLens；inspector 也以场景/绘制/掉帧为主，缺 Jalium 式活可视/逻辑树、DP 分层来源、绑定/事件/资源/Repl 页面。
- 缺口 4（文本/排版）：Jalium CSS 文本覆盖 ruby/竖排/bidi/hyphenation/字体特性；Apex 以 COLR/CBDT+4 相位为主，可验收竖排 ruby、first-letter 投影、表格/多栏文本碎片。
- 反例/警示：Jalium 双管线（DrawingContext 主路径 vs UIRuntime GPU 原型）造成概念冗余；Apex 应只保留一条 scene→render 路径，勿复制 GPU 编译器旁路。

## 12. 证据与已读文件
- 已读：README.md、Directory.Build.props、AUDIT_REPORT.md、docs/{css-conformance,custom-control-architecture,vello-0.10-rewrite,metal-d3d12-parity}.md、PERFORMANCE_REPORT.md；对照 /Users/nianjiu/Worksapce/apex/README.md 与 crates/apex-{components,runtime,editor}/README.md、apex-components/src/css。
- 已读核心：Core/{DependencyObject,DependencyValueStore,UIElement,Visual,FrameworkElement,LayoutManager,CompositionTarget}.cs；Controls/{Control,DataGrid,EditControl,Window}.cs。
- 已读渲染：Interop/{RenderTargetDrawingContext,RenderBackendSelector,RenderContext,RenderTarget}.cs；Gpu/{UIRuntime,UIRuntimeV2,UICompiler,LayoutEngine,RenderIR,RenderGraph/RenderGraph}.cs。
- 已读样式/工具：Core/Css/{CssEngine,CssEvaluationScheduler,CssFlowLayout,CssGridLayout,CssTableLayout,CssMultiColumnLayout,CssPositionedLayout,CssAnimations,CssTransitions,CssViewTransitions}.cs；Controls/Css 目录；Css.Tooling/{CssTooling,BundledNodeRuntime}.cs。
- 已读 Xaml/诊断：Xaml/{XamlReader,ThemeLoader,HotReloadRuntime,HotReloadAgent}.cs；Xaml.SourceGenerator/{JalxamlSourceGenerator,BindingMarkupLowering}.cs；Controls/DevTools/{DevToolsWorkspace,DevToolsWindow,DevToolsOverlay}.cs；Editor/LanguageServer/Client/EditControlLspIntegration.cs。
- 已读媒体/输入/无障碍：Media/{AnimatedBitmap,BitmapDecoder,ImageSourceLoader,AudioPlayer,NativeVideoSurface,Pipeline/WsolaSpeedProcessor}.cs；Input/{InputManager,FocusManager,Gestures/GestureRecognizer}.cs；Automation/{Uia/UiaAccessibilityBridge,AtSpi/AtSpiAccessibilityBridge,MacOS/MacOSAccessibilityBridge}.cs；未逐文件读 Controls 954 文件与 Core/Css 315 文件。

---

# 05. Avalonia

## 0. 快照

- 仓库：`rea/avalonia`，Avalonia **12.2.1**（commit `f82550b`，2026-12-01）；`src` 29 MB / 2970 个 `.cs` / 180 个 `.xaml`；本分片只读源码，未改仓库。
- 定位：跨平台 .NET UI 框架、WPF 精神续作，覆盖 Windows/macOS/Linux/iOS/Android/WASM（readme.md:5-9）。
- 快照无 `docs/` 目录（readme 引用的 `docs/build.md` 缺失），结论全部以源码为准。
- 深度 A 但按**模块级**：Avalonia.Base / Controls / Skia / Metal / Vulkan / Native 及平台桥；不逐平台下钻原生实现。
- 关键事实：**DataGrid 不在本仓**（独立 NuGet 包）；12.x 用新 `TableView` 承担只读表格（TableView.cs:17）。

## 1. 定位与架构

- 分层：属性/样式/布局/输入/媒体/合成（Avalonia.Base）→ 控件与 TopLevel（Avalonia.Controls）→ Skia 渲染接口（Skia/Avalonia.Skia）→ GPU 上下文（OpenGL/Metal/Vulkan）→ 平台窗口（Native/X11/Wayland/Win32/Android/iOS/Browser）。
- XAML 编译到 IL：Build.Tasks 内嵌 XamlX + XamlX.IL.Cecil 源码（Avalonia.Build.Tasks.csproj:13-14,38-42）；运行时仅保留加载/预览路径（Avalonia.Markup.Xaml.Loader）。
- 合成器中心化：每窗口一个 `Compositor` + `ServerCompositor`；UI 线程提交 `CompositionBatch`，渲染由 `RenderTimer` 驱动（MediaContext.Compositor.cs:22-37）。
- 12.x 新增 `PresentationSource`，在 UI 线程聚合 LayoutManager/Renderer/FocusManager/输入根，TopLevel 只做壳（PresentationSource.cs:13-28）。
- 渲染后端可插拔：`CreateBackendContext` 按 null / ISkiaGpu / IGlContext / IMetalDevice / IVulkanPlatformGraphicsContext 分派（PlatformRenderInterface.cs:33-46）。
- 平台原生代码（native/）不在快照内，只能分析托管侧桥接；相关细节标【推演】。

## 2. 核心数据结构

- 属性三件套：StyledProperty / DirectProperty / AttachedProperty；值统一进 `ValueStore`：`_frames` 有序帧 + `EffectiveValue` 字典 + 本地绑定表（ValueStore.cs:19-32）。
- 帧优先级 12 档：Animation > StyleTrigger > Template > Style，每档再分 Theme / TemplatedParentTheme 三列（FramePriority.cs:6-20）；LocalValue 不建帧（ValueStore.cs:48-62）。
- `StyleInstance` 本身是 ValueFrame；选择器激活态决定是否生效，无 activator 时可跨控件共享实例（StyleBase.cs:114-158; StyleInstance.cs:22-39,104-129）。
- 场景图：Visual → CompositionVisual → ServerCompositionVisual；绘制指令录成 `CompositionRenderData` 挂为 DrawList（CompositingRenderer.cs:200-210; RenderDataDrawingContext.cs:13,269）。
- 表格：`TableView : ListBox`，Columns 为 `AvaloniaList<TableViewColumn>`，行容器 `TableViewRow`（TableView.cs:17-35,170-199）。
- 虚拟化：`VirtualizingStackPanel` 持 RealizedStackElements + `Dictionary<object, Stack<Control>>` 回收池（VirtualizingStackPanel.cs:62-78,188-224）。

## 3. 帧循环与失效

- `RenderLoop` 汇总所有 `IRenderLoopTask.Render()` 的 wantsNextTick；无人要下一帧则 `Tick = null` 停表（RenderLoop.cs:123-182）→ 空闲零 CPU。
- `MediaContext` 把渲染排到 `DispatcherPriority.Render`；输入饥饿超阈值时降级为 Input 优先级，避免只渲染不处理输入（MediaContext.cs:76-107）。
- 布局不是独立帧：InvalidateMeasure 进 LayoutManager 双队列（LayoutManager.cs:22-24），`QueueLayoutPass()` 经 `MediaContext.BeginInvokeOnRender` 在渲染前执行（LayoutManager.cs:456-462; MediaContext.cs:191-226）。
- 失效链：AffectsRender 属性变化 → `Visual.InvalidateVisual` → `PresentationSource.Renderer.AddDirty`（Visual.cs:465-468,493-547; CompositingRenderer.cs:84-103）。
- `ServerCompositor` 每 tick：ApplyPendingBatches → 动画 → 资源失效 → own-properties → adorner → 逐 target Render（ServerCompositor.cs:232-291）。
- 批提交节流：上一批未完成不提交（MediaContext.Compositor.cs:65-83）；有合成动画或最近 10 tick 有批才请求下一 tick（ServerCompositor.cs:49,280-290）。

## 4. 渲染管线

- UI 线程调用 `Visual.Render(_recorder)`，录指令列表而非直接画（CompositingRenderer.cs:200-210）；再序列化批次由渲染线程反序列化执行（ServerCompositor.cs:96-130）。
- 合成目标按脏矩形 + partial presentation 决策：是否读回根层、是否建中间 layer、backdrop 视觉是否强制 layer（ServerCompositionTarget.cs:203-276）。
- Skia 后端逐指令映射 SKCanvas；圆角矩形支持外/内 BoxShadow（裁剪 + 平移绘制）与描边（DrawingContextImpl.cs:420-543）。
- 文本走 `SKTextBlob`：GlyphRunImpl 按 TextOptions 两级缓存 blob（GlyphRunImpl.cs:18-19,117-130），`Canvas.DrawText` 一次提交（DrawingContextImpl.cs:599-641）。
- GPU 后端：GL/Metal/Vulkan 各自创建 GRContext 并包装为 ISkiaGpu（SkiaMetalGpu.cs:16-25; PlatformRenderInterface.cs:39-44）；VulkanPlatformGraphics 支持共享/独享设备（VulkanPlatformGraphics.cs:18-29）。
- macOS 表面候选顺序 GL → Metal → 软件 framebuffer（TopLevelImpl.cs:102）；软件路径用 DeferredFramebuffer 回传 BGRA（DeferredFramebuffer.cs:8-55）。

## 5. 布局

- 两段式 Measure/Arrange，带上次输入缓存，未变则短路；Measure 内先 `ApplyStyling`/`ApplyTemplate`（Layoutable.cs:367-408,544-560）。
- MeasureCore 统一处理 margin、MinMax、layout rounding 与 ContainerQuery 尺寸上报（Layoutable.cs:562-621）；ArrangeCore 处理对齐与最终 Bounds（665-748）。
- LayoutManager 从失效元素向上找根、再自根向下测量；双队列循环到空，MaxPasses 防死循环并处理 bring-into-view（LayoutManager.cs:139-175,340-425）。
- Panel 默认所有子填满；Children 变更同步 Logical/Visual 两棵树并 InvalidateMeasure（Panel.cs:134-186）；AffectsParentMeasure/Arrange 为静态钩子（Panel.cs:103-127）。
- 虚拟化面板只 realize 视口 + cache，按 RecycleKey 分池回收（VirtualizingStackPanel.cs:188-224,617-635）。
- 容器查询：ContainerQuery / StyleQuery 与 ContainerSizing 参与测量（ContainerQuery.cs:10; Layoutable.cs:568-599）【推演：响应式样式的尺寸依据】。

## 6. 文本

- `TextLayout` 构造期完成全部行布局，输出 `TextLine[]`；支持 max lines / max height / trimming / justify（TextLayout.cs:76,565-720），绘制在 `Draw()`（TextLayout.cs:295）。
- `TextFormatterImpl.FormatLine` 先查 `TextRunCache`，命中则跳过 shaping（TextFormatterImpl.cs:29-55）；未命中调 `ITextShaper`（346-399）。
- HarfBuzz 整形：UTF-16 buffer、GuessSegmentProperties、features、RTL 视觉序、tab 特判（HarfBuzzTextShaper.cs:21-110）。
- 字体回退：`FontManager.TryMatchCharacter` 依次查自定义 fallback 与系统集合（FontManager.cs:310-330）。
- Skia 侧复用 SKTextBlob，并在全局禁用亚像素时降级为灰度（GlyphRunImpl.cs:117-145; DrawingContextImpl.cs:612-640）。

## 7. 输入与无障碍

- 原生事件三段式：PreProcess → `Device.ProcessRawEvent` → Process → PostProcess（InputManager.cs:32-37）；MouseDevice 维护按键状态/捕获/双击（MouseDevice.cs:49-130）。
- 路由事件 + FocusManager：焦点作用域、Tab 停靠、方向导航（FocusManager.cs:68,210）；KeyboardNavigationHandler 处理 Tab 循环（KeyboardNavigationHandler.cs:7-37）。
- 文本输入法：`TextInputMethodManager` 跟踪焦点与光标矩形，驱动平台 IME；手势有 Pinch/Swipe/Scroll/Pull（InputMethodManager.cs:7; PinchGestureRecognizer.cs:5）。
- 无障碍：`AutomationPeer` 抽象定义 ControlType/Name/Provider，`Control.GetOrCreateAutomationPeer` 懒建（AutomationPeer.cs:633-650; Control.cs:442-464）；`AutomationProperties` 提供 AutomationId/Name/View（AutomationProperties.cs:79）。
- 平台桥：Win32 UIA `AutomationNode`、Linux AT-SPI `AtSpiNode`、macOS `AvnAutomationPeer`+avn.idl、iOS `UIAccessibilityElement`、Android wrapper，各自映射 pattern（AvnAutomationPeer.cs:15; AutomationPeerWrapper.cs:15）。

## 8. 主题/材质/视觉

- `ThemeVariant` 为继承属性：Requested → Actual 解析；资源字典按 ThemeDictionaries（Light/Dark/Default）查找（ThemeVariant.cs:37-44; BaseResources.xaml:120,282-442）。
- `ControlTheme` + BasedOn 按 StyleKey 隐式查找资源，Theme 属性可显式覆盖；主题帧可整体移除（StyledElement.cs:652-675,769-786）。
- Fluent 与 Fluent2 两套 ControlTheme XAML；状态靠 pseudo-class 与嵌套 Style（:pointerover/:pressed/:disabled）（Button.xaml:13-96）。
- 材质：Acrylic 由 Skia 用噪声纹理 + tint opacity 合成（DrawingContextImpl.cs:1396-1420）；`AcrylicPlatformCompensationLevels` 做平台补偿。
- 视觉特效：`BlurEffect` / `DropShadowEffect` 为可动画 Effect（Media/Effects/BlurEffect.cs:5; DropShadowEffect.cs），配合合成器 backdrop layer。

## 9. 动画

- 属性动画 `Animation`：关键帧 cue / easing / fill / direction / iteration；Animator 按属性类型注册（Animation.cs:230-295,303-358）。
- 16 种 Transition（Double/Color/Brush/TransformOperations/BoxShadows…），在 Style Setter 中声明，状态切换隐式触发（Animation/Transitions; Button.xaml:23-26）。
- 时钟：动画订阅 `MediaContext._clock`，渲染 pass 前 Pulse；无订阅不跑（MediaContext.cs:30-36,134-153; Clock.cs:8-20）。
- 合成动画：`KeyFrameAnimation` / `ExpressionAnimation` / `ImplicitAnimationCollection`，在 ServerCompositor 每 tick 的 `Animations.Process()` 求值（ServerCompositor.cs:238; KeyFrameAnimation.cs:13; ExpressionAnimation.cs:18）。
- 动画优先级最高（`BindingPriority.Animation = -1`），直接进入值级联（BindingPriority.cs:9-14; FramePriority.cs:6-20）。
- 【推演】合成动画在渲染线程求值；属性动画在 UI 线程，二者经 CompositionBatch 合流。

## 10. 独特能力（可验收）

- 编译期 XAML→IL + 编译绑定：验收为构建产物无运行时 XAML 解析、CompiledBinding 走表达式节点不反射（CompiledBinding.cs:17-31; Avalonia.Build.Tasks.csproj:13-14）。
- 统一值级联：local/binding/style/theme/animation 同栈竞争且可整帧移除；验收为删除一个 Style 后属性精确回落到下一优先级（ValueStore.cs:715-772）。
- 渲染线程合成器 + GPU 外部对象互操作（IOSurface/SharedEvent、Vulkan external）：验收为跨 API 共享纹理零拷贝上屏（Metal.cs:95-120; IExternalObjectsRenderInterfaceContextFeature）。
- TableView + 虚拟化 + star/auto 列宽预算：验收为 10 万行滚动稳定、列宽总和等于可用宽度（TableViewLayoutHelper.cs:15-121,213-253）。
- 容器查询/样式查询 + 主题变体：验收为同一棵树内按容器宽度和主题切换重算样式（ContainerQuery.cs:10; ThemeVariant.cs:37）。
- 全平台无障碍桥：验收为同一 AutomationPeer 在 UIA/AT-SPI/NSAccessibility 暴露一致的 ControlType/Name/pattern（AutomationPeer.cs:633-650）。

## 11. 对 Apex 缺口与启示（可验收）

- 缺口 1（最高）：无渲染线程/批序列化合成器。Avalonia 的 UI 线程只录 draw list，ServerCompositor 在后台 RenderTimer 上执行（MediaContext.Compositor.cs:103-114; ServerCompositor.cs:251-291）；Apex 由主线程 `Presenter.draw` 直接提交（crates/apex-runtime/src/desktop.rs:241-252）。验收：录制与提交解耦，渲染线程可独立节流/暂停且掉帧不影响输入。
- 缺口 2（高）：无统一属性值级联。Apex 有 Signal + CSS，但未见 local/CSS/动画/绑定同栈优先级与整帧移除（ValueStore.cs:34-76; FramePriority.cs:6-20）。验收：同一属性四方竞争结果确定、撤销后精确回落。
- 缺口 3（高）：无合成期特效与真实材质。Apex `Material` 仅 Scene / PaintedMaterial，无 backdrop 读回/模糊/部分呈现（crates/apex-components/src/theme.rs:7-31,55-58）；Avalonia 有 Blur/DropShadow、Acrylic、partial presentation（ServerCompositionTarget.cs:233-265; DrawingContextImpl.cs:1396）。验收：窗口亚克力/模糊在 GPU 与软件路径像素一致并可降级。
- 缺口 4（中）：无障碍缺 peer/pattern 对象模型。Apex 有 AccessKit 树（crates/apex-runtime/src/accessibility.rs:18），但缺每控件 AutomationPeer 与 Selection/RangeValue/Toggle/Scroll pattern 的可测试映射。验收：每个控件稳定 AutomationId/Name/ControlType + 至少一个 pattern。
- 缺口 5（中）：模板/主题资源分离不足。Avalonia 是 lookless Control + ControlTheme + TemplateBinding（ControlTheme.cs:41-63; Button.xaml:13-96），Apex 为 Base+Recipe 直接产 Element；验收：同一控件切换多套主题不重建树。
- 启示路径：先补 1（渲染所有权/命令队列），再补 2（属性存储抽象），最后 3/4；`DamageTracker` 已有（crates/apex-scene/src/damage.rs:68）可对接 partial presentation。

## 12. 证据与已读文件

- 已读（含部分段）：`src/Avalonia.Base/{StyledElement.cs, Visual.cs, Layout/Layoutable.cs, Layout/LayoutManager.cs, PropertyStore/ValueStore.cs, PropertyStore/FramePriority.cs, Styling/StyleBase.cs, Styling/StyleInstance.cs, Styling/Style.cs, Styling/ControlTheme.cs, Styling/ThemeVariant.cs, Rendering/RenderLoop.cs, Media/MediaContext.cs, Media/MediaContext.Compositor.cs, Rendering/Composition/CompositingRenderer.cs, Rendering/Composition/Server/ServerCompositor.cs, Rendering/Composition/Server/ServerCompositionTarget.cs, Animation/Animation.cs, Data/CompiledBinding.cs, Input/InputManager.cs, Input/MouseDevice.cs, Input/FocusManager.cs}`。
- 已读（含部分段）：`src/Avalonia.Controls/{Control.cs, Panel.cs, TableView.cs, Presenters/TableViewLayoutHelper.cs, VirtualizingStackPanel.cs, Automation/Peers/AutomationPeer.cs, Automation/AutomationProperties.cs}`。
- 已读（含部分段）：`src/Skia/Avalonia.Skia/{PlatformRenderInterface.cs, DrawingContextImpl.cs, GlyphRunImpl.cs, Gpu/Metal/SkiaMetalGpu.cs}`、`src/HarfBuzz/Avalonia.HarfBuzz/HarfBuzzTextShaper.cs`、`src/Avalonia.Metal/IMetalDevice.cs`、`src/Avalonia.Vulkan/VulkanPlatformGraphics.cs`、`src/Avalonia.Native/{Metal.cs, TopLevelImpl.cs, DeferredFramebuffer.cs, AvnAutomationPeer.cs}`。
- 已读（主题/平台清单）：`src/Avalonia.Themes.Fluent/{Controls/Button.xaml, Accents/BaseResources.xaml}`、`src/Windows/Avalonia.Win32.Automation/AutomationNode.cs`、`src/Avalonia.FreeDesktop.AtSpi/AtSpiNode.cs`、`src/iOS/Avalonia.iOS/AutomationPeerWrapper.cs`。
- 方法：模块级深度 A；DataGrid 缺失以 TableView 替代分析；原生平台实现不在快照，相关结论标【推演】。

---

# 06. Qt

> 范围声明：**模块级，未逐文件**。快照为 qtbase + qtdeclarative 两模块（338M + 186M），共 22,745 个 .cpp/.h/.qml（.cpp 6,597 / .h 5,758 / .qml 10,390，含 3rdparty 与 tests）。
> 抽读约 37 个核心文件的关键函数段（见 §12），结论均带 `文件:行`；推断标【推演】。

## 0. 快照
- 版本 Qt 6.12.2 alpha1：qtbase/.cmake.conf:14、qtdeclarative/.cmake.conf:1；无 qtbase README，qtdeclarative/README.md:4 自述 QML/Qt Quick 模块族。
- 双技术栈共存：Qt Widgets（qtbase/src/widgets）与 Qt Quick/QML（qtdeclarative/src/{qml,quick}），共享 QtGui/QPA 底座。
- 源码含 3rdparty（HarfBuzz、V4 等）与 10,390 个 .qml（Controls 各风格以 QML 实现）【推演：QML 文件多为控件样式与示例】。
- 方法：只做模块级纵切；不逐文件、不构建、不修改仓库。

## 1. 定位与架构
- 分层：corelib（QObject/事件循环/property）→ gui（QWindow/QPainter/文本/QPA）→ widgets；Qt Quick 走 qml（QQmlEngine + V4）→ quick（QSG + RHI）。
- 应用入口 QApplication 构造后初始化调色板/字体/样式/无障碍工厂：qapplication.cpp:451、:464、:478-488。
- QML 入口 QQmlEngine 构造即初始化 V4、内置模块与根上下文：qqmlengine.cpp:273、:323、:299；实例化由 QQmlComponent::create 进入 beginCreate：qqmlcomponent.cpp:950、:1087。
- 平台抽象 QPA：QGuiApplication 由插件工厂创建 platform integration：qplatformintegrationfactory.cpp:21、qguiapplication.cpp:1333。
- 字体/主题/剪贴板等平台能力经 QPlatformTheme 注入：qplatformtheme.cpp:510、:521、:560；QML 类型注册宏见 qqmlintegration.h:56。
- 无障碍工厂在 quick 初始化时安装：qquickglobal.cpp:311；Widget 侧在 QApplication 初始化安装：qapplication.cpp:487。

## 2. 核心数据结构
- QObject + 每类静态 QMetaObject（属性/信号/槽表）；反射调用 qmetaobject.cpp:347，跨线程排队投递 qobject.cpp:4222。
- QWidget 用 d-pointer：QWidgetPrivate/QTLWExtra/QWidgetData(crect)；全局 QWidgetSet/QWidgetMapper 建于 qapplication.cpp:515-516；顶层 backing store 与 repaint manager 挂在 TLW extra：qwidget.cpp:11337-11339。
- QWindow/QPlatformWindow/QPlatformIntegration 三层窗口抽象；更新请求是平台窗口上的“挂起标志+定时器”：qwindow.cpp:2898-2907、qplatformwindow.cpp:476、:837。
- QPainter 持有 QPaintEngine + QPainterState 栈；begin 时向设备取引擎并装初始 state：qpainter.cpp:1730、:1745。
- QML 数据：QQmlEngine 内含 V4 ExecutionEngine；QML 编译为 QV4::CompiledData::CompilationUnit 并缓存（qqmltypeloader_p.h:403）；每对象 QQmlData + QQmlBinding（qqmlbinding.cpp:134）；属性绑定底层 QPropertyBindingPrivate/QPropertyObserver（qproperty_p.h:160）。
- 场景图：QQuickItem 对应 itemNode，根 QSGRootNode 挂到 QSGRenderer（qquickwindow.cpp:558-564）；QSGNode 脏标记驱动预处理：qsgrenderer.cpp:195-213。

## 3. 帧循环与失效
- Widgets 失效：QWidget::update → QWidgetPrivate::update 裁剪后 repaintManager->markDirty：qwidget.cpp:11280、:11314、:11339；markDirty 合并区域并去重 UpdateRequest：qwidgetrepaintmanager.cpp:168。
- 绘制时机：平台窗口更新定时器触发 deliverUpdateRequest（qplatformwindow.cpp:476、:837），QWidgetRepaintManager::paintAndFlush 统一绘制脏区并 flush（:709、:975）；syncBackingStore 转发：qwidget.cpp:1745。
- 区域优化：drawWidget 先减去不透明子控件区域（qwidget.cpp:5535-5536）再发 QPaintEvent（:5611-5613）；显示前递归激活布局（:8368-8370）。
- Quick 失效：QQuickItem::update 仅对 ItemHasContents 生效（qquickitem.cpp:4676），dirty/addToDirtyList 挂入窗口脏链表（:7032、:7046）；QQuickWindow::maybeUpdate（qquickwindow.cpp:2520）→ threaded renderloop（qsgthreadedrenderloop.cpp:1411、:1431）。
- 渲染帧：syncSceneGraph 先 updateDirtyNodes（qquickwindow.cpp:528、:571、:2156），再 renderSceneGraph（:624）；QSGRenderer 每帧 preprocess + render（qsgrenderer.cpp:121、:215）。
- 动画驱动“按需提帧”：QUnifiedTimer 统一 tick（qabstractanimation.cpp:281-317）；Quick 动画控制器 commit 后 m_window->update()（qquickanimatorcontroller.cpp:63-77）。

## 4. 渲染管线
- Widgets：QPainter 立即模式 → QPaintDevice::paintEngine（raster 实现于 qpaintengine_raster.cpp）；painter state 变更走 updateState（qpainter.cpp:894），文字入口 drawTextItem（:6221）。
- Widgets 合成：绘制进顶层 backing store（QImage），paintAndFlush 后 flush 到平台窗口/纹理（qwidgetrepaintmanager.cpp:709、:975）。
- Quick：QSGRenderer::renderScene 先 preprocess 节点再 render（qsgrenderer.cpp:121-146、:215）；nodeChanged 维护预处理集合（:195-212）。
- Qt 6 Quick 默认 RHI 后端：QQuickWindowPrivate 使用 rhi/swapchain 的 command buffer 渲染（qquickwindow.cpp:535-541、:624-659），软件后端保留分支（:565-568）。
- 线程模型：QSGRenderThread::run 在渲染线程循环 syncAndRender（qsgthreadedrenderloop.cpp:962、:602），GUI 线程只做 sync 准备【推演：默认 threaded loop 下】。

## 5. 布局
- QWidget 布局协议：QLayout::activate 汇总 sizeHint/min/max 并按 constraint 设父控件尺寸（qlayout.cpp:980、:997-1033）；invalidate 清缓存并 post LayoutRequest（:471、:956-964）。
- 布局触发：QWidgetPrivate::setVisible 在显示前递归 activate 布局（qwidget.cpp:8368-8370）；QLayout::widgetEvent 处理父 Resize/LayoutRequest（qlayout.cpp:520-548）。
- Box 布局：QBoxLayout::setGeometry 调 qGeomCalc 分配（qboxlayout.cpp:735、:775），RTL 视觉镜像（:766-773），heightForWidth 反算（:755-762）。
- QML 锚点：独立于 QWidget 的第二套约束系统，垂直/水平锚点分别求解并检测锚点环（qquickanchors.cpp:572、:659、:578-581）。
- QML 隐式尺寸：QQuickItem::polish 延迟到 polish 阶段算 implicitWidth/Height（qquickitem.cpp:4696-4705）；二维网格布局由 QtQuick.Layouts 模块承担【推演：本次未读该模块】。

## 6. 文本
- 布局入口：QTextLayout::beginLayout 先 itemize（qtextlayout.cpp:595-606），endLayout 收尾（:614），createLine 逐行生成（:785）。
- 分段：QTextEngine::itemize 做 bidi（QBidiAlgorithm，qtextengine.cpp:2026）、script item（:2030）与 emoji 序列切分（:2040-2067）。
- 整形：按 script item 懒整形，HarfBuzz 路径 shapeTextWithHarfbuzzNG（qtextengine.cpp:1610）；QTextLine::layout_helper 做换行/对齐/字距（qtextlayout.cpp:1846、:1865-1868）。
- 字体：应用字体注册 QFontDatabase::addApplicationFont（qfontdatabase.cpp:2324），per-widget 字体从平台主题填充（qapplication.cpp:555-580）。
- Quick 文本走 RHI 距离场字形缓存（qsgrhidistancefieldglyphcache.cpp 存在）【推演：未读实现】。

## 7. 输入与无障碍
- 事件链：平台 handleMouseEvent（qwindowsysteminterface.cpp:1156）→ QGuiApplicationPrivate::processMouseEvent（qguiapplication.cpp:2353）→ QWidgetWindow::handleMouseEvent（qwidgetwindow.cpp:515）→ QWidget::event 虚分派（qwidget.cpp:8933、:8980-8998）。
- 键盘/焦点：QWidgetWindow::handleKeyEvent（qwidgetwindow.cpp:727）；Tab/Backtab 焦点轮转在 QWidget::event（qwidget.cpp:9013-9018）；禁用控件丢弃鼠标/键盘事件（:8937-8958）。
- Quick 输入：QQuickWindow::keyPressEvent/mousePressEvent 交 delivery agent（qquickwindow.cpp:1827、:1875）；QQuickItem::event 再分派 pointer/IME（qquickitem.cpp:9457-9483），默认处理器忽略事件（:4195、:4273）。
- IME：QQuickItem 响应 InputMethodQuery/InputMethod（qquickitem.cpp:9459-9470），输入法查询入口 :5958；Widget 端 updateMicroFocus（qwidget.cpp:12032）。
- Widget 无障碍：QAccessible::updateAccessibility 发事件（qaccessible.cpp:952），QAccessibleWidget 提供角色/名称（qaccessiblewidget.cpp:118）。
- Quick 无障碍：QAccessibleQuickItem 读取 Accessible 附加属性（qaccessiblequickitem.cpp:433）；动作信号定义于 qquickaccessibleattached.cpp:337-347。

## 8. 主题/材质/视觉
- 调色板：QPalette 用 resolveMask 按角色/组级联，未设置项回退到 other（qpalette.cpp:970-1000）；系统调色板由 QPlatformTheme::palette 提供（qplatformtheme.cpp:510）。
- 系统主题信号：QStyleHints::colorScheme 暴露明暗方案（qstylehints.cpp:133、:159）；应用启动时动画开关取自主题 UiEffects（qapplication.cpp:547-549）。
- Widget 样式：QStyle::State_* 状态位（qstyle.h:68），QCommonStyle::drawControl 按控件元素+子元素绘制（qcommonstyle.cpp:1278），polish 注入调色板/几何（:6219）；QStyleFactory 按名创建（qstylefactory.cpp:57）。
- 样式表：QStyleSheetStyle::polish 解析规则并缓存、按伪类设 WA_Hover/调色板（qstylesheetstyle.cpp:2902-2933），drawControl 覆盖原生绘制（:3635）。
- Quick Controls：QQuickStyle 必须早于 QML 类型注册，支持 fallback（qquickstyle.cpp:446、:473）；内置 basic/material/fusion/macos/windows/fluentwinui3 等。
- Material 令牌：全局 accent 默认 Pink、亮/暗背景常量（qquickmaterialstyle.cpp:350-368）；字体/字号按控件角色初始化（qquickmaterialtheme.cpp:45-107）。

## 9. 动画
- 统一时钟：QUnifiedTimer::updateAnimationTimers 计算 delta（consistentTiming/speedModifier）并广播给所有 animationTimer（qabstractanimation.cpp:281-317）；无动画时停驱动（:333-348）。
- Widget/属性动画：QVariantAnimation::updateCurrentTime 重算当前区间（qvariantanimation.cpp:681），QPropertyAnimation 在状态切换时启停并处理同属性竞争（qpropertyanimation.cpp:255-289）。
- QML Behavior：setTarget 将动画挂到目标属性的 bindable 代理上（qquickbehavior.cpp:437-456）。
- QML Animator：代理 job 在 GUI 线程 tick（qquickanimatorjob.cpp:108），实际变换在渲染线程由 controller advance 提交（qquickanimatorcontroller.cpp:63-77），sync 前 preSync（:90-105）。
- 提帧：动画运行时每帧 commit 并请求窗口 update（qquickanimatorcontroller.cpp:76-77）；渲染线程自带 animation driver（qsgthreadedrenderloop.cpp:962-966）。

## 10. 独特能力（可验收）
- C++/QML 元对象互通：Q_OBJECT/QML_ELEMENT 声明即注册；属性/信号/方法可反射调用，跨线程队列连接（qobject.cpp:3088、:4222；qmetaobject.cpp:347）。验收：不改绑定代码，C++ 类可直接在 QML 实例化并双向收发信号。
- 运行时声明式绑定：QML 编译为 V4 单元并缓存（qqmltypeloader_p.h:403），绑定更新带环路检测（qqmlbinding.cpp:143-151），required property 缺失则创建失败（qqmlcomponent.cpp:1192-1198）。验收：属性依赖自动重算、环路给出定位诊断。
- 双渲染栈：QPainter 立即模式覆盖 raster 等多引擎（qpainter.cpp:1693-1730），Quick 场景图+RHI+渲染线程（qsgrenderer.cpp:121；qsgthreadedrenderloop.cpp:962）。验收：同一产品可切 Widgets/Quick，Quick 在 UI 卡顿时仍按渲染线程节奏出帧。
- QPA 平台抽象 + PlatformTheme：插件式 integration（qplatformintegrationfactory.cpp:21）+ 调色板/字体/主题提示（qplatformtheme.cpp:510-560）。验收：同一 Widgets/QML 源码在桌面/移动/嵌入式编译运行并继承原生主题。
- 样式生态：QStyle 状态化绘制 + QSS 伪类 + Quick Controls 多风格（qcommonstyle.cpp:1278；qstylesheetstyle.cpp:2902；qquickstyle.cpp:446）。验收：单控件在 enabled/hover/pressed/focus/disabled 下由样式系统统一产出不同外观。
- 无障碍桥：工厂式接口映射（qaccessible.cpp:628、:952），Quick 侧提供 Accessible 附加属性与动作（qaccessiblequickitem.cpp:433；qquickaccessibleattached.cpp:337）。验收：屏幕阅读器可读角色/名称并触发 press/toggle 动作。

## 11. 对 Apex 缺口与启示（可验收）
- 缺口1 渲染线程与 sync/render 解耦：Qt 在 GUI 线程 sync、渲染线程提交（qquickwindow.cpp:528、:624；qsgthreadedrenderloop.cpp:962）；Apex 为单线程帧编排（README 的 FramePacer/RenderSurface；GAP-ANALYSIS §0.2 指每帧重建/全树布局）。验收：UI 线程 20ms 抖动时动画/滚动仍按显示器节拍出帧且无数据竞争。
- 缺口2 区域失效与节点级更新：QWidgetRepaintManager 脏区合并/不透明子区扣除（qwidgetrepaintmanager.cpp:168；qwidget.cpp:5535），Quick 脏链表只更新变更节点（qquickitem.cpp:7046；qquickwindow.cpp:2156）。Apex DamageTracker 已存在但未接入（GAP-ANALYSIS §1.1/§0.3）。验收：局部 hover 只重绘脏瓦片，draw call 与布局次数随脏节点数增长。
- 缺口3 主题/样式状态矩阵与系统主题桥：Qt 用 QPalette 组×角色、QStyle 状态位、QPlatformTheme 系统主题、QSS 伪类、Material 令牌分角色字体（qpalette.cpp:970；qstyle.h:68；qplatformtheme.cpp:510；qstylesheetstyle.cpp:2902；qquickmaterialtheme.cpp:45）。Apex 仅 11 色 token/3 档字号间距，无 OS colorScheme 跟随（GAP-ANALYSIS §0.2/Top10 #2）。验收：每控件全状态×明/暗/高对比，OS 切换即时生效。
- 缺口4 富文本行级能力：Qt 的 QTextLayout 分段→整形→换行/对齐 API 完整（qtextlayout.cpp:595、:1846；qtextengine.cpp:2009-2067）；Apex Parley 按段落整形但富文本装饰（下划线/删除线/链接/等宽数字）缺失（GAP-ANALYSIS Top10 #3）。验收：同段内链接/等宽/装饰共存，行断点与光标映射稳定。
- 缺口5 统一动画时钟与声明式 Behavior/Animator：Qt 单 QUnifiedTimer 驱动全部动画并支持渲染线程 Animator（qabstractanimation.cpp:281；qquickanimatorcontroller.cpp:63）；Apex 动画表达力缺 stagger/布局过渡（GAP-ANALYSIS Top10 #4）。验收：全局倍速/暂停一致，布局变化有 FLIP 级过渡。

## 12. 证据与已读文件
- 版本/规模：qtbase/.cmake.conf:14、qtdeclarative/.cmake.conf:1、qtdeclarative/README.md:4。
- Widgets/Gui 核心（关键段实读）：qwidget.cpp、qapplication.cpp、qwindow.cpp、qplatformwindow.cpp、qwidgetwindow.cpp、qwidgetrepaintmanager.cpp、qpainter.cpp、qlayout.cpp、qboxlayout.cpp、qcommonstyle.cpp、qstylesheetstyle.cpp、qstylefactory.cpp（grep 锚点）、qstyle.h（grep 锚点）、qtextlayout.cpp、qtextengine.cpp、qpalette.cpp、qplatformtheme.cpp、qstylehints.cpp（grep 锚点）、qabstractanimation.cpp、qvariantanimation.cpp、qpropertyanimation.cpp、qobject.cpp（grep 锚点）、qmetaobject.cpp、qguiapplication.cpp（grep 锚点）、qplatformintegrationfactory.cpp（grep 锚点）。
- Quick/QML 核心：qqmlengine.cpp、qqmlcomponent.cpp、qqmlbinding.cpp、qqmlobjectcreator.cpp、qqmlpropertybinding.cpp（grep 锚点）、qqmltypeloader_p.h（grep 锚点）、qqmlintegration.h（grep 锚点）、qquickwindow.cpp、qsgrenderer.cpp、qsgthreadedrenderloop.cpp、qquickitem.cpp、qquickanchors.cpp、qquickanimatorjob.cpp、qquickanimatorcontroller.cpp、qquickbehavior.cpp、qquickstyle.cpp、qquickmaterialstyle.cpp、qquickmaterialtheme.cpp、qaccessible.cpp、qaccessiblewidget.cpp、qaccessiblequickitem.cpp（grep 锚点）、qquickaccessibleattached.cpp、qquickaccessiblefactory.cpp、qquickglobal.cpp（grep 锚点）。
- 对照文档：/Users/nianjiu/Worksapce/apex/README.md、docs/GAP-ANALYSIS.md（Apex 自述缺口，用于 §11 对齐）。
- 声明：模块级抽样，未逐文件；行号基于当前快照，重构后可能漂移；标【推演】处未做运行验证。

---

# 07. Flutter
## 0. 快照
- 根：/Users/nianjiu/Worksapce/apex/rea/flutter；HEAD a426575（2026-12-03），git describe `3.33.0-0.0.pre-8881-ga426575637d`；SDK 自述见 README.md:18-24。
- 语言：Dart 框架 + C++ 引擎（Metal/Vulkan/GLES/Skia/Impeller）；框架与引擎同仓，engine/src/flutter 下 27 个一级目录。
- 规模：packages/flutter/lib/src 共 682 个 .dart；widgets 186 文件/161,050 行、rendering 49/52,898、material 182/175,947、semantics 5/8,136（find+wc 统计）。
- 判定：超大型框架；本轮只做模块级，深读 8 个核心文件、其余按目录与 grep 抽查，未逐文件通读。
- 版本：【推演】3.33 系列来自本地 tag 描述而非发布清单；README 仅声明单代码库覆盖 mobile/web/desktop（README.md:18-24）。

## 1. 定位与架构
- 定位：跨平台声明式 UI SDK，README 以“layered architecture/控制每个像素”为卖点（README.md:18-24, :58-60）。
- 三棵树：不可变 Widget 配置（framework.dart:314）→ 可变 Element 实例树（framework.dart:3592）→ RenderObject 布局/绘制树（object.dart:2010）。
- 双 owner：BuildOwner 管 Element 构建脏表（framework.dart:2936；BuildScope 2719），PipelineOwner 管 layout/compositing/paint/semantics 四类脏表（object.dart:1021, :1105, :1264, :1432）。
- 引擎边界：dart:ui 的 FlutterView.render 提交 Scene（view.dart:352-365）；语义经 FlutterView.updateSemantics 下发（window.dart:400-401）。
- 引擎分层：flow（LayerTree/Compositor）→ shell（Rasterizer/Surface）→ impeller（Aiks/DisplayList）或 Skia（compositor_context.cc:149-153）。
- Material 层：Theme 是 InheritedWidget 包装（theme.dart:50, :234），MaterialApp 默认装配 AnimatedTheme（app.dart:1057）；material 共 182 文件，本轮仅抽样 theme。

## 2. 核心数据结构
- Widget：不可变配置；canUpdate 只比较 runtimeType + key（framework.dart:314, :384）。
- Element：可变，持有 depth/slot/dependencies/State；updateChild 做同型复用、换槽或重建（framework.dart:3592, :4017；StatefulElement 5935, update 6021）。
- RenderObject：约束驱动的 layout/paint 协议；_isRelayoutBoundary 决定脏传播终止点（object.dart:2010, :2580, :2817, :2870）。
- RenderBox + BoxConstraints：min/max 四边、tight/loose、deflate/enforce/constrain（box.dart:100, :200, :234, :292, :377）。
- 视图根：ViewConfiguration（物理/逻辑约束 + DPR）与 RenderView（view.dart:24, :134）。
- 语义：SemanticsNode（id/transform/flags/actions/merge）与 SemanticsOwner（id→node + 脏集合）（semantics.dart:2893, :5065）。

## 3. 帧循环与失效模型
- 调度：ensureVisualUpdate 仅在 idle/postFrame 调 scheduleFrame，一帧只挂一个 vsync（scheduler/binding.dart:909-961）。
- 帧序：handleBeginFrame 跑 transient（Ticker/动画）→ handleDrawFrame 跑 persistent → post-frame（scheduler/binding.dart:1229-1263, :1341-1360）。
- 构建：WidgetsBinding.drawFrame 先 buildScope 重建脏 Element，再 super.drawFrame，最后 finalizeTree 卸载（widgets/binding.dart:1582-1624）。
- 渲染：flushLayout → flushCompositingBits → flushPaint → compositeFrame → flushSemantics（rendering/binding.dart:701-711）。
- 布局脏传播：非 relayout boundary 的 markNeedsLayout 递归标父，boundary 才进 owner 脏表（object.dart:2683-2700）。
- 绘制脏传播：已是 repaint boundary 且已有 layer 才独立入队，否则冒泡父节点（object.dart:3345-3370）；Element 脏表按 depth 排序重建（framework.dart:2833-2835, :3651）。

## 4. 渲染管线
- 层树：LayerTree.Preroll 求 paint bounds/readback，Paint 逐层输出 DisplayList（layer_tree.cc:28, :96-143）。
- 合成：RenderView.compositeFrame 用 SceneBuilder 打包 layer 树并 view.render（view.dart:352-365）。
- 光栅化：Rasterizer.DoDraw/DrawToSurfaces 处理 pipeline 合并、GPU disabled 与 resubmit（rasterizer.cc:536, :644-675）。
- 后端选择：ScopedFrame 有 aiks_context 走 Impeller，否则走 Skia 画布（compositor_context.cc:149-153, :183）。
- Impeller 入口：GPUSurfaceMetalImpeller.AcquireFrame 生成 SurfaceFrame，提交回调调用 impeller::RenderToTarget（gpu_surface_metal_impeller.mm:54, :189）；上下文在 raster 线程延迟创建以避启动关键路径（shell.cc:309-334）。
- DisplayList 两遍：FirstPassDispatcher 收 backdrop/裁剪，CanvasDlDispatcher 录制 entity（dl_dispatcher.cc:1393-1420）；着色器由构建期 impellerc 预编译（impeller/README.md:18-19, :48-52）。

## 5. 布局
- 协议：父以 Constraints 调 child.layout；仅 parentUsesSize=true 时父依赖子尺寸并随之重排（object.dart:2817-2888）。
- relayout boundary 四条件：!parentUsesSize || sizedByParent || 约束 tight || 根（object.dart:2870）。
- flushLayout 取脏 boundary 按 depth 升序逐个 _layoutWithoutResize；子 PipelineOwner 随后，禁止反向弄脏父（object.dart:1161-1187）。
- RenderBox 默认 performResize 用 computeDryLayout；sizedByParent 时先 resize 再 performLayout（box.dart:2025, :2874；object.dart:2920-2935）。
- RenderView.performLayout 将 root 约束传给 child，尺寸取 child 或最小约束（view.dart:294-305）。
- 约束相等且非脏时 layout 直接早退（object.dart:2871-2888），避免重复布局。

## 6. 文本
- TextPainter.layout 以 (minWidth,maxWidth,textWidthBasis) 为键缓存段落，命中即返回（text_painter.dart:1268-1280）。
- 段落由 ui.ParagraphBuilder 构建，引擎 Paragraph.layout 执行整形/断行（text_painter.dart:1248-1256；engine lib/ui/text.dart:3107, :3511）。
- paint 复用段落缓存；仅有绘制属性变化时仍要重建段落并重排，因引擎无单独 paint 更新 API（text_painter.dart:1388-1409）。
- Impeller 文本经 TypographerContext 注入 AiksContext（aiks_context.h:17-19, :36）；本轮未深入 engine 文本后端。
- 模块级：Flutter 文本能力在 engine，Dart 层只是缓存与排版门面；与 Apex 的 Parley+Swash 分层相近。【推演】

## 7. 输入与无障碍
- 指针：Down/Signal/Hover 时做一次命中测试并缓存路径，Move/Up 复用该路径（gestures/binding.dart:407-436）。
- 命中根：GestureBinding.hitTestInView 加入自身，RenderView.hitTest 转发 child（gestures/binding.dart:454；view.dart:313-314）。
- 手势仲裁：PointerUp 后 sweep，arena 第一个成员获胜，其余拒绝（arena.dart:157-177）。
- 焦点：FocusManager 集中维护焦点树并 _markNeedsUpdate（focus_manager.dart:1668, :2008）。
- 语义成节点：isSemanticBoundary 决定成节点，mergeAllDescendantsIntoThisNode 做子树合并（object.dart:5710；semantics.dart:5480, :6170）。
- 增量下发：flushSemantics 自上而下 updateChildren 再单独跑几何；SemanticsOwner 按 depth 处理脏节点并 build 下发（object.dart:1465-1547；semantics.dart:5105-5190, :5332）。

## 8. 主题 / 材质 / 视觉
- ThemeData 聚合 colorScheme/textTheme 等 token（theme_data.dart:220, :1201, :1287）。
- Theme 是 InheritedWidget；Theme.of 通过 dependOnInheritedWidgetOfExactType 建立依赖（theme.dart:136-143）。
- 通知：_InheritedTheme.updateShouldNotify 比较 ThemeData 不等（theme.dart:245），依赖它的 Element 被标脏重建。
- 过渡：ThemeDataTween.lerp → ThemeData.lerp，默认 200ms（theme.dart:21, :254-262；theme_data.dart:1938）。
- AnimatedTheme 用 ImplicitlyAnimatedWidget 驱动，每次 build 产出当前插值 Theme（theme.dart:280-317）；MaterialApp 默认装配（app.dart:1057）。
- ThemeData 还派生 MaterialBasedCupertinoThemeData，支撑 Material/Cupertino 混排（theme_data.dart:2970-2995）。

## 9. 动画
- 时钟：SchedulerBinding 的 transientCallbacks 每帧在 handleBeginFrame 统一执行（scheduler/binding.dart:565, :1262-1263）。
- Ticker：scheduleTick 经 scheduleFrameCallback 注册，_tick 回传 elapsed（ticker.dart:272-291）。
- AnimationController：forward 等驱动 Ticker，_tick 计算 value 并通知监听者（animation_controller.dart:230, :470, :934）。
- 隐式动画：ImplicitlyAnimatedWidget.didUpdateWidget 重新 forEachTween 并从当前值过渡（implicit_animations.dart:361-426）。
- 主题动画是隐式动画特例：ThemeDataTween 每帧 lerp（theme.dart:254-262, :316-317）。
- 模块级：animation 目录含 Controller/Tween/Curves/Simulation；本轮只抽查控制流，未逐类分析。

## 10. 独特能力（可验收）
- 可验收：三树解耦与 Element 复用——同 runtimeType+key 更新原 Element，State 保留（framework.dart:384, :4017, :6021）。
- 可验收：布局失效域——!parentUsesSize/紧约束/根/sizedByParent 四类 relayout boundary（object.dart:2870）；可构造只重排子树用例。
- 可验收：多视图——RendererBinding 维护 viewId→RenderView，drawFrame 逐视图 compositeFrame（rendering/binding.dart:331-348, :705-710）。
- 可验收：语义按需开启（ensureSemantics）与增量下发（semantics/binding.dart:144；semantics.dart:5105, :5332）。
- 可验收：Impeller 构建期 shader 编译 + 两遍 DisplayList 派发（impeller/README.md:18-19, :48-52；dl_dispatcher.cc:1400-1420）。
- 可验收：主题切换 200ms 全量 token 插值（theme.dart:21, :280-317）。

## 11. 对 Apex 的缺口与启示（可验收）
- 可验收：Apex 是否有等价 parentUsesSize/relayout boundary 的“父不依赖子尺寸则子树独立重排”契约；README 只声明 Taffy+LayoutCache，未见失效域协议。【推演】
- 可验收：Apex AccessKit 是否维护独立语义树并做 boundary merge/几何增量；README 声明无障碍同步但未见 SemanticsNode 中间层（对照 semantics.dart:5480, :5105）。【推演】
- 可验收：Apex wgpu 管线是否构建期预编译并启动预热；Flutter 明确 impellerc 离线编译与 PSO upfront（impeller/README.md:18-19），Apex 未见同口径门禁。
- 可验收：Apex 多窗口 run_multi_dynamic 是否有单帧编排器统一 flush 各窗口；Flutter 用 viewId→RenderView 一次 drawFrame 驱动（rendering/binding.dart:331-348）。
- 可验收：Apex 主题过渡是否覆盖全部 token（Flutter ThemeData.lerp 全量）；README 仅列 StyleTransition，未说明 token 覆盖范围。
- 可验收：Apex 元素层是否实现同型+key 复用与 GlobalKey 式跨树迁移；Flutter 的 Element.updateChild 是可对照基准（framework.dart:4017）。【推演】

## 12. 证据与已读文件
- 已读（深读）：rendering/object.dart、widgets/framework.dart、rendering/binding.dart、widgets/binding.dart、rendering/view.dart、semantics/semantics.dart、material/theme.dart、scheduler/binding.dart。
- 已读（模块级/片段）：rendering/box.dart、semantics/binding.dart、material/{theme_data,app}.dart、gestures/{binding,arena}.dart、widgets/{focus_manager,implicit_animations}.dart、painting/text_painter.dart、animation/animation_controller.dart、scheduler/ticker.dart。
- 已读（引擎）：impeller/README.md、shell/common/{rasterizer,shell}.cc、flow/{compositor_context.cc,layers/layer_tree.cc,surface.cc}、shell/gpu/gpu_surface_metal_impeller.mm、impeller/display_list/{aiks_context.h,dl_dispatcher.cc}、lib/ui/{text,window}.dart。
- 已读（对照）：本仓 README.md；Apex 根 README.md（/Users/nianjiu/Worksapce/apex/README.md）。未读：engine 文本整形/字体、Skia 后端、其余 180+ material 控件与各平台嵌入层，结论限模块级。

---

# 08. egui

## 0. 快照
- 版本 0.38.0（Cargo.toml:29），edition 2024 / rust-version 1.95（Cargo.toml:26,28）；workspace 级 `unsafe_code = "deny"`（Cargo.toml:176）。
- 纯 Rust 立即模式 GUI，目标 Web / 原生 / 游戏引擎（README.md:22,28）；官方框架 eframe（README.md:28）。
- 分层：架构文档称 egui 只依赖 emath+epaint（ARCHITECTURE.md:12-20），实际 Cargo 另有 accesskit/ahash/bitflags；后端 egui-wgpu/egui_glow、输入 egui-winit、测试 egui_kittest（ARCHITECTURE.md:40-60）。
- 规模：context.rs 5492 行、ui.rs 3264 行、response.rs 1317 行；epaint/tessellator.rs 2964 行、text_layout.rs 3008 行；本轮分段读 33 个 egui 文件，其余模块级抽查。

## 1. 定位与架构
- 定位：作者层最简单的 Rust GUI；纯立即模式、无回调，README 自述“更易用但弱于保留式”（README.md:24,194-200）。
- 组件契约：`Widget::ui(self, &mut Ui) -> Response`；控件是可消耗 builder，可直接 `if ui.button(..).clicked()`（widgets/mod.rs:72-80）。
- 单帧：`Context::run_ui`→`run_pass`→begin_pass/UI/end_pass；产出 `FullOutput{platform_output,textures_delta,shapes,pixels_per_point,viewport_output}`（context.rs:978,1011,2945；data/output.rs:13-40）。
- 集成：eframe 每帧入口收敛为 `logic`+`ui`（另有 save/on_exit 生命周期），原生 `run_native` 与 Web `WebRunner` 共用（eframe/src/epi.rs:164-197；eframe/src/lib.rs:293）。
- 测试：egui_kittest 基于 AccessKit 做查询/操作/wgpu 快照（ARCHITECTURE.md:58-60）。

## 2. 核心数据结构
- `Context(Arc<RwLock<ContextImpl>>)` 全局共享；每 viewport 持有 input/prev_pass/this_pass/graphics/output/repaint（context.rs:808,216-288）。
- `Ui`：scope_id、Painter、Arc<Style>、Placer、UiStack、Sense、enabled/sizing_pass（ui.rs:42-86）；构造时立即注册 WidgetRect（ui.rs:176-190）。
- `WidgetRect` 8 字段（id/parent_id/layer/rect/interact_rect/sense/enabled/visible），是上一帧命中与 a11y 的唯一事实（widget_rect.rs:9-57）。
- `Response` 压到 88 字节，14 个布尔状态装进 u16 Flags（clicked/hovered/drag/changed/visible…）（response.rs:24-85,92-155）。
- 绘制 IR：`Shape` 限 64B、14 变体（Rect/Path/Text/Mesh/Callback/Clear…）；`Mesh`=u32 indices+Vertex(pos,uv,srgba)（shape.rs:27-97；mesh.rs:12-72）。
- 文本结果：`Galley{Arc<LayoutJob>,Vec<PlacedRow>,rect,pixels_per_point}`，Row 自带已三角化 RowVisuals（text_layout_types.rs:801-935）。

## 3. 帧循环与失效模型
- 每帧入口 `run_ui`/`run_pass`；根 Ui 按需创建，`root_ui` 重入直接 panic（context.rs:978-1083）。
- 单帧多趟：`run_dyn` 循环 begin→UI→end，直到无 `request_discard`，受 `max_passes` 限制（context.rs:1108-1160）。
- begin_pass 先用上一帧 WidgetRects 命中，再算 click/drag/hover 快照（context.rs:528-558；hit_test.rs:42-129；interaction.rs:109-180）。
- 重绘请求：零延迟记两次（outstanding=1）补帧延迟；回调只在新 delay 更小时触发（context.rs:128-173）。
- eframe 事件循环用 `WaitUntil(next_repaint_time)`/`Wait`，逐窗口维护下次重绘，避免忙轮询（eframe/src/native/run.rs:298-305）。
- 隐藏窗口可只跑 `run_logic`：不推进 UI/动画/焦点，不产出绘制（context.rs:1176-1230；epi.rs:182）。

## 4. 渲染管线
- Painter 只做 layer/clip/opacity/fade 变换并追加 Shape 到 PaintList，不做布局（painter.rs:15-43,201-239）。
- 结束帧按 Order 层序 drain 成 `Vec<ClippedShape>`，再由 `Context::tessellate` 转 `ClippedPrimitive`（context.rs:3242-3244,3394-3431）。
- Tessellator 仅在 clip_rect 或 texture_id 变化时开新 Mesh；Callback/Clear 作为独立 Primitive 保序（tessellator.rs:1526-1549,2492-2534；epaint/lib.rs:182-201）。
- AA：feathering 默认 1 物理像素；小实心圆用 atlas 中 r≤8 的 9 级预光栅盘；大 Path/Band/Bezier 可 rayon 并行（tessellator.rs:1452-1457,2540-2587；texture_atlas.rs:103-137）。
- wgpu：单 pipeline+scissor，每 Mesh 一次 draw_indexed；Callback 重置 pipeline 并把 RenderPass 交给用户；Clear 用独立 pipeline（egui-wgpu/src/renderer.rs:562-703）。
- 顶点/索引缓冲倍增复用；`update_buffers` 每帧 staging 上传，纹理增量由 `FullOutput.textures_delta` 先行应用（renderer.rs:1025-1158；output.rs:17-23）。

## 5. 布局
- 每帧重算的游标模型：`Region{min_rect,max_rect,cursor}` + `Layout{main_dir,main_wrap,cross_align,cross_justify}`（layout.rs:14-50,102-125；placer.rs:7-12）。
- `Ui::allocate_space`：next_space→justify/align→advance 游标→注册 WidgetRect（ui.rs:1437-1500；placer.rs:113-195）。
- 主方向可换行；换行后行高由 `end_row`/`set_row_height` 维护，交叉轴对齐/拉伸由 Layout 决定（placer.rs:137-210）。
- Grid 是 Placer 的内嵌策略，同一 allocate 入口可切 GridLayout（placer.rs:25-43,119-121）。
- 尺寸悖论用多趟 discard 兜底；README 明确承认立即模式需先布局才知道窗口尺寸（README.md:216-218；context.rs:1148-1159）。

## 6. 文本
- LayoutJob 支持 wrap 宽度/max_rows/break_anywhere、halign/justify、行高与 extra_letter_spacing（text_layout_types.rs:49-140,678-709；text_layout.rs:150-162,755-802）。
- 缺字回退：解析 fallback face 后重取 metrics，仍无则 U+FFFD；Context 可设 MissingGlyphPolicy（text_layout.rs:266,335-368；fonts.rs:150-169）。
- Galley 缓存按 viewport 分区，注释明说防止交替 viewport 互逐；pass 开头 flush 本 viewport 未用项（fonts.rs:80-88,177-190；galley_cache.rs:25,252）。
- 图集 fill_ratio>0.8 时清空 glyph 位图与 galley 缓存，仅保留解析后的 face（fonts.rs:181-185）。
- `TextureAtlas` 行式装箱，dirty 矩形记录增量；`take_delta` 返回 partial ImageDelta（texture_atlas.rs:60-79,202-215,220-262）。
- 图集首像素恒白作为 WHITE_UV，无纹理色块共用（texture_atlas.rs:94-101）。

## 7. 输入与无障碍
- `RawInput` 含 viewport_id/viewports/safe_area/screen_rect/max_texture_side/time/predicted_dt/events/hovered_files/dropped_files/focused/system_theme（raw_input.rs:18-92）。
- 命中基于上一帧；`WidgetHits` 分 close/contains_pointer/click/drag，并按层截断防止点穿（hit_test.rs:14-38,62-129）。
- `Sense` 4 位（CLICK/DRAG/FOCUSABLE），hover 为空；`Sense::click()` 默认含 FOCUSABLE（sense.rs:4-22,60-82）。
- 点击/拖拽状态机：Escape 中止、长按触摸转 secondary click、Press/Release 决定 click 与 drag（interaction.rs:137-180）。
- 焦点在 Memory：request/surrender/move_focus、focus lock、focused_via 方向（memory/mod.rs:919-1005）。
- AccessKit：pass 开头建 Window 根+像素变换；控件调用 `widget_info`/`labelled_by` 即自动填 role/label/actions，结束帧出 TreeUpdate；Role 穷举分类，新增未归类即编译失败（context.rs:573-586,3215-3239；response.rs:973-1096；accessibility.rs:11-196）。

## 8. 主题 / 视觉
- `Style` 聚合 text_styles/spacing/interaction/visuals/animation_time/wrap_mode/debug；`Visuals` 含 dark_mode、Widgets 5 态、selection、window/panel 语义色（style/mod.rs:92-194；style/visuals.rs:25-120；widget_visuals.rs:11-31）。
- 控件视觉由 `Style::interact`/`noninteractive` 按 Response 状态选取（style/mod.rs:203-226）。
- 主题切换：`set_theme(ThemePreference)`+`set_visuals_of(Theme,…)`；原生窗口只在主题变化时发 SetTheme（context.rs:2613,2710,2981-3006）。
- 实验性 theme：StyleProvider 按 WidgetStyle 类型注册，widget_style 用上一帧 WidgetState 计算（theme/themes.rs:7-56；theme/mod.rs:19-48）。
- 控件 style 未就绪时主动 request_repaint，下一帧再取正确状态（theme/mod.rs:32-39）。

## 9. 动画
- AnimationManager 两个 IdMap：bool 动画存 last_value/last_tick，value 动画存 from/to/toggle_time（animation_manager.rs:6-26）。
- bool 动画步长用 stable_dt 夹紧防卡顿跳变；首帧直接返回目标值（animation_manager.rs:37-64）。
- value 动画用 predicted_dt/2 前推；目标切换时从当前插值位置续跑，避免回跳（animation_manager.rs:95-109）。
- Context 暴露 animate_bool/_responsive/_with_time/_with_easing/animate_value_with_time，未收敛自动 request_repaint（context.rs:3745-3838）。
- Style::animation_time 为默认时长；反向自动翻转 easing（context.rs:3745-3750,3785-3825）。

## 10. 独特能力（可验收）
- 单帧多趟收敛（request_discard/max_passes）：可验收“内容尺寸决定窗口尺寸”时同帧稳定、不闪一帧（context.rs:1108-1160）。
- 64B Shape 单一 IR + 按 clip+纹理合并 Mesh：可验收跨控件/跨层批量 draw，Shape 超 64B 有测试断言（shape.rs:88-97；tessellator.rs:1526-1549）。
- 1 物理像素 feathering + 预光栅盘 + rayon 大图形并行：可验收任意 2D 图形 AA 不依赖 MSAA（tessellator.rs:1452-1457,2540-2587）。
- AccessKit 树与 UI 同趟生成，控件只需 widget_info/labelled_by；kittest 用同一棵树做查询/操作/快照（response.rs:973-1096；ARCHITECTURE.md:58-60）。
- 多 viewport（根/子窗口/deferred UI 回调）+ 隐藏窗口 run_logic：可验收后台窗口只跑逻辑不推进 UI（context.rs:1202-1230,3323-3349）。
- wgpu 可预测渲染（关抖动+软件纹理过滤）服务跨机快照；Callback 可在任意层/裁剪内画自定义 GPU 内容（renderer.rs:176-224,647-684）。

## 11. 对 Apex 的缺口与启示
- 可验收：文本布局缓存按 viewport 分区。egui 注释指出交替 viewport 会互逐 galley 缓存（fonts.rs:82-87）；Apex `TextSystem` 只有全局 short/long LRU（apex-text/src/shape.rs:262-263），多窗口交替有抖动风险【推演】。
- 可验收：字形图集脏矩形增量上传。egui `take_delta` 只发 partial ImageDelta（texture_atlas.rs:202-215）；Apex 对整页 Bitmap `write_texture`（apex-render/src/textures.rs:142-160），新增字形会重传整页【推演】。
- 可验收：自定义 GPU 绘制回调保序嵌入。egui `Shape::Callback`→`Primitive::Callback`，在层序/裁剪内拿到 RenderPass（shape.rs:76-77；renderer.rs:647-684）；Apex `apex_scene::Primitive` 仅 Quad/Image/Path（apex-scene/src/bitmap.rs:200-207），无等价扩展点。
- 可验收：单帧多趟收敛。Apex 全仓 grep 未见 request_discard/max_passes；README 自述保留式（apex README.md:7），需实测“内容决定尺寸”是否一帧稳定（未验证）。
- 可验收：AccessKit 驱动的通用查询/操作门面。Apex 已有 `Accessibility::update/perform`（accessibility.rs:36,78）与 golden 像素对比（apex-test/src/golden.rs），但全仓无 kittest 依赖，缺 role/label 查询 DSL。
- 可验收：不可见窗口逻辑心跳与 RequestPaintWhileHidden 对等语义；Apex RedrawGate 是否保留该行为需核对（未验证）。

## 12. 证据与已读文件
- 已读：README.md、ARCHITECTURE.md、rea/egui/Cargo.toml。
- 已读：egui/src/{context,ui,painter,response,placer,sense,hit_test,interaction,widget_rect,accessibility,animation_manager}.rs；data/{input/raw_input,output}.rs。
- 已读：egui/src/style/{mod,visuals,widget_visuals}.rs、theme/{mod,themes}.rs、widgets/mod.rs。
- 已读：epaint/src/{lib,mesh}.rs、shapes/shape.rs、tessellator.rs、texture_atlas.rs、text/{fonts,text_layout_types}.rs。
- 已读：egui-wgpu/src/{lib,renderer}.rs；eframe/src/{lib,epi}.rs、eframe/src/native/run.rs。
- 对照 Apex：README.md、crates/apex-text/src/{atlas,shape}.rs、crates/apex-render/src/textures.rs、crates/apex-scene/src/bitmap.rs、crates/apex-test/src/golden.rs、crates/apex-runtime/src/accessibility.rs（grep）；另 grep 抽查 text_layout.rs/galley_cache.rs/pass_state.rs/ui_builder.rs，并全仓 grep kittest/request_discard。

---

# 09. iced

## 0. 快照
- 版本 0.15.0-dev（Cargo.toml:170），commit `280cd8f8a`（2026-12-01），edition 2024、MSRV 1.93（Cargo.toml:171,178）。
- 规模：375 个 `.rs`、104,334 行（含 examples），18 个 workspace 成员：core/graphics/wgpu/vello_cpu/winit/runtime/program/widget/renderer/test/tester/devtools/futures/debug/highlighter/selector/beacon/examples（Cargo.toml:148-166）。
- README 宣称 wgpu + tiny-skia 双后端（README.md:38-41），实际仓库已无 `tiny_skia/`；软件后端换成 `vello_cpu`（Cargo.toml:25-33、vello_cpu/Cargo.toml）。
- 内置控件 38 个 `pub mod`、22 套内置主题（widget/src/lib.rs:12-51；core/src/theme.rs:65-88）；全仓 Cargo.toml 0 处 accesskit。

## 1. 定位与架构
- Elm Architecture：`Program` 固定 State/Message/Theme/Renderer/Executor 五要素，方法仅 name/settings/window/boot/update/view/subscription/theme/style/scale_factor/presets（program/src/lib.rs:27-107）。
- 作者入口 `iced::application(boot, update, view).run()`；`Program` 之上再包 `Instance` 做有状态解释（src/application.rs:82-185；program/src/lib.rs:371-426）。
- 四泛型 `Widget<Message, Theme, Renderer>`；`Element` 是 `Box<dyn Widget + 'a>` 类型擦除，视图函数返回 `impl Widget`（core/src/widget.rs:40；core/src/widget/element.rs:16-18）。
- 后端解耦：core 只认抽象 `Renderer`，wgpu 与 vello_cpu 各自实现；`iced_renderer::fallback` 用枚举在 startup 组合主/备（core/src/renderer.rs:16；renderer/src/lib.rs:9-30；renderer/src/fallback.rs:16-35,250-287）。
- devtools 与 tester 都是 `Program` 装饰器而非内核特权（devtools/src/lib.rs:46-70；tester/src/lib.rs:41-60）。

## 2. 核心数据结构
- `Widget` 10 个方法：size/tag/state/diff/layout/draw/operate/update/mouse_interaction/overlay，另有 `Meta::is_void` 供容器过滤（core/src/widget.rs:40-166）。
- `Tree{tag,state,translation,size,children}`；`Tag=TypeId`、`State=Box<dyn Any>`，tag 不同则整棵重建，相同才递归 diff（core/src/widget/tree.rs:11-68,204-228）。
- `Renderer` 仅有 layer/transformation/fill_quad/allocate_image/hint/reset/tick；图元只有 `Quad{bounds,border,shadow,snap}`（core/src/renderer.rs:16-97,101-124）。
- `Layout{position,size,parent}` 是只读投影，子布局位置来自 `Tree.translation`（core/src/layout.rs:13-86）。
- `Shell` 绑定一次事件处理的所有副作用：消息 Bus、redraw_request、IME、clipboard、Invalidation（core/src/shell.rs:18-27）。
- `Invalidation::{None,Overlay,Layout(Diff),Widgets}` 按严重度 Ord 排列，`invalidate` 取 max（core/src/shell.rs:35-46,220-226）。

## 3. 帧循环与失效
- winit 单循环：`RedrawRequested` 先 `window.tick` 量化帧时钟 → `UserInterface::update` → `draw` → `compositor.present`（winit/src/lib.rs:737-993）。
- `UserInterface::update` 逐事件驱动 overlay 与根树；Invalidation 为 Layout 时按 `Diff::{Skip,Perform}` 决定是否再 diff 后 relayout（runtime/src/user_interface.rs:198-479,242-261,344-360）。
- `Widgets` 失效直接返回 `State::Outdated`，外层保留 cache 重跑 update 并重建整棵 UI；同一 RedrawRequested 内 layout/overlay 反复失效最多重跑 2 次，超过打 warning 防活锁（runtime/src/user_interface.rs:462-467；winit/src/lib.rs:784-835）。
- 重绘时机三态 `RedrawRequest::{NextFrame,At(Instant),Wait}` 按 Ord 取 min；窗口用 `ControlFlow::WaitUntil` 精确唤醒（core/src/window/redraw_request.rs:5-12；core/src/shell.rs:130-152；winit/src/lib.rs:688-706）。
- 帧时钟 `FrameClock::quantize` 按显示器刷新率取格；`frame_burst>1` 且超出 period 判掉帧并 reanchor（winit/src/window.rs:204-266,303-316）。
- update 端 `while !messages.is_empty()` 同步排空，每轮结束重建 subscription recipes（winit/src/lib.rs:1233-1285）。

## 4. 渲染管线
- core `Renderer` 是录制器：widget 只登记 quad/text/image/layer；每帧 `UserInterface::draw` 先 `reset(viewport)` 再整树重录（runtime/src/user_interface.rs:557-566；core/src/renderer.rs:87-91）。
- wgpu `prepare` 把四类批次写入 staging belt；`render` 在单个 render pass 内按 layer→quads/triangles/primitives/images/text 顺序画（wgpu/src/lib.rs:283-393,395-639）。
- 图层栈同时管裁剪与变换；`Stack::merge` 把 bounds 相同且图元层级区间不重叠的相邻层自动合并（graphics/src/layer.rs:48-144；wgpu/src/layer.rs:308-354）。
- 扩展点：`Primitive`+`Pipeline`（TypeId 存储）允许用户注册自有 wgpu 管线，`draw` 可直接插入现有 pass 或退回独立 encoder；`Shader` widget 即此通道（wgpu/src/primitive.rs:14-80,182-223；widget/src/shader.rs:19-28）。
- vello_cpu 复用同一 Layer Stack，CPU 逐 quad 画阴影/圆角/边框，再处理 geometry/text（vello_cpu/src/lib.rs:37-46,67-136）。
- fallback 只做启动期 A→B 探测而非运行期热切换；`nudge::snap` 负责物理像素取整/零面积裁剪（renderer/src/fallback.rs:250-287；wgpu/src/lib.rs:455；core/src/renderer.rs:13）。

## 5. 布局
- `Limits{min,max,compression,infinite}` 双轴各带两标志；`Length` 新增 `Bounded`/`Fluid` 表达有界伸缩，`FillPortion(u16)` 做比例分配（core/src/layout/limits.rs:7-40；core/src/length.rs:6-52）。
- `Limits::resolve` 统一把 Fill/Fixed/Fit/Shrink/Fluid 解析为像素，infinite 轴允许越过 max（core/src/layout/limits.rs:223-283）。
- `flex::resolve` 移植自 druid，分静态/交叉轴流体/主轴流体多趟；每容器把 `Meta` 向量缓存在 Tree.state 里复用（core/src/layout/flex.rs:57-105,137-139）。
- 布局结果写回 Tree 的 `size`/`translation`，`Layout` 只是读取；因此布局与绘制、命中共享同一快照（core/src/layout.rs:79-85）。
- 文本/图片测量下放给 Renderer（text::Renderer、measure_image），布局层不依赖具体字体引擎【推演：core/src/widget/text.rs:204-208 以 Renderer: text::Renderer 约束】。

## 6. 文本
- `Paragraph` trait 统一 with_text/resize/compare/hit_test/hit_span/span_bounds/select/copy，差异分 None/Bounds/Shape 三级（core/src/text/paragraph.rs:9-109,118-148）。
- 整形用 cosmic-text（graphics/Cargo.toml:33）；GPU 字形走 cryoglyph atlas，按 group 分图集、版本化上传、按 handle 存活期 trim（wgpu/src/text.rs:38-140,224-236）。
- 文本批次先入 `pending_text`，flush 成 Group；`Cache` 命中按变换+内容判定，避免每帧重建 buffer（wgpu/src/layer.rs:100-124,224-240,265-272）。
- 选择/复制属于核心契约：selection 返回逐行矩形，Ctrl/Cmd+C 由 UserInterface 转 `operation::text::copy`（core/src/text/paragraph.rs:82-98；runtime/src/user_interface.rs:404-453）。
- IME：`InputMethod::Enabled{cursor,purpose,preedit}`，支持 on-the-spot 或 runtime 覆盖层，Purpose 含 Secure/Terminal；winit 负责画 preedit（core/src/input_method.rs:8-84；winit/src/window.rs:370-377）。
- `metrics_hinting` 让字形按物理像素 hint 而布局保持逻辑坐标线性（core/src/renderer.rs:72-85,165-185）。

## 7. 输入与无障碍
- 归一化事件 `Event::{Keyboard,Mouse,Window,Touch,InputMethod,Clipboard,Waken}`；Status 只有 Ignored/Captured，merge 时 Captured 优先（core/src/event.rs:16-68）。
- 事件自根向下分发，widget 用 `shell.capture_event` 阻止祖先继续处理（core/src/shell.rs:109-127）。
- 鼠标语义集中在 `mouse::Cursor`（overlay 打开时 `levitate` 让底层 hover 失效）与 `Interaction` 枚举（runtime/src/user_interface.rs:285-303,568-571）。
- 键盘焦点是可选 Operation 而非 trait 必备：focusable.rs 提供 focus/unfocus/count/focus_next 等（core/src/widget/operation/focusable.rs:7-90）。
- 无障碍完全缺失：无 accesskit、Widget 无语义/角色钩子、Event 无 a11y 动作；对照 Apex 已有 accesskit 增量投影（Apex 侧 crates/apex-runtime/src/accessibility.rs:1-60），这是 iced 的结构性欠账【推演：后补需改全部内置控件】。

## 8. 主题/材质/视觉
- 22 套内置主题 + `Custom(Arc<Custom>)`；Seed 仅 6 色，`Palette::generate` 派生 8 档背景对与 5 组 Swatch（core/src/theme.rs:14-88；core/src/theme/palette.rs:8-37,66-107,152-165）。
- `Pair::new` 自动走 `readable` 保证文字对比度；Swatch 以 base 与 background/text 混色派生（core/src/theme/palette.rs:54-62,120-147）。
- 控件样式用 `Catalog` + `StyleFn` 闭包；`Themer` 可对子树套另一 Theme 并覆盖 text_color/background（widget/src/themer.rs:17-150）。
- 视觉原语克制：Quad(border+shadow+snap)、Border/Shadow/Gradient、Transformation；无材质/模糊/背景过滤抽象，需自定义 primitive 补齐【推演】（core/src/renderer.rs:99-124）。
- 系统主题跟随：winit 收 ThemeChanged 后广播 SystemThemeChanged，`Theme::default(Mode)` 决定 Light/Dark（winit/src/lib.rs:614-623,1020-1023；core/src/theme.rs:252-275）。

## 9. 动画
- `core::Animation<T>` 基于 lilt：easing/duration/delay/repeat/auto_reverse；`go(at)` 改目标，`interpolate(at)` 是纯函数投影（core/src/animation.rs:11-153）。
- 无全局动画调度器；widget 自判 `is_animating` 并用 `shell.request_redraw_at` 预约下一时刻（widget/src/transition.rs:43-56；core/src/shell.rs:135）。
- `RedrawRequest::At` 汇总到窗口 `redraw_at`，事件循环以 WaitUntil 唤醒，空闲时不产生帧（core/src/window/redraw_request.rs:5-12；winit/src/window.rs:303-316）。
- `Transition` 绑定旧/新 widget 树与动画程序，`on_finish` 产出消息；光标闪烁、tooltip 延迟均复用 request_redraw_at（widget/src/transition.rs:43-140；widget/src/text_editor.rs:434；widget/src/tooltip.rs:192-198）。

## 10. 独特能力
- 可组合后端 fallback：`Compositor<A,B>::new` 先试 A 再试 B，`Renderer<A,B>` 全 trait 委托；同一 UI 代码可跑 wgpu 或 vello_cpu（renderer/src/fallback.rs:16-35,242-287）。验收：禁用 GPU 仍出图。
- 自定义 GPU 管线：Primitive/Pipeline + Shader widget，复用 iced 的层/裁剪/变换并按 TypeId 共享管线（wgpu/src/primitive.rs:14-80；widget/src/shader.rs:19-28）。验收：examples/custom_shader 可跑。
- Devtools 时间旅行：录制 Message 序列，从 boot 重放到第 N 条以回看状态（devtools/src/time_machine.rs:5-50）。验收：可回退任意消息点。
- 端到端测试壳：Simulator 提供 find/click/typewrite/snapshot，截图按字节比较，golden 回归（test/src/simulator.rs:98-296,320）。验收：无窗口跑点击流并 diff PNG。
- 增量视图原语：`Lazy` 以 Dependency 哈希缓存子树；`Component` 持内部 State/Event 并按 size hint 变化选择 invalidate_widgets 或 layout（widget/src/lazy.rs:14-78；widget/src/component.rs:42-108,285-300）。
- 多窗口 + daemon + 叠加布局：`view(state, window::Id)`、daemon 无窗后台、Stack/Float/Sticky/Pin 脱离文档流（program/src/lib.rs:54-58；src/daemon.rs:26-35；widget/src/stack.rs:15-20；widget/src/float.rs:14-24）。

## 11. 对 Apex 缺口与启示
- 【缺口1】渲染后端抽象与降价：iced 用极窄 `Renderer`（layer/quad/text/image）把两后端与 fallback 组合器分离；Apex 有 apex-render + apex-software，但缺“启动探测失败自动降级”的同 UI 契约（对照 docs/GAP-ANALYSIS.md §0.3 合批/渲染项）。
- 【缺口2】图层自动合并与批次缓存：iced 按 bounds 与图元层级判断层可合并，文本按变换+内容缓存上传；Apex 差距清单首条即“损伤区+图元分类合批+视图级失效”，此为可落地算法而非重构（graphics/src/layer.rs:143-198；wgpu/src/text.rs:98-140）。
- 【缺口3】产品级测试/诊断闭环：iced 的 tester（模拟点击+截图 golden）与 devtools（Message 重放）都挂在 Program 装饰层；Apex 有 apex-test/apex-inspector 但文档自述未接入工作台，可按装饰器模式接入（test/src/simulator.rs:98-296；devtools/src/time_machine.rs:5-50）。
- 【启示4】失效分级优于布尔脏位：None/Overlay/Layout(Diff)/Widgets 的 max 合并 + 每帧最多 2 次重跑，给出“重排 vs 重建”的代价模型与防活锁（core/src/shell.rs:35-46；winit/src/lib.rs:784-817）。
- 【启示5】定时重绘而非固定 ticker：RedrawRequest::At + WaitUntil 精确唤醒，天然空闲零帧；对照 Apex pacer 双推进缺陷，这是“单一时钟+下一截止时间”的最小正确模型（winit/src/lib.rs:688-706；winit/src/window.rs:245-266）。
- 【启示6】把 a11y 与文本选择/IME 放进核心契约：iced 的 Widget 无 a11y 钩子、Paragraph 却统一 hit_test/select/copy 与 InputMethod 请求；Apex 已内建 accesskit，应坚持 Role/Label/Action 一等字段，同时让通用 Text 复用同一选择/IME 抽象，避免控件各写一套（core/src/text/paragraph.rs:9-109；core/src/input_method.rs:8-84）。

## 12. 证据与已读文件
- 本轮整读/定向读 48 个 iced 文件（core 19、runtime/program 3、winit 2、wgpu 4、graphics/vello/renderer 4、widget 9、src 2、test/tester/devtools 4、README 1）与 4 个 Cargo.toml，另读 2 篇 Apex 文档（docs/GAP-ANALYSIS.md、docs/APEX.md）；结论均带 `文件:行`。
- 关键锚点：Widget/Meta（core/src/widget.rs:40,161）、Tree/Tag（core/src/widget/tree.rs:11,204）、Invalidation（core/src/shell.rs:35）、UI 更新/绘制（runtime/src/user_interface.rs:198,557）、帧循环（winit/src/lib.rs:531-993）、图层合并（graphics/src/layer.rs:143）、Quad 管线（wgpu/src/lib.rs:395）、软件后端（vello_cpu/src/lib.rs:67）。
- 专项检索：全仓 `accesskit` 0 命中（Cargo.toml 与源代码均无）；`tiny-skia` 目录不存在，软件后端为 `vello_cpu 0.4`；`request_redraw_at` 在 7 个控件/组件文件共 11 处调用（canvas/component/sensor/shader/text_editor/tooltip/action）。

---

# 10. Slint

## 0 快照
- Slint（前身 SixtyFPS），Rust 声明式 GUI 工具包；`.slint` 标记语言 AOT 编译，目标从桌面到 STM32/ESP32/RP2040（README.md:8-11）。
- 单仓分层：internal/compiler、internal/core、internal/renderers、internal/backends、internal/compiler/widgets、api/{rs,cpp,node,python}、internal/interpreter、tools/lsp。
- 运行时支持 no_std + unsafe_single_threaded 单线程（internal/core/properties.rs:442-506），并非只面向桌面。
- 5 套风格共 157 个 `.slint`（fluent/material/cosmic/cupertino 各 24、qt 23、common 20）。
- 【推演】定位约等于「QML 的静态编译版 + Rust 运行时 + 多语言绑定 + MCU 下探」，以编译期消除动态性换低资源占用。

## 1 定位与架构
- 编译链：TypeLoader → object_tree → run_passes → LLR → generator（internal/compiler/lib.rs:529-551；passes.rs:76；llr.rs:27-33）。
- 代码生成 5 种产物：C++、Rust、SlintSc 安全子集、Interpreter、Python（generator.rs:43-52）；API 层再包 Node/JS。
- 运行时核心：Property 体系、ItemTree、layout、input、textlayout、renderer、window（internal/core 目录；window.rs:96-183）。
- 窗口/渲染解耦：WindowAdapter 必须持有 Renderer（window.rs:88-96），Renderer 为 sealed trait（renderer.rs:54-416）。
- 后端选择顺序 Qt→Winit→LinuxKMS→Headless（internal/backends/selector/lib.rs:15-49,82-110）。
- 作者层：std-widgets 自身用 `.slint` 编写，编译器按 style 注入 StyleMetrics/Palette（passes.rs:80-96,141-156）。

## 2 核心数据结构
- Property<T> = handle（指针+低两位锁/绑定标志）+ UnsafeCell 值（properties.rs:988-999,659-721）。
- BindingHolder 用 vtable 擦除具体绑定：evaluate/mark_dirty/intercept_set/velocity/common_property（properties.rs:353-362,521-566）。
- 依赖关系是侵入式双链表，绑定或属性析构时自动摘链（properties.rs:143-321）。
- PropertyTracker 复用同一 BindingHolder，做脏跟踪与渲染缓存（properties.rs:1423-1520）。
- ItemTree 以 vtable+连续分配承载组件全部 item，ItemRc 为 (tree,index)，ItemWeak 可失效（item_tree.rs:44-48,335,1216）。
- 数据层：Model trait、ModelRc、VecModel，以及 Map/Filter/Sort 适配器（model.rs:175,507,880；model/adapters.rs:214,447,879）。

## 3 帧循环与失效
- 读 `get()` 惰性求值并登记依赖；写 `set()` 先给现有绑定 intercept_set 机会（properties.rs:1058-1065,1124-1150）。
- 失效沿依赖表递归传播，`was_dirty` 短路避免重复（properties.rs:947-965）。
- Window 持有两个 tracker：属性变更→update_window_properties；绘制依赖变更→adapter.request_redraw（window.rs:478-529,588-593）。
- `draw_contents` 把整次渲染作为 redraw_tracker 的求值根，同时统计是否有活动动画（window.rs:2130-2196）。
- 后端 request_redraw 用 pending 标志合帧并按显示节奏节流（winitwindowadapter.rs:2126-2135；frame_throttle.rs:52-92）。
- 输入前先推进动画时钟（window.rs:996-997），有动画时 about_to_wait 持续续帧（winit/event_loop.rs:260-268）。

## 4 渲染管线
- RendererSealed 只约定文本度量/命中/光标/字体注册/快照，不约定 draw 入口（renderer.rs:54-416；DrawOutcome:21-28）。
- ItemRenderer 定义 rectangle/border/image/text/text_input/path/shadow/blur/opacity/layer/clip 原语（item_rendering.rs:701-843）。
- PartialRenderer 三步：compute_dirty_regions 登记属性依赖→filter_item→只绘制脏项（partial_renderer.rs:1-15,427-640）。
- DirtyRegion 最多 3 个矩形，超出即合并放大；ItemCache 以 PropertyTracker + scale factor 失效（partial_renderer.rs:268-330；item_rendering.rs:35-78）。
- 四族渲染器：femtovg（OpenGL/WGPU，femtovg/lib.rs:123-166）、Skia（skia/lib.rs:715）、software（software/lib.rs:746）、anyrender/vello（anyrender/lib.rs:5-24）。
- software 支持 NewBuffer/ReusedBuffer/SwappedBuffers 三种重绘语义，并按脏区对齐输出（software/lib.rs:620-740）。

## 5 布局
- LayoutInfo{min,max,min_percent,max_percent,preferred,stretch}（layout.rs:20-73）；Constraint{min,max}（layout.rs:447-455）。
- 求解器分工：box（layout.rs:1233）、grid（1039）、flexbox（2001）；grid_layout_info 聚合约束（1100-1131）。
- 编译器把 width/min-width/max-width/horizontal-stretch 提取为绑定约束（internal/compiler/layout.rs:197-288,335-351）。
- lower_layout/default_geometry 生成 item 的 layout_info 与默认几何（passes.rs:217-224）；Repeater 行数作为额外输入参与 grid 求解（layout.rs:316-434）。
- 【推演】布局无独立脏系统：尺寸即 Property，变化走同一依赖失效链，避免双通道不一致。

## 6 文本
- 栈：parley 整形 + fontique 选字 + skrifa 取度量（textlayout/sharedparley.rs:5-74）。
- 算法：按字体覆盖切整形块→整形→Unicode 断行机会→行装箱（textlayout.rs:5-24）。
- Renderer 默认实现 text_size/content_widths/char_size/font_metrics/byte-offset 命中（renderer.rs:64-292）。
- 每帧 begin_frame 清字体解析与布局缓存（window.rs:2142-2148；textlayout/sharedparley.rs:106）。
- 软件/MCU 路径可在编译期预栅格化 glyph 与图片（compiler/lib.rs:106-112；passes.rs:335-424）。
- IME 由 WindowAdapterInternal::input_method_request 统一下发（window.rs:273,354-360；items/text.rs:1622,1682）。

## 7 输入与无障碍
- 唯一入口 Window::dispatch_event_with_result，后端只投递 InternalEvent（api.rs:657-680）。
- 指针：input.rs:1809 维护 grab 栈/hover/拖拽状态，DragMove 与 Drop 由 DropArea 协商（input.rs:1620-1840）。
- 键盘：聚焦链先 capture_key_event 再冒泡，Tab 兜底切换（window.rs:1510-1620；focus_next_item:1916）。
- 无障碍语义：AccessibleStringProperty + AccessibilityAction（含 SetValue/SetSelectionOffsets）（accessibility.rs:19-70）。
- AccessKitTree 支持初始树/脏节点增量/focus 更新，winit 经 accesskit_winit 桥接（accesskit_tree.rs:188,315-404,636；winit/accesskit.rs:29-96）。
- 【推演】命中走 item 树几何遍历，无独立空间索引；大规模重叠场景命中成本随 depth 线性。

## 8 主题/材质/视觉
- 主题不是配置项而是 `.slint` 全局：FluentPalette/FluentFontSettings（fluent/styling.slint:9-45）、MaterialPalette/Elevation（material/styling.slint:10-55）。
- 系统色/强调色：SlintInternal.color-scheme/accent-color；accentify 用 OKLCH 保持色相只换 chroma（styling.slint:34-43；graphics/color.rs:262-275）。
- 编译器按 style 把 StyleMetrics/Palette 默认值注射进控件库（passes.rs:80-96,141-156）。
- Qt 风格不自绘：NativeButton/NativeGroupBox 转发 QStyle，原生 padding 也回传（qt/button.slint:26；qt_widgets.rs:7-23,159-161）。
- 视觉原语覆盖渐变、阴影、背景模糊、Path、九宫格图片（graphics/brush.rs:27,281,361；builtin_elements.rs:2385-2417,3273）。

## 9 动画
- 动画是绑定的属性：给绑定属性 set 时被 intercept_set 拦截，改为启动/重定向动画（properties.rs:374-401,1124-1150）。
- PropertyValueAnimationData 状态机 Delaying/Animating/Done，含 delay/direction/iteration（properties_animations.rs:175-245）。
- EasingCurve 8 种 + Spring(bounce)（animations.rs:152-173）；重定向时从旧绑定读 velocity 并继承（properties_animations.rs:94-145,685-690）。
- AnimationDriver 以全局 Property<Instant> 当时钟，current_tick 读取即登记依赖（animations.rs:266-348）。
- 渲染末尾 track_active_animations 置窗口标志，后端据此续帧（window.rs:2181-2196；winit/event_loop.rs:266）。
- 跨状态过渡由编译器 lower_states 降为动画绑定（passes.rs:148；PropertyAnimation items.rs:1234）。

## 10 独特能力（可验收）
- 渲染器无关部分重绘：同一 PartialRenderer 供 femtovg/skia/software/anyrender 使用；验收=改单属性只重绘其脏区，未变 item 缓存不重算（partial_renderer.rs:427-640,925-1000）。
- 赋值即动画 + 双向绑定：验收=set 被拦截进入动画且重定向保留弹簧速度；`<=>` 两端写任一端等价（properties.rs:1124-1150；two_way_binding.rs:12-30）。
- AOT 优化：Rectangle{} 可按使用属性降为 Empty，未用属性/常量绑定被删除；验收=生成 item 类型与符号数随实际使用缩小（builtin_elements.rs:28-46；passes.rs:277,302-315）。
- 5 套风格 + 原生 Qt：验收=同一 UI 改 SLINT_STYLE 切换视觉，Qt 下按钮由 QStyle 绘制（widgets 目录；qt_widgets.rs:7）。
- 无障碍动作闭环：验收=屏读器触发 Default/SetValue/SetSelectionOffsets 后 UI 与模型同步变化（accessibility.rs:57-70；accesskit_tree.rs:253-310）。
- MCU 路径：验收=无文件系统目标用 EmbedTextures + software 渲染器启动并显示预栅格文本（compiler/lib.rs:106-112；software/lib.rs:620-740）。

## 11 对 Apex 缺口与启示（可验收）
- 缺口1 部分重绘的“脏源”仍粗：Apex presenter 已接 damage（apex-render/src/surface.rs:357-439），但 paint list 每帧整体重建（apex-runtime/src/desktop.rs:233 注释），GAP 记录 733 draw calls（docs/GAP-ANALYSIS.md:171）；启示=让绑定追踪直接产出“哪些 item 需重绘”而非场景整体 diff；验收=单属性变化时 paint_items/draw calls 不随树规模增长。
- 缺口2 主题深度：Apex 仅 11 色 token/3 档字号间距（docs/GAP-ANALYSIS.md:44），Slint 每套风格 23-24 个 `.slint` 文件含完整控件与 Palette；验收=新增控件零硬编码颜色，切主题仅替换全局 token。
- 缺口3 双向绑定与绑定级动画：Apex 全仓无属性级 two-way 实现（仅窗口注册表出现 bidirectional 字样），动画独立于 reactive（apex-runtime/src/animation.rs:137-147）；验收=提供 `link_two_way` 等价 API，赋值触发弹簧且重定向保速度。
- 缺口4 编译期 UI 优化：Apex `view!` 宏层无使用分析/常量传播/未用绑定删除（apex-macros 仅 component/style 宏，src/lib.rs:29-43）；验收=静态 view 生成代码中的常量绑定被折叠、未用属性不进入产物。
- 缺口5 无障碍动作矩阵：Apex 已有 AccessKit 树，但可对照 Slint 补齐 SetValue/SetSelectionOffsets 等动作回调（accessibility.rs:57-70）；验收=屏读器改值/选文本能改变业务模型。

## 12 证据与已读文件
- 编译：compiler/lib.rs:529-551；passes.rs:76-424；llr.rs:27-33；generator.rs:43-52；builtin_elements.rs:28-46,497-521（73 个 element、49 个 item）。
- 属性/动画：properties.rs:143-1508；properties_animations.rs:89-245；two_way_binding.rs:12-100；animations.rs:152-348。
- 帧/渲染：window.rs:96-183,478-593,996-997,1510-1620,2130-2196；renderer.rs:54-416；partial_renderer.rs:1-15,268-330,427-1000。
- 布局/文本/输入/无障碍：layout.rs:20-73,1039-1231；textlayout.rs:5-24；sharedparley.rs:5-106；input.rs:1620-1840；accessibility.rs；accesskit_tree.rs；winit/accesskit.rs。
- 渲染器/后端/风格：femtovg/lib.rs:123-166；skia/lib.rs:715；software/lib.rs:620-760；anyrender/lib.rs:5-24；qt_widgets.rs:7-23；widgets/{fluent,material,cosmic,cupertino,qt}。
- 已读：48 个 Slint 文件（全文或核心段）+ 3 篇 Apex 文档（README.md、docs/APEX.md、docs/GAP-ANALYSIS.md）+ Apex 源码定点 grep；未构建、未跑测试。
- 全文【推演】仅用于无直接行号支撑的跨文件结论；其余均可按上方 `文件:行` 复核。

---

# 11. cpui

## 0 快照
- CPUI 0.1.x（0.1.2）：Rust 1.89+ 原生桌面 UI，纯 CPU 光栅、无 GPU 上下文；800×600 空闲 27MB、hello 2.0MB/100ms（rea/cpui/README.md:17,21,33）。
- 两 crate 分层：cpui 管帧模型/布局/控件/输入/主题/无障碍；cpui-render 用 swash 栅格字形并在 CPU 合成，Apple 走 IOSurface，其它 softbuffer（rea/cpui/docs/design.md:88-94；rea/cpui/crates/cpui-render/src/lib.rs:1-5）。
- 立即模式每帧重述 UI；节点输出与上帧比较只绘差异；空闲零帧、稳定帧零分配（rea/cpui/docs/design.md:52-64）。
- 40+ 控件；双主题 + 五灰阶；macOS/Windows/Linux Verified，iOS/Android Experimental（rea/cpui/README.md:36-37,127-134）。

## 1 定位与架构
- 目标排序 低占用>速度>人体工学>多平台>现代外观；非目标 GPU 后端/保留式状态管理/浏览器（rea/cpui/docs/design.md:13-31）。
- 帧管线固定：build 树→layout_widths→wrap_texts→layout_heights→after_layout→declare hints/damage→renderer.draw→paint 前序绘制（rea/cpui/crates/cpui/src/context.rs:641-733；rea/cpui/crates/cpui/src/paint.rs:12-21）。
- Renderer 拥有 Target/FontSystem/StrokeCache/Region history；可离屏（Snapshot）或窗口，字体可跨窗口共享（rea/cpui/crates/cpui-render/src/renderer.rs:22-60,62-87,452-509）。
- 立即结果/延迟布局：clicked() 原地返回，命中使用上帧 rect，本帧布局在 UI 描述完后计算（rea/cpui/docs/design.md:52-54）。
- 一帧最多 4 个 build pass，直到 settle/relayout/hover/AT 请求收敛（rea/cpui/crates/cpui/src/context.rs:41,648-661,735-737）。

## 2 核心数据结构
- Region 固定 3 个 IRect，重叠即合并；满 3 个后并入“面积增长最小”的矩形，故有界且零分配（rea/cpui/crates/cpui-render/src/region.rs:9-49）。
- Generations<K,V> 双代缓存：new/old，cap 软限、4×cap 硬限帧内轮转；旧代命中提升回新代（rea/cpui/crates/cpui-render/src/cache.rs:75-147）。
- StrokeCache 把图标笔迹按 1/64px、1/4096rad 量化，512KB/代、单 mask≤64×64，命中直接贴覆盖率图（rea/cpui/crates/cpui-render/src/cache.rs:150-244）。
- Renderer 字段即帧状态：damage、history[4]、cover、base、wallpaper、pending、stale（rea/cpui/crates/cpui-render/src/renderer.rs:22-60,299-307）。
- Style 是可 Copy 的 29 字段值类型：Sizing/Direction/Align/Edges/Shadow/ring/opacity/grid/offset（rea/cpui/crates/cpui/src/style.rs:291-353）。
- Theme 为 27 个语义色 + 尺寸全 Copy 结构；Id(u64) 由父 Id 与 (kind,同级序号) 或 key 做 FxHash（rea/cpui/crates/cpui/src/theme.rs:25-112；rea/cpui/crates/cpui/src/id.rs:17-32；rea/cpui/crates/cpui/src/ui.rs:1027-1043）。

## 3 帧循环与失效
- 事件循环 Wait 为空闲；动画期间由 DisplayLink/定时器唤醒，RedrawRequested 才出帧（rea/cpui/crates/cpui/src/app/runner.rs:363-375；rea/cpui/crates/cpui/src/app/view.rs:417-422）。
- Context::draw 先 begin 处理输入与 dt，再多 pass rebuild；结束后 declare_hints/declare_damage，再次 renderer.draw（rea/cpui/crates/cpui/src/context.rs:641-708）。
- 损伤来自逐节点 paint rect+内容 hash 对比；哈希变化时新旧矩形都申报，全无变化申报 0 面积（rea/cpui/crates/cpui/src/context/damage.rs:70-103,105-159）。
- Renderer 按目标缓冲 age 合并最近 history；未知/过期缓冲全绘；损伤面积≥60% 升级整帧（rea/cpui/crates/cpui-render/src/renderer.rs:814-823）。
- 跳过条件 retained && damage 面积 0 && !stale；背景/缩放/尺寸变化置 stale（rea/cpui/crates/cpui-render/src/renderer.rs:565-571,645-663,757-768）。
- 成功后 history 轮转并清 stale；Apple 最多 3 张 IOSurface 轮转，全忙可等 4ms 或跳过该帧（rea/cpui/crates/cpui-render/src/renderer.rs:904-927；rea/cpui/crates/cpui-render/src/present/apple.rs:30-33,295-321）。

## 4 渲染管线
- 坐标为逻辑像素×scale；颜色 0xAARRGGBB 非预乘 sRGB；覆盖率 gamma 表暗底 1.25、亮底 1.1（rea/cpui/crates/cpui-render/src/lib.rs:1-5；rea/cpui/crates/cpui-render/src/renderer.rs:348-360）。
- 绘制顺序：base 大块不透明底→按 layer 前序；浮层独立 layer，clip/opacity 继承，整棵不可见子树直接跳过（rea/cpui/crates/cpui/src/paint.rs:12-53；rea/cpui/crates/cpui/src/context.rs:879-916）。
- decorate 先填边框色再按宽度内缩填背景，一次抗锯齿；阴影先擦覆盖区，半透明 ring 用单条描边避免接缝（rea/cpui/crates/cpui/src/paint.rs:274-317）。
- 脏矩形≥2^21 物理像素时按行带并行，最多 4 线程、每带≥2^20 像素；小帧单线程（rea/cpui/crates/cpui-render/src/renderer.rs:305-306,787-791,829-833；rea/cpui/crates/cpui-render/src/parallel.rs:10-14）。
- 呈现：Apple IOSurface 三缓冲 + purgeable，其它 softbuffer 2s 空闲释放；均经 present::Presenter 抽象（rea/cpui/crates/cpui-render/src/present/apple.rs:220-291,324-341；rea/cpui/crates/cpui-render/src/present/soft.rs:24,126-132）。

## 5 布局
- 布局树是扁平 Vec<Node>，open/close 栈建父子链；Node 存 style/content/rect/scroll/extent/shrink/min_content/float/pin/baseline（rea/cpui/crates/cpui/src/layout.rs:97-126,138-220）。
- 两阶段：宽度自底向上 fit+grow；文本回写换行后，高度 fit+grow+place，避免高度依赖未定宽（rea/cpui/crates/cpui/src/layout.rs:286-298；rea/cpui/crates/cpui/src/context.rs:725-729）。
- Sizing 支持 Fit/Grow(w)/Fixed/Percent；Grow 受 min/max 冻结后重分配，剩余空间按权重（rea/cpui/crates/cpui/src/style.rs:72-103；rea/cpui/crates/cpui/src/layout.rs:403-532）。
- 行可 wrap，支持按首文本基线对齐；grid 等宽列与 col_span；float 贴锚点并避窗口边（rea/cpui/crates/cpui/src/layout.rs:319-347,608-625,944-945）。
- 可收缩文本按 layout_priority 低者先削，最小到不可断单元/省略号；row 默认 cross=Center（rea/cpui/crates/cpui/src/layout.rs:222-228,556-597；rea/cpui/crates/cpui/src/style.rs:391-408）。

## 6 文本
- 简单 LTR 逐字符直排；复杂文本（拉丁连字/Arabic/Indic/Thai/bidi）走 swash ShapeContext + unicode-bidi（rea/cpui/crates/cpui-render/src/text/line.rs:1-16,71-96,414-589）。
- 词级整形缓存 2MB/词≤256B；行缓存 512 条、硬限 2048；ASCII 可走无整形快路径（rea/cpui/crates/cpui-render/src/text/line.rs:182-186,337-340,554-589,666）。
- 字形缓存 2MB/代、按帧轮转；advance 64K 条；metrics 64、emoji 序列 1024；hinting 仅非 Apple 默认开（rea/cpui/crates/cpui-render/src/text/glyphs.rs:28-31,62-63,99-103,145-160）。
- 支持 CJK 标点挤压、emoji 组合序列、可变字重轴/缺重加粗描边、斜体合成，并用 cap_height 居中基线（rea/cpui/crates/cpui-render/src/text/line.rs:26,869-949；rea/cpui/crates/cpui-render/src/text/glyphs.rs:127-143,583-610；rea/cpui/crates/cpui/src/paint.rs:526-544）。
- IME preedit 与正文拼接后再整形（bidi/连写正确），候选段画 2px 下划线、光标 1.5px（rea/cpui/crates/cpui/src/paint.rs:216-247）。

## 7 输入与无障碍
- Input 统一指针/滚轮/键盘 Shift/Cmd/快捷键/文本/preedit/拖放/文件对话框；KeySet 位图判断编辑键（rea/cpui/crates/cpui/src/input.rs:598-642,119-167）。
- 命中用上一帧 rect 建 hits；press+release 同帧先 release；惯性滚动、长按/触摸选择在同一 begin 阶段推进（rea/cpui/crates/cpui/src/context.rs:811-839,942-949）。
- 焦点环统一 3px 随圆角，按 focus_ring(t) 渐入；控件高度/行高/密度由主题 token 驱动（rea/cpui/crates/cpui/src/style.rs:1396-1422；rea/cpui/crates/cpui/src/theme.rs:99-107）。
- AccessKit 节点记录 role/label/value/placeholder/description/toggled/selected/numeric/live/set 位置；仅 AT 活跃时生成 TreeUpdate（rea/cpui/crates/cpui/src/access.rs:1-3,19-59,161；rea/cpui/crates/cpui/src/app/view.rs:320-322）。
- AT 动作入队后在同帧追加 build pass 应用；被省略号裁掉的链接不进入语义树（rea/cpui/crates/cpui/src/access.rs:129-134,377-427；rea/cpui/crates/cpui/src/context.rs:648-659）。

## 8 主题/材质/视觉
- 27 个语义色按角色成对（x/x_foreground），亮暗两套；五套 Tailwind 灰阶 Neutral/Stone/Zinc/Gray/Slate（rea/cpui/crates/cpui/src/theme.rs:42-80,551-610）。
- 默认 4/6/10 圆角、24/32/40 控制高、28 行高、8 间距、0.12s motion、0.5 禁用透明（rea/cpui/crates/cpui/src/theme.rs:238-247）。
- with_accent 自动派生 hover/active/前景黑白/ring/selection；with_font_size 等比字体并取偶高；compact 降密度（rea/cpui/crates/cpui/src/theme.rs:374-408,430-446,484-494）。
- WCAG 工具：contrast + readable 把文本向 4.5:1 混合；主题切换按 2×motion 做颜色渐变（rea/cpui/crates/cpui/src/theme.rs:518-536；rea/cpui/crates/cpui/src/context/settings.rs:191-205）。
- 视觉全部程序化：阴影=blur+offset+alpha，ring 随圆角外扩，边框内缩填充；无位图材质（rea/cpui/crates/cpui/src/style.rs:253-261,1396-1400；rea/cpui/crates/cpui/src/paint.rs:274-348）。

## 9 动画
- Motion{seconds,easing} 链式 API；预设 Linear/EaseIn/EaseOut/EaseInOut 为二次曲线，CubicBezier 用 Newton 8 次+二分 32 次解 x→t（rea/cpui/crates/cpui/src/motion.rs:15-129,146-230）。
- 每个 (Id,slot) 一个 Transition{from,to,progress,shown}；目标变化从当前显示值重新起跑，中途反向不跳变（rea/cpui/crates/cpui/src/context.rs:1148-1193）。
- dt 动画中最多 1/15s，空闲后首帧按 1/60s 起步；theme.motion=0 时所有过渡瞬时完成（rea/cpui/crates/cpui/src/context.rs:766-774,1066-1071）。
- 公开入口 ui.animate(key,target) / animate_with(key,target,Motion)，key 作用域在父容器；动画中自动 repaint 续帧（rea/cpui/crates/cpui/src/ui.rs:922-950；rea/cpui/crates/cpui/src/context.rs:1079-1083）。

## 10 独特能力（可验收）
- 纯 CPU 低占用：macOS 800×600 空闲 27MB、5s 0 帧且 CPU≤30ms、hello 2.0MB/100ms；验收=按 performance.md 预算跑 cpui-bench，空闲 `CPUI_TRACE=1` 无帧日志（rea/cpui/docs/performance.md:34-39,117-119）。
- 有界损伤闭环：3 矩形合并+节点输出 hash+多缓冲 age 追补；验收=只改一个按钮颜色时只重绘 1–3 个矩形，滚动 10 万行 p95≈0.19ms（rea/cpui/crates/cpui-render/src/region.rs:28-49；rea/cpui/crates/cpui/src/context/damage.rs:70-103；rea/cpui/docs/performance.md:23）。
- 稳定帧零分配：build/layout/paint 全复用 Context 缓冲；验收=用计数 allocator 在稳定 UI 上连续 1000 帧堆分配为 0（rea/cpui/docs/design.md:62-64；rea/cpui/crates/cpui/src/context.rs:1,842-877）。
- 缓存预算化：字形 2MB/代、笔迹 mask 512KB/代、行 512 条；验收=同文本重复绘制不新增栅格，缓存超限按代淘汰且内存上限可断言（rea/cpui/crates/cpui-render/src/text/glyphs.rs:28；rea/cpui/crates/cpui-render/src/cache.rs:150-160,186）。
- 空闲缓冲归还：IOSurface 空闲可 purgeable，遮挡/最小化/失焦停绘；验收=窗口静止 5s 帧数=0，内存回到约 27MB（rea/cpui/crates/cpui-render/src/present/apple.rs:324-370；rea/cpui/crates/cpui-render/src/renderer.rs:665-711）。
- 主题切换与无障碍同帧收敛：换主题当前帧重建并颜色渐变，AT 请求追加 pass；验收=切主题无闪帧，VoiceOver 动作在 1 帧内反映（rea/cpui/crates/cpui/src/context/settings.rs:174-205；rea/cpui/crates/cpui/src/context.rs:648-659）。

## 11 对 Apex 缺口与启示（可验收）
- 缺口1 损伤区重绘接入（Apex P0，当前“实现未接”）：CPUI 的 hash→Region→buffer-age 三段链可作验收蓝本；【推演】Apex 已有 16×16 DamageTracker 但需贯通场景→呈现；验收=单属性变化只提交 1–3 矩形且空闲 0 帧（docs/GAP-ANALYSIS.md:375；rea/cpui/crates/cpui/src/context/damage.rs:70-103；rea/cpui/crates/cpui-render/src/renderer.rs:814-823）。
- 缺口2 视口裁剪 cull（Apex P0，❌）：CPUI 在 paint 层用 clip 交集+透明/裁剪子树整跳；验收=10 万行列表仅绘制可见行，屏外子树 paint 调用为 0（docs/GAP-ANALYSIS.md:374；rea/cpui/crates/cpui/src/paint.rs:35-43）。
- 缺口3 稳定帧零分配（Apex P1，❌）：CPUI 复用 tree/elements/strings/hits 等缓冲；【推演】Apex 保留式场景更易做到；验收=稳态 1000 帧分配字节数为 0，掉帧/重建场景有回归门禁（docs/GAP-ANALYSIS.md:376；rea/cpui/docs/design.md:62-64；rea/cpui/crates/cpui/src/context.rs:842-877）。
- 缺口4 主题/焦点/动效 token 深度（Apex P0/P1）：CPUI 有 27 语义色、3px ring、控制高/行高/密度、Motion 预设；验收=所有可聚焦控件统一 3px 环，theme.motion=0 全关，正文对比≥4.5（docs/GAP-ANALYSIS.md:389-394；rea/cpui/crates/cpui/src/theme.rs:518-536；rea/cpui/crates/cpui/src/style.rs:1396-1422）。
- 缺口5 CPU 多线程光栅/原生 CPU 呈现（Apex P2，❌）：CPUI 行带并行+I/OSurface purgeable/softbuffer 释放；验收=无 GPU 可开 800×600 交互窗，空闲≤30MB、整帧≤0.25ms（docs/GAP-ANALYSIS.md:383；rea/cpui/crates/cpui-render/src/parallel.rs:10-14；rea/cpui/docs/performance.md:21,34）。
- 缺口6 无障碍闭环（Apex VoiceOver walk 未完成）：CPUI 的 AT 激活门控+动作回环+隐藏节点过滤可照搬；验收=VoiceOver 能读按钮/输入/列表 size/pos，激活后 UI 更新在 1–2 帧内（docs/IMPLEMENTATION.md:1954；rea/cpui/crates/cpui/src/access.rs:129-134,377-427；rea/cpui/crates/cpui/src/app/view.rs:320-322）。

## 12 证据与已读文件
- 文档：rea/cpui/README.md:21-39,125-134；rea/cpui/docs/design.md:13-94；rea/cpui/docs/performance.md:18-119；rea/cpui/docs/theming.md:12-386。
- 渲染：rea/cpui/crates/cpui-render/src/{lib,region,cache,renderer,parallel,present}.rs；present/{apple,soft}.rs；draw/frame.rs:640-760；text/{line,glyphs}.rs。
- 框架：rea/cpui/crates/cpui/src/{theme,style,id,motion,paint,layout,context,access,input,ui}.rs；context/{damage,settings}.rs；app/{view,runner}.rs。
- Apex 对照：docs/GAP-ANALYSIS.md:368-395,538-545,599；docs/IMPLEMENTATION.md:1954；docs/APEX.md:243-269。
- 已读 29 个 cpui 文件（全文或核心段）+ 4 篇 Apex 文档；未构建、未跑测试；仅 Write 本分片，未改仓库；【推演】仅用于 Apex 对照与跨文件判断。

---

# 12. floem

## 0. 快照
- 仓库 `rea/floem` @ `1351ffb`（2026-09-23），workspace 0.2.0；主 crate + `reactive` + `renderer` + `vello/vger/skia/tiny_skia` + `editor-core`，`src`、`reactive/src`、`renderer/src` 合计约 77,165 行（`find ... | wc -l`）。
- 定位：桌面优先的保留式视图树 + 细粒度信号；README 主打一次构建、Taffy、动画/过渡、虚拟列表、多后端、检视器（`README.md:45-56`）。
- 依赖：taffy 0.9.2（含 grid）、parley 0.7、understory（box tree/focus/virtual list）、peniko（`Cargo.toml:47-121`）。
- 无 OS 无障碍：全仓 grep 无 accesskit；只有焦点策略（`src/box_tree.rs:70-89`）和“用于无障碍”的注释（`src/style/components.rs:855`）。

## 1. 定位与架构
- 自述循环 event→update→layout→paint（`src/paint/renderer.rs:5-31`）：事件经 GlobalEventCx 路由，反应式 effect 写更新消息，窗口集中处理。
- 三棵树：View 树（逻辑 ViewId）→ Taffy 布局树 → BoxTree（空间/裁剪/z 序，ElementId）（`src/box_tree.rs:9-45`、`src/view/storage.rs:66-84`）。
- 主 crate 经 `floem_reactive` / `floem_renderer` 解耦；后端在 `Renderer` 枚举中选 Vello/Vger/Skia/TinySkia（`src/paint/renderer.rs:66-74`、`:199-208`）。
- 【推演】这是“保留式 + 信号驱动”的折中：视图对象不重建，但每帧按脏标记重跑 style/layout/paint，而非 React 式全树 diff。

## 2. 核心数据结构
- `ViewId` 是 slotmap key（`src/view/id.rs:94-101`）；thread_local `ViewStorage` 用 SecondaryMap 存 views/children/parent/states/overlays（`src/view/storage.rs:9-10, 66-84`）。
- `ViewState` 持有样式栈、combined/computed style、layout_props、animations 栈、taffy layout_id（`src/view/state.rs:321-360`，动画栈 `:334`）。
- `BoxTree` = understory Tree + `FxHashMap<NodeId, ElementMeta>`；`ElementId=(NodeId, ViewId, is_view)`，一个 View 可拥有多个矩形（`src/box_tree.rs:46-62, 185-191`）。
- `Style` 为 `Rc<FxHashMap<StyleKey, Rc<dyn Any>>>` + merge_id + 选择器位图（`src/style/mod.rs:861-888`）；信号分 Sync(Mutex)/Local(TrackedRefCell)（`reactive/src/signal.rs:224-230, 451-470`）。
- `Scope` 是信号/effect 生命周期树（`reactive/src/scope.rs:22-64, 335-339`）；信号订阅者是 `Mutex<HashSet<EffectId>>`（`reactive/src/signal.rs:643-649`）。

## 3. 帧循环与失效
- 更新消息两队列：`CENTRAL_UPDATE_MESSAGES` 按 root ViewId 分派到 `UPDATE_MESSAGES`（`src/message.rs:19-30`）；`request_all` 同时请求 style/layout/box-tree-commit/paint（`src/view/id.rs:838-846`）。
- 窗口处理：style 循环至无 dirty（处理继承属性下传）→ layout → box tree 本地同步 → commit（`src/window/handle.rs:593-626, 628-641, 659-767`）。
- 预算：每轮更新 4ms、最多 32 次迭代（`src/app/handle.rs:56`、`src/window/handle.rs:943-1009`）；剩余工作靠下一次 proxy wake 继续（`src/app/handle.rs:230-243`）。
- 绘制触发：`request_paint` 后 `window.request_redraw()`，按显示器刷新率算最小帧间隔（`src/app/handle.rs:686-695, 719-727`）；动画窗口用 `ControlFlow::WaitUntil` 排下一帧（`:736-763`）。
- 跨线程信号进入 SYNC_RUNTIME，UI 线程 `Runtime::drain_pending_work` 唤醒并请求更新（`src/app/mod.rs:326-330`、`reactive/src/runtime.rs:192-211`）；遮挡窗口动画 timer 100ms 休眠（`src/app/handle.rs:806-815`）。

## 4. 渲染管线
- 每帧 begin(capture)→背景 fill→按 BoxTree 显式栈遍历（z 序、隐藏/零面积剔除、drag overlay 最后）→finish（`src/window/handle.rs:813-849`、`src/paint/mod.rs:146-273`）。
- 每个 ElementId 建独立 PaintCx，携带 world_transform、local bounds、clip；先 bg/border，再 clip，再 `view.paint`，post 阶段 outline（`src/paint/mod.rs:276-337`）。
- `Renderer` trait 统一 begin/set_transform/clip/stroke/fill/push_layer/pop_layer/draw_glyphs/draw_svg/draw_img/finish（`renderer/src/lib.rs:103-207`）；Vello 用 layer 模拟 clip（`src/paint/mod.rs:339-350`）。
- 后端自管缓存：Vello 按内容 hash 缓存 SVG scene（`vello/src/lib.rs:36-44`）；TinySkia 字形缓存键含 font blob/glyph/字号/4 档子像素 bin（`tiny_skia/src/lib.rs:50-58`）。
- 损伤区只用于 hover/hit-test 刷新，不用于局部重绘：commit 产出 dirty_rects 后仅检查 pointer 命中（`src/window/state.rs:1004-1029`），paint 仍全量遍历；【推演】Apex 做真 damage 可反超。

## 5. 布局
- Taffy 0.9.2 Flex/Grid；根节点强制 size_full，按 root_size/user_scale 计算（`src/window/state.rs:753-790`）；Custom measure/finalize 节点上下文（`src/view/storage.rs:47-53`）。
- 样式→布局仅在该 view 的 taffy_style 改变时 set_style 并置 needs_layout（`src/style/cx.rs:568-587`）；LayoutProps 从 computed_style 提取（`:458-468`）。
- 布局后全树写 local bounds/clip/transform，再 commit 两次解析 overlay/fixed 世界坐标并产 damage（`src/window/state.rs:855-872, 1004-1014`）。
- Scroll 不触发布局：只改 child_translation 并单 view 更新 box tree（`src/views/scroll.rs:715-734`）；VirtualStack 用 before/after 两个 Taffy spacer 撑总高度（`src/views/virtual_stack.rs:186-237, 511-518`）。
- 响应式断点 Xs..Xxl 与精确窗口宽进入 style cache key（`src/style/cache.rs:52-70`、`src/layout/responsive.rs:19-73`）。

## 6. 文本
- Parley 0.7 + fontique/swash；全局 `FONT_CONTEXT` Mutex + 线程局部 `LAYOUT_CONTEXT`（`src/text/layout.rs:29-34`）。
- `TextLayout` 自持文本/换行/对齐/选区几何缓存，提供 hit_test、cursor_point、visual_line_*（`src/text/layout.rs:154-160, 199, 505-560, 729-782`）。
- 测量走 Taffy measure/finalize：measure 按可用宽度算 overflow 尺寸，finalize 用 content_box 宽二次排版（`src/text/layout_state.rs:340-390`）；Label 挂 text 子节点（`src/views/label.rs:371-382`）。
- 溢出策略 Wrap / NoWrap(Clip|Ellipsis) 为样式，可继承（`src/style/mod.rs:2026, 3438-3449`）；绘制逐 visual line 的 glyph run 调 renderer（`src/text/layout.rs:782-809`）。
- 无通用下划线/删除线装饰，仅 IME 预编辑下划线（`src/views/editor/mod.rs:84`）；【推演】富文本装饰需自建 span 装饰层。

## 7. 输入与无障碍
- Hit test 查 BoxTree visual stack（visible+pickable），2 条缓存，布局/树变更时 clear（`src/event/path.rs:100-155`）；事件按 capture→target→bubble（`src/event/README.md:62-75`、`src/event/dispatch.rs:358-476`）。
- 键盘先走 focus path，未消费再全局；Tab/Shift+Tab 线性遍历，Alt+方向键空间导航，Enter/Space 合成 Click（`src/event/dispatch.rs:1164-1166, 1536-1553`、`src/event/README.md:154-169`）。
- 焦点资格来自 style Focusable 与 BoxTree FocusNavMeta（focusable/keyboard_navigable/order/group/autofocus）（`src/box_tree.rs:70-89`）；style pass 写 PICKABLE/VISIBLE 与焦点元数据（`src/style/cx.rs:592-637`）。
- 指针捕获按 W3C Pointer Events：pending→active、Got/Lost、touch 隐式捕获、PointerUp 自动释放（`src/event/README.md:130-152`）；`is_active` 综合 capture/click/focus（`src/window/state.rs:411-415`）。
- 无 OS 无障碍树：只有自绘焦点与键盘策略（`src/box_tree.rs:69-89`）；Apex 已有 accesskit，对齐时不应回退。

## 8. 主题/材质/视觉
- `DesignSystem` 仅 11 个语义字段（bg/text/primary/status/padding/radius/font_size）+ light/dark（`src/style/theme.rs:110-146`）；`ThemeExpr` 经样式上下文做 `with_theme` 局部覆盖（`:382-471`）。
- 主题切换经 `ThemeChanged` 广播到所有窗口（`src/app/handle.rs:220-226`）；窗口级 theme override 与默认主题（`src/window/mod.rs:46-48, 211-225`）。
- 视觉能力：圆角背景、四边独立 border、outline、box-shadow（fill+blur）；无应用内 Backdrop/材质层，仅 Windows system backdrop 与 macOS 标题栏透明（`src/view/mod.rs:1174-1220`、`src/app/handle.rs:537, 550`）。
- 【推演】令牌深度弱于 Apex 的 Fluent 目标；可借鉴的是“设计系统→上下文值→样式解析”的闭环，而非令牌数量。

## 9. 动画
- 关键帧 0-100；稀疏属性缓存 `PropCache` 记录每个 prop 的 frame 列表，支持部分属性独立插值（`src/animate/mod.rs:158-195`）。
- 状态机 Idle/PassInProgress/PassFinished/ExtMode/Completed，支持 delay/repeat/auto_reverse/reverse_once（`src/animate/mod.rs:288-317, 816-921`）。
- 弹簧 overshoot：本地进度 >0.97 且 easing 未 finished 时进入 ExtMode，可超过 duration 直至收敛（`:1130-1140`）；`on_visual_complete` 与 `on_complete` 分离（`:380-387, 848-894`）。
- 每帧 `animate_into` 把插值折叠进 combined_style，再作为 computed_style 驱动布局/绘制（`src/view/state.rs:555-600`、`src/animate/mod.rs:1075-1148`）。
- 过渡是另一条路径：`TransitionState` 按 before/after/Instant 插值，prop extractor 在 style pass 步进并再次 schedule_style（`src/style/transition.rs:34-100`、`src/style/cx.rs:458-494`）。
- 视图转场：`view_transition()` 设 keyframe 0/100=computed 且 run_on_create/remove（`src/animate/mod.rs:427-433`）；display:none 时子树反向播放并等待完成计数（`src/style/cx.rs:812-885`）。

## 10. 独特能力（可验收）
- 一次构建 + 作用域化反应式子树：`derived_children` 换子树、`keyed_children` 键控 diff、每子 scope 随移除 dispose（`src/view/mod.rs:256-295, 428-508`）；验收：万次叶信号更新不重建兄弟，删除后 effect 计数归零。
- 多矩形空间树：一个 View 多个 ElementId，scroll=内容+双滚动条，事件按 ElementId→ViewId 路由（`src/box_tree.rs:9-45`）；验收：三矩形各自命中但同一 handler。
- 样式缓存 + 原因位图：Chromium 风格 MatchedPropertiesCache（256 桶×4）（`src/style/cache.rs:39-70, 291-335`），StyleReasonFlags 区分 SELECTOR/ANIMATION/TRANSITION/TARGET/INHERITED（`src/style/recalc.rs:23-69`）；验收：hover 只重算声明 :hover 的 view，命中率可观测。
- 虚拟栈三档 extent：Fixed / 逐项 Fn 前缀和 / 首项实测 Assume，spacer 撑总高（`src/views/virtual_stack.rs:37-42, 357-425, 511-518`）；验收：100 万行变高列表滚动条比例正确、挂载数 O(视口)。
- 可替换后端 + 检视器 + headless：Renderer trait 与 TinySkia 兜底（`renderer/src/lib.rs:103-207`、`src/paint/renderer.rs:98-101, 199-208`）；Capture/Profile（`src/inspector/mod.rs:500-583`）；HeadlessHarness 合成指针（`src/headless.rs:95-244`）；验收：`FLOEM_FORCE_TINY_SKIA=1` 可渲染，headless 断言布局/绘制顺序。

## 11. 对 Apex 的缺口与启示（可验收）
- 缺口1 视图级失效 + 增量布局：Apex 自列 G3/G4 验收为“单一信号只重建脏子树”“标签变化不触发整树 Taffy”（`docs/GAP-ANALYSIS.md:973-974`，现状 `:381-382`）；floem 的 request_all→StyleReason/taffy node 粒度 + 4ms 预算（`src/view/id.rs:838-890`、`src/window/handle.rs:943-1009`）是直接蓝图；验收：叶信号变更只触发本 view style、祖先链 layout、本节点 paint，布局耗时随脏节点数而非全树增长。
- 缺口2 帧调度纪律：Apex 记录 pacer 每帧推进两次、实测 12.9 FPS（`docs/GAP-ANALYSIS.md:35`，G5 `:975`）；floem 以显示器刷新率为最小帧间隔、AnimationFrame 驱动 `WaitUntil`、遮挡窗口动画 timer 休眠（`src/app/handle.rs:686-763, 806-815`）；验收：180Hz 屏稳定 ≤刷新率、无重复推进、遮挡时 0 动画唤醒。
- 缺口3 动画/样式/布局统一与视图转场：Apex 列动画表达力 Top4、CSS keyframes 未接入运行时（`docs/GAP-ANALYSIS.md:55, 91, 494`，G8 `:978`）；floem 的 animate_into 折叠 computed_style + transition extractor + run_on_create/remove 等待退出（`src/animate/mod.rs:1075-1148`、`src/style/cx.rs:812-885`）可整体移植；验收：width/background 关键帧同时驱动布局与绘制；路由切页先播退出动画、on_visual_complete 后才隐藏旧视图。
- 启示：先做“每 View 的 style/layout/box-tree/paint 四类脏标记 + 样式结果缓存”，再把动画输出接进样式解析，最后接 CSS 引擎；否则 keyframes 解析正确也无处落地【推演】。
- 反向保留：Apex 已有 accesskit、CPU 回退与 damage 通道（`docs/GAP-ANALYSIS.md:108`），floem 反而缺 accesskit；对齐 floem 时不要删这三项【推演】。

## 12. 证据与已读文件
- 主链路：`src/lib.rs`、`src/app/mod.rs`、`src/app/handle.rs`、`src/window/handle.rs`、`src/window/state.rs`、`src/view/{mod,id,storage,state}.rs`、`src/message.rs`、`src/box_tree.rs`。
- 样式/动画：`src/style/{mod,cache,recalc,cx,transition,theme,components}.rs`、`src/animate/mod.rs`。
- 布局/绘制/文本/输入：`src/layout/{mod,responsive}.rs`、`src/paint/{mod,renderer}.rs`、`src/text/{mod,layout,layout_state}.rs`、`src/views/{virtual_stack,scroll,label}.rs`、`src/event/{path,dispatch}.rs`、`src/event/README.md`。
- 渲染底座：`renderer/src/{lib,text/mod,gpu_resources}.rs`、`vello/src/lib.rs`、`tiny_skia/src/lib.rs`、`Cargo.toml`。
- 其他：`README.md`、`src/inspector/{mod,profiler}.rs`、`src/headless.rs`、`src/views/localization.rs`、`editor-core/Cargo.toml`；共 48 个 floem 文件（含局部精读）。方法：rg 定位 + 分段 Read；未构建/测试，未修改仓库。

---

# 13. zed / gpui

> 快照：Apex 工作树 `rea/zed`（2026-12-06）。项目很大，本轮只做模块级抽样：精读 6 个核心面（Scene、Entity 通知、Window 帧循环、Metal/Atlas、文本、输入+a11y）；Linux/Windows/web 后端与 elements 全量未逐行。

## 0. 快照

- 规模：`crates/gpui/src` 实测 102,717 行；`scene/platform/window/app/element/style` 六文件合计 24,587 行；`gpui_apple`+`gpui_wgpu` 合计 12,090 行。
- 定位：Rust 混合即时+保留 UI 框架（`crates/gpui/README.md:1`）；保留的是 Entity 与元素状态，每帧重建的是 Element 树与 Scene。
- 后端：macOS/iOS 走 Metal（`gpui_apple/src/metal_renderer.rs:457`），Linux/Windows/Web 走 wgpu（`gpui_wgpu/src/wgpu_renderer.rs:1089`），选择逻辑在 `gpui_platform/src/gpui_platform.rs:62-80`。
- 入口：`Element`（`gpui/src/element.rs:53`）、`Render`（`element.rs:173`）、`Entity`（`app/entity_map.rs:515`）、`Window::draw`（`window.rs:4105`）。

## 1. 定位与架构

- 分层：gpui 核心（App/Window/Entity/Element/Scene/Platform trait）→ gpui_platform 选后端 → gpui_apple(Metal)/gpui_wgpu；各 OS 窗口输入在 gpui_macos|linux|windows|ios|web。控件与主题在 `ui`、`theme`（`theme/src/theme.rs:237`），不在 gpui。
- 三个寄存器：Entity 存跨视图状态；View = Entity + `Render`（`element.rs:173`）；Element 是每帧构建的瞬态树（`element.rs:53`）。
- 平台抽象只收 Scene：`PlatformWindow::draw(&Scene)`（`platform.rs:1417`），另有 `sprite_atlas()` 与 `PlatformTextSystem`（`platform.rs:1642`）；渲染器不依赖 App。
- 渲染后端不共享实现：Metal 用 objc2 直连 CAMetalLayer（`metal_renderer.rs:1-40`），wgpu 后端自有 `shaders.wgsl`，仅共享 `Scene`/`PrimitiveBatch` 数据。
- 窗口根：`draw_roots` 取 root element → request_layout → stretch 到视口 → prepaint → paint（`window.rs:4370-4410`），最后 `platform_window.draw(&scene)`（`window.rs:4303-4310`）。

## 2. 核心数据结构

- `Scene` 按图元类型分列 Vec：shadows/quads/paths/underlines/三种 sprites/surfaces/native_views，另存 paint_operations 与 layers（`scene.rs:53-71`）；Layer 记 ranges/bounds/max_kind/has_native_view（`scene.rs:41-50`），排序键 DrawOrder 贯穿所有图元列（`scene.rs:306-333`）。
- `Primitive` 9 变体与 `PrimitiveBatch` 9 类一一对应（`scene.rs:493`、`scene.rs:806`）；Quad/Underline/Shadow 为 `repr(C)` GPU 实例布局（`scene.rs:866/886/905`）。
- Entity 是 EntityId+TypeId 的强引用（`entity_map.rs:515`），可 downgrade；读取经 EntityMap 并记录 accessed（`entity_map.rs:249`）。
- App 全局：`pending_effects: VecDeque<Effect>`（`app.rs:990`），Effect 仅 Notify/Emit/RefreshWindows/NotifyGlobal/Defer/EntityCreated 六种（`app.rs:3732`）。
- Style 是 Tailwind/CSS 子集：flex/grid、overflow/scrollbar、inset/size/margin/padding/border/gap、background/shadow/text/opacity（`style.rs:180`）；Display（`style.rs:1131`）、Position（`style.rs:1236`）、TextStyle（`style.rs:438`）。
- Atlas 契约：`PlatformAtlas::get_or_insert_with(AtlasKey)` 返回 `AtlasTile{texture_id,tile_id,padding,bounds}`（`platform.rs:1891`、`platform.rs:2123`）；纹理分 Monochrome/Polychrome/Subpixel（`platform.rs:2155`）。

## 3. 帧循环与失效

- `Window::draw`（`window.rs:4105`）：prepare_frame → invalidate_entities（`window.rs:4294`）→ draw_roots；结束后 `record_entities_accessed` 取本帧读过的 Entity（`window.rs:4254`、`app.rs:1602-1628`），建立 WindowId→EntityId 追踪集。
- `Context::notify`（`app/context.rs:216`）→ `App::notify`（`app.rs:3419`）：若该 Entity 正被窗口渲染，直接 `invalidate_view`（`window.rs:177`），否则入 `Effect::Notify` 队列；`update` 末尾 `flush_effects` 循环排空（`app.rs:2388`）。
- 失效沿视图树向上：`mark_view_dirty` 用 dispatch_tree 的 view_path_reversed 标脏祖先，遇已脏即停（`window.rs:2794-2805`）；未脏子树用 `reuse_paint` 回放上一帧 scene 片段（`window.rs:4781-4832`）。
- 帧请求与节流：`PlatformWindow::on_request_frame`（`platform.rs:1358`）回调综合 require_presentation、输入率、inactive/low-power/thermal、动画帧间隔裁决最小间隔（`window.rs:2126-2215`）。
- 测试模式在 flush_effects 末尾同步 draw 所有脏窗口（`app.rs:2425-2434`）；生产由平台 `schedule_frame`（`app.rs:2438-2444`）；`present` 调平台 draw（`window.rs:4303`）。

## 4. 渲染管线

- 场景定稿：`Scene::finish` 按 order 排序全部图元列并回填动画 sprite 索引（`scene.rs:306-333`）。
- 合批：`Scene::batches` 做 9 路 peek 归并，输出 (order, kind) 有序的连续 Range；同 kind 连续段合并，遇到其它 kind 更小 order 即切段（`scene.rs:372`、`scene.rs:592-700`），批次数≈交错次数。
- Metal：`draw`（`metal_renderer.rs:457`）取 nextDrawable → `write_instances` 一次上传全部实例（`metal_renderer.rs:1420`）→ 不透明 quad 深度预写（`metal_renderer.rs:858`）→ 逐 batch 设 viewport z 区间与 quad 深度光标（`metal_renderer.rs:746-760`）。
- sprite 批次以 atlas texture_id 为键，Monochrome/Polychrome 分管线；macOS 不消费 SubpixelSprites（`metal_renderer.rs:816`），平台声明不支持子像素（`gpui_macos/src/window.rs:2004`）。
- Atlas：MetalAtlas 多页，Monochrome A8 / Polychrome BGRA8，etagere 分配，超大图开专用纹理，generation+free list 复用（`metal_atlas.rs:43/245/280-370`）；帧完成回调前持有 frame guard（`metal_renderer.rs:507-570`）。
- wgpu 复用同一 `scene.batches()`（`wgpu_renderer.rs:1464/1666`），`draw` 带设备丢失与连续失败恢复（`wgpu_renderer.rs:1089-1135`）。

## 5. 布局

- 三阶段 Element：request_layout → prepaint（提交 bounds/插入 hitbox）→ paint（`element.rs:75/85/97`）。
- Taffy 集成：`request_layout` 以 scope 复用节点，仅上下文变化 mark_dirty（`taffy.rs:243-256`）；`request_keyed_measure` 相同 key 原地复用并保留缓存尺寸（`taffy.rs:282-315`）；`compute_layout`（`taffy.rs:453`）。
- 根规则：根元素 auto 尺寸拉满视口（`taffy.rs:376`、`window.rs:4410`），否则取显式尺寸。
- 跨帧策略：每帧 `layout_engine.clear()`（`window.rs:4201`），布局缓存靠 taffy 节点 cache + element state；仅 paint 属性变化时仍可能 request_layout【推演：取决于元素是否自缓存 LayoutId】。

## 6. 文本

- TextSystem 管字体解析/度量/回退/缺失字形上报（`text_system.rs:234-252`）；回退链硬编码 .ZedMono→.ZedSans→Helvetica→Segoe UI→Noto 等（`text_system.rs:264-277`）。
- 平台整形：`PlatformTextSystem::layout_line`（`platform.rs:1642/1669`）；`shape_line` 只处理单行并压缩装饰 run，多行走 `shape_text`（`text_system.rs:685/729`）。
- 行布局跨帧缓存：`LineLayoutCache` 以 layout_index 切片，`reuse_layouts`/`truncate_layouts`/`finish_frame` 复用未重绘子树（`text_system/line_layout.rs:669/721-798`、`window.rs:4820-4822`）。
- 字形缓存键 RenderGlyphParams 含字体/字号/子像素相位/scale/合成斜体（`text_system.rs:1123-1144`）；子像素能力由平台声明（`platform.rs:1420`），macOS 返回 false（`gpui_macos/src/window.rs:2004`）。
- 装饰：`Underline` GPU 图元（`scene.rs:886`）+ `decoration_runs` 合并（`text_system.rs:697-713`）；TextStyle 支持 underline/strikethrough/line_clamp/white_space（`style.rs:438-490`）。

## 7. 输入与无障碍

- Hitbox 按绘制顺序入表，`hit_test` 逆序命中；BlockMouse 截断，BlockMouseExceptScroll 保留外层滚动（`window.rs:1185-1210`）；Hitbox 携带 content_mask 裁剪（`window.rs:849-860`）。
- 输入模态：键盘操作时 hover 失效（`window.rs:800-805`）；captured_hitbox 优先（`window.rs:797-799`）。
- 焦点：FocusHandle/FocusId + dispatch_tree.focus_path；`Window::focus` 触发 refresh 与焦点监听（`window.rs:2995-3010`）；多击键输入 1s 超时（`window.rs:1667`）。
- AccessKit：初始化 root Window 节点 + ActionRequest 通道（`window.rs:1980-2005`）；每帧 `a11y.begin_frame`（`window.rs:4376`），A11y 结构在 `window/a11y.rs:126`。
- 元素级无障碍：`Element::a11y_role` 为 None 即不入树，`a11y_synthetic_children` 支持自绘文本 run/caret（`element.rs:114-140`）；action 经 `on_a11y_action`（`_accessibility.rs:207-212`）。

## 8. 主题/材质/视觉

- 核心只管外观基色：`Colors` 8 色（`colors.rs:10`）随 WindowAppearance 取 light/dark（`platform.rs:3022`）；完整主题在 `theme` crate（`theme/src/theme.rs:237`）与 ui 层【推演：分层职责】。
- 窗口材质：Opaque/Transparent/Blurred/Mica/MicaAlt（`platform.rs:3048-3070`）；macOS 用 NSVisualEffectView 实现 Blurred（`gpui_macos/src/window.rs:280`）。
- 视觉图元：BoxShadow 含 offset/blur/spread/inset（`style.rs:349`）；Background 支持 Solid/LinearGradient/PatternSlash/Checkerboard 与 Srgb/Oklab 插值（`color.rs:745-790`）；Fill 当前仅 Color（`style.rs:853`）。
- 广色域：WindowOptions.use_display_p3（`platform.rs:2834`）；Metal 按 DisplayP3 配置 layer（`metal_renderer.rs:11/179-190`）。

## 9. 动画

- 弹簧：SpringConfig/SpringState/SpringAnimation，支持速度保持、重定向、epsilon 收敛、sampled_easing 适配 duration 曲线（`spring.rs:13/252/472`）。
- 声明式曲线：AnimationElement + ease 函数（`elements/animation.rs:15/555-566`）。
- Scene 级动画：MonochromeSprite 带 SpriteAnimationId，`advance_animations` 在 present 前只改 transform/alpha，不重建场景（`scene.rs:91-140`、`scene.rs:1098`）；`animation_frame_interval` 求最小间隔（`scene.rs:106`）。
- 调度：scene_animation_interval 参与窗口节流（`window.rs:2191-2230`）；next_frame_callbacks 驱动逐帧回调（`window.rs:2193`）；隐藏/低电量/热压力降帧【推演：按窗口请求分支】。

## 10. 独特能力（可验收）

- 【验收】Inspector：debug_assertions 或 inspector feature 下点选元素，映射 InspectorElementPath 到源码（`inspector.rs:3`、`window.rs:1072-1075`）。
- 【验收】Profiler：帧时间/输入延迟直方图 + 可切换帧覆盖层（`debug_overlay.rs:13`、`window.rs:4162`）。
- 【验收】测试基建：TestAppContext/TestApp/visual_test_context 可无窗口渲染并断言 Scene、随机 element tree（`test.rs:19-28`、`app/test_app.rs:1-40`、`app/visual_test_context.rs`）。
- 【验收】原生合成：PaintNativeView/PaintSurface 把平台 NSView、CVPixelBuffer 垫在场景下方并参与 hit-test/遮挡（`scene.rs:1169/1189`、`platform.rs:1382-1412`）。
- 【验收】其它：UniformList 虚拟滚动（`elements/uniform_list.rs:58`）、dioxus 热补丁（`hot_reload.rs:1-30`）、web/ios/android/ohos 多端入口（`gpui_platform/src/gpui_platform.rs:62-80`）。

## 11. 对 Apex 缺口与启示（可验收）

- 【缺口① 视图级精准失效】GPUI 用 accessed Entity 集把 notify 精确路由到窗口/视图，并 `reuse_paint` 回放未脏子树（`window.rs:4254/4294/4781`、`app.rs:1602-1628/3419`）；Apex 任意 scene 变更即 `scene_dirty`，整棵 paint list 重建（`apex-runtime/src/desktop.rs:229-234`）。【验收】单节点改色只产生局部 damage，paint-list 重建计数为 0 并纳入 FrameStats。
- 【缺口② 统一排序+合批】GPUI 单 Scene 按 DrawOrder 交错排序、同类合批、逐 quad 深度解决遮挡（`scene.rs:306/372/592`、`metal_renderer.rs:746-760`）；Apex 单 pass 固定先 quads 后 paths、无深度缓冲（`apex-render/src/surface.rs:520-527`、`quads.rs:98`、`paths.rs:56`）。【验收】1k 交错 quad/path/glyph 遮挡正确，draw calls 有上限基准。
- 【缺口③ present 期动画】GPUI 动画只改 GPU 实例、不重建场景（`scene.rs:91-140`）；Apex 动画回调 `AppEvent::Frame` 后若脏仍全量 rebuild（`apex-runtime/src/desktop.rs:224-234`）。【验收】spring 只动 transform/opacity 时 CPU 场景/布局重建为 0，`schedule_frame_at` 遵守动画帧间隔。
- 【缺口④ 文本装饰与行复用】GPUI 有 Underline 图元、装饰 run 与跨帧 LineLayoutCache（`scene.rs:886`、`text_system.rs:697`、`text_system/line_layout.rs:721`）；Apex 只有段落整形 LRU（`crates/apex-text/src/shape.rs:262`），缺下划线/删除线图元（`docs/GAP-ANALYSIS.md:379`）。【验收】富文本装饰用单图元绘制，跨帧不重整形。
- 【启示】不必照搬瞬态 Element/Entity 模型；保留 Apex 场景图，引入 DrawOrder/batch 与「Scene Node→View 访问集」失效索引即可，改造面小于重写（【推演】）。

## 12. 证据与已读文件

- 精读段：`scene.rs` 40-140/290-372/480-700/800-930；`entity_map.rs` 480-620；`context.rs` 55-245/730-790；`app.rs` 1600-1630/2360-2450/3410-3460/3730；`window.rs` 177-250/760-880/1170-1225/1980-2215/4105-4440/4781-4832；`platform.rs` 1290-1430/1890-2175/3020-3075；`element.rs` 53-140；`style.rs` 180-500/845-900；`text_system.rs` 225-300/630-900/1080-1150。
- 渲染/动画：`metal_renderer.rs` 440-830/1380-1430；`metal_atlas.rs` 32-400；`wgpu_renderer.rs` 1089-1140/1464；`taffy.rs` 243-420；`spring.rs` 13-100/456-560；`colors.rs:10`；`elements/{animation,svg,uniform_list}.rs`；`inspector.rs`；`debug_overlay.rs`；`hot_reload.rs`；`window/a11y.rs`。
- 对照 Apex：`desktop.rs` 20-95/220-260；`pacer.rs` 14-195；`surface.rs` 342-550；`quads.rs:98/277`；`paths.rs:56/186`；`apex-text/shape.rs:262`；`apex-layout/tree.rs:55`；`apex-runtime/accessibility.rs:36`；`docs/GAP-ANALYSIS.md:204/373-382`。
- 计数与局限：共读约 45 个文件（Zed ~27、Apex ~18，含 grep 定位），关键锚点约 70 处；Linux/Windows/web 后端、elements 全量与 keymap/macOS 窗口细节未逐行；行号随快照（`rea/zed` 非独立 git 提交）。

---

# 14. mygo

## 0 快照
- `mygo` v0.11.1（`mygo.go:70`）；Go 1.27.3+，Bun 仅开发期；MIT；本地 commit 6c848a1d（2026-12-03）。
- 规模：2469 个 `.go` 文件、708,233 行；`ui/` 456 文件/245,165 行；`internal/` 55 个包。
- 双 UI：系统 WebView 页面（WKWebView/WebKitGTK/WebView2）或纯 Go GPU 原生 UI，可同窗混用；手机与 wasm 浏览器复用原生 UI（`README.md:24-48`；`docs/architecture.md:876-885`）。
- 无 cgo：purego `dlopen`+汇编 trampoline 调 AppKit/GTK，Windows 走 syscall；`CGO_ENABLED=0` 任意机器交叉编译（`docs/architecture.md:25-31,271-287`）。
- 目标：约 7MB 二进制、空闲 0 帧 0 定时器、原生 UI 小窗 44–67MB（`docs/architecture.md:10-24`）。

## 1 定位与架构
- 四层：应用 → `mygo` → `platform.Backend` → darwin/linux/windows/web；后端只翻译原生调用，策略全在 core（`docs/architecture.md:185-209`；`internal/platform/platform.go:83`）。
- 原生 UI 独立于平台契约：view → build/layout/paint → `internal/scene` → gpu(d3d11|metal|gl)/raster；`surface.Conn` 使 `ui` 不依赖 `mygo`/后端（`docs/architecture.md:3124-3129`；`internal/surface/surface.go:12-20`）。
- 每窗口一个稳定 `*ui.Context`；子构建器临时换父；控件构造即建树，输入在构造返回后结算，风格近 Dear ImGui（`docs/architecture.md:3074-3110`）。
- 类型化 IPC：`Bind` 反射服务，`GenerateTypeScript` 从 Go 源码生成 TS；支持 `Channel[T]`、`Source[T]`、`Event[T]` 与每页随机 secret（`ipc.go:92-127,564`；`typescript.go:15-21`；`docs/architecture.md:1383-1450`）。
- TS 生成解析 AST 取注释与 const 值，而非只用 reflect 类型名（`internal/tsgen/generate.go:83-150`；`internal/tsgen/source.go:80-147`）。

## 2 核心数据结构
- `Element` 16B：`{owner *elementOwner; slot, gen uint32}`；`lookup` 校验 inFrame+slot+epoch，开发期失效即 panic、生产期静默（`ui/frame.go:66-138`）。
- 节点池按 32 个一块（`chunkSize`）分配，slot 复用靠 epoch 区分新旧（`ui/context.go:87,156-165`；`ui/runtime.go:83-90`）。
- 每帧重建树，持久状态按身份哈希（父身份+位置/`Key`）存 `engine.states`，焦点/滚动/编辑器/动画跨帧存活（`docs/architecture.md:3555-3558`；`ui/runtime.go:110-210`）。
- `scene.Op` 是设备像素扁平显示列表：填充/阴影/字形/图片/裁剪/effect/hole，共享字形图集（`internal/scene/scene.go:1-6,63-111`）。
- `platform.Surface` 契约：`RequestFrame`/`PresentPixels`/`PresentDamage`/`SetTextInput`/`UpdateAccessibility`/`NewWebView`/`PlaceWebViews`（`internal/platform/surface.go:11-65`）。
- `ListState` 用“锚点行+行顶偏移”而非内容偏移；行高 64 行一块+均值估算；选择集按 app key 保存（`ui/list.go:846-884`；`docs/architecture.md:4400-4424`）。

## 3 帧循环与失效
- `runFrame`：构建（最多 3 pass，处理 build 中消费的输入）→布局→commit（命中链/焦点序/标签）→paint→present→prune→a11y；关窗延迟到帧尾（`ui/runtime.go:778-1044`；`docs/architecture.md:3526-3535`）。
- 帧仅在 input/`Invalidate`/`After`/`AnimationFrame` 时申请；空闲窗口 display link 暂停且不 arm 定时器（`ui/runtime.go:1095-1119,1217-1230`；`docs/architecture.md:18-24`）。
- 只动画面走 `repaintFrame`：不 build 不 layout，只重跑上次登记过的 Draw/DrawOver 回调并拼回 scene；hover 仅改外观也可只重绘（`ui/runtime.go:1172-1274`；`docs/architecture.md:3636-3662`）。
- 配速：macOS 14+ `CADisplayLink`，否则按刷新率 NSTimer；暂停超 2 帧后立即画，隐藏窗不靠 link；`frameAhead` 提前要帧；慢动画按刷新率整数分频（`internal/darwin/surface.go:410-452`；`ui/runtime.go:1129-1143`）。
- `pacing.Uncapped`（`MYGO_UNCAPPED`）仅供基准/低延迟解除等垂直同步，浏览器无效（`internal/pacing/pacing.go:1-49`）。
- `After` 只保留最早唤醒；窗口被遮挡时 held，恢复可见才继续动画（`ui/runtime.go:1547-1615`）。

## 4 渲染管线
- `paint()` 每帧重置 scene，设置像素尺寸/scale/文本图集/TextParams；透明根保留 vibrancy；无系统圆角时自裁帧角（`ui/paint.go:77-159`）。
- 渲染器每帧重画整个 scene、只保留纹理；GPU 变实例化 quad，按 scissor+image 批处理，SDF 画圆角/阴影/渐变/虚线/图集覆盖/最内层圆角裁剪（`docs/architecture.md:5346-5362,5871-5933`）。
- 遮挡剔除按后画不透明核心（最多 8 个 occluder）；连续圆角在 Metal/CPU 按 Core Animation 曲线；大阴影/描边用 bands/9-patch（`docs/architecture.md:5503-5525,5877-5910`）。
- 字形/路径由 `internal/vec` 覆盖率图集承载；图集满则 `MakeRoom` 后至多重画 2 次，仍放不下的大路径落 CPU layer（pathSpill）（`ui/runtime.go:974-980,1276-1294`；`docs/architecture.md:5858-5870`）。
- Effects：各 GPU 渲染器各自的 MSL/HLSL/GLSL 片段 + CPU 双胞胎；`ui/shader` 把 Go 语法编译到同一 IR 并有解释器；支持 backdrop、层缓存、组透明度（`docs/architecture.md:5364-5496`）。
- 内嵌 WebView 用 `OpHole` 在 scene 挖洞，原生 view 从透明 surface 透出；洞上字形禁亚像素，命中用 `Covers` 让页面优先（`ui/webview.go:358-462`；`docs/architecture.md:5103-5145`）。

## 5 布局
- `boxLayout` 分派 CSS grid 或 flexbox；flex 实现 grow/shrink/wrap/auto margin/baseline；grid 实现固定/Fr/fit-content 轨道与 colspan/rowspan（`ui/layout.go:619-631,931+`；`ui/grid.go:193-215`）。
- `layoutTree`→`layoutBox`→`computeBox`：按文本/输入/图片/列表叶节点分派，滚动轴用 inf 内容约束，绝对定位最后放置（`ui/layout.go:70-108,636-714`）。
- 布局缓存：每帧整树重建，但 `sameLayout` 比较 layoutStyle/flags/文本样式/spans/媒体尺寸/子序列，同尺寸复用上次盒、文本布局与测量值（`ui/layoutcache.go:119-208`；`docs/architecture.md:3602-3635`）。
- `flexItem` 压到 64B 缓存行，scratch 复用；同尺寸二次 commit 用 hold 免重测（`ui/layout.go:716-754,966-971`）。
- 虚拟列表只构建视口+overscan 行，按锚点/已知行高从两端扩展，有 `listMaxRows` 上限；百万行偏移用 float64（`ui/list.go:846-884`；`docs/architecture.md:4400-4424`）。
- 内容自适应 flyout 在 `layoutTree` 后用非提交测量 `contentWidth/contentHeight` 定尺寸，避免 build 期重入（`docs/architecture.md:1303-1328`）。

## 6 文本
- `internal/text.engine` 抽象系统文本栈：DirectWrite `IDWriteTextLayout`、Core Text `CTTypesetter`、Pango、浏览器 canvas2D；提供 font/shape/glyph/positions/baseline/decorate/join/textParams（`internal/text/engine.go:21-75`）。
- 行与字形按视觉顺序输出（RTL run 亦然），带 cluster/RTL/行内对象/grapheme 边界；布局含 Truncated/Width/Height（`internal/text/layout.go:395-470`；`internal/text/engine.go:126-159`）。
- `System.Layout/LayoutFrom` 按参数缓存；未换行文本在另一宽度共享行或仅 realign，避免重复整形（`internal/text/layout.go:1101-1132`）。
- `ui.ShapeText/ShapeRichText(With)` 暴露对齐/两端对齐/缩进/禁断词/Balance/Pretty；`TextLayout` 提供 caret/位置/选区/行/对象查询（`ui/text_layout.go:84-176,241-333`）。
- 字形栅格进覆盖率/彩色图集；亚像素位置量化与基线吸附随平台（macOS 向下/Windows 最近/Linux 向上）；字体平滑、ClearType、GTK hint 与系统一致；数字 kerning、拉丁跨宽度、韩文 keep-all、Tab/下划线/描边/阴影按各引擎几何（`docs/architecture.md:5526-5673`）。
- IME 客户端提供 `TextForRange/Selection/MarkedRange/ReplaceText/SetMarkedText/BoundsForRange/IndexForPoint`（`ui/text_input_client.go:26-50`）。

## 7 输入与无障碍
- `SurfaceEvent` 统一为 DIP：指针/滚轮/键/文本/composition/焦点/菜单编辑命令/文件拖放/触控/无障碍，含鼠标侧键与 repeat 语义（`docs/architecture.md:3157-3172`）。
- 命中从上次 commit 的 hit 列表倒序；先测裁剪后可见矩形，再逆变换；帧间输入落到上一帧状态，release 可延后一拍（`ui/input.go:228-251`；`docs/architecture.md:3543-3555`）。
- IME 过滤：组合中按键归 IME；macOS marked text、Linux keysDown 自测 repeat、Windows `VK_PROCESSKEY`；支持 replacement range 与光标两侧最多 512 rune（`docs/architecture.md:3178-3209`；`ui/text_input_client.go:26-50`）。
- Linux/Windows 触摸归一到鼠标/触控板：单击、长按右键、8 DIP 拖动滚动、双指缩放（`docs/architecture.md:3213-3235`）。
- 每帧生成 pre-order `platform.AccessTree`：角色/名称/值/范围/状态/边界/动作；模态后内容 inert；列表焦点行与 combobox active descendant 专化（`ui/access.go:732-793,814-836`）。
- 三平台落 NSAccessibilityElement/AppKit 通知、ATK+AT-SPI、UIA fragment/pattern；动作回放为指针/键盘；文本行盒支撑 AX 行/范围查询；ARIA 关系/地标/live region/announcement 全映射，读屏不读原生 live region 时引擎自读（`docs/architecture.md:3236-3450`；`internal/platform/access.go:26-120`）。

## 8 主题/材质/视觉
- `Theme` 覆盖 background/surface/accent/danger/warning/success/selection/focus ring/radius/spacing/scrollbar；Light/Dark 随系统外观，变化重建帧（`ui/theme.go:8-80`；`ui/runtime.go:750-775`）。
- 桌面偏好：macOS `controlAccentColor`+NSWorkspace 无障碍显示选项；Windows DWM accent/高对比/文本缩放/客户端动画；Linux GTK 设置与 settings portal；含 reduced motion 与指针能力（`docs/architecture.md:4365-4395`）。
- `Themed` 支持子树主题；`Material` 是背景绘制扩展点，官方 glass 插件以它落地 Liquid Glass（`ui/material.go:11-42`；`docs/architecture.md:4350-4364`）。
- 视觉细节：macOS 连续圆角按 QuartzCore supercircle SDF；宽色域直通 Metal；Oklab/sRGB 渐变混合；透明窗自裁圆角（`docs/architecture.md:5346-5351,5503-5525`）。
- 文本观感随桌面：Core Text 四档 smoothing、Direct2D gamma/enhanced contrast、GTK antialias/hint/subpixel order（`docs/architecture.md:5577-5621`）。

## 9 动画
- 每元素每 key 一个 `channel{value,velocity,target,at}`；曲线或阻尼弹簧，弹簧解析求解，任意帧间隔同一轨迹；中断保留位置/速度，Delay 期间旧路径继续（`ui/motion.go:170-326`；`docs/architecture.md:3977-3996`）。
- 只有真正移动时才申请帧，结束后不 arm 定时器（`docs/architecture.md:3993`；`ui/runtime.go:1095-1119`）。
- FLIP 过渡：元素按 ID 记住父内位置/尺寸/外观，动画 position/size/opacity/颜色/阴影；Enter/Exit 保留离场副本，父先于子；打断仍走弹簧（`ui/transition.go:10-75`；`docs/architecture.md:4013-4028`）。
- Pose/drag 在只重绘帧也能推进（`repose`/`updateWorld`），无需重跑 view；拖拽用双通道偏移+释放速度+Snap 投影（`docs/architecture.md:3996-4009`）。
- ReduceMotion 下动画直达目标，颜色可仍过渡，`NonMotion` 可显式继续；列表 MoveAnimation/FollowAnimation 走运动通道（`docs/architecture.md:3993-3996,4414-4424`；`ui/draggable.go:128`）。

## 10 独特能力（可验收）
- 同窗混合 WebView+GPU 原生 UI：`ui.WebView` 挖洞、缩放、圆角、点击穿透/Covers、Tab 进出页面、未处理键回传；验收：嵌入网页管理台并在其上盖原生 dialog，点按/焦点/Tab 全正确（`ui/webview.go:358-462`；`docs/architecture.md:5103-5145`）。
- 同一原生 UI 跑 macOS/Linux/Windows/浏览器/手机：D3D11/Metal/GL + WebGL2/Canvas2D + iOS/Android 宿主；验收：counter 示例五端交互冒烟（`README.md:34-43`；`docs/architecture.md:876-940`）。
- 平台文本栈像素级原生观感：与 AppKit/Direct2D/GTK label 对照测试；验收：三平台截图 diff + IME 组合/韩文回溯用例（`docs/architecture.md:5526-5621`）。
- 工业级无障碍：三原生 API + ARIA 关系/表格/菜单/live region/文本行范围/动作回放；验收：VoiceOver/NVDA/Orca 矩阵（`docs/architecture.md:3236-3450`）。
- 类型化 IPC：Bind→TS 生成、Channel/Source/Event、每页 secret；验收：生成 `.ts` 编译通过，流式取消与跨导航 token 失效（`ipc.go:92-127`；`internal/tsgen/generate.go:83`）。
- 交付闭环：dmg/NSIS/deb/rpm/PKGBUILD/install.sh、codesign/notarize/staple、签名增量更新窗口；验收：三平台安装/卸载/升级/签名校验（`cmd/mygo/build.go:36-60`；`internal/update/delta.go:77,212`；`docs/architecture.md:7470`）。

## 11 对 Apex 缺口与启示（可验收；缺口判断为对照推断【推演】）
- 系统文本栈与原生文本一致性：Apex 用 Parley+Swash 自绘整形/栅格（`crates/apex-text/Cargo.toml:16-17`），拿不到 AppKit/DirectWrite/Pango 的原生断行/字体回退/平滑/修饰线；启示是把平台文本引擎做成 `engine` 接口并建三平台截图基准。验收：同文档三平台与原生控件截图 diff + 复杂脚本/Emoji 回退（`internal/text/engine.go:21-75`；`docs/architecture.md:5526-5621`）。
- IME 环绕文本与替换范围：Apex 只转发 winit 的 Enabled/Preedit/Commit/Disabled（`crates/apex-platform/src/event.rs:85,132`；`crates/apex-runtime/src/input.rs:128-136`），无 `TextForRange/ReplaceText`；MyGo 支持 marked range、replacement range、光标周围 512 rune。验收：日文再转换、韩文 jamo 回退、Option-E 死键、候选窗定位（`ui/text_input_client.go:26-50`；`docs/architecture.md:3178-3209`）。
- 原生 WebView 混排：Apex 全仓无 webview 实现（`rg -i 'webview|webkit' crates` 零命中），但目标含企业级管理台；MyGo 证明可在 GPU UI 挖洞嵌系统 WebView 并统一输入/焦点。验收：原生壳内嵌后台页面，原生浮层覆盖页面且事件路由正确（`ui/webview.go:358-462`；`docs/architecture.md:5103-5145`）。
- 类型化 Web 前端 IPC：Apex 的 IPC 是隔离 worker 的二进制帧（`crates/apex-app/src/ipc.rs:1-30`），无页面桥/TS 生成；MyGo 的 Bind→TS、Channel/Source、每页 secret 可直接补齐。验收：服务方法生成 `.d.ts` 并编译，双向流取消/权限隔离（`ipc.go:92-127`；`internal/tsgen/generate.go:83`）。
- 无障碍深度：Apex AccessKit 只映射约 14 种角色、其余 Group，动作仅 Focus/Click/Expand/Collapse/SetValue/Scroll，无 live region 与文本行盒（`crates/apex-runtime/src/accessibility.rs:15-70,78-108,166-180`）；MyGo 覆盖 ARIA 关系/地标/表格/菜单/live region/announcement/文本行范围。验收：NVDA/VoiceOver/Orca 表格编辑与 live region 播报（`docs/architecture.md:3236-3450`）。
- 交付与更新完整度：Apex 打包仅 `.app`/Windows 目录+NSIS 脚本/AppDir+deb（`crates/apex-cli/src/packager.rs:1,10-16`），有签名增量更新（`crates/apex-cli/src/updater.rs:1,67`）但缺 dmg 公证/staple、rpm/PKGBUILD、更新 UI；MyGo 已闭环。验收：三平台包签名、公证 stapling、rpm 安装、delta 升级回滚（`cmd/mygo/build.go:36-60`；`internal/update/delta.go:77,212`）。

## 12 证据与已读文件
- 核心 6 文件精读：`ui/runtime.go`（778-1044 帧循环）、`ui/layout.go`（70-108,619-754,931+）、`ui/paint.go`（77-142,290-345）、`internal/text/engine.go`（21-75）+`internal/text/layout.go`（395-470,1101-1132）、`ui/access.go`（732-836）、`bridge.go`+`ipc.go`+`internal/tsgen/generate.go`（IPC/TS）。
- 支撑源码：`ui/frame.go`、`ui/element.go`、`ui/context.go`、`ui/input.go`、`ui/list.go`、`ui/layoutcache.go`、`ui/grid.go`、`ui/motion.go`、`ui/transition.go`、`ui/theme.go`、`ui/material.go`、`ui/text_layout.go`、`ui/text_input_client.go`、`ui/webview.go`、`internal/scene/scene.go`、`internal/platform/{surface,platform,access}.go`、`internal/surface/surface.go`、`internal/darwin/surface.go`、`internal/web/surface.go`、`internal/pacing/pacing.go`、`cmd/mygo/build.go`、`internal/update/delta.go`。
- 文档：`README.md`、`docs/architecture.md`（上述行段）。
- Apex 对照：根 `README.md`、`docs/IMPLEMENTATION.md`（651-659,728-733）、`crates/apex-text/Cargo.toml`、`crates/apex-platform/src/{event,window}.rs`、`crates/apex-runtime/src/{input,accessibility,pacer}.rs`、`crates/apex-app/src/ipc.rs`、`crates/apex-cli/src/{packager,updater}.rs`。
- 统计口径：累计已读/抽查 48 个文件（MyGo 37 + Apex 对照 11，含文档与抽查）；MyGo 结论均有源码或文档行号，Apex 缺口为对照推断【推演】。

---

# 15. viva

## 0 快照
- Go 模块 `github.com/vivaui/viva`，go 1.26.0；README 标注当前版本 v0.6.9；三原生目标 + WebAssembly Web 目标（README.md:27,62,73-78）。
- 规模实测：components 102 个非测试 .go、ui 44（62 个子目录）、base 112、gfx 50、app 193、text 32、internal 40 个子包、组件示例 123 个文件（componentdemo 非测试）。
- 测试密度：仓库 1331 个 `_test.go`；组件示例基准 19 个静态 case 152–677 ns/op、0 alloc（componentdemo/README.md:161-175）。
- 后端矩阵：Cocoa+Metal、Win32+D3D11、XCB+Vulkan（GTK3 可选）、自研 CPU 光栅、Web WebGL2→Canvas2D（README.md:14-21,53-60,175-185）。
- CLI 与可选能力：viva build/package/dev/feed、诊断、Ed25519 更新、音频、代理、系统密钥、状态栏/通知（README.md:27-51,120-147,198-207）。
- 本次精读 7 个核心文件：scene/scene.go、render/store.go、app/painter.go、devreload/{dev,supervisor}.go、inspector/inspector.go、componentdemo/state.go；另读 gfx/base/window/text 与 6 份基准文档。

## 1 定位与架构
- 层次方向固定为 gfx → style → base → ui：style 只有视觉词汇，base 持有行为/状态/布局，ui 是 base 的公开别名层；components 与 base 并列（style/style.go:1-11；ui/engine.go:8-11）。
- app 拥有窗口生命周期、绘制协调与 Driver（无窗口运行）；平台适配在 internal/platform/{darwin,windows,linux,web}（app/run.go:17-60；app/driver.go:42-74；app/backend_darwin.go:9-15）。
- 平台中立帧核：internal/framebuild 把即时 Canvas 协调成 retained scene + render store + 文本标签，各后端只消费 platform.Frame（framebuild.go:1-24,89-116；internal/platform/contract.go:708-723）。
- 组件模型：BeginXxx 值类型声明 + Paint，声明期零分配；示例包只做目录、主题和事件分派（components/button.go:44-71；componentdemo/state.go:13-50,64-99）。
- 侧包：inspector（悬浮探针）、document（修订号+原子保存，document/document.go:20-28,59-134）、field（表单节奏）、window（TextInput/Appearance/Invalidator）、headless（快照像素化）。
- 【推演】整体是"即时 API + 保留场景"的混合模型：应用每帧从头描述，框架差分到稳定身份，追求零空闲帧与局部 GPU 上传，而非全量重绘或纯保留树。

## 2 核心数据结构
- `scene.ID` = generation:slot 的 64 位稳定身份；Kind 只有 Group/Rectangle/Triangle/Shadow；Change 携带 Parent/PreviousSibling 以固化确定性绘制序（internal/scene/scene.go:3-25,103-150）。
- `render.Rectangle` 把圆角矩形、三角形、软阴影、描边覆盖压成同一实例；`render.Update{First,Count,Rebuild,Shrink}` 是增量上传契约（render/store.go:10-36,70-87）。
- `gfx.Canvas` 是每帧 Reset 的即时列表：rectangles/triangles/shadows/images/texts/runs/hits/clips/layers/nativeViews（gfx/canvas.go:1154-1208）。
- `gfx.Hit` 同时承载交互与语义：ID/Bounds/Layer/Scope/Role/Label/Disabled/Checked/Mixed/Selected/Expandable/Sort/Range/ReadOnly；Inspector 与无障碍共用（inspector.go:160-180）。
- 身份树 `gfx.Tree` 用 intern 的 Scope/Name 路径而非哈希；Embed 经 Tree.Mount 重挂子视图身份，同一组件多槽位互不冲突（gfx/identity.go:1-21,205；gfx/embed.go:1-28）。
- 平台帧 `platform.Frame{Update,Rectangles,TextLabels,Accessibility,TextInput,NativeViews}` 是六个后端的唯一输入（contract.go:708-723）。

## 3 帧循环与失效
- 原生循环阻塞在 `nextEventMatchingMask:untilDate:distantFuture`，无 idle timer/帧循环；resize/redraw/close/hide 走自定义 NSEvent 派发（darwin/native.m:5768-5800）。
- 一次重绘：paintCanvas → settleInteraction → publish；settle 最多补绘 2 次以收敛 hover/focus（app/painter.go:1155-1187,1244-1282）。
- 每帧 Canvas.Reset→BeginFrame→应用 Paint→EndFrame，像素缩放/标题栏/滚动/交互态在此注入（painter.go:1296-1327）。
- framebuild.Build：裁剪→syncShapes→DrainChanges→render.Store.Apply；标签仅在内容变化时重发（framebuild.go:89-116）。
- publish：帧构建后同步 native view/光标/文本输入/语义树，结构未变时复用上次 hit 与 accessibility 载荷（painter.go:1348-1394）。
- 空闲归零：scheduleIfAnimating 仅在过渡进行中申请恰好一帧；输入突发可合并到帧时钟（painter.go:1329-1344,1202-1210）。

## 4 渲染管线
- 增量粒度：纯追加走后缀追加；中段插入 splice+重编号；无法表达才整表 rebuild；删除单批就地 compact（render/store.go:303-380,643-745）。
- 批次：按 Layer+Clip 连续段分组并稳定排序，一次 draw 一个 scissor（render/batch.go:7-38）。
- Metal：预编译 metallib、每实例 6 顶点、实例 80B（5×float4）；片元用 SDF 画圆角、描边羽化与 CSS 式软阴影；部分更新用 didModifyRange（shaders/scene.metal:5-11,211,367；core_render.m:1495-1497,2075）。
- D3D11：内嵌 DXBC、不加载 shader 编译器；实例 80B；可选 reusable upload buffer 把 Motty 首帧私有工作集 118.66→56.05 MiB（windows/renderer_windows.go:17-21；docs/benchmarks/2026-12-01-windows-d3d11-first-frame.md:1-20）。
- Vulkan：purego 运行时加载、映射缓冲直写、`vkCmdDraw(6,count,0,first)`、SPIR-V 内嵌（vulkan/vulkan_scene_linux.go:237-340,509）。
- CPU/Web：softscene 维护矩形 Damage 区与标签图片复用，raster 画 BGRA/LCD/位图（softscene/scene.go:50-142；raster/raster.go:10-40）；Web WebGL2 失败自动切 Canvas2D（platform/web/render_gl_js.go、render_warp_js.go；2026-11-19-web-renderers:15-50）。

## 5 布局
- gfx 只提供值类型 Row/Column/Grid 切分器：零分配、容器无关、带 Cut/Inset/Centered 辅助（gfx/layout.go:86-293）。
- base 实现测量/求解：measure→solve、flex basis、flow 换行、baseline、自定义 Layout 接口（base/layout.go:79-173,265,411；layout_custom.go:40-116）。
- 页面是函数式声明：`func(C)` + Key/Index 身份，框对象跨帧复用；布局代 generation 防旧 Box 误用（base/page.go:1-24,59；base/frame.go:93,361-367）。
- 未变布局近零成本：10k 行表 3,838 ns/0 alloc，声明页 15,393 ns/0 alloc（2026-10-25-performance-audit:120-146）。
- field 包统一标题/控件/描述/错误节奏，垂直/水平/响应式三向，组件自绘时也必须复用 Measure/Paint（field/field.go:58-124,129-179）。
- 【推演】布局是"保留帧 + 脏代"而非全量 diff；无 CSS 解析器，主题 token 直接驱动几何，因此可预测、可基准化。

## 6 文本
- `text.Editor`：rune 存储 + 256 条/256K rune 撤销上限 + 组合历史/多选区；提供 UTF-16 双索引（text/editor.go:6-16,20-31,70）。
- 原生编辑契约 `window.TextInput`：焦点 hit 解析覆盖层；State/OnEvent 或直连 Editor 二选一；支持 NavigationKeys/Terminal/TypeAhead/KeyReleases/DisableIME（window/text_input.go:120-163,173-253）。
- macOS 用 NSTextInputClient 真 IME（insertText/setMarkedText/replacementRange）；Windows DirectWrite、Linux Pango + IBus/Fcitx（darwin/native.m:1193,3551-3572；README.md:165-171）。
- 测量/整形：CoreText 直连 + 系统字体回退 + 有界缓存；缓存命中 31.5 ns vs 未命中 10 µs（gfx/text_engine.go:21-35；2026-10-25-performance-audit:140-146）。
- 渲染侧标签是独立纹理，仅文本变化才重传；等宽用 cell 网格 + runs，字形可按列分区着色（softscene/scene.go:36-48；gfx/canvas.go:1780-1819）。
- 字形保真矩阵覆盖 Latin/CJK/混合/大写、11–24px、多 scale、明暗底，作为跨后端对照工具（internal/textsharp/cases.go:15-37）。

## 7 输入与无障碍
- `input.Region` 一张表描述命中：Target/Bounds/Scope/Focusable/Disabled/Blocks/BlockSurface/Label/Backdrop/MovesWindow/PassSecondary/PassPrimary/Layer（internal/input/input.go:19-91）。
- 键盘激活按 Role 分派：按钮/链接/Tab/菜单项 Enter+Space，复选框仅 Space，输入框 Enter 提交，方向键走焦点移动（input.go:473-524）。
- Focus 保留拓扑与 ring 可见性，处理 scope/trap/Escape/focus-return/embed 映射（interaction/focus.go:10-30；painter.go:1251-1294）。
- 语义角色 25 种，独立 retained 树镜像到 NSAccessibility、UI Automation patterns、AT-SPI、ARIA（internal/semantic/role.go:8-35；README.md:153-158）。
- AT 请求（Focus/Press/Increment/SetValue/SetText/SetSelection）走与键盘/鼠标相同路径，控件无法区分来源（app/accessibility.go:37-93）。
- 触摸/捏合/修饰键单击各有独立状态机；Terminal 可要求按键释放并汇报 Alt/Escape 语义（interaction/touch.go；painter.go:287-290；window/text_input.go:199-219）。

## 8 主题/材质/视觉
- `gfx.Theme` 是语义 token 值：背景/卡片/弹层/主次/选中/危险/警告/5 色图表 + Metrics + 默认 Motion + tooltip 延迟（gfx/theme.go:122-164）。
- 内置 shadcn Vega Neutral+Blue 明/暗预设，OKLCH 预计算为 RGB，运行时无色解析器（gfx/theme.go:276-345）。
- Metrics 统一控制高/圆角/字号/内边距/间距；Regular/Compact/Large 三密度整组替换（gfx/theme.go:25-120）。
- style 包只存视觉词汇：Variant 7、Size 8、Status 4，以及 Button/Switch/Checkbox/TextEntry/Select Look 结构（style/style.go:12-64；style/look.go:9-76）。
- 视效：SDF 圆角/羽化描边/分层软阴影/Elevate 阴影级别；焦点环宽度全控件统一（gfx/theme.go:59-78；gfx/canvas.go:1392-1486）。
- 材质：Windows 11 Mica/Mica Alt/Acrylic 在窗口线程按帧回调、含高对比/省电降级；透明窗口与系统外观热切换（app/app.go:124-164；docs/windows-materials.md）。

## 9 动画
- Motion = duration+easing 或 spring(bounce)；默认 150ms cubic-bezier(0.4,0,0.2,1)，零 Duration 即关闭（gfx/motion.go:36-61）。
- `Canvas.Animate(id,slot,target,motion)` 按 hit+slot 存动画态，中途改目标连续；`PlayOnce` 提供一次性进度（motion.go:637-701）。
- 动画状态随帧清扫：不再绘制的控件自动丢弃，避免无界增长（motion.go:398-499）。
- 系统 reduced-motion 直接跳到目标；窗口失焦时自转元素停转，后台窗口不申请帧（motion.go:604-623）。
- 过渡只在进行中经 scheduleFrame 申请下一帧，settle 后归零；Inspector 也用同一帧时钟（painter.go:1333-1343）。

## 10 独特能力（可验收）
- 同一份 Go 组件/输入/文本/无障碍代码跨 6 后端：Metal/D3D11/Vulkan/CPU/WebGL2/Canvas2D；验收：三浏览器×两渲染器同一 fixture 通过指针/键盘/IME/无障碍/截图像素门禁（2026-11-19-web-renderers:31-50）。
- 事件驱动零空闲：验收：静态窗口稳定后 CPU≈0%、0 帧/0 GPU 提交（README.md:186；m1-retained-scene:33-38）。
- 合并局部更新：验收：10k 节点未变 drain 2.0 ns、单节点 12.4 ns、单实例 apply 23.5 ns；1000 行滚动 255 ns/0 alloc（m1:22-30；audit:120-146）。
- 身份树 + 画布嵌入：同一示例可复制到多个槽位，事件按 mount 回路；验收：同一 demo 三份并存，焦点/点击/文本编辑互不串扰（gfx/embed.go:1-28；gallery/gallery.go:59-73）。
- 热重载 worker 交换：窗口不关，焦点/指针/滚动/窗口状态保留，候选先 Paint 验证，不可变窗口配置变更拒绝；验收：保存后窗口仍存活且状态不丢，坏构建保留旧 UI（devreload/dev.go:104-148；supervisor.go:367-451）。
- 应用内 Inspector：一键 off→hovered→all，直接由 hit 区域渲染角色/标签/尺寸/层/8 类状态；验收：任意控件可描边并读数（inspector.go:13-44,70-99,119-157）。

## 11 对 Apex 的缺口与启示（可验收）
- 【缺口1·Web 目标】【推演】Apex 清单无 wasm32/web-sys/WebGL 依赖，无浏览器部署；Viva 用 WebGL2→Canvas2D 双渲染器跑同一组件并输出 ARIA。验收：`apex build --target web` 产出 stripped wasm+静态站点，目录/表格/编辑器在两种渲染器行为与像素一致，上下文丢失自动降级。
- 【缺口2·热重载语义】【推演】Apex snapshot.rs 自述 "restart + restore"，窗口重启；Viva 用宿主窗口 + worker 进程交换，保留焦点/指针/滚动并先验证候选。验收：`apex dev` 保存后窗口不消失、IME 组合不丢、失败构建保留旧画面。
- 【缺口3·剖分缓存】【推演】Apex PathRenderer.prepare 每帧调用 fill/stroke_aa_triangles 重建全部路径顶点（apex-render/src/paths.rs:114,130），无几何缓存；Viva 审计把同类"动画期反复剖分"列为首要修复（41% earcut，预期 1.5–2×）。验收：60 帧弹窗淡入淡出，首帧后 0 次三角化分配、顶点字节不变，仅实例区间上传。
- 【启示4·命中单源】把指针路由/键盘焦点/无障碍镜像/Inspector/headless 快照统一到一张 typed Hit 表，AT 动作复用输入路径；验收：改一次 hit 状态四处读取一致，AT Press 与鼠标 Click 产生同一事件序列（input.go:19-91；app/accessibility.go:37-93）。
- 【启示5·组件契约】Viva 102 组件 + 每组件 live example + 从源码生成的文档 + 符号存在性测试；验收：目录页枚举全部组件、每例可交互、生成文档引用缺失符号即测试失败（README.md:193-197；docs/README.md:27-37）。
- 【启示6·预算即测试】首帧/空闲/内存/上传量进入仓库基准并随机器与构建模式记录；验收：每次发布跑同一矩阵，超阈值即失败（benchmarks/*.md；m3-gallery-style:51-60）。

## 12 证据与已读文件
- 核心七件：internal/scene/scene.go、internal/render/store.go、app/painter.go、internal/devreload/{dev,supervisor}.go、inspector/inspector.go、internal/componentdemo/state.go（通读或按段精读）。
- 架构/渲染：internal/framebuild/framebuild.go、internal/render/batch.go、internal/platform/contract.go、softscene/scene.go、raster/raster.go、darwin/{core_render.m,shaders/scene.metal,native.m,core_text.m}、windows/renderer_windows.go、vulkan/vulkan_scene_linux.go、web/render_{gl,warp}_js.go（定位）。
- 上层：gfx/{canvas,theme,motion,layout,identity,embed,text_engine,state}.go、base/{page,frame,layout,layout_custom}.go、style/*.go、window/*.go、text/editor.go、field/field.go、document/document.go、components/button.go、ui/engine.go、internal/{input,interaction,semantic,gallery}。
- 文档/度量：README.md、docs/README.md、docs/initial-frame.md、docs/benchmarks/{2026-10-25-performance-audit,m1-retained-scene,m3-gallery-style,2026-12-01-cpu-fallback,2026-12-01-windows-d3d11-first-frame,2026-11-19-web-renderers}。
- Apex 对照：crates/apex-render/src/{paths.rs,quads.rs}、crates/apex-runtime/src/{snapshot.rs,accessibility.rs,presenter.rs}、crates/apex-platform/src/{services.rs,desktop.rs}、crates/apex-inspector/src/lib.rs。
- 已读文件数：约 70 个（viva 约 55、Apex 对照约 15）；仓库零改动，本分片为唯一写盘。

---

# 16. vello

## 0 快照
- 仓库：`rea/vello`（Linebender Vello），commit `ac1baf2`（2026-12-03，Upgrade to skrifa 0.50），工作树干净；MSRV 1.89（`README.md:98-100`）。
- 同仓三个渲染器：`vello_cpu`（SIMD CPU）、`vello_gpu`（CPU 预处理 + GPU 光栅/合成）、`research/vello_research`（compute 中心实验渲染器）（`README.md:18-44`、`ARCHITECTURE.md:3-9`）。
- 本分片主线为 Sparse Strips 两渲染器，compute 管线作对照；许可证 Apache-2.0/MIT（`README.md:136-154`）。

## 1 定位与架构
- 定位：面向 GUI/创作工具/科学可视化的高性能 2D 矢量渲染库，对标 Skia/Cairo（`README.md:86-96`）。
- Sparse Strips：路径展平→4×4 tile 分箱→水平条带；覆盖率只保留在路径边界，内部区域紧凑表示（`ARCHITECTURE.md:21-28`）。
- 共享层：`vello_common`（几何、tiling、paint、filter、strip）、`glifo`（字形运行）、`vello_tests`（快照/场景），两渲染器只在执行端分叉（`README.md:65-78`、`vello_common/src/record.rs:4-13`）。
- compute 渲染器：编码→Resolver 打包→Recording→WgpuEngine 派发，用前缀和并行化传统串行步骤（`ARCHITECTURE.md:50-61`、`vello_research/src/render.rs:135-160`）。
- 双着色器体系：vello_gpu 用 WESL 生成 WGSL/GLSL+反射（WebGL2）；compute 用 WGSL 自定义 `import/ifdef` 预处理（`ARCHITECTURE.md:92-107`）。

## 2 核心数据结构
- `Strip{x,y,packed_alpha_idx_fill_gap:u32}`：bit31=fill_gap，低 31 位=alpha 缓冲索引；哨兵 x=u16::MAX（`vello_common/src/strip.rs:15-28,198-220`）。
- 段：`StripAlphaFillSegment{fill,alpha_idx}` 与 `StripFillSegment{tile_x0,tile_x1,tile_y}` 以 tile 为单位（`strip.rs:30-112`）；存储为 `StripStorage{strips:Vec<Strip>,alphas:Vec<u8>}`（`strip_generator.rs:19-26`）。
- Tile 固定 4×4 像素；`packed_winding_line_idx` 低 5 位存 T/B/L/R/W 边掩码、高 27 位存线索引；行活跃度用 `CulledWindings.active:Vec<u32>` 位图（`tile.rs:220-266,44-57`）。
- compute 编码：`Encoding{path_tags,path_data,draw_tags,draw_data,transforms,styles,resources,n_paths,...}` 多并行流（`vello_encoding/src/encoding.rs:25-53`）；`Layout` 记录各流打包偏移（`resolve.rs:16-39`）。
- 画笔：`Paint::{Solid,Indexed}` + `EncodedPaint::{Gradient,Image,BlurredRoundedRect}`（`vello_common/src/paint.rs:44`、`encode.rs:538-547`）。
- 状态：`RenderState{paint,stroke,fill_rule,blend_mode,tint,transforms}`（`render_state.rs:12-27`）；`ViewportState` 管理裁剪与条带生成器栈（`viewport.rs:15-34`）。

## 3 帧循环与失效
- 库内无事件循环：宿主每帧重建场景再整帧提交；示例在 RedrawRequested 中 `fragment.reset()`→绘制→`scene.reset()`→`append`→`render_to_texture`（`research/examples/with_winit/src/lib.rs:493-552,561-633`）。
- vello_gpu 同样每帧 `scene.reset()`（`vello_gpu/examples/winit/src/main.rs:296,331`）；reset 清空 strips、encoded paints、recorder、视口与状态（`vello_gpu/src/scene.rs:979-993`）。
- 无节点级失效/脏矩形：失效只在资源缓存层——管线缓存、持久 image atlas 复用或重建、图像 dirty/override、字形缓存 before/after 钩子（`vello_research/src/lib.rs:403-406,538-557`、`render.rs:160-177`、`vello_cpu/src/render.rs:70-81`）。
- 【推演】因此重绘粒度为整场景；`ResetOptions{size,shrink}` 用于跨帧改尺寸并按需释放内存（`vello_common/src/reset.rs:7-16`、`vello_gpu/src/scene.rs:995-1005`）。

## 4 渲染管线
- Sparse Strips 执行：vello_cpu 按条带行分桶后 SIMD/多线程细光栅；vello_gpu 把 strip+paint 调度为 GPU render pass（`record.rs:4-13`、`vello_cpu/src/dispatch/mod.rs:17-75`、`vello_gpu/src/schedule/execute.rs:18-66`）。
- vello_gpu 每帧：场景预编码 paint→Schedule→`Renderer::render` 记录 encoder；`GpuStrip` 每实例字段为 x,y,width,dense_width,col_idx,payload,paint_flag,depth_index（`render/common/scene_preparer.rs:25-110`、`render/wgpu/mod.rs:244-311`、`render/common/mod.rs:282-301`）。
- GPU 光栅：普通顶点/片元管线读 alpha 纹理与 encoded-paint 纹理，支持 solid/图像/线性/径向/扫掠渐变/模糊圆角矩形/外部纹理，矩形可走单 quad 快路径（`vello_gpu_shaders/shaders/render.wesl:1-24,53-71,98-130`）。
- 图层调度：自底向上、惰性分配、按 round 合批；奇偶深度层在两类中间纹理页间 ping-pong，活跃分配不超过最大层深（`schedule/mod.rs:24-94`）；filter 层用对偶临时区多 pass，非默认 blend 先写 scratch 再回拷（`schedule/mod.rs:101-119`、`blend.rs:17-34`）。
- compute 管线：pathtag_reduce/scan→bbox_clear→flatten→draw_reduce/leaf→clip_reduce/leaf→binning→tile_alloc→path_count/tiling→backdrop→coarse→fine；几乎全为 compute dispatch，仅末尾 fine 写纹理，coarse 生成 `CMD_FILL/SOLID/COLOR/GRAD/IMAGE` 的 PTCL 命令流；tile 为 16×16、256 线程/workgroup，而 Sparse Strips 用 4×4（`vello_research/src/render.rs:250-505,559-617`、`coarse.wgsl:64-130`、`shared/config.wgsl:46-51`、`tile.rs:261-266`、`vello_gpu/src/lib.rs:250-253`）。
- 像素与合成：统一 premultiplied RGBA8（`pixmap.rs:18-32`）；compute 输出 `rgba8unorm` storage texture（`fine.wgsl:43-50`）；16 种 Mix + Compose 混合（`shared/blend.wgsl:6-22`）；AA 支持 Area/MSAA8/MSAA16（`vello_research/src/lib.rs:176-195`）。

## 5 布局（N/A）
- 无布局引擎：几何以用户坐标 + `Affine` 传入，仅按视口尺寸裁剪；`render_with` 文档明确 size 是场景边界而坐标可越界裁掉（`vello_cpu/src/render.rs:860-887`）。
- 约束求解/流式排版属上层（Xilem/Parley 等），仓库不含 Taffy 类算法；与 Apex `apex-layout` 无可对照物。

## 6 文本（N/A 说明）
- 无整形/换行/光标：只有字形运行入口 `Scene::glyph_run` 与 compute 的 `Scene::draw_glyphs`，字形与位置由上层整形器给出（`vello_gpu/src/scene.rs:738-750`、`vello_research/src/scene.rs:452-491`）。
- 字形光栅与缓存存在：`glifo` 共享字形运行；vello_cpu 有字形准备缓存与图集，compute 资源含 glyph_runs/glyphs/normalized_coords（`README.md:71-72`、`vello_cpu/src/render.rs:45-53`、`vello_encoding/src/encoding.rs:95-153`）。
- 结论：文本“渲染”具备，“排版/编辑/选区”N/A。

## 7 输入与无障碍（N/A）
- 纯渲染库：无输入事件、焦点、无障碍树；窗口/事件由示例的 winit 层负责（`research/examples/with_winit/src/lib.rs:493-640`）。
- 全仓无 accesskit 依赖（仅示例注释提到辅助技术会阻塞主线程，`with_winit/src/lib.rs:91`）；无障碍需宿主 UI 框架提供。

## 8 主题/材质（N/A）
- 无主题 token/样式系统；材质等价物是 `PaintType`（solid/gradient/image）+ `Tint` + `BlendMode`，编码为 `EncodedPaint` 供 GPU 采样（`paint.rs:44`、`encode.rs:538-547`、`render_state.rs:12-27`）。
- 无主题切换机制：颜色/画笔由调用方逐 draw 设置并 reset（`vello_gpu/src/scene.rs:898-932`）。

## 9 动画（N/A）
- 无时间线/缓动/关键帧；动画由宿主每帧重编码场景驱动（示例把 `elapsed` 放进 `SceneParams.time`，`with_winit/src/lib.rs:526-537`）。
- 【推演】无帧间插值数据结构，性能上限取决于整帧重建/调度开销，而非增量动画。

## 10 独特能力（可验收）
- 同一 Strip 表示双后端：同场景可走 CPU SIMD 多线程或 GPU 顶点/片元（不需 compute，可 WebGL2），便于确定性对照（`ARCHITECTURE.md:21-42`、`vello_gpu/src/lib.rs:8-47`）。
- 精确面积 AA/MSAA 可选：Area/Msaa8/Msaa16 在创建期裁剪管线集，可按场景切换（`vello_research/src/lib.rs:176-195,368-370`、`render.rs:563-617`）。
- 图层纹理 atlas 调度：任意嵌套层树在不超过最大层深的中间纹理数内完成；超出配置返回 `IntermediateTextureError::LimitReached`（`schedule/mod.rs:58-94`、`vello_gpu/src/lib.rs:221-248`）。
- 完整混合语义：16 种 Mix + Compose；非默认 blend 独立 pass + scratch 回拷，根目标自动转中间层（`shared/blend.wgsl:6-22`、`schedule/mod.rs:112-119`）。
- 全 GPU 前缀和管线：路径计数/裁剪归约/分箱/瓦片分配均在 compute 内并行；线性资源不足由 `bump.failed` 置位而非越界（`render.rs:250-505`、`coarse.wgsl:68-86`）。
- 编码可增量组合：`Encoding::append` 支持带变换拼接并重映射 glyph/ramp/image patch（`encoding.rs:94-170`）；图像 atlas/渐变 ramp 有缓存与驱逐（`render.rs:160-200`）。

## 11 对 Apex 缺口与启示
- G1 覆盖表示缺失：Apex 以 CPU 三角化 `PathPrim::triangles` 生成顶点、解析 AA 在片元（`crates/apex-render/src/paths.rs:1-60`、`crates/apex-scene/src/path.rs`），复杂路径顶点量随几何膨胀且每帧重建；Vello 的 strip 把覆盖与颜色解耦、alpha 仅存边界（`vello_common/src/strip.rs:15-28`、`tile.rs:220-266`）。启示：引入 tile/coverage 中间层并缓存三角化；可验收指标=复杂路径顶点数/内存与 AA 一致性快照。
- G2 离屏图层/合成缺失：Apex 仅有 `layer:i32` 排序与 damage，无 opacity/blend/mask/filter 离屏合成（`crates/apex-scene/src/graph.rs:22,275-310`、`docs/GAP-ANALYSIS.md:78`）。Vello 的惰性 atlas 调度 + blend/filter pass 是完整范式（`schedule/mod.rs:96-119`）。启示：毛玻璃/阴影/混合需先有层纹理与合成 pass；可验收=层树渲染正确性与中间纹理上限。
- G3 跨后端共享光栅 IR：Apex 的 wgpu 路径与 `apex-software` 光栅是两套独立实现，仅靠黄金图对照（`crates/apex-render/src/quads_tests.rs:14`、`crates/apex-software/src`）；Vello 用同一 strips 供 CPU/GPU（`ARCHITECTURE.md:30-42`）。启示：抽出共享 tiling/coverage 表示；可验收=CPU/GPU 像素差在阈值内一致。
- G4 每帧数据复用：Apex 有 16×16 damage（`crates/apex-scene/src/damage.rs:1-9`）但渲染端仍重建顶点/绑定；Vello 的 Encoding append + 资源 dirty 标记可参考（`encoding.rs:94-170`、`vello_research/src/lib.rs:538-557`）。启示：按 damage 与资源脏标记缓存 GPU buffer【推演】。

## 12 证据与已读文件
- 文档：`README.md`、`ARCHITECTURE.md`、`vello_toy/README.md`。
- vello_common：`src/{lib,strip,strip_generator,tile,pixmap,encode,paint,record,reset,viewport,render_state}.rs`（部分节选）。
- vello_cpu：`src/render.rs`、`src/dispatch/mod.rs`；vello_gpu：`src/{lib,scene,blend,draw}.rs`、`src/schedule/{mod,execute}.rs`、`src/render/{wgpu/mod,common/mod,common/scene_preparer}.rs`。
- 着色器：`vello_gpu_shaders/shaders/render.wesl`、`research/vello_shaders/shader/{coarse,fine}.wgsl`、`shared/{blend,config}.wgsl`。
- compute：`research/vello_research/src/{lib,render,wgpu_engine,scene}.rs`、`research/vello_encoding/src/{lib,encoding,resolve,path,config}.rs`、`research/examples/with_winit/src/lib.rs`、`vello_gpu/examples/winit/src/{main,render_context}.rs`。
- Apex 对照（只读）：`crates/apex-render/src/{lib,paths,retained}.rs`、`crates/apex-scene/src/{lib,damage,graph}.rs`、`crates/apex-text/src/{lib,atlas}.rs`、`docs/{APEX,GAP-ANALYSIS}.md`。

---

# 17. Ely-GPUI-Components

## 0 快照
- 31 个 `ely-*` crate：core/gallery/debug/desktop 等支撑件 + 20 余个业务垂直；ely-core 342 个 .rs、88,982 行（本代理 find+wc 统计）。
- 定位：GPUI 组件库，全部组件明暗双版，暖灰低饱和，"颜色承载语义而非装饰"（README.md:3-5）；gpui-pre 0.3.15（README.md:14-16）。
- 范围：T00-T60 任务，覆盖基础控件→表单/浮层→图表/金融→编辑器/终端/Git→文档/协同/AI→日历/项目/画布→DevTools/设置/地图（TASKS.md:19-152）。
- 成熟度：无 crate 标记 stable，公共 API 待 owner 签署（README.md:70）；T49/T56/T60 未勾选（TASKS.md:180-197）。

## 1 定位与架构
- 三层：ely-core 提供 theme/motion/i18n/primitives + 第 1-14 章通用组件（ely-core/src/lib.rs:1-40）；垂直 crate 只消费 core 主题与基础件（ely-charts/src/lib.rs:4）。
- 组合契约：能力 trait `Sizable/Disableable/Selectable/Changeable` 统一 30/19/5/80 个组件（docs/adr/0048-capability-traits.md:5）；87 个组件实现 `ParentElement`（docs/adr/0049-containers.md:5）。
- 全局单例：`Theme`、`I18n` 均为 `gpui::Global`；一次 `init` 校验资产、注册字体/主题、绑定 Tab 与 F6（ely-core/src/lib.rs:50-94）。
- 垂直切片各自成 crate：charts 17 类图、editor、documents、devtools、finance、canvas 等只共享 core（ely-charts/src/lib.rs:35-64）。
- Gallery 即活规范：44 页 `stories.json`，URL 可指定 page/story/theme（README.md:41-50；crates/ely-gallery/stories.json:1）。

## 2 核心数据结构
- `Theme`：mode/high_contrast/color_blind_safe/transition/custom[2]/colors/density/radius_scale/font_scale/字体族/reduced_motion/platform（ely-core/src/theme/mod.rs:52-78）。
- `Palette`：36 个语义色 + `chart[8]` + `ansi[16]` + `Syntax`(13)，按字段名寻址，未知 token panic（ely-core/src/theme/palette.rs:59-73,111-194）。
- 尺寸令牌：Density/ControlSize/TextSize/Radius/Elevation/ContainerSize 统一换算为 Rems（ely-core/src/theme/tokens.rs:124-564）；垂直章另有 ChartSizes 等 measures（ely-core/src/theme/measures.rs:9-51）。
- `CodeEditor`：Buffer + `Vec<Selection>` + `History<Snapshot>` + `Marks`（诊断/背景/Inlay/CodeLens/Ghost/Diff/Git/断点/anchors）+ `Frame`（ely-editor/src/state.rs:144-172,82-98）。
- 图表 `Plot`：labels/names/values + `Layout(Scene→Geometry)` + `Tips` + Pick(Band/Point/Dot) + 规则/注释/缩放（ely-charts/src/plot.rs:35-105）；Geometry 存 Rect/Line/Dot（ely-charts/src/geometry.rs:37-73）。
- `RenderSurface`：Draw 闭包 + `Drawn{size,revision,frame}`，宿主交回 BGRA RenderImage（ely-rendering/src/surface.rs:11-18,30-57）。

## 3 帧循环与失效
- 沿用 GPUI 帧循环；组件用 `cx.notify()`/`refresh_windows()` 标脏，只显式请求下一帧（ely-editor/src/state.rs:547-556）。
- 主题切换是 280ms 全调色板插值：8ms 后台 timer 循环，generation id 防旧动画覆盖，逐帧刷新窗口（ely-core/src/theme/mod.rs:30,206-231）。
- 动画帧显式请求：`Transition` 在 share<1 时 `request_animation_frame`（ely-core/src/motion/transition.rs:104-108）；图表 Glide 跟值时同（ely-charts/src/plot.rs:113-117）。
- 指针热路径写入 `Entity<State>` 后 notify，仅命中索引变化时重绘（ely-charts/src/pointer.rs:232-274）。
- 光标闪烁为 530ms 后台 Task，仅 focus 时运行，失焦即释放 Task（ely-editor/src/state.rs:126,536-559）。
- `RenderSurface` 只在设备像素尺寸或 revision 变化时重绘，替换后 `window.drop_image`，元素释放时再清 atlas（ely-rendering/src/surface.rs:79-102,63-70）。

## 4 渲染管线
- 主路径为 GPUI 元素树（taffy 布局 + prepaint + paint）；Ely 以 div/StyledText 组合，自绘处下探 canvas（ely-editor/src/view.rs:265-434）。
- 图表三段式：渲染期生成 Geometry，canvas 内用 `paint_quad`/`PathBuilder` 画线柱与十字线，标签/图例/tooltip 仍是普通元素（ely-charts/src/plot.rs:159-223；ely-charts/src/pointer.rs:119-195）。
- 编辑器用 `uniform_list` 只构建可视行，`StyledText::with_highlights` 承接语法色；minimap 用 canvas 画色块与视口（ely-editor/src/view.rs:331-339,142-224）。
- 文本输入经 canvas 上的 `ElementInputHandler` 接入 GPUI/IME，根节点声明 `Role::MultilineTextInput`（ely-editor/src/view.rs:387,417-432）。
- `RenderSurface` 把宿主帧当图片贴入布局盒：`paint_image(bounds,bounds,Corners::default(),frame,0,false)`（ely-rendering/src/surface.rs:105-119）。
- 帧契约由断言守住：`frame_count()==1` 且尺寸必须等于请求的设备像素尺寸（ely-rendering/src/surface.rs:140-149），【推演】因此不适合逐帧变尺寸的 GPU 直出。

## 5 布局
- 全库以 Rems 表达尺寸，`px_to_rems(value/16)`；字体/图标乘 font_scale，圆角乘 radius_scale（ely-core/src/theme/tokens.rs:120-138,166-177,522-545）。
- 控件高度/内边距 = ControlSize × Density：24/28/32 与 ±4，衬距 8/12/16 与 ±2（ely-core/src/theme/tokens.rs:124-153）。
- 主题内置页面几何：sidebar 56/240、sheet 380、titlebar 32、pane_min 160、handle 命中 6、tooltip 最宽 256（ely-core/src/theme/tokens.rs:188-216,457-520）。
- 图表 frame = 盒尺寸减 gutter/foot/inset；横向图的 gutter 用 text_width 实测量宽并夹到半宽（ely-charts/src/plot.rs:137-151）。
- 滚动：`bring_into_view` 求最小位移；Tab 聚焦时 `reveal_when_focused` 只滚一次；overlay 滚动条自动淡出（ely-core/src/layout/scroll.rs:18-67,107-130）。
- 87 个容器实现 `ParentElement`，含 SplitPane/MultiChartLayout/InfiniteCanvas 等原特殊容器（docs/adr/0049-containers.md:5）。

## 6 文本
- 字体基座 Inter/JetBrains Mono，字号 11/12/13/14/16/20/24/32 且乘 font_scale（ely-core/src/theme/mod.rs:67-69；tokens.rs:63-82,522-535）。
- 语义文本 Title/Subtitle/Paragraph/Label/Caption/Overline/Heading 固化字号、字重、颜色、行高（ely-core/src/typography/text.rs:42-147,190-273）。
- `tabular` 开 tnum 对齐数字列；`literal` 关 calt/liga，避免 `==` 连字（ely-core/src/typography/text.rs:10-22）。
- 富文本用 `StyledText::with_highlights` 承接编辑器逐 span 语法色（ely-editor/src/view.rs:123-126）。
- i18n 为全局 catalog，缺键/缺参 panic；RTL 消息前插 U+200F，因 gpui 不设段落方向（ely-core/src/i18n/mod.rs:101-114,120-133）。
- 图表用 text_width 量轴标签决定 gutter，提示与轴复用同一主题字号（ely-charts/src/plot.rs:139-147）。

## 7 输入与无障碍
- `FocusScope` 独占 Tab/Shift-Tab；root 在焦点元素离树时收回焦点；trap 循环直到容器自身（ely-core/src/primitives/focus.rs:34-101,121-194）。
- 覆盖层 `Takeover` 记住打开前焦点并归还；未关闭即被丢弃的 overlay 会被回溯清扫（ely-core/src/primitives/focus.rs:196-318）。
- 每个焦点停靠点须有 role+name：gallery `--audit` 走 44 页 2,272 个停靠点全过，首轮曾 846 处失败（docs/adr/0050-every-focus-stop-has-a-role-and-a-name.md:5）。
- 编辑器根节点 `Role::MultilineTextInput` + aria_label；IME 组合期保存 Snapshot，提交后才记 undo（ely-editor/src/view.rs:387-388；state.rs:155-157,522-533）。
- 减少动态：duration 降 1ms、光标不闪、Stagger 步长 0，并同步 `cx.set_reduce_motion` 给 gpui 自身动画（ely-core/src/motion/curve.rs:27-33；transition.rs:176-180；theme/mod.rs:184-190）。
- interaction crate 另给 Resizable/Rotatable/RovingFocus/SelectionArea/ScrollSync（ely-interaction/src/lib.rs:1-20；roving.rs:1-176）。

## 8 主题/材质/视觉
- 暖灰体系：light bg `#fcfaf7`、dark `#252525`（不用纯黑）；accent 在 light 是墨色、dark 是米白（ely-core/src/theme/palette.rs:231-374）。
- 语义契约"组件读 token，绝不写字面量"：36 色覆盖 fg 四级、soft 状态底、glass、shimmer、tooltip、paper/ink（palette.rs:112-194）。
- 高对比只强化 Ely 自有 palette 的边框与次级文字；色盲安全图色 8 条各 ≥3:1 且三类色盲可分（palette.rs:209-219,292-298,365-371）。
- 阴影 3 级 × 明暗 2 套，多图层 BoxShadow；glass token 供模糊面板（theme/tokens.rs:549-563；palette.rs:174-175）。
- 切换是整 Palette 全字段 HSLA 插值，280ms ease_in_out_cubic；支持 owner 自定义 palette（theme/mod.rs:192-231；palette.rs:46-53）。
- 平台主题可替换：桌面 crate 的 follow_omarchy 跟随系统主题（README.md:39）；Platform 进入 Theme 供标题栏/键帽绘制（theme/mod.rs:74-75）。

## 9 动画
- 时长令牌 FAST 120 / BASE 200 / SLOW 320 / THEME 280ms，位移 NUDGE 4px；reduced_motion 一律 1ms（ely-core/src/motion/curve.rs:7-33）。
- 曲线：ease_out_cubic、ease_in_out_cubic、阻尼 spring（过冲 <5% 后收敛）（curve.rs:40-62）。
- 在场/离场：Transition 离场期间仍绘制内容，避免布局跳动；Stagger 每子项 60ms 错峰（motion/transition.rs:83-119,173-195）。
- `PageTransition` 新页压在旧页上，旧页上方放拦截指针的层；切换中反向可掉头；`Page::shared` 子元素跨页滑翔（motion/page.rs:109-165）。
- 效果库：Blink/Flash/Glow/Marquee/Pulse/Shake、Confetti/Particles/Ripple、Shimmer 骨架、Progress/Skeleton/Reorder（motion/mod.rs:17-30）。
- 图表自身也动画：Glide 以 SLOW 跟值；焦点圆环/十字线逐帧重绘（charts/plot.rs:113-117；pointer.rs:156-181）。

## 10 独特能力（可验收）
- RenderSurface：元素级"宿主绘制帧"原语；验收=尺寸/revision 变才重绘、旧帧离开 atlas、帧数/尺寸不符即失败（ely-rendering/src/surface.rs:20-58,130-157）。
- 44 页 Gallery + URL 切片 + 三平台截图：验收=单 story 单主题可渲染，capture 输出明暗两套 PNG（README.md:41-50）。
- 全量 a11y 审计：验收=`gallery --audit` 0 失败，2,272 个焦点停靠点全有 role/name（docs/adr/0050:5）。
- 垂直参考实现：17 类图表、带 minimap/sticky/fold/IME/内联 chat 的编辑器、JSON/YAML 树查看器与资源监控（charts/lib.rs:35-64；editor/state.rs:144-172；devtools/document.rs:145-182；devtools/monitor.rs:59-140）。
- 主题能力：自定义 palette、色盲安全图色、高对比、Omarchy 跟随（palette.rs:209-219；README.md:39）。
- 与 gpui-kit 同窗共存：同一 Assets、两个 init、根 FocusScope 包裹（README.md:35）。

## 11 对 Apex 缺口与启示（可验收）
- 缺口1 令牌深度与状态矩阵：Apex 仅 11 色 token、3 档字号/间距/圆角，缺 elevation/动效/控件高度 token，状态矩阵不全（docs/GAP-ANALYSIS.md:44,126-134,389-395）。Ely 给到 36 语义色+8 图色+16 ANSI+13 语法色+3 级阴影+密度缩放。验收=组件私有字面色 0 处、快照覆盖 rest/hover/pressed/focus/disabled/invalid。
- 缺口2 组件规模与统一能力面：Apex 目录约 40 个基础控件（docs/components.md:1-44），apex-components 中未见 Sizable/Disableable/Selectable/Changeable/ParentElement 统一 trait；Ely 为 30/19/5/80 实现 + 87 容器 + 44 页组件面。验收=泛型函数同时接受 Button/Switch/Slider 可编译；组件清单对齐 44 页。
- 缺口3 焦点视觉与 a11y 覆盖：Apex 只有单色 2px 焦点条、键盘可见性弱（GAP-ANALYSIS.md:134）；Ely 要求每个停靠点 role+name 且 2,272 点审计通过。验收=焦点审计 0 失败、焦点环对比度 ≥3:1。
- 对齐项：Apex 已有 bitmap 缓存 `RenderSurface`（apex-runtime/src/pacer.rs:194-236）与 focus trap/焦点恢复（apex-components/src/focus.rs:14-64）；【推演】Ely 可借鉴的增量只有元素级 atlas 释放与帧契约断言（ely-rendering/src/surface.rs:63-70,140-149），不必重写。
- 启示：Theme+I18n+measures 单点全局注入，比分散配置更利于一致性验收（ely-core/src/theme/mod.rs:78；measures.rs:9-51）。
- 启示：Gallery 兼作视觉/无障碍/回归验收台，比单测更快暴露 token 与焦点问题（README.md:41-50；ADR 0050:5）。【推演】

## 12 证据与已读文件
- 规范：README.md(83)、TASKS.md(234)、crates/ely-gallery/stories.json(44 页)。
- 核心：ely-core/src/{lib.rs(105), theme/mod.rs(232), theme/tokens.rs(568), theme/palette.rs(415), theme/measures.rs(436), motion/curve.rs(92), motion/transition.rs(195), primitives/focus.rs(371), primitives/capability.rs(130), typography/text.rs(273), i18n/mod.rs(约 160), layout/scroll.rs(443)}。
- 垂直：ely-charts/src/{lib.rs,plot.rs(253),pointer.rs(325),geometry.rs(447)}；ely-editor/src/{state.rs(584),view.rs(435)}；ely-devtools/src/{document.rs(248),monitor.rs(152)}；ely-rendering/src/surface.rs(157)；ely-interaction/src/lib.rs。
- ADR：0023/0048/0049/0050；Apex 对照：docs/GAP-ANALYSIS.md、docs/components.md、crates/apex-runtime/src/pacer.rs、crates/apex-components/src/{focus.rs,theme.rs}。
- 约束：只读仓库，仅写本分片；未编译、未跑测试。

---

# 18. Winc

> 根：`/Users/nianjiu/Worksapce/apex/rea/Winc`；只读分析，未改动仓库，未构建/未跑测试。

## 0 快照
- 定位：Rust 2024 / 1.99.1 原生桌面编辑器，CPUI 自绘 UI，macOS/Linux/Windows；GPL-3.0-or-later（`README.md:18-21,110-112,203`）。
- 体量：17 个 `winc-*` 库 crate + 可执行 `winc` + `xtask`；按职责拆为内核、界面、平台三圈（`README.md:133-154`，`crates/` 目录）。
- 指标：冷启动首帧 95 ms、100 MB 文件内存 35 MB、3.9 GB/4100 万行打开 154 ms、按键到帧 1.0 ms、滚动帧 0.6 ms（`README.md:36-42`）。
- 功能面：多光标/查找替换/分栏/原生输入法/平滑滚动、Vim、9 个内置 LSP 服务器、外部格式化、Markdown/图片/SVG/PDF/LaTeX/Word/表格预览、Git、SSH 远端、终端、16 套内置主题（`README.md:48-64`）。
- 视觉资产：内置 8 浅 8 深共 16 套主题，另有 JSONC 用户主题、VS Code 主题导入与壁纸「幕」主题（`crates/winc-app/src/theme/list.rs:104-149`，`crates/winc-app/src/theme/veil.rs:1-7`）。

## 1 定位与架构
- `winc` 仅调用 `winc_app::run`；`run` 读配置/状态、恢复现场、建事件循环，Clap 之外的一切在 `winc-app`（`crates/winc-app/src/lib.rs:73-90,375`）。
- 内核无界面：`winc-editor` 不做绘制，所有位置为 char 偏移（`crates/winc-editor/src/lib.rs:1-6`）；`winc-syntax` 只出 token 类别（`crates/winc-syntax/src/lib.rs:1-4`）；`winc-vim` 不依赖窗口/渲染（`crates/winc-vim/src/lib.rs:1-9`）；`winc-preview` 只认字节和文本（`crates/winc-preview/src/lib.rs:8-10`）。
- 依赖方向：`winc-app` → `winc-editor`（core/syntax/preview/search/lsp/backend）；`winc-typeset`/`winc-vim`/`winc-pty` 由 `winc-app` 直接使用；`winc-config`/`winc-i18n`/`winc-emoji` 横切（`README.md:137-154`，`crates/winc-editor/Cargo.toml:12-19`，`crates/winc-app/Cargo.toml:12-26`）。
- 多窗口：每窗口一个 `App`，`Winc` 路由 `Envelope{Recipient::Window|Active, UserEvent}`；LSP Hub、剪贴板与文件交接在各窗口间共享（`crates/winc-app/src/winc.rs:39-80,204-208`）。
- 【推演】这是「专业内核 + 薄平台壳」结构，而非通用 UI 框架；可迁移价值在内核契约（Lines/Highlighter/Host/协议），不在窗口 chrome。

## 2 核心数据结构
- `Editor{documents, active, panes, workspace, bookmarks, folds, preview_defaults}`；前台窗格标签在前、其他窗格随后，窗格树为 `Node::Split{axis, share}`（`crates/winc-editor/src/lib.rs:73-107`，`panes.rs:20-31`）。
- `Document` 同时承载文本、选区、撤销、高亮、编码/缩进、折叠、书签、多光标、粘滞缓存、图片/表格/差异/日志/十六进制/终端/阅读视图（`crates/winc-editor/src/document.rs:471-620`）。
- 文本 `Content = Rope | Box<LargeText>`；`LargeText{original, added, pieces, chars_before, lines_before, last_line}` 原文留磁盘、改动进缓冲、片段表 + 前缀索引、最近行缓存（`crates/winc-editor/src/document/content.rs:11-20`，`crates/winc-editor/src/document/large.rs:87-115`）。
- 高亮状态为每行行首 `LineState`（≤4 字节），token 仅 `(start,end,kind)`（`crates/winc-syntax/src/lexer.rs:12-23,50-108`）。
- LSP 侧 `Client` + `Shared` + `Pending{uri,revision,deadline,kind,sent}`；诊断按 URI 覆盖，事件按批唤醒（`crates/winc-lsp/src/client.rs:149-156,378-389,425-431`）。
- 终端协议为 `[u32 长度][u8 类型][载荷]`（`MAGIC="winc-pty"`、`VERSION=10`、上限 64 MiB）；Vim 为模式位集 + `ENTRIES` 前缀树 + `Host` trait（`crates/winc-pty/src/protocol.rs:1-34`，`crates/winc-vim/src/command.rs:1-4,14-33`，`host.rs:286`）。

## 3 帧循环与失效
- `winit::ApplicationHandler`：`about_to_wait` 取各窗口最早 tick，`ControlFlow::Wait`/`WaitUntil`，无动画即休眠（`crates/winc-app/src/winc.rs:1326-1330`）。
- 失效是全窗布尔 `frame.dirty`；`request_redraw` 置脏并顺带触发文件树后台读取（`crates/winc-app/src/app/lifecycle.rs:32-55`，`crates/winc-app/src/app.rs:932-936`）；【推演】无脏矩形，交互重绘为整窗。
- `RedrawRequested → App::redraw`：不可见跳过；当前标签未读完则保留上一帧；否则 `prepare_frame`（LSP、Vim、动画、滚轮滑行、布局、搜索/图片推进）后整帧重绘（`crates/winc-app/src/app/lifecycle/events.rs:328`，`crates/winc-app/src/app/lifecycle/window.rs:824-890`）。
- 绘制前清 `dirty`，绘制中再次提出的重绘留到下一帧；高亮未算完或大文件查找未完成时绘制后立刻再脏，不等刷新率（`crates/winc-app/src/app/lifecycle/window.rs:879-881,911-931`）。
- 动画帧率由显示链接（macOS 14+/Windows）或 `next_frame` 计时器安排；呈现缓冲被占满时延迟两个间隔重试（`crates/winc-app/src/app/animation.rs:494-517`）。
- `WINC_FRAME_LOG` 每 5 s 输出 draw p50/p95/max、慢帧、指针到帧延迟、跳帧与回收 surface；静态画面零绘制，交互帧靠 CPU 绘制速度兜底（`crates/winc-app/src/frame_log.rs:13,87-144`）。

## 4 渲染管线
- 单入口 `view::draw(app, frame)`：清空并重建命中区 → 底色 → 侧栏 → 各窗格（前台最后）→ 终端/Git 面板 → 状态栏/圆角 → 浮层/提示（`crates/winc-app/src/view.rs:138-210`）。
- `FrameRenderer::draw(|frame| view::draw(...))` 提交一帧；滚动帧由 `begin_scroll_frame`/`end_scroll_frame` 包裹（`crates/winc-app/src/app/lifecycle/window.rs:848-852`）。
- 渲染是 CPU 光栅（CPUI `cpui-render`）；macOS 帧直接写入 IOSurface，不用 wgpu/Metal 场景图（`README.md:133`）。
- 绘制与命中同源：绘制时把可点击矩形收集进 `app.hits`，点击用 `layout::hit` 取第一命中（`crates/winc-app/src/view.rs:146-147`，`crates/winc-app/src/layout.rs:251-258`）。
- 设置/弹窗动画用上一帧 `Capture` 快照做淡出与换页，避免重绘底层（`crates/winc-app/src/app/animation.rs:114-170`，`crates/winc-app/src/view.rs:141-145`）。
- 【推演】保留的是应用模型而非场景树；每帧立即模式式重画整窗，绘制列表不缓存。

## 5 布局
- `Layout::compute(width,height,panel_width,shown,search_rows,picker_rows,gutter_width,status_height)` 一次产出约 30 个区域（`crates/winc-app/src/layout.rs:34-128,216-248`）。
- 单位逻辑像素，原点窗口左上；布局模块是绘制与点击的唯一几何来源（`crates/winc-app/src/layout.rs:1-4`）。
- 宽度先 `.round()` 再算侧栏起点，避免拖动分隔条时小数造成整列抖动（`crates/winc-app/src/layout.rs:133-138`）。
- 侧栏以 `shown∈[0,1]` 分数露出，卡片向窗口外平移；隐藏时 `right()<=0`，动画中禁用分隔条（`crates/winc-app/src/layout.rs:38-44,156-159`）。
- 滚动模型：底部 40% 过滚（`OVERSCROLL=0.4`）；标尺把显示行映射到轨道；滑块最短 24 px（`crates/winc-app/src/layout.rs:327-343,381-474,553-567`）。
- 【推演】无约束求解器，编辑器 chrome 的手工固定矩形（子模块 dialog/overlays/settings/workspace/wrap）；与 Apex 的 Taffy 布局是两条路线（`crates/winc-app/src/layout.rs:17-30`）。

## 6 文本
- 行接口 `Lines{line_start,line_of,line_content,...}` 统一 `Rope` 与大文件，字符为坐标单位（`crates/winc-core/src/text/lines.rs:120-130`，`crates/winc-editor/src/document/content.rs:59-146`）。
- 阈值：超过 16 MiB 按大文件打开，超过 4 GiB 拒绝，开头 8 KiB 含 NUL 判为二进制；大文件行索引在打开时并行扫描建立（`crates/winc-search/src/file.rs:12-32`，`crates/winc-editor/src/document.rs:413-419`，`crates/winc-editor/src/document/large.rs:116-160`）。
- emoji 规则独立 crate，宽度、折行、渲染、终端共用；一个 emoji 序列占 2 列（`crates/winc-emoji/src/lib.rs:1-4`，`crates/winc-core/src/text/lines.rs:402-460`，`crates/winc-core/src/text/wrap.rs:363-375`）。
- 高亮按行缓存、编辑行起失效、单帧预算 4000 行；远跳用 `state_near` 从 4000 行前起扫，代价是超长块结构可能误着色（`crates/winc-syntax/src/lib.rs:31-49,73-105,129-165`，`crates/winc-app/src/view/editor.rs:83`）。
- 查找替换按 8 ms 时间片推进、带检查点与按需重填窗口（`crates/winc-editor/src/editing/search.rs:27,400`）；大文件折行是后台 `WrapJob`（`crates/winc-editor/src/editing/folding/wrapping.rs:144-160`）。
- 预览排版保留 `SourceMap`，把渲染文字字节映射回 Markdown 原文，供点击/编辑定位（`crates/winc-preview/src/markdown.rs:92-135`）。

## 7 输入与无障碍
- 桌面键鼠/触摸统一进 `App`；快捷键表与 Vim 层分离，Vim 靠 `Host` 抽象作用于编辑区、预览、文件树、Git 日志（`README.md:50`，`crates/winc-vim/src/host.rs:286`）。
- IME 预编辑与提交由 winit `Ime::Preedit/Commit` 接入，提交才写入文档（`crates/winc-app/src/app/input/keyboard/ime.rs:14-45`）。
- 触摸：点按放光标、双击选词、滑动滚动、拖动滚动条/分隔条、长按 500 ms 上下文菜单；Windows 标题栏与窗边同样响应（`README.md:62`）。
- 无障碍：仅 macOS 把内容视图声明为 `AXTextArea`，公开选中文字/范围给读屏与翻译；无完整语义树、无 AccessKit（`crates/winc-app/src/macos/accessibility.rs:1-5,117-130`，`crates/winc-app/src/app/selected.rs:1-2`）。
- 【推演】非 macOS 无辅助功能桥；焦点/巡逻焦点由应用自管，读屏只能读到窗口与选区。

## 8 主题/材质/视觉
- `Palette` 按用途分组：frame/card/popup、边框/阴影/遮罩、文字/强调、交互态、编辑区、语法色（`crates/winc-app/src/theme.rs:34-120`）。
- 16 套内置主题由 `Tokens` 编译期生成 `static Palette`，可带 `adjust` 函数；显示名随界面语言（`crates/winc-app/src/theme/list.rs:19-70,104-149`）。
- 用户主题 JSONC 继承内置 `base`，暴露 11 个基础色 + gutter/git/9 个语法色；VS Code 主题导入读本机配色文件，整条继承链共用 16 MiB 预算（`crates/winc-app/src/theme/custom.rs:20-50`，`crates/winc-app/src/theme/vscode.rs:1-38`）。
- 「幕」主题专为壁纸设计：壁纸 30% 不透明度下，正文≥6.5:1、语法≥4.5:1、弱化文字≥3:1，浮层保持不透明（`crates/winc-app/src/theme/veil.rs:1-7`）。
- 壁纸按窗口解码、缓存到 `wallpaper.cache` 并合成进帧（`crates/winc-app/src/app/lifecycle/wallpaper.rs:49-56,180-215`）；减少动态由系统 `accessibilityDisplayShouldReduceMotion` 控制（`crates/winc-app/src/macos/window.rs:453`）；【推演】无毛玻璃模糊管线，层次靠纯色卡片、圆角、阴影与壁纸透出。

## 9 动画
- 全局 `Clock` 进度 + 集中时长常量：侧栏 200 ms、树/折叠/拾取器 160 ms、标签 150 ms、滚轮滑行 125 ms、差异脉冲 600 ms、TOC 闪烁 1200 ms（`crates/winc-app/src/app/animation.rs:13-70`）。
- 浮层统一 `dialog_curve`：淡入 + 0.95→1.0 缩放，淡出略缩小（`crates/winc-app/src/app/animation.rs:103-112`）。
- `CardFx` 每帧对比开关状态，打开淡入、关闭用最后一帧快照淡出；换页保留旧画面并淡出（`crates/winc-app/src/app/animation.rs:114-170`）。
- `settle_animations` 统一清除结束动画；`schedule_frame` 仅在 `animating()` 为真时续帧（`crates/winc-app/src/app/animation.rs:374,494-503,521+`）。
- 【推演】动画是 App 内手写状态机，不是通用动画图；每个新动画都要手工登记到 `animating()`。

## 10 独特能力（可验收）
- 大文件即时可用：3.9 GB/4100 万行 154 ms、100 MB 文件驻留 35 MB（`README.md:39-40`）；验收=大文件打开后随机滚动不整篇入内存，`LargeText` 走片段表 + 行索引（`crates/winc-editor/src/document/large.rs:92-148`）。
- 帧内预算式响应：高亮 4000 行/帧、查找 8 ms/片、未完成立即续帧；验收=巨文件键入 1 帧内回显，高亮与查找结果逐帧追上（`crates/winc-app/src/view/editor.rs:83`，`crates/winc-editor/src/editing/search.rs:27`，`crates/winc-app/src/app/lifecycle/window.rs:911-931`）。
- 预编译多语言 DFA + 跨行状态 + 内嵌语言（`<script>/<style>`、Markdown 代码块）；验收=块注释/多行字符串滚出再滚回颜色一致，内嵌段按子语言着色（`crates/winc-syntax/src/lib.rs:1-4`，`crates/winc-syntax/src/lexer.rs:26-43`）。
- 独立 Vim 引擎跨界面复用（编辑区、预览、文件树、Git 日志）；验收=同一命令表/寄存器/宏在四个宿主上行为一致（`crates/winc-vim/src/lib.rs:1-9`，`README.md:50`）。
- Markdown 排版内核：数学、Mermaid、表格、锚点、源码映射、可编辑预览；按块内容哈希保留排版缓存；验收=只改一块时其余块复用排版缓存，点击公式/表格回到原文（`crates/winc-typeset/src/lib.rs:58`，`memo.rs:1-8,51`，`block.rs:114-197`）。
- 终端与 Git 工作台：命令块、回滚、重排、按时间片查找；并排词级 diff、按 hunk 暂存、提交选中行、blame/提交图（`crates/winc-pty/src/term.rs:1-5`，`crates/winc-app/src/app/terminal/find.rs:24-25`，`README.md:54,56`）。

## 11 对 Apex 缺口与启示（可验收）
- ★缺口1 大文件文本内核：Apex `apex-editor` 是 4 KiB COW Rope 全内存、百万行验证（`crates/apex-editor/README.md:7`）；Winc 在 16 MiB 处切到磁盘背衬 `LargeText`，3.9 GB/4100 万行可开（`crates/winc-search/src/file.rs:17`，`crates/winc-editor/src/document/large.rs:92-148`）。启示=在统一 `Lines` 契约后加 disk-backed 分段存储；验收=打开 >16 MiB/1000 万行文件时内存不随文件线性增长，随机行读取 O(log n)+一次 pread。
- ★缺口2 完整 LSP 客户端：Apex 仅「LSP 钩子」（`crates/apex-editor/README.md:3`）；Winc 有请求表、revision 标记丢弃过期结果、超时/取消、诊断按 URI 合并、UTF-16/32 换算、增量/全文同步与退避（`crates/winc-lsp/src/client.rs:29-108,378-401`，`crates/winc-lsp/src/position.rs:9-101`）。启示=以 (doc,revision) 为键建异步请求管线；验收=连打时补全/悬停不闪旧结果，服务器崩溃有明确错误事件。
- ★缺口3 语法/排版工具链：Apex 目前是 Rust 高亮 + 增量 Markdown 内核（`crates/apex-editor/README.md` 模块职责）；Winc 把语言定义编译成 DFA、Vim 独立成 crate、预览有 typeset+SourceMap 且覆盖 DOCX/EPUB/LaTeX/PDF（`crates/winc-syntax/src/lib.rs:1-4`，`crates/winc-vim/src/lib.rs:1-9`，`crates/winc-preview/src/lib.rs:8-22`，`crates/winc-typeset/src/memo.rs:1-8`）。启示=新增语言应只加数据，预览编辑应可回写源码；验收=加一门语言不改引擎，预览改字能精确映射回原文。
- 缺口4 异步任务边界：Apex 有 `TaskScope`；Winc 把「读小文件」放 8 线程池（10 s 保活），把可能永久阻塞的 git/格式化/网络放 `spawn_blocking` 独立线程，并做 panic 安全 crew 与 Linux `malloc_trim`（`crates/winc-editor/src/background.rs:13-23,56-85,91-161,325-336`）。启示=子进程/网络永不占通用池；验收=慢格式化或 git push 不拖慢文件保存与目录读取。
- 缺口5 远程文件系统：Winc 用虚拟路径统一本地/远端，watcher 与搜索跑在文件所在主机，界面线程禁止等待远端（`winc-backend/src/remote.rs:7`，`winc-editor/src/workspace/watch.rs:130-138`，`crates/winc-app/src/lib.rs:86-87`）；Apex `NativeServices` 无远端 FS 抽象。启示=定义 `Fs`/`Watcher` trait + local/remote 两实现；验收=远端项目打开/搜索/保存与本地同 UX，UI 线程零 RTT 阻塞。
- 缺口6 无障碍反差：Winc 仅 macOS 选区桥（`crates/winc-app/src/macos/accessibility.rs:1-5`），Apex 已有 AccessKit，处于领先；启示=为编辑区/终端补 role/value/selection/action 与实时行文本；验收=读屏可读当前行并可设置选区，不退化现有 AccessKit 树。

## 12 证据与已读文件
- 全文：`README.md`、`crates/winc-app/src/lib.rs`、`crates/winc-app/src/frame_log.rs`、`layout.rs`、`app/lifecycle.rs`、`crates/winc-editor/src/lib.rs`、`background.rs`、`document/content.rs`、`panes.rs`、`crates/winc-lsp/src/client.rs`、`position.rs`、`crates/winc-syntax/src/lib.rs`、`lexer.rs`、`crates/winc-typeset/src/block.rs`、`memo.rs`、`crates/winc-preview/src/lib.rs`。
- 核心段：`crates/winc-app/src/winc.rs`（事件循环/Shared）、`crates/winc-app/src/app/lifecycle/{events,window}.rs`（重绘/调度）、`crates/winc-app/src/app/animation.rs`（时钟/续帧）、`crates/winc-app/src/app.rs`（request_redraw/spawn）、`crates/winc-app/src/view.rs`（draw 顺序）、`crates/winc-editor/src/document.rs`（Document 字段）、`crates/winc-editor/src/document/large.rs`（大文件）、`crates/winc-editor/src/editing/search.rs`（8 ms 片）、`crates/winc-lsp/{server,protocol}.rs`、`crates/winc-pty/{term,protocol}.rs`、`crates/winc-vim/{lib,command,operator,host}.rs`、`crates/winc-preview/src/markdown.rs`、`crates/winc-typeset/src/lib.rs`、`crates/winc-search/src/{file,engine,exclude}.rs`、`crates/winc-emoji/src/lib.rs`、`crates/winc-i18n/src/lib.rs`、`crates/winc-core/src/text/{lines,wrap}.rs`、`crates/winc-app/src/theme/{list,custom,vscode,veil}.rs`、`crates/winc-app/src/macos/accessibility.rs`、`crates/winc-backend/src/remote.rs`、`crates/winc-editor/src/workspace/watch.rs`。
- 对照：Apex `README.md`、`crates/apex-editor/README.md`、`crates/apex-terminal/README.md`。
- 方法：只读；未运行 `cargo`；约 60 个 Winc 文件（全文、核心段或定点 grep）+ 3 个 Apex 文档；跨文件结论未直接带行号者标【推演】。

---

# 19. ELYTerminal

## 0 快照
- ELYTerminal 0.2.8，MIT，edition 2024 / Rust 1.100，单 package `elyterminal`；`src/` 约 5.3 万行（含测试），一主窗 + 宠物副窗。证据：`Cargo.toml:2-3`、`README.md:1-8`。
- 栈：`gpui-pre 0.3.15` + Ely 组件（锁 commit），`alacritty_terminal 0.26` 与 `vte` 用 ELY 组织 fork，三平台 gpui 平台 crate 亦用 fork。证据：`Cargo.toml:12,23-24,76-79`。
- 产品边界：左会话/中终端/右 Git|Files，明确 Deferred：会话内 tabs、sixel、push/pull、quick terminal。证据：`PRD.md:84-102,225-227`。
- 本次深 B 聚焦 GPUI×alacritty 集成、分屏/拖拽、材质/图片、CLI 控制与设置；约 40 个文件被打开，13 个完整/近全读。

## 1 定位与架构
- 主窗 `Workspace` 是单一 GPUI Entity，由 Ely `ColumnShell` 三栏拼装；窗口用透明标题栏、Client 装饰、`WindowBackgroundAppearance` 打开。证据：`src/app.rs:233-261`、`src/workspace.rs:355-434`。
- 终端引擎 = alacritty `Term` + 自写 `Tapped` 读端：每个 pty 字节先过 OSC 扫描器（133/7501/5522/OSC7/9/777/99），再交 vte 解析；扫描与解析同一次 read 完成。证据：`src/term/tap.rs:16-26,78-113,219-239`、`src/term/pty.rs:224-274`。
- `Pty` 持 `Arc<FairMutex<Term<Listener>>>`、alacritty EventLoop、图形 `Shared`、notifier；Unix 另持 master 以查前台进程组。证据：`src/term/pty.rs:87-107,115-138,411`。
- 视图/会话/面板均为 GPUI Entity 订阅：`pane()` 内 `cx.new(TerminalView)`，Workspace 订阅 TerminalEvent；PTY 事件异步批量回流。证据：`src/workspace/panes.rs:16-58`、`src/term/view.rs:247-261`。
- 控制面与设置是两条独立通道：设置走内存 Global + 原子 JSON；CLI 走本地 TCP 门（见 §10）。证据：`src/settings/store.rs:23-62,128-157`、`src/control.rs:29-41`。

## 2 核心数据结构
- `TerminalView` 聚合 `Pty`、焦点、IME `marked`、光标 `caret/glide/target`、`Pointer`、`MouseMode`、kitty `Pictures`、`Finder`、`Records`、kitty `TermMode`、剪贴板会话、`opening` 单元格开窗参数。证据：`src/term/view.rs:68-137`。
- `Pty`：term/pid/quote/graphics/wake/notifier/master/login；`Quote` 决定拖入路径按 POSIX/PowerShell/cmd 转义。证据：`src/term/pty.rs:25-35,87-107,411`、`src/term/drop.rs:12-27`。
- 渲染帧 `Frame{rows,cursor,caret}`；`Row{text,runs:Vec<(字节长,Style)>,alone,keeps}`；`Style` 含 fg/bg/bold/italic/5 种下划线/删除线。证据：`src/term/frame.rs:23-71`。
- 会话树：`Session{panes,layout,focused,name,bell,waiting,look,group}`，`Layout = Pane(id) | Split(axis,share,first,second)`，`Pane` 持 TerminalView/Program/目录/远程 host。证据：`src/sessions.rs:36-55`、`src/sessions/panes.rs:10-50`。
- `Settings` 是单结构 ~90 字段（图片/渐变/蒙版/透明度/模糊/Backdrop/控制开关/窗口位置），全部 `serde(default, deny_unknown_fields)` 并逐字段范围校验。证据：`src/settings/mod.rs:116-244,347-420`。

## 3 帧循环与失效
- 无独立渲染线程：`TerminalView::render` 拉取式取当前帧，锁 term 生成 `Frame`，再交给 paint；无输出时无帧。证据：`src/term/view.rs:322-430`。
- 失效由 pty 事件驱动：`pump` 用 `try_recv` 合并一批事件，`handle` 末尾一次 `cx.notify()`；只有 `Wakeup` 才更新“刚有输出”时间。证据：`src/term/view.rs:247-261`、`src/term/view/events.rs:33-111`。
- 动画也按需：`graphics.tick(now)` 返回下一帧延迟，起一个 timer 再 `notify`；一次只进一帧、不追帧。证据：`src/term/view.rs:345-363`、`src/term/graphics/frames.rs:85-123,131+`。
- 常驻定时器仅三类：光标 600ms 闪烁、空闲 2s 压缩回滚、状态点 80ms 步进；状态点任务只在有可见移动 mark 时存在。证据：`src/term/view.rs:57-59,263-277`、`src/term/view/events.rs:5-31`、`src/workspace.rs:205-227`、`src/sessions/orb.rs:13`。
- 尺寸在 paint 的 layout 闭包计算 `floor(bounds/cell)`，变化才 `pty.resize` 并 `notify + request_animation_frame`；光标未落位时持续请求动画帧。证据：`src/term/paint.rs:66-95,107-112`、`src/term/view.rs:279-293`。
- 【推演】失效粒度是 Entity 级：pty 一批输出会重跑整个 TerminalView（乃至 Workspace）的 render/布局/文本 shaping，未做脏行、脏矩形或图元合批；这是与 Apex 保留场景图最根本的分歧。

## 4 渲染管线
- 双阶段 GPUI canvas：layout 只测格与同步 pty；paint 依次画 `Under 图片 → 边缘地面 → Between 图片 → 文本 → Over 图片 → 预编辑/光标`。证据：`src/term/paint.rs:49-119`。
- 地面按样式 run 合并后批量 `paint_quad`；`edges::paint` 按 Ghostty 规则把边缘格地面延伸到 padding 外边。证据：`src/term/paint.rs:99,215-242`、`src/term/paint/edges.rs:9+`。
- 文本按 Style run 生成 `TextRun`，整行一次 `draw()`；每格组合字符、盒线字符走 `alone` 单格绘制；下划线/删除线另行 `decorate`。证据：`src/term/paint.rs:178-187,244-266,391+`。
- 盒线/方块/powerline 不用字体：`boxes::shapes` 表驱动生成矩形/多边形，经 PathBuilder 几何填充，跨格无缝。证据：`src/term/boxes.rs:22-31,33-61`、`src/term/paint/glyphs.rs`。
- kitty 图片以 cell 矩形 + `ContentMask` 画 `paint_image`，支持三层 z；隐藏 session 时 `drop_pictures` 归还纹理。证据：`src/term/paint.rs:205-240`、`src/term/view.rs:235-243`、`src/term/graphics/draw.rs:17-23`。
- 亚像素稳定：paint origin 与 cell 宽高都按 device pixel 取整，图片用设备像素 cell 尺寸上报 pty。证据：`src/term/paint.rs:123-126`、`src/term/view.rs:405-419`。

## 5 布局
- 主窗由 `ColumnShell` 生成三栏；左右栏可 toggle、`ResizeBorder` 拖动、宽度 160–960px，拖动停 500ms 后写设置；玻璃态时切 `ResizeBorder::glass`。证据：`src/workspace.rs:355-434,484-491`、`src/workspace/widths.rs:7,34-58`。
- 会话内 pane 是递归 `SplitPane` 树：axis + share 存 `Layout`，拖分隔线 `on_resize` 回写 share；`draw` 递归产出一个 pane 或一个 split。证据：`src/workspace/panes.rs:43-50,177-193,254-305`。
- 分屏会重跑当前 pane 的 Program/目录（`split`），关闭 pane 从树移除并重选焦点；`move_pane` 只在树中与邻居交换，尺寸随节点走。证据：`src/workspace/panes.rs:61-90,92-140,195-210`。
- 终端内容尺寸由自身 canvas 反推：列/行取 floor，padding 由设置给出；“初始列×行”模式用 `opening` 逐帧调窗口尺寸直至稳定。证据：`src/term/paint.rs:70-91`、`src/term/view.rs:220-225`。
- 会话栏拖拽排序（分组内 `Reorder`）、Files 树节点拖到终端触发 `TerminalEvent::Dragged`；OS 文件拖入按 shell 语法引用后粘贴。证据：`src/workspace/reorder.rs:24-56`、`src/term/drop.rs:80-126`。

## 6 文本
- 字体链：主族 + 有序 fallbacks + CJK 专用族 + 内置 Nerd Font 图标；ligatures 可关。证据：`src/term/fonts.rs:27-50`、`src/term/paint.rs:269-293`。
- 单元格 = `M` advance × (`font_size * line_height`)，均 snap 到设备像素；baseline 用 ascent/descent 居中。证据：`src/term/fonts.rs:51-75`。
- 每个 cell 一个字形（组合 marks 追加），宽字符用 spacer 标志，搜索/选择命中会扩到宽字符两格；隐藏格与图片占位符不出字形。证据：`src/term/frame.rs:105-152`。
- 行内 run 以字节长度记录，`spans` 再换算成列宽；同 Style 连续格合并，避免逐 cell shaping。证据：`src/term/frame.rs:157-164`、`src/term/paint.rs:178-187`。
- 颜色解析覆盖 named/256/truecolor，并叠加程序 OSC 4/10/11/12 的每终端覆盖；dim 取 66% 不透明度。证据：`src/term/ink.rs:20-77`。
- IME 预编辑单行画在光标格的地面上，控制字符转 `␊` 等图形；UTF-16 选区与 marked range 由 `EntityInputHandler` 实现。证据：`src/term/paint.rs:130-159`、`src/term/input.rs:313-390`、`src/sessions.rs:103-112`。

## 7 输入与无障碍
- 键编码分两代：legacy xterm/application-cursor 与 kitty keyboard flags；macOS 另有 natural text editing（Option/Command 词行编辑），Windows 在 ConPTY 要求时发 win32-input-mode 记录。证据：`src/term/input.rs:51-118,120+`、`src/term/keys.rs:6-50,57-73`。
- 按下/释放成对发送：只对本终端见过的 press 发 release；被全局绑定接管的键不外发。证据：`src/term/input.rs:82-99`。
- 鼠标：字符/词/行选择、越界自动滚动、X10/普通/button/any + SGR/UTF8 上报、滚轮按模式分流、shell 提示符内点击移光标。证据：`src/term/pointer.rs:17-78,81+`。
- 安全：非 bracketed paste 含换行先弹确认；bracketed paste 剥离 ESC/Ctrl-C；OSC 52 可写，OSC 5522 读默认逐次询问。证据：`src/term/keys.rs:75-82`、`src/term/clipboard.rs:1-45`、`src/term/view.rs:468-472`。
- 无障碍：仅 `FocusHandle::tab_stop(true)`、全命令可重绑、焦点键 Tab/Shift-Tab/F6 始终给程序；`grep -ri accessib src` 零命中，无 AccessKit role/网格行语义/选择播报。【推演】读屏用户拿不到终端内容与 pane 边界。

## 8 主题/材质/视觉
- `TerminalTheme` = 21 色（bg/fg/cursor/cursor text/selection + 16 ANSI）；内置 14 套（Ely Dark/Light + 12 个 iTerm2 导入），支持暗色第二主题、用户自定义与 Omarchy 跟随。证据：`src/themes/mod.rs:18-44,48+`、`PRD.md:34-40`。
- 主题不只染终端：`themes::chrome::palette` 把主题推导成 Ely `Palette`（bg/surface/border/accent/focus…），一套主题染全部 chrome。证据：`src/themes/chrome.rs:8-45,77-94`。
- 透明与模糊是窗口级 `WindowBackgroundAppearance`：opacity>=1 为 Opaque，否则按 blur 开关取 Transparent/Blurred/Mica/MicaAlt；四平台各有补丁路径。证据：`src/blur.rs:21-46`、`PRD.md:187-193`。
- 平台材质细节：macOS NSVisualEffectView；Windows Acrylic/Mica + Win10 拖动时临时去模糊；Wayland ext_background_effect_v1 或 KDE blur；X11 写 `_KDE_NET_WM_BLUR_BEHIND_REGION`。证据：`src/blur.rs:1-130`、`src/blur/*.rs`、`PRD.md:187-193`。
- 背景图实现 CSS 语义：scope(Terminal|Window)、`background-size` cover/contain/fill/auto/百分比、position、repeat、渐变角+两色、mask 2–16 stops+size/position、图片 opacity；平铺上限 400 块。证据：`src/workspace/wallpaper.rs:67-171`、`src/workspace/wallpaper/mask.rs:41,89`、`src/settings/mod.rs:150-180`。
- 标题栏透明且内容延伸其下；有背景图时 chrome 玻璃透明度归零，让图成为唯一地面。证据：`src/app.rs:238-246`、`src/themes/chrome.rs:80-85`、`PRD.md:93`。

## 9 动画
- 光标 glide：90ms smoothstep，从旧格滑向新格；paint 每帧读位置，未落位就继续请求动画帧。证据：`src/term/view/glide.rs:6-35`、`src/term/paint.rs:107-112`。
- kitty 图片动画：按每帧 gap 步进，一次 tick 只前进一帧；隐藏 session 暂停并释放纹理，恢复时重新起算。证据：`src/term/graphics/frames.rs:85-123,131+`、`src/term/view.rs:235-243`。
- 宠物 Ely 是独立置顶小窗，render 内无条件 `request_animation_frame`，常驻呼吸/摇摆/眨眼/跳；窗口不可见时 gpui 不给帧。证据：`src/pet.rs:440-464,85-110`。
- 会话状态 3×3 点阵：工作 ripple/按 progress 填环、等待 dip、结束按形状 stagger 点亮；仅在 mark 会动时以 80ms 步进重绘。证据：`src/sessions/orb.rs:13-110`、`src/workspace.rs:205-227`。
- 参数变化用 500ms settle 防抖落盘（窗口 bounds 与栏宽），不是视觉动画。证据：`src/app.rs:30`、`src/widths.rs:10`。

## 10 独特能力（可验收）
- **可编排控制门**：`elyterminal ctl sessions|read SESSION [N]|send SESSION TEXT|key SESSION enter ctrl-c`。验收：开启设置后 `ctl sessions` 列出 pid/焦点/标题/目录；关闭设置或未运行返回明确错误；token 比较恒时，端口随机，文件 0600。
- **kitty 图形+剪贴板全协议**：direct/file/tmp/shm、RGB/RGBA/PNG/zlib、分块、Unicode placeholder、相对放置、动画、三层 z、每 session 配额；OSC 5522 读写+按程序授权。验收：动画图在终端滚动/改尺寸/隐藏恢复下位置与播放正确，隐藏后 GPU 纹理释放。
- **语义化 shell 集成**：OSC 133 A/B/C/D 提示符与退出码、OSC 7501 程序状态、OSC 9/777/99 通知、Cmd-↑/↓ 跳到上/下提示符、点击移光标。验收：无集成的 shell 面板显示“无目录”，有集成时 Files/Git 随 `cd` 切换。
- **CSS 语义背景图 + 全平台材质链**：验收：同一组 size/position/repeat/mask/gradient 参数在 4 平台像素一致；opacity=1、blur off、Mica 不可用时降级为 Acrylic/Transparent 且日志说明路径。
- **会话恢复**：`sessions.json` 保存 pane 树、程序、目录、名称、分组与分割比例（不存回滚与 `-e` 会话）；目录不存在的 pane 丢弃。验收：杀进程重启后布局与目录复原，CLI 启动参数优先于恢复。
- **远程 Files over ssh**：OSC 7 带 host 时，Files 用同 destination 的独立 ssh 列远端目录，Git 留本地。验收：ssh 会话中远端目录可浏览、拖拽路径插入终端，退出 ssh 后回本地。

## 11 对 Apex 缺口与启示（可验收）
- **缺口 1：PTY 会话/工作台产品层缺失**。`apex-terminal` 只有 Cell 网格/解析/编码模型，没有 pty spawn、OSC 扫描、shell 集成、pane 树、会话恢复；ELY 证明这些才是“终端产品”。验收：`apex-terminal` 增 `Session`（pty+扫描器+bounded pump）、`PaneTree`、`sessions.json` 恢复，e2e 覆盖 split/close/restore。
- **缺口 2：材质/背景合成链缺失**。Apex 有透明表面与 macOS 材质降级，但无 ELY 式 CSS `background-size/position/repeat/mask/gradient` + 图片 opacity + Terminal/Window scope + 400 tile 上限，也无 Windows Mica/acrylic、Wayland/KDE blur、X11 region 的逐平台探测。验收：场景层支持背景图盒模型与蒙版，GPU/软件后端像素一致，平台能力探测日志可审计。
- **缺口 3：终端可编排面与无障碍语义缺失**。ELY 用 0600 token + 环回端口 + 5s/10s 超时暴露 `sessions/read/send/key`，并保证只由用户开启；Apex 有 IPC 帧协议与 AccessKit 桥，但终端没有对应控制面和网格语义。验收：外部 agent 可列会话/读末 N 行/发文本与键；读屏能播报焦点 pane、行文本、选择范围与退出码。
- **缺口 4：GPU 终端图片分层/动画调度**。Apex 场景有 ImageQuad，但缺 Under/Between/Over 三层的终端合成时机、unicode placeholder 与动画 tick 的“一 tick 一帧”语义。验收：图片在文本下/文本上两种 z 正确，动画帧按 gap 播放，隐藏 pane 纹理归还。
- **缺口 5：按需动画与零空闲帧的整合**。ELY 的光标 glide、图片 tick、状态点、宠物分别有独立时钟，且都由可见性门控；Apex 有 Animation/FramePacer，但需提供“组件注册下一帧延迟”的统一接口才能保持空闲 0 帧。验收：终端静置 60s GPU 提交为 0；有输出/glide/动画时按需唤醒且不追帧。

## 12 证据与已读文件
- 架构/引擎：`Cargo.toml`、`src/main.rs`、`src/app.rs`、`src/term/pty.rs`、`src/term/tap.rs`、`src/term/shell.rs`、`src/term/status.rs`、`src/term/clipboard.rs`。
- 渲染/输入：`src/term/view.rs`、`src/term/frame.rs`、`src/term/paint.rs`（含 `paint/edges.rs`、`paint/glyphs.rs`）、`src/term/boxes.rs`、`src/term/fonts.rs`、`src/term/ink.rs`、`src/term/input.rs`、`src/term/keys.rs`、`src/term/pointer.rs`、`src/term/drop.rs`。
- 布局/视觉：`src/workspace.rs`、`src/workspace/panes.rs`、`src/workspace/widths.rs`、`src/workspace/reorder.rs`、`src/workspace/wallpaper.rs`（含 `mask.rs`）、`src/blur.rs`（含 `blur/*.rs`）、`src/themes/mod.rs`、`src/themes/chrome.rs`、`src/settings/mod.rs`、`src/settings/store.rs`。
- 会话/控制/动画：`src/sessions.rs`、`src/sessions/panes.rs`、`src/sessions/saved.rs`、`src/sessions/orb.rs`、`src/workspace/control.rs`、`src/control.rs`、`src/term/view/glide.rs`、`src/term/view/events.rs`、`src/term/graphics.rs`、`src/term/graphics/frames.rs`、`src/pet.rs`。
- 文档与 Apex 对照：`README.md`、`README_zh.md`、`PRD.md`（§1–§15）、`/Users/nianjiu/Worksapce/apex/docs/GAP-ANALYSIS.md`（§0.3、§6.3、§6.5）、`/Users/nianjiu/Worksapce/apex/crates/apex-terminal/README.md`。
- 方法说明：结论均带 `文件:行`；行为推断、性能归因与 Apex 缺口映射标【推演】；未运行 ELYTerminal，未做实测帧率。

---

# 20. ElyOffice

## 0 快照
- 源：`rea/ElyOffice-main-extracted/ElyOffice-main`；workspace v0.1.18，edition 2024 / rust 1.100（Cargo.toml:8-10）。
- 规模：8 个 app 二进制 + 12 个共享 crate；`apps/`+`crates/` 合计 261,715 行、1,452 个 `.rs`。
- 七个真实应用（Doc/Table/Show/PDF/Mail/Tree/Mark）；`ely-agent` 只有 8 行空白壳（apps/ely-agent/src/main.rs:6-7）。
- 底座：gpui-pre 0.3.15 + 私有 `ely-gpui-component` git rev（Cargo.toml:23-26）；tests/scripts 134 个条目、patches/{libreoffice,mupdf,gpui} 三套上游补丁。
- 定位：离线优先、单安装包、文档引擎进程隔离（README.md:26-30）。

## 1 定位与架构
- 分层：apps（Host/窗口）→ ely-office（Engine 抽象、保存/恢复/CLI/共享窗口）→ ely-lok / ely-pdf-engine / ely-mail-engine → worker 进程或进程内 runtime。
- `Engine` 契约统一 load/open/write/snapshot/history/close/restart/stopped/settled（crates/ely-office/src/engine.rs:26-134）；Markdown 同契约但 `type Worker=()` 进程内实现（apps/ely-mark/src/engine.rs:50-70）。
- 每个文档应用一个 LOK worker、多标签共享：Doc/Table/Show 各建在 `Core` 上（apps/ely-doc/src/docs.rs:1；apps/ely-table/src/book.rs:1；apps/ely-show/src/deck.rs:1）。
- Mail 不走 worker：进程内 tokio 2 线程 + SQLite（apps/ely-mail/src/mail.rs:193-195）；PDF 用独立 `ely-pdf-worker`（crates/ely-pdf-engine/src/client.rs:101-130）。
- 同应用多窗口共享一个 `Shared`（worker、recovery、next tab id），二启经单实例锁 + door 交接（crates/ely-office/src/shared.rs:18-45；crates/ely-platform/src/instance.rs:39-70）。

## 2 核心数据结构
- `LokView`：worker、Doc、Geom、scroll、doc_size、generation、`HashMap<(i32,i32),TileEntry>`、Retired 图像、fetching（crates/ely-lok/src/view.rs:64-90）。
- `Events` 批：seq、revision、generation、all、rects、cursor/selection、文本锚点、states、a11y、cell/table（crates/ely-lok/src/events.rs:39-88）。
- `Geom{zoom,dpi}`：twips↔逻辑像素；图块 3840 twips，纹理边=`px*DPI`（crates/ely-lok/src/view/geom.rs:6-31；crates/ely-lok/src/lib.rs:39）。
- PDF `Doc`：Open、内存密码、owner/pdf 标志、warnings、MuPDF undo steps 与游标 `at`（crates/ely-pdf-worker/src/main.rs:25-44）。
- 设置 `Store`：JSON、version 检查、锁内读改写、临时文件+fsync+persist（crates/ely-platform/src/settings.rs:28-101）。
- Mail `Store`：SQLite WAL + 原文件目录；FTS5 `tokenize='trigram'`（crates/ely-mail-engine/src/store/schema.rs:50-54；store.rs:142-160）。

## 3 帧循环与失效
- 不自建循环：`gpui_platform::application().run` 独占事件循环（crates/ely-ui/src/run.rs:65-72）；Ely 只 `cx.notify()`，动画才 `request_animation_frame()`。
- 每个 LokView 一条后台 lane：`select_biased!` 输入优先、图块其次；滚动/悬停合并且滚动可等图块（crates/ely-lok/src/view/lane.rs:62-80,146-180）。
- Worker 主动推 EVENTS（UNASKED），客户端分流 reply/event 入 Feed；`feed.next()` 用 waker await，不占线程（client/frames.rs:100-103；client/feed.rs:84-131；view.rs:355-398）。
- 失效按图块：内核 INVALIDATE_TILES 只 bump generation+rect（events.rs:171-179）；视图把相交 tile 标 stale，屏上图块立即重请求（view.rs:476-494）。
- 旧帧不覆盖新帧：Tile 带 generation，编辑时钟把一次编辑追到“显示它的 generation”（view/clock.rs:5-18,92-110）；painted-box 让不可见图块失效被丢弃（events/painted.rs:50-66）。
- 空闲零帧：动画仅在 running 时请求帧，场景计时器结束即停（shell/panel.rs:179-181；shell/scene.rs:60-68）。

## 4 渲染管线
- LOK 全由 worker 光栅化：按 `geom.tile_pixels()` 请求 BGRA 图块（lane.rs:96-101；client/doc.rs:200-226），客户端转 RenderImage 后逐块 `paint_image`，页面 mask 裁剪（view/render.rs:111-139）。
- 交互层在 Ely 画：选区/查找/光标/对象框/8 手柄/蚂蚁线/单元格框（render.rs:153-199）；文档固定 `COLOR_SCHEME_ELY_LIGHT`，不随 UI 暗色反色（render.rs:29-45）。
- 图块缓存只留屏幕附近，超一屏进 Retired 延迟释放；DPI 变化整屏 retire（render.rs:301-325）。
- PDF 同构：512px 图块、只画可见页、单飞渲染（apps/ely-pdf/src/pages.rs:19-52,315-323；view.rs:39-120）。
- PDF 页面栈虚拟化：Layout 只放可见页（layout.rs:78,125）；缩略图用 `uniform_list`（side.rs:364）。
- Markdown 不用 tile：整篇由组件库 `MarkdownDocument` 渲染（apps/ely-mark/src/view.rs:3-10）。

## 5 布局
- 应用壳：TitleBar→菜单实测拟合→tabs→toolbar→左/右滑动面板→内容→status（crates/ely-ui/src/shell/mod.rs:129-222）。
- 菜单“先画后学”：canvas 探针读真实宽度，放不下移出标题行并记 floor，变化才请求帧（shell/fit.rs:47-123）。
- 侧栏先保内容最小宽，再让收拢面板退场、开启面板沿用已画宽度（shell/panel.rs:141-159）。
- 只有用户切换才滑动；内容自身出现/消失直接落位（panel.rs:89-115；shell/mod.rs:181-197）。
- 文档页按 twips 排页，窄文档水平/垂直居中，表格从左上生长（render.rs:328-338,385-402）。
- Mail 双栏 SplitPane 持久化比例（apps/ely-mail/src/panes.rs:36-46）；Markdown 正文宽 36/48/64 rem（apps/ely-mark/src/look.rs:103-123）。

## 6 文本
- 统一坐标：`px_of/twips_of`，输入、选区、图块、光标共用同一 zoom/DPI（geom.rs:14-31）。
- 打印坐标锚点：内核给局部 rect+(x,y) anchor，视图换算到 print twips 再回屏幕，公式栏滚动/缩放不漂（events/text.rs:9-42；view/text.rs:23-57）。
- IME 是组合而非按键模拟：UTF-16 range splice 后一次 POST_TEXT，结束才 commit（view/ime.rs:42-86）。
- 可访问性文本流只在 reader 连上时读；先交缓存段落，新段落到了再换，避免阻塞渲染（view/reading.rs:28-70；docs/accessibility.md:19）。
- 长文有实测成本：5000 段/1.3 MB 调试构建每帧约 25 ms，仅 AT 连着时发生（docs/accessibility.md:19）。
- Markdown 文本模型在组件库；Look（focus/typewriter/measure/font/scale/行号）只改显示不改源（apps/ely-mark/src/look.rs:59-123）。

## 7 输入与无障碍
- 输入统一枚举 Key/Mouse/Text/Copy/Paste/Complete/Theme/Run/Drag/Visible/Scrolled/Part/Turn/Write，并标是否编辑（view/input.rs:36-120）。
- 修饰键映射 vcl 位：macOS Cmd=MOD1、Ctrl=MOD3，其他平台 Ctrl=MOD1（view/input.rs:129-149）。
- 文档吃掉 Tab（NextField），F6/Shift+F6 才是出口，焦点顺序可预测（view/input.rs:26-29；docs/accessibility.md:11）。
- 视图暴露 `Role::MultilineTextInput`+aria_label/value，AX 活跃时挂 synthetic 段落子节点（render.rs:70-76）。
- 减少动态三级决策：env > 用户设置 > 系统；软件渲染器强制减少（crates/ely-platform/src/accessibility.rs:4-25）。
- 富剪贴板走 arboard（HTML/PNG），因 gpui 原生剪贴板只有文本/图片（docs/gaps.md:5）。

## 8 主题/材质/视觉
- 6 个内置主题（Ely 默认+Paper/Nordic/Sage/Graphite/Indigo），均以 Omarchy colors.toml 形式经同一映射生成（theme/presets.rs:7-141,144-154）。
- 对比度硬约束：正文 4.5:1、标记/焦点 3:1；不足时沿 via→黑/白 `lift`，缺色相回落并登记（theme/omarchy/palette.rs:7-46,49-120）。
- Default+System+omarchy_sync 三者同时成立才跟外部 Omarchy，否则用预设；每应用可单独覆盖（theme/mod.rs:161-212；settings/app_theme.rs:58-84）。
- 设置写用“pending + 最后一笔写赢 + 写后重读”，避免旧值盖新值（settings/app_theme.rs:87-119；settings/mod.rs:124-157）。
- UI 字体/字号进 `Theme.font_family/font_scale`，缺字警告；滚动条常显/淡出（theme/mod.rs:103-118,148-152）。
- 文档内容保持文件原色（纸白/网格原样），只有 chrome 随主题（render.rs:29-45；README.md:50）。

## 9 动画
- 启动场景：图标 0.92→1 缩放+淡入 180 ms、离场 150 ms、扫描条 1280 ms，全有 reduced-motion 静止分支（crates/ely-start/src/scene.rs:4-57；shell/scene.rs:59-136）。
- 侧栏滑动 `Slide{from,to,since}`+ease_in_out_cubic；中途反向从当前 share 起算不跳变（panel.rs:19-55）。
- 页面切换淡入 0.4→1.0 200 ms（shell/page.rs:25-33）。
- 帧只在 running 时请求，结束回空闲零帧（panel.rs:179-181；shell/mod.rs:149-151）。
- 减少动态时所有时长按 0 处理（scene.rs:63），系统设置或软件渲染器均可触发。

## 10 独特能力（可验收）
- 七应用单安装包且离线启动（README.md:26-43）；Agent 仅占位（apps/ely-agent/src/main.rs:6-7）。
- 常驻预热引擎：`app engine` 按内存阈值（<4 GB 不起、<8 GB 只给最近应用）预启；启动降后台优先级、被接管升前台、退出前再起 successor（crates/ely-office/src/resident.rs:82-139,199-224；ely-lok/src/priority.rs:100-110）。验收：`engine`/`engine stop`、idle.log、nice/IO 优先级。
- LOK 进程协议：每用户 socket/命名管道、HELLO 校验“版本+wire+内核 ID”、idle 锁、私有 endpoint、stdout 只 READY（endpoint.rs:61-127,221-330）；上游补丁序列见 patches/UPSTREAM.md:1-12。
- PDF：61 个 RPC 标签覆盖打开/解锁/渲染/文本/搜索/大纲/编辑/表单/OCR/文本层/链接/附件/涂黑/签名/优化/打印副本（crates/ely-pdf-engine/src/proto.rs:8-90）；Tesseract OCR 与文本层写回（ely-pdf-worker/src/ocr.rs:21-34）。
- Mail：IMAP/POP3/SMTP 离线、FTS5 trigram 中文可搜、UIDVALIDITY 变更整组丢弃、排队变更按 Gone/Renumbered/Refused 分型、keyring 密码库（schema.rs:50；push.rs:38-76；vault.rs:53-100）。
- Markdown 视觉/源码/预览+数学/Mermaid/HTML/PDF 导出（apps/ely-mark/src/view.rs；output/html.rs:123-128）；CLI 就地编辑与单实例 door（ely-office/src/remote.rs:54-140；remote/client.rs:34-90）。

## 11 对 Apex 的缺口与启示
- 缺口1 进程级文档引擎托管：Apex 的 `DocumentEngine/DocumentHost` 是进程内 `&mut self`（crates/apex-app/src/recovery.rs:512-570），没有 spawn/adopt/handoff、常驻预热、后台优先级、HELLO 版本+内核 ID、低内存单引擎策略。
- 缺口2 图块协议与事件泵：Apex 已有 64 MiB 帧、UNASKED push、Stale/Nothing（crates/apex-app/src/ipc.rs:15-40），但没有每文档 seq/revision/generation、相交矩形失效、painted-box 丢弃、编辑→generation 追帧，也没有输入优先/滚动合并且可等图块的 lane；【推演】接外部光栅引擎会出现旧块盖新块。
- 缺口3 外部引擎文本→可访问性：Apex 的 AccessKit 从保留树投影（crates/apex-runtime/src/accessibility.rs:18-73），没有“按段交全文、插入点/选区映射 UTF-16、仅 reader 连上时读”的引擎文本流（docs/accessibility.md:19）；接 LOK/PDF 时读屏只能读到空壳。
- 缺口4 主题对比度推导+外部主题跟随：Apex 有 token 调色板与 `with()`（crates/apex-components/src/theme.rs:410-536），但没有“任意外部色→逐表面 lift 到 4.5/3.0”的算法与 Omarchy 文件监听；Ely 的 palette.rs:38-120 可移植为 `Theme::from_external()`。
- 缺口5 多写者设置协议：Apex `SettingsStore` 为加密单写者（crates/apex-app/src/persist.rs:118,270），缺 Ely 的跨进程 `.settings.lock`、锁内读改写、临时文件 fsync+persist、外部文件 150 ms settle 监视与 pending/最后一笔冲突规则（settings.rs:82-101；settings/mod.rs:124-157）。
- 启示：Ely 的“内核只画图块、Ely 画交互层”是可复用边界——把不可控的第三方排版/渲染关进进程，UI 侧只保留坐标换算、输入队列、失效代数与可访问性文本流。

## 12 证据与已读文件
- 协议/进程：`crates/ely-ipc/src/{lib,relay}.rs`、`crates/ely-lok/src/{worker,client,endpoint,priority,lib}.rs`、`crates/ely-office/src/{engine,resident,shared,recover,autosave}.rs`。
- 视图/失效/输入：`crates/ely-lok/src/view.rs` 与 `view/{render,lane,clock,geom,ime,input,text,reading,scroll,zoom}.rs`、`crates/ely-lok/src/events.rs`、`events/{painted,text}.rs`、`client/{feed,frames,doc}.rs`。
- 主题/布局/壳：`crates/ely-ui/src/theme/{mod,presets}.rs`、`theme/omarchy/palette.rs`、`shell/{mod,root,panel,fit,scene,page}.rs`、`settings/{mod,window,app_theme,storage}.rs`、`ely-platform/src/{accessibility,settings,instance}.rs`。
- 引擎/文档：`crates/ely-pdf-engine/src/{proto,client}.rs`、`ely-pdf-worker/src/{main,ocr}.rs`、`ely-mail-engine/src/{store.rs,store/schema.rs,store/search.rs,sync.rs,push.rs,html.rs,vault.rs}`、`apps/ely-mark/src/{engine,view,look,blocks}.rs`、`apps/ely-{doc,table,show}/src/{docs,book,deck}.rs`。
- 文档证据：`README.md`、`docs/accessibility.md`、`docs/gaps.md`、`docs/qa.md`、`docs/test-map.md`、`patches/UPSTREAM.md`；Apex 对照：`README.md`、`crates/apex-app/src/{ipc,recovery,persist}.rs`、`crates/apex-runtime/src/accessibility.rs`、`crates/apex-components/src/theme.rs`。
- 已读：ElyOffice 82 个文件（另做 1,452 个 `.rs` 结构抽样与 261,715 行统计）+ 6 个 Apex 对照文件；行号均为本次快照实测。

---

# 21. Lapce

> 路径约定：裸 `app.rs/doc.rs/editor.rs/window*.rs/proxy.rs/main_split.rs/keypress*` 等 = `rea/lapce/lapce-app/src/`；`syntax/*`、`style.rs/lens.rs/language.rs/encoding.rs` = `lapce-core/src/`；`wasi.rs/catalog.rs/psp.rs/lsp.rs/dap.rs` = `lapce-proxy/src/plugin/`；`lapce-rpc/src/*` 为 RPC 文件；`docs/`、`crates/`、Apex 根 `README.md` 属 Apex 仓库。

## 0. 快照
- `rea/lapce` @ `fbd06b3`（2026-11-29）；workspace 0.4.6 / edition 2024 / rust 1.98（`Cargo.toml:29-31`）；4 个 crate，lapce-app 约 49.7k 行、lapce-proxy 9.5k、lapce-core 5.4k、lapce-rpc 3.8k（`find ... wc -l`）。
- 纯 Rust + Floem 0.2（git rev `31fa8f4`，features `editor/serde/default-image-formats/rfd-async-std`；`Cargo.toml:82-91`）+ xi-rope + tree-sitter 0.22（README 自述 `README.md:24`；`lapce-core/Cargo.toml:28`）。
- 能力口径：内置 LSP、模态编辑、远程开发、WASI 插件、内置终端（`README.md:30-34`）；锁文件同时带 vger(wgpu)/tiny-skia 渲染后端（`Cargo.lock:1705-1717,1781-1820`）。
- 无无障碍树：Cargo.lock 与源码均无 accesskit；只有焦点信号 + `keyboard_navigable()`（`app.rs:616-618`）。

## 1. 定位与架构
- 逻辑三层：本地 UI 负责编辑；proxy 负责磁盘/PTY/LSP/插件；WASI 插件在 proxy 侧（`docs/why-lapce.md:17-25`）。本地工作区 proxy 是进程内线程，SSH 工作区才启动独立 lapce-proxy 进程（`lapce-app/src/proxy.rs:76-94`；`lapce-app/src/proxy/remote.rs:145-180`）。
- 跨端协议是 JSON-lines RPC：请求/响应/通知/错误四态 + `stdio_transport` 双线程读写（`lapce-rpc/src/lib.rs:21-45`；`lapce-rpc/src/stdio.rs:13-40`）；远端进程输出即同一协议（`lapce-proxy/src/lib.rs:44-80`）。
- 依赖方向：app→{core,proxy,rpc}；core→{rpc,floem-editor-core}；proxy→{core,rpc,floem-editor-core}（`lapce-app/Cargo.toml:23-26,51`；`lapce-core/Cargo.toml:21-23`；`lapce-proxy/Cargo.toml:36-39`）。
- 编辑内核来自 Floem 的 `views::editor`/`floem-editor-core`（Buffer/Cursor/Selection/Command/visual line）；lapce-core 只补 language/syntax/lens/encoding 并整体 re-export（`editor.rs:25-38`；`lapce-core/src/lib.rs:11-13`）。
- 状态树：AppData（窗口集合/配置/插件路径）→WindowData（窗口 tab/尺寸）→WindowTabData（工作区/主分割/面板/终端/插件）（`app.rs:161-173`；`window.rs:68-84`；`window_tab.rs:172-199`）。

## 2. 核心数据结构
- `AppData`：`windows: im::HashMap<WindowId, WindowData>`、`config: RwSignal<Arc<LapceConfig>>`、`watcher`、`plugin_paths`、`app_command`（`app.rs:161-173`）。
- `WindowTabData`：workspace/focus/keypress/register + main_split/file_explorer/panel/terminal/plugin + `ProxyData` + 状态/消息（`window_tab.rs:172-199`）；`CommonData` 聚合 completion/hover/find/config/keyboard_focus（`window_tab.rs:133-161`）。
- `Doc` 每路径一份：Buffer/Syntax/FoldingRanges/Diagnostics/CodeLens/InlayHints/SemanticStyles/Sticky 缓存（`doc.rs:210-260`）；`MainSplitData.docs: HashMap<PathBuf, Rc<Doc>>`（`main_split.rs:391-399`）；同一 Doc 可派生多个 Editor，光标独立（`doc.rs:436-455`）。
- 编辑器双体：`EditorData`（视图/滚动/find/kind，`editor.rs:213-227`）+ `EditorView`（ViewId/Taffy 节点/viewport，`editor/view.rs:139-146`）。
- 代理与插件：`ProxyData{proxy_rpc,core_rpc,notification}`（`proxy.rs:34-39`）；`PluginCatalog{plugins,daps,debuggers,unactivated_volts}`（`catalog.rs:39-48`）。
- 文本模型：`Syntax{rev,language,text:Rope,layers,lens,styles:Spans<Style>}`（`syntax/mod.rs:899-911`）；proxy 侧 `Buffer{rope,rev,mod_time}`（`lapce-proxy/src/buffer.rs:19-27`）。

## 3. 帧循环与失效
- 无自建帧循环：`floem::Application::new().window(...)` 交给 Floem（`app.rs:307-311,375-385,3955-3969`）；帧循环/重绘语义见 Floem 深 A 分片 12。
- 失效靠信号：窗口 tab 用 effect 消费 proxy 通知（`window_tab.rs:626-631`）；编辑器用 effect 追踪 doc 版本/光标/配置并显式 `request_layout/request_paint`（`editor/view.rs:160-182,188-233,239-273`）。
- lapce-app 内约 19 处显式 `request_paint/request_layout`（rg 计数，集中于 editor/terminal/text_input）；其余由 Floem 样式闭包订阅信号自动失效【推演】。
- 跨线程入口统一 `create_signal_from_channel`（`proxy.rs:130`）；终端字节流走独立 term channel，10ms 合并重绘（`proxy.rs:140-148`；`terminal/event.rs:50-68`）。
- 语法解析在 rayon 线程：rev 校验 + 原子 cancel_flag，过期结果丢弃（`doc.rs:836-860`）；语义 token 同样 rev 校验（`doc.rs:936-963`）。
- 无 damage 局部重绘：paint 内反复重取 screen_lines，代码自注“可能重算但最省心”（`editor/view.rs:1181-1199`）；光标闪烁是唯一常驻定时器（`window.rs:111-112`；`doc.rs:450-453`）。

## 4. 渲染管线
- 自定义 `EditorView::paint` 固定顺序：当前行→选区→diff→查找→文档高亮→括号作用域→文本→sticky→滚动条（`editor/view.rs:1169-1210`）。
- 文本按可视行缓存 `text_layout(line)`，逐行 clip 后 `draw_text`（`editor/view.rs:710-760`）；布局期用同一缓存算最大行宽（`editor/view.rs:1104-1114`）。
- gutter/断点/code lens/fold 是独立 Floem 视图，按 `screen_lines.info_for_line().y - viewport.y0` 绝对定位（`editor/view.rs:1428-1720`）。
- 终端每帧取 `term.renderable_content()`，合并同色背景段，但逐字符 `TextLayout::new()+draw_text`（`terminal/view.rs:326-486,629-660`）；这是绘制热点，Apex 不应照抄。
- 文本整形/字形由 Floem(parley) 完成，Lapce 提供 `Spans<Style>` 与每行额外样式（`editor/view.rs:1200-1210`；`doc.rs:898-916`）。
- 视觉后端由 Floem 决定；视觉特效只有下拉阴影 `box_shadow_blur(3.0)`（`app.rs:1057,1149,2186`）与 code lens `border_radius(6.0)`（`editor/view.rs:1661`）。

## 5. 布局
- 工作台：左面板 + (主分割/底面板) + 右面板，`stack+flex_col+flex_grow`（`app.rs:2193-2218`）；根层 title→workbench→status，再叠 completion/hover/rename/palette 等 overlay（`app.rs:3373-3410`）。
- 编辑器自定义 Taffy 节点：内容宽=`max_line_width+10`、高=最后 vline×line_height；本地文档不强制撑满，支持 scroll beyond last line（`editor/view.rs:1094-1156`）。
- viewport 在 `compute_layout` 读取并写回 signal（`editor/view.rs:1158-1167`）；外层 `scroll(...)` 提供 scroll_to/scroll_delta/ensure_visible，光标自动滚入视口（`editor/view.rs:2142-2225`）。
- 分屏是比例树：`children: Vec<(RwSignal<f64>, SplitContent)>`（`main_split.rs:128-136`）；拖动条读取两侧 `layout_rect` 起拖（`app.rs:1642-1710`）。
- DPI/缩放统一交 Floem `window_scale`，配置 `ui.scale` 变更后重设（`app.rs:616,3945`；`config/ui.rs:107`）；软换行由 EditorStyle 的 WrapProp 驱动（`editor/view.rs:126-133`）。

## 6. 文本
- Rope 用 `lapce-xi-rope`；编辑由 Buffer 产出 delta+InvalLines，同一批 delta 同步给 proxy（`doc.rs:555-589,656-686`）。
- tree-sitter 高亮：`Syntax` 持 layer/注入查询，产出 `Spans<Style>`，高亮名映射到 37 项 `SCOPES`（`syntax/mod.rs:927-1000`；`style.rs:5-49`）。
- 语言注册表 140 个枚举项；语法库从用户目录 `libloading` 动态加载 `libtree-sitter-*.{so,dylib,dll}`，查询从 queries 目录读（`language.rs:193-194,1826-1965`）。
- 语法/查询独立升级：启动查 GitHub release，按版本下载 zip/tar.zst 并解包，更新后重置全部 Doc 的 Syntax 并重解析（`app/grammars.rs:22-141`；`app.rs:3975-4040`）。
- `Lens` 是行高/metric 的 rope 树，供 vline↔行号换算（`lens.rs:12-70`）；LSP 语义 token 转为 `Spans<Style>` 与 tree-sitter 样式叠加（`doc.rs:919-963`）。
- LSP 覆盖 semantic tokens/inlay hints/code lens/folding/document highlight/call hierarchy（`psp.rs:27-58,786-863`）；对照 Apex 目前仅诊断/悬浮（`docs/GAP-ANALYSIS.md:926`）。

## 7. 输入与无障碍
- 单一根 KeyDown：`WindowData.key_down`→活跃 WindowTab→当前 Focus（Workbench/Palette/Rename/Panel/…）（`app.rs:618-625`；`window.rs:336-349`；`window_tab.rs:2374-2427`）。
- KeyPressData 是状态机：count、多键序列 pending、keymap 前缀匹配、when 条件（||/&&）、模式过滤（`keypress.rs:279-330`；`condition.rs:41-90`）。
- 键位三层合并：内置 common + OS 专属 + 用户 keymaps.toml，支持覆盖/禁用（`keypress.rs:566-598`；`keypress/loader.rs:26-91`；`defaults/keymaps-common.toml:3-15`）。
- 字符输入：未匹配的单字符/空格才走 `focus.receive_char`（`keypress.rs:424-444`）；编辑器仅 Insert 模式插入（`editor.rs:3410-3445`）。
- IME 仅在插入模式开启并设置光标区域，处理 Preedit/Commit（`editor/view.rs:247-300`；`app.rs:3758-3762`）；文本框走同一 IME 路径（`text_input.rs:195-206`）。
- 无 AccessKit/语义树/读屏角色（grep 0），只有键盘导航与焦点信号（`app.rs:616-618`）；Apex 已有 accesskit，应保留并补编辑器语义。

## 8. 主题/材质/视觉
- 主题是 103 个 `LapceColor` 常量 + 129 个图标常量（`config/color.rs:25-70`；`config/icon.rs:1-20`）；暗/亮主题各约 210 行 token（`defaults/dark-theme.toml:85-97`）。
- 变量解析：`$var` 递归最多 6 层，缺失回退默认主题，再失败 HOT_PINK 告警（`color_theme.rs:30,50-70`；`config.rs:354-359`）。
- 主题来源：内置亮/暗 + 本地 + 插件主题/图标主题（`config.rs:305-325,489-533`）；切换即 `resolve_theme` 重算 token（`config.rs:261-300`）。
- 编辑器样式全部由配置映射到 Floem EditorStyle：光标/选区/当前行/缩进线/空白符/Modal/Wrap/滚动越界（`editor/view.rs:89-137`）。
- 视觉是扁平色块 + 少量圆角/3px 阴影；无模糊/材质/透明（全仓 grep 无 vibrancy/backdrop；`config/ui.rs:41-42`）。
- 配置热更新：notify 监听 settings/keymaps，500ms 去抖后 reload 全部窗口（`config/watcher.rs:9-40`；`app.rs:3917-3969`）。

## 9. 动画
- 无通用动画/过渡：全仓无 `Animation`/`animate` 调用；Floem 有动画但 Lapce 未用【推演】。
- 光标闪烁：`blink_interval` 最小 200ms、可 0 关闭，`should_blink` 按焦点决定（`config/editor.rs:300-304`；`doc.rs:2311-2335`）。
- hover 延迟由 `exec_after(hover_delay)` 定时，移出即失效 token（`editor.rs:2850-2869`）。
- 自动保存/格式化、设置输入均用 `exec_after` 去抖（`doc.rs:757-810`；`settings.rs:603`）。
- 终端更新按 10ms 窗口合并 `request_paint`（`terminal/event.rs:50-68`）；这是节流而非动画。
- `wave_box` 是静态手绘波浪装饰（diff 视图），非动效（`wave.rs:20-60`；`editor/diff.rs:363`）。

## 10. 独特能力（可验收）
- 远程开发闭环：SSH 探测 host spec→比对/上传 lapce-proxy→远端 `--proxy` 子进程→双向 JSON-lines RPC；验收：远端文件保存、终端、LSP 均可用（`lapce-app/src/proxy/remote.rs:76-180,249-370`；`lapce-rpc/src/stdio.rs:13-40`）。
- 本地优先增量同步：每次编辑只发 `RopeDelta+rev`，proxy 校验 `rev+1` 后 apply 并转 LSP didChange；验收：乱序/丢包 rev 不匹配即拒绝，打字不随 RTT 卡顿（`lapce-app/src/doc.rs:656-686`；`lapce-rpc/src/proxy.rs:267-270`；`lapce-proxy/src/buffer.rs:116-126`；`lapce-proxy/src/dispatch.rs:168-179`）。
- WASI 插件：wasmtime 14 + wasmtime-wasi + experimental HTTP（`lapce-proxy/Cargo.toml:59-60`）；`volt.toml` 声明 wasm/主题/图标/激活语言/工作区 glob；`host_handle_rpc` 桥接插件 RPC；验收：安装/全局或工作区禁用/语言触发/主题切换（`lapce-proxy/src/plugin/wasi.rs:416-540`；`lapce-proxy/src/plugin/catalog.rs:223-272`；`lapce-rpc/src/plugin.rs:60-74`）。
- 插件反哺 LSP/DAP：插件协议支持 StartLspServer/RegisterDebuggerType，语言服务按需拉起；验收：插件自带 LSP 后补全/诊断出现（`lapce-proxy/src/plugin/psp.rs:55-58,987-1010`；`lapce-proxy/src/plugin/catalog.rs:39-48`；`lapce-proxy/src/plugin/dap.rs:75-95`）。
- 多编辑器共享 Doc：同一文件可开多编辑器/多分屏，光标独立；tab 可拖拽到四向新分屏；验收：双窗格同文件编辑实时互见、光标不串（`lapce-app/src/main_split.rs:391-399,616-638`；`lapce-app/src/doc.rs:436-455`；`lapce-app/src/app.rs:1551-1600`）。
- 运行时语法升级：140 语言、按发行版下载 native grammar/query，更新后全量重解析；验收：不升应用也能新增/修复高亮（`lapce-core/src/language.rs:1826-1965`；`lapce-app/src/app/grammars.rs:22-141`）。

## 11. 对 Apex 的缺口与启示（可验收）
- 缺口 A（G21 编辑器生态）：Apex 自评语法仅 Rust、折叠/补全缺失（`docs/GAP-ANALYSIS.md:320-321,998`）；Lapce 的 language 注册表+tree-sitter+Lens+LSP 全链路可对照。验收：1MB 文件 60fps、折叠/补全/gutter 可用。Apex 已定“不做动态库 ABI”（`docs/APEX.md:327`）且 `forbid(unsafe_code)`（`README.md:7`），应改用 WASM grammar 或编译期 feature，勿照抄 libloading（`lapce-core/src/language.rs:1940`）。
- 缺口 B（远程/三层边界）：Apex 把 SSH/SFTP/转发列为应用层 P3（`docs/GAP-ANALYSIS.md:938`），终端产品层缺口在 Top10 第 7（`:60`）；Lapce 证明“UI 本地编辑 + proxy 远端 FS/PTY/LSP + delta 同步”可行。验收：200ms RTT 打字无感、远端保存/终端/LSP 可用、乱序 rev 拒绝。
- 缺口 C（插件隔离与贡献）：Apex 已有 deny-by-default 能力 ACL，但插件是链接进同一进程的 Rust trait（`crates/apex-app/src/plugin.rs:9-17,127-180`）；Lapce 用 WASI 沙箱 + 语言/glob 激活 + 主题/图标贡献。验收：第三方不可信插件越权/崩溃不拖垮宿主、按语言/工作区启停、可贡献主题/图标/命令。Lapce 仍给插件 `inherit_env`、预开根目录、HTTP `allow-all`（`lapce-proxy/src/plugin/wasi.rs:431-434,468-492`），Apex 必须收紧白名单【推演】。
- 缺口 D（终端 G22）：Lapce 把 PTY 放 proxy、UI 解析 alacritty Term、支持鼠标选择/复制（`lapce-proxy/src/terminal.rs:66-105`；`lapce-app/src/terminal/raw.rs:49-80`；`lapce-app/src/terminal/view.rs:510-585`），但逐字符 TextLayout 是反例（`lapce-app/src/terminal/view.rs:477-484`）。验收：远端终端、缩放重排、选择复制；渲染走 Apex 字形图集。
- 启示 1：失效面要固定到 viewport 级。Lapce 仅约 19 处显式 request，依赖细粒度信号；Apex 应对应 G3/G4（`docs/GAP-ANALYSIS.md:975-976`），避免整面板重建与整树 Taffy。
- 启示 2：保留 Apex 的 accesskit 与 damage 通道（G1 `docs/GAP-ANALYSIS.md:973`；Lapce 两项皆缺，`lapce-app/src/app.rs:616-618`）；这是可反超项。

## 12. 证据与已读文件
- 应用/状态：`lapce-app/src/{app.rs,window.rs,window_tab.rs,proxy.rs,proxy/remote.rs,main_split.rs,editor_tab.rs,command.rs,lib.rs}`。
- 编辑器/文本：`lapce-app/src/{doc.rs,editor.rs,editor/view.rs,editor/diff.rs}`；`lapce-core/src/{lib.rs,style.rs,lens.rs,language.rs,encoding.rs,syntax/mod.rs,syntax/highlight.rs}`；`lapce-app/src/app/grammars.rs`。
- 输入/主题：`lapce-app/src/{keypress.rs,keypress/loader.rs,keypress/condition.rs}`、`config/{ui,editor,color,color_theme,watcher}.rs`、`settings.rs`、`text_input.rs`、`wave.rs`、`defaults/{keymaps-common.toml,dark-theme.toml}`。
- 终端/插件/RPC：`lapce-app/src/terminal/{view,raw,event}.rs`；`lapce-proxy/src/{lib,dispatch,buffer,terminal}.rs`；`lapce-proxy/src/plugin/{catalog,wasi,psp,lsp,dap}.rs`；`lapce-rpc/src/{lib,stdio,proxy,core,plugin}.rs`。
- 其他：`README.md`、`Cargo.toml`、`lapce-app/Cargo.toml`、`lapce-core/Cargo.toml`、`lapce-proxy/Cargo.toml`、`Cargo.lock`、`CHANGELOG.md`、`docs/why-lapce.md`；Apex 对照 `README.md:7`、`docs/GAP-ANALYSIS.md`、`docs/APEX.md`、`crates/apex-app/src/plugin.rs`。
- 方法：git log + rg 定位 + 分段 Read；未构建/运行/修改仓库；共读 53 个文件（12 全文 + 41 分段/定向检索），所有 `文件:行` 均属本快照。

---

# 22. ZMark
> 对象：`/Users/nianjiu/Worksapce/apex/rea/zmark`，版本 0.2.16；路径均相对该根。

## 0 快照
- Rust 1.100 / GPUI `gpui-pre =0.3.12` + `gpui-component 0.9.1`；zmark_core（领域）+ zmark_app（UI）+ release_tool；src 约 3.2 万行、116 个 .rs（`crates/zmark_app/Cargo.toml:13-16`，`crates/zmark_core/Cargo.toml:3-14`）。
- 纯本地桌面临时稿/文件/多根工作区；10 语言、7 调色板 + 自定义、17 可重绑快捷键（`README.md` 高亮表）。
- 单二进制、无 Electron/WebView；Mermaid 纯 Rust（ADR 0019），图片仅本地路径，不拉网络（`crates/zmark_app/src/local_images.rs:28-51`）。
- 自带帧探针、目录预算扫描、内存/纹理预算、HTML 导出与多平台打包脚本（`crates/zmark_app/src/frame_probe.rs:1-30`）。

## 1 定位与架构
- 严格两层：`zmark_core` 为 headless 领域（AST/锚点/Mermaid/syntect/导出/配置/i18n/文件操作），`zmark_app` 为 GPUI 壳；ADR 0004 明确 core-ui 解耦（`crates/zmark_core/src/lib.rs:1-11`，`crates/zmark_app/src/lib.rs:6-17`）。
- 入口先加载 Preferences，再 `gpui_platform::application().with_assets(...).run`，用户偏好与首文档在开窗前就绪（`crates/zmark_app/src/main.rs:20-43`）。
- 单窗口 1200x800，自定义 titlebar/decorations；`WorkspaceView` 被 `gpui_component::Root` 包裹后挂载（`crates/zmark_app/src/main.rs:51-88,137`）。
- `WorkspaceView` 持有 AppState/两个滚动句柄/预览高度表/语法缓存/回调集合，是唯一 GPUI 交互实体（`crates/zmark_app/src/views/workspace.rs:4142` 起 render）。
- Finder 打开事件经 `on_open_urls` channel 缓冲后投递到视图，冷启动事件不丢（`crates/zmark_app/src/main.rs:38-42,114-131`）。

## 2 核心数据结构
- `Document { path, scratch_name, buffer, status: Clean|Modified|ConflictOnDisk, parsed: Arc<ParsedDocument>, last_saved_content, observed_disk_content, parse_stale }`（`crates/zmark_core/src/document.rs:57-73`）。
- `ParsedDocument { blocks: Vec<BlockElement>, anchors: Vec<SourceAnchor>, code_blocks: Arc<Vec<ParsedCodeBlock>> }`；块枚举含 Heading/Paragraph/FencedCode/BlockQuote/List/Table/TableOfContents/Spacer/Rule（`crates/zmark_core/src/ast.rs:339-383`）。
- `SourceAnchor { block_index, source_line_start, source_line_end }` 与 `SyncScrollMap`（排序后线性插值、gap 内按空白行比例）（`crates/zmark_core/src/anchor.rs:5-9,28-121`）。
- 应用态：`Vec<OpenDoc{ key: DocKey::Path|Scratch(u64), doc, session }>` + `active`，每文档独立撤销/光标/选区会话（`crates/zmark_app/src/state.rs:55-80,405-425`）。
- 预览态：`PreviewScrollState { sizes/origins 前缀和, measured: Vec<Option<f32>>, layout_key, pending_restore, logical_override, 滚动条拖拽态 }`（`crates/zmark_app/src/views/preview/virtual_list.rs:34-70`）。
- 编辑器：`Arc<Vec<String>>` 行缓冲 + `char_count` 缓存 + 100 步/8MiB 双栈撤销（`crates/zmark_app/src/editor_engine.rs:5-6,235-251`）。

## 3 帧循环与失效
- GPUI 保留式元素树，无手写 60Hz 主循环；所有重绘由 `cx.notify()`/`window.notify_text_*` 触发，空闲零帧【推演：与 GPUI 模型一致】（`crates/zmark_app/src/views/workspace/source.rs:263-276`）。
- 编辑后：`mark_editor_dirty` → `schedule_parse`（按体积 100ms/300ms/暂停）→ 防抖任务解析 → `invalidate_preview_list` → Split 下对齐光标块 → notify（`crates/zmark_app/src/views/workspace.rs:728-757`，`crates/zmark_app/src/state.rs:11-28`）。
- 缓冲不在每次击键全量物化：`editor_dirty` 布尔驱动脏点，只在解析/保存/切文档时 `sync_from_editor` 合并文本（`crates/zmark_app/src/state.rs:756-772`）。
- 预览布局键 = AST 指针 + 列宽 + 字号 + 行高 + rem；变化时先锚定视口顶块再重建尺寸表，避免跳动（`crates/zmark_app/src/views/preview/virtual_list.rs:263-315`）。
- 同步滚动是 16ms 任务插值（首步 0.35、后续 0.28），Reduce Motion 直接跳（`crates/zmark_app/src/views/workspace.rs:1793-1798,1821-1847,1850-1875`）。
- 帧探针 `ZMARK_FRAME_PROBE` 录制 3 秒 p50/p95/p99，场景含 resize/doc-switch/task-toggle/block-edit，隔离偏好不污染用户配置（`crates/zmark_app/src/frame_probe.rs:1-30`）。

## 4 渲染管线
- Markdown：`pulldown-cmark` offset_iter → 顶层块元素 + 行号锚点；TABLES/FOOTNOTES/STRIKETHROUGH/TASKLISTS/HEADING_ATTRIBUTES 全开（`crates/zmark_core/src/ast.rs:538-580`）。
- 代码高亮：syntect + two-face，归一为 7 个语义角色（Plain/Keyword/Function/Attribute/String/Number/Comment），单块 64KiB 上限、50ms 软预算、4MiB LRU 缓存（`crates/zmark_core/src/syntax.rs:152-199,735-782`）。
- Mermaid：`sanitize_mermaid` 先缝合跨行边、去 `;`、子图去引号、剥 `:::`、边笛卡尔展开，再调 `rusty_mermaid::to_svg`（`crates/zmark_core/src/mermaid.rs:891-976`）。
- 渲染结果做包围盒归一 + 1000px 纹理预算 + HiDPI 桶化，防止 3600x1500 SVG 光栅成 7200px 位图（`crates/zmark_core/src/mermaid.rs:979-1011,1037-1064,1138-1191`）。
- 图表异步资产：源码哈希+明暗为主题键，后台线程渲 SVG 到临时文件，再按列宽/DPI 光栅且总像素≤4MP（`crates/zmark_app/src/views/preview/mermaid.rs:13-94`）。
- 图片：路径白名单（禁 URI/query）→ 有界解码（20MiB 输入/4000px 边/64MB 解码/48MB 缓存）→ 最长边 1600px 快照（`crates/zmark_app/src/local_images.rs:15-25,28-51,99-160`）。
- 导出：同一 AST 生成单文件 HTML，内嵌排版 CSS，Mermaid 保留为围栏代码（`crates/zmark_core/src/export.rs:14-45`）。

## 5 布局
- 预览用自有尺寸表而非 GPUI `ListState`：每块估计高度 + 实测覆盖 + 前缀和 origins，滚动条/跳转均从全表推导（`crates/zmark_app/src/views/preview/virtual_list.rs:1-11,122-135,253-259`）。
- 可见区只向下 overdraw，范围由 origins 二分 `partition_point` 求得；越过底部先夹紧 offset，避免顶部空白一帧（`crates/zmark_app/src/views/preview/virtual_list.rs:192-229`）。
- 同帧测量：`MeasuredBlocks` prepaint 里对可见块 `layout_as_root` 取真实高度，以首块表内 origin 为起点累加并 `prepaint_at`，最多追加 64 块、额外 32px overdraw（`crates/zmark_app/src/views/preview/measured_blocks.rs:19-24,114-166`）。
- 重新解析只沿用未变块的真实高度（公共前缀/后缀匹配），其余回到估计，杜绝整表抖动（`crates/zmark_app/src/views/preview/virtual_list.rs:286-311,569-582`）。
- 阅读版心：块 `max_w(max_column_width) + mx_auto`；媒体宽取 `pane-64` 与列宽较小值（`crates/zmark_app/src/views/preview.rs:124-126,168-172`）。
- 源码侧 `uniform_list` 按固定行高 `font_size*line_height` 虚拟化，行号 gutter 宽度随行数变化（`crates/zmark_app/src/views/editor.rs:8-11`，ADR 0026）。

## 6 文本
- 自定义 `VisualLine` 折行：优先空格/Tab/CJK/连字符等断点，实测字形度量；未变物理行复用旧度量（`crates/zmark_app/src/editor_engine.rs:9-15,47-135`）。
- 宽度估算兜底：ASCII 1、CJK/Emoji 2、Tab 4、零宽 0，用于无字体度量的路径（`crates/zmark_app/src/editor_engine.rs:17-45`）。
- 预览选区用 `(block_ix, char_offset)` 文档坐标，跨块裁剪为每块 char range，复制走 `extract_plain_text_char_range`，与虚拟化无关（`crates/zmark_app/src/views/preview/selection.rs:10-70`）。
- 系统输入桥：`EntityInputHandler` 全量 UTF-16↔char 转换；IME 组合维护 active/selected 相对区间与原文 offset，四个 `replace_*` 入口都有 8MiB 输入预算（`crates/zmark_app/src/views/workspace/source.rs:1058-1260`）。
- 源码 Markdown 逐个 token 着色（标题前缀弱化、行内码圆角底色、链接下划线），代码块逐行映射回 syntect spans（`crates/zmark_app/src/views/editor.rs:20-96`，`crates/zmark_app/src/views/editor.rs` `physical_line_tokens`）。
- 每文档保留撤销/光标/选区；后台文档历史总量 32MiB，超限先清最大历史（`crates/zmark_app/src/state.rs:1414-1435`）。

## 7 输入与无障碍
- 所有快捷键经 `actions::sync_key_bindings(preferences)` 注册；17 项可重绑、冲突替换、Backspace 解绑（`crates/zmark_app/src/main.rs:49`，`crates/zmark_app/src/actions.rs`）。
- 文本输入挂 `ElementInputHandler::new(bounds, source_view)`，仅当 `source_accepts_input` 为真；块内编辑时由块编辑器接管（`crates/zmark_app/src/views/editor.rs:1021-1026`）。
- 输入语义覆盖 composition（`marked_text_range`/`replace_and_mark_text_in_range`/`unmark_text`），搜索框也复用系统输入而非 KeyDown 拼接（ADR 0037）。
- 焦点路由区分源码/预览/搜索/块编辑器，组合输入期间切换会先 cancel 再落盘光标【推演：由 composition 状态与 switch 流程推断】（`crates/zmark_app/src/views/workspace/source.rs:228-236,387-420`）。
- 没有任何 `accessibility/aria/a11y` 代码；GPUI 0.3.12 未见 AccessKit 桥，故系统读屏不可用【推演：全仓 grep 无结果 + 框架版本】（对照 Apex：`crates/apex-runtime/src/accessibility.rs` 已有增量 AccessKit 投影）。

## 8 主题/材质/视觉
- `ThemeColors` 含 20+ 语义槽：bg/surface/border/text/accent/code_bg/conflict_* + 12 语法色；选中背景按调色板暖/中性分化（`crates/zmark_app/src/theme.rs:60-90,128-165`）。
- 7 内置调色板（Default/Claude Warm/macOS/Tokyo Night/Nord/GitHub/Solarized/One Dark）+ custom；custom 有 19 槽、明暗两套（`crates/zmark_app/src/theme.rs:100-109`，`crates/zmark_core/src/config.rs:30-115`）。
- 非法 palette id 在启动时回落 default 并回写配置，避免坏配置卡死主题（`crates/zmark_app/src/state.rs:487-491`）。
- 无模糊/亚克力/材质层；视觉扁平，仅 titlebar 平台装饰与边框/圆角/透明度（`crates/zmark_app/src/platform.rs` titlebar_options；【推演：无 vibrancy 调用】）。

## 9 动画
- 通用 `animated()`：`ease_out_quint` 一次性动画；Reduce Motion 时完全跳过而非 0 时长（`crates/zmark_app/src/views/motion.rs:24-44`）。
- 脏点只在 clean→dirty 跳变推进 generation，避免每键重启脉冲（`crates/zmark_app/src/views/motion.rs:14-22`）。
- 块编辑过渡：高度组 `HeightMotion{range,from,progress}`，编辑器与渲染块交叉淡入淡出，下面块随组高移动（`crates/zmark_app/src/views/preview/measured_blocks.rs:28-37`，`crates/zmark_app/src/views/preview.rs:300-326`）。
- 滚动用 16ms 定时任务逐帧逼近目标，非 GPUI Animation，便于与滚轮事件和回声抑制协调（`crates/zmark_app/src/views/workspace.rs:1793-1847`）。

## 10 独特能力（可验收）
- 双向块对齐同步滚动：源码→预览按行内插值，预览→源码按块 progress，100ms 回声抑制 + 方向防倒灌；验收：Split 下滚任一侧，另一侧不反向、不漂移（`crates/zmark_app/src/views/workspace.rs:1519-1650,1740-1790`）。
- 同帧预览测量：重解析/切文档/改行高后视口顶块保持；验收：帧探针 `doc-switch`/`task-toggle`/`line-height` 结束后顶块仍为 500（`crates/zmark_app/src/views/preview/measured_blocks.rs:114-166`，ADR 0039 实测段）。
- 纯 Rust Mermaid + CJK：子图/多层/双向边/UTF-8 标签可渲；验收：`render_to_svg` 测试断言中文标签与暗色底色（`crates/zmark_core/src/mermaid.rs` 测试模块）。
- 有界资源：语法 64KiB/块 + 4MiB LRU；图片 48MiB 缓存 + 1600px 边；图表 1000px 纹理预算 + 4MP 光栅上限（`crates/zmark_core/src/syntax.rs:187-199`，`crates/zmark_app/src/local_images.rs:15-25`，`crates/zmark_app/src/views/preview/mermaid.rs:82-94`）。
- 本地优先状态机：原子写、磁盘冲突三态、删除不重建、会话恢复；验收：外部改文件后 Clean 自动重载、Modified 进 ConflictOnDisk（`crates/zmark_core/src/document.rs:225-305`，`crates/zmark_app/src/state.rs:1687-1715`）。

## 11 对 Apex 缺口与启示（可验收）
- 缺口 G1（Mermaid 兼容层）：Apex 仅 `parse_flowchart/layout_flowchart` 分层 DAG 盒模型，无子图/边笛卡尔/`;`/`:::` 预处理器，也无 SVG 输出（`crates/apex-markdown/src/diagram.rs:128-241`，`crates/apex-markdown/README.md`）。启示：先移植 `sanitize_mermaid` 与 4 条 ADR 0019/0035 规则，再接 `rusty-mermaid`；验收：ZMark 测试里的中文子图样例在 Apex 产出 `<svg>`。
- 缺口 G2（AST↔源码同步滚动）：Apex 全仓无 `SourceAnchor`/`sync_scroll`，`apex-virtual` 只有通用 `SizeTable/KeyedAnchor`，缺块↔行映射（Apex `crates/apex-virtual/README.md`）。启示：pulldown 步进时记录行号 → `SyncScrollMap` 双向插值 + 100ms 回声抑制；验收：1.5MB 文档 Split 滚动无反向/漂移。
- 缺口 G3（预览同帧测量与高度延续）：Apex 无 `MeasuredBlocks` 等价物；通用虚拟表仅估计值，重解析后会闪空/跳（`crates/zmark_app/src/views/preview/virtual_list.rs:286-311`，`measured_blocks.rs:114-166`）。启示：prepaint 内 `layout_as_root` + 前/后缀 carry_measured；验收：连续改窗宽 p50 从 14ms 级降至 9ms 级（ADR 0039 测量）。
- Apex 反向优势：已有 AccessKit 增量投影（`crates/apex-runtime/src/accessibility.rs`）与 `apex-editor` COW Rope，不应向 ZMark 退化；ZMark 的行级 `Vec<String>` + 100 步快照只是中小文档可行解。
- 启示（安全/资源预算）：ZMark 的“输入 8MiB/单块 64KiB/图片 20MiB/解码 64MB/缓存 48MiB”常量可直接作为 Apex Markdown 预览的验收阈值；其 `frame_probe` 九场景可作为 Apex 帧门禁模板（`crates/zmark_app/src/frame_probe.rs:1-30`）。
- 启示（导出）：单文件 HTML + 内嵌 CSS + TOC 锚点 + `<br>`，Mermaid 留围栏；Apex 若补 `apex-markdown` 导出，可复用此“保真降级”边界（`crates/zmark_core/src/export.rs:14-45`，README NOTE）。

## 12 证据与已读文件
- 核心已读：`README.md`；`crates/zmark_core/src/{lib,ast,anchor,document,mermaid,config,syntax,export}.rs`（部分段落）；`crates/zmark_app/src/{main,lib,state,editor_engine,theme,frame_probe,local_images}.rs`（部分段落）。
- 视图已读：`crates/zmark_app/src/views/{workspace,editor,preview,motion}.rs`；`views/preview/{virtual_list,measured_blocks,selection,mermaid}.rs`；`views/workspace/source.rs`（输入段）。
- ADR 已读：0002/0019/0022/0026/0037/0039（逐篇摘要与关键结论）；README 中架构表与快捷键表。
- Apex 对照：`README.md`、`crates/apex-markdown/README.md`、`crates/apex-markdown/src/diagram.rs`（符号）、`crates/apex-virtual/README.md`、`crates/apex-runtime/src/accessibility.rs`（grep）、`crates/apex-editor/src`（清单）。
- 推断标记：凡“框架无能力/无调用”的结论均标【推演】，未在真机跑 ZMark 二进制。

---

# 23. herdr

> 证据写法 `文件:行`；【推演】= 未直接读到实现、由结构与文档推断。快照日期 2026-12-06；仓库 `/Users/nianjiu/Worksapce/apex/rea/herdr`，版本 0.9.5，HEAD `e8d7d97`（2026-11-20）。

## 0 快照
- 项目：herdr 0.9.5（Cargo.toml:3），edition 2021，单 Rust 二进制；自述 “the runtime your coding agents live on”（README.md:29-38）。
- 依赖：ratatui 0.30 + crossterm 0.29 + portable-pty 0.9（vendored patch）+ tokio + interprocess（Cargo.toml:32-58）。
- VT 内核非自研：`crates/ghostty-vt` 打包 libghostty-vt（Zig 构建），pane 只做壳与呈现（crates/ghostty-vt/build.rs:15-38；crates/ghostty-vt/src/lib.rs:28-30）。
- 形态：常驻 server 拥有 PTY/布局/agent 状态；TUI client 连 server 收 ANSI 帧写 stdout（main.rs:558-577；client/mod.rs:1625-1632）。

## 1 定位与架构
- 进程模型：默认启动自动拉起/连接 server；`herdr server` headless，`herdr client` 连本机 client socket；`--remote` 走 SSH bridge；`update --handoff` 替换 server（main.rs:558-591；docs/next/.../session-state.mdx:117-136）。
- 双平面：客户端二进制协议（4B 长度前缀 + bincode，MAX_FRAME=2 MiB，protocol/wire.rs:24,1656）与公共 API（换行分隔 JSON，Unix socket/Windows pipe，0600，socket-api.mdx:608-654；server/socket_paths.rs:10-11）。
- 服务端主循环由五类事件驱动：API 请求、内部 AppEvent、客户端线程事件、定时器、render_notify（server/headless.rs:627-646）。
- 单写者状态：AppState/App 在 server 主线程独占，PTY 线程只发 AppEvent（app/mod.rs:105-170；events.rs:78）。
- 协议按 endpoint generation 冻结枚举顺序，新行为只能走 EndpointControl 命名扩展（protocol/wire.rs:458-462,1384-1390）；【推演】这是跨版本远程兼容的基础。

## 2 核心数据结构
- AppState（app/state.rs:898）聚合 workspaces/terminals/palette/view/popup；App 持有 runtime registry、RenderSignal 与 API/事件通道（app/mod.rs:105-170）。
- Workspace（workspace.rs:176）→ Tab（workspace/tab.rs:38）→ TileLayout（layout.rs:91）；PaneId 为全局原子 u32（layout.rs:10-12）。
- 布局是 BSP：`Node::Pane | Split{direction,ratio,first,second}`，比例 clamp 0.1-0.9（layout.rs:73-93,294）。
- PaneRuntime 持有 portable-pty、GhosttyPaneTerminal(Mutex) 与渲染信号；TerminalRuntime 仅为终端层门面（pane.rs:1500；terminal/runtime.rs:15-18）。
- 线上单元：CellData{symbol,fg,bg,modifier,skip,hyperlink}（wire.rs:697-716）、FrameData（wire.rs:763）、PaneSurfaceFrame/Patch（wire.rs:1268-1292）、ClientMessage/ServerMessage（wire.rs:464,1384）。

## 3 帧循环与失效
- 最小渲染间隔 16ms（app/mod.rs:39）；RenderSignal 合并 generic/pty_sources/terminal_title_sources，PTY 只记录脏 pane 而非全量（render_signal.rs:14-115）。
- Headless tick：排空内部事件（每批≤64，通道 256）→ API → 客户端事件 → 定时任务 → 判定渲染（app/mod.rs:181-182；server/headless.rs:430-600）。
- 三档渲染门：cadence（16ms）、presentation（有可见客户端）、interactive（刚键入 pane 的额外预算）（server/headless.rs:546-560；server/headless/render.rs:5-35）。
- 失效裁剪：PTY 脏源对所有客户端都不可见时跳过渲染；否则优先走 retained pane surface 快路径（server/headless.rs:575-600）。
- 每连接渲染基线：Semantic{last_surface,revision,reuse/delta/scroll 开关} 或 TerminalAnsi{BlitEncoder,seq}（server/render_stream.rs:14-40,116-140）。
- 持久化不在 tick 内写盘：session_save_deadline 调度 + 后台 SessionWriter；布局快照 15min 一份、最多 48（app/mod.rs:147；persist/writer.rs:78-79）。

## 4 渲染管线
- 服务端虚拟渲染：ratatui Terminal + CursorTrackingBackend(TestBackend)，把活动 tab/pane 画进离屏 Buffer（server/render_stream.rs:457-490,547-600）。
- 握手二选一编码：SemanticFrame（结构化 CellData，本地/原生默认）或 TerminalAnsi（服务端预 diff 的 ANSI 字节）（wire.rs:42-49）。
- 语义增量三件套：surface_reuse（复用未变 cell）、surface_delta（变更 span，>4096 或≥全量即放弃）、surface_scroll（先整行位移再残余 patch）（surface_reuse.rs:6-7；surface_delta.rs:10-12；surface_scroll.rs:15-16）。
- 终端内容由 ghostty render state 逐 cell 写入 Buffer，带 palette override、宽字符/组合字、同步输出续帧抑制（pane/terminal.rs:2357-2420）。
- 图像：Kitty graphics placement 裁剪进 pane，宿主机 cell 尺寸、direct graphics、按资产 key 去重/保留（wire.rs:1240-1268；kitty_graphics.rs:20-45）。
- OSC8 超链接在 Buffer→CellData 时转为 URI 索引表随帧下发（wire.rs:790-830；ui/tab_surface.rs:135-155）。

## 5 布局
- BSP 一次算出 PaneInfo{outer,inner,scrollbar,split borders}，scrollbar 占一列 gutter（layout.rs:35-60；ui/panes.rs:197-240）。
- chrome：单 pane 可无边框；多 pane 聚焦 pane 用 accent 边框、其余 overlay0；gap/outer 可配（ui/panes.rs:483-620）。
- sidebar 上下分区（workspace / agent 详情），按比例并 clamp 到至少 3 行（ui/sidebar.rs:28-66）。
- 布局可导出/应用为可移植 BSP JSON；pane.neighbor/edges 内嵌同一 snapshot，外部无需私有布局状态（socket-api.mdx:190-251）。
- zoom 只隐藏同 tab 其它 pane，不改 BSP 树与 split 比例（layout.rs:91-110；ui/tab_surface.rs:62-70）。

## 6 文本
- 宽度用 unicode-width；truncate_end 预留一列省略号，CJK 宽度有单测（ui/text.rs:3-44）。
- 终端以 grapheme cluster 为一个 cell symbol，宽字符两列，组合/emoji 由 ghostty 处理（pane/terminal.rs:2380-2430）。
- 读取 API 提供 recent text/ANSI、unwrapped 变体与历史快照，供 agent/pane.read（pane/terminal.rs:523-540）。
- sidebar token 行：固定/弹性 token 预算，窄时从右往左丢弃弹性 token，分隔符宽度计入（ui/sidebar.rs:106-215）。
- 选择复制以 screen-buffer 绝对行锚定，滚动不漂移；copy-mode 有 vim 式命令（selection.rs:1-30；copy_mode.rs:1-56）。

## 7 输入与无障碍
- 双通道：direct 与 tmux 式 prefix；默认 ctrl+b，可配多个前缀键（input/keybindings.rs:5-8；config/keybinds.rs:13-34；README.md:56）。
- 键盘协议三路解析：Kitty keyboard / modifyOtherKeys / legacy；非拉丁布局 Ctrl 按物理键回写（input/parse.rs:5-12,50-80）。
- 鼠标：cell/像素双坐标；SGR pixel mouse 经 HostGeometry 映射到 pane 内像素；右键 herdr/pane 可配（input/mouse.rs:1-120；socket-api.mdx:160-165）。
- 共享控制：attach/observe/control takeover 三种连接模式（wire.rs:490-551）。
- 无障碍：src 与 next docs 未检到 screen-reader/ARIA/高对比度专用层，只有 CJK IME 光标显露（ui/tab_surface.rs:157-205）；【推演】可访问性完全外包给宿主终端/OS。

## 8 主题/材质/视觉
- 18 个内置主题（含成对 light/dark）+ token 级 custom 覆盖 + auto_switch 跟随宿主明暗（config/theme.rs:4-23,56-77）。
- Palette 语义 token：accent/panel_bg/sidebar_bg/active_row_bg/selection_bg/surface0-2/overlay/text/subtext/状态色（app/state.rs:35-77）。
- 宿主主题同步：client 上报 OSC10/11 默认色、palette 与 appearance，server 应用到 pane 默认色并用对比度兜底（terminal_theme.rs:1-46；app/theme_sync.rs:29-50；wire.rs:628-641）。
- 无模糊/阴影/圆角/材质，视觉靠字符、ANSI 色、边框与背景块（ui/panes.rs:562-620）【推演】。

## 9 动画
- 无 UI 补间/缓动系统；16ms 是输出合并节奏而非动画时钟（app/mod.rs:39）；【推演】全仓未检到 animation/tween 路径。
- 动感来自被托管程序自身的 spinner/进度条，检测清单显式匹配 braille/半圆 spinner（detect/manifests/claude.toml:9-12）。
- 仅有的时间行为是 toast/metadata 截止、交互渲染窗口、快照周期，均非视觉动效（app/mod.rs:147-160；server/headless/render.rs:5-35）。
- 窗口标题剥离 spinner 帧、title 变更按源合并，避免状态栏抖动（config/window_title.rs:30；render_signal.rs:91-113）。

## 10 独特能力（可验收）
- 24 种 agent 的屏幕态检测（Idle/Working/Blocked/Unknown）：声明式 regex 清单可远端更新，`agent.explain` 返回命中规则（detect/mod.rs:11-43；detect/manifest.rs:18-45；socket-api.mdx:97-109）。
- 事件驱动 `agent.wait` 钉住 pane 占用者；`agent.prompt` 可携带 wait 原子提交，避免 prompt/wait 竞态（socket-api.mdx:114；api/wait.rs:20-80；api/event_hub.rs:19-45）。
- detach/reattach 进程不断；server 重启恢复布局+cwd，18 种 agent 原生 resume；`--handoff` 跨更新保留 PTY（>64 pane 分批）（session-state.mdx:10-136；persist/snapshot.rs:11-32）。
- 多机：保存的 SSH 机器并入同一窗口/agent 列表，独立重连（remote.rs:1-20；README.md:31-34）。
- 插件包：herdr-plugin.toml 声明 build/startup/actions/events/panes/link_handlers，argv 启动无 shell，全 CLI 即 API，无沙箱（plugins.mdx:18-52,60-99；socket-api.mdx:449-606）。
- 同一 server 同时服务语义帧与 ANSI 客户端，每连接独立能力开关（render_stream.rs:14-40；client/handshake.rs:208）。

## 11 对 Apex 的缺口与启示（可验收）
- 缺口1 分离式 UI 传输：Apex 有 64 MiB 二进制 IPC 帧（crates/apex-app/src/ipc.rs:16,57），但 rg 无 UnixListener/local_socket，也无 per-connection 场景基线与 delta/scroll 编解码。验收：远程 attach 只传变更 span/滚动位移，重连可重建基线。
- 缺口2 会话存活与进程 handoff：Apex 有 RecoveryStore/RecoveryPoint（crates/apex-app/src/recovery.rs:304,346），但无后台 PTY owner、detach/reattach、跨二进制更新 handoff。验收：杀 client 后重连，终端进程仍在。
- 缺口3 外部自动化面：Apex 有 PluginHost/Commands，但无 JSON socket 的 agent 状态等待/事件订阅。验收：一条请求完成 spawn→prompt→wait(blocked,timeout)，事件可重放并能报告历史丢失。
- 缺口4 终端语义表面：apex-terminal 有 Grid/TerminalModel/TerminalPump（crates/apex-terminal/src/grid.rs:183；parser.rs:31；pump.rs:43），缺 OSC8 映射 + Kitty 资产场景 + scroll patch 的线上模型。验收：远端 60fps 只发变更行/位移。
- 缺口5 agent 状态层：Apex 无屏幕 regex 状态仲裁与可解释命中。验收：24 agent 清单 + explain 输出对齐 herdr。
- 启示：可借协议与状态工程（语义表面+多编解码+事件失效快照+0600 socket+generation 冻结），不必借 ratatui；Apex 的 GPU SDF 能做得更好【推演】。

## 12 证据与已读文件
- 关键锚点：入口 main.rs:511-591；主循环 server/headless.rs:412-646；渲染 server/render_stream.rs:14-600；协议 protocol/wire.rs:464-1700；布局 layout.rs:73-341；持久化 persist/writer.rs:78-120。
- 已读 herdr 文件（约 48 个）：README.md、Cargo.toml、docs/next 的 session-state/socket-api/plugins、src/{main,render_signal,events}.rs、app/{mod,runtime,state,theme_sync}.rs、server/{mod,headless,socket_paths,render_stream}.rs、server/headless/render.rs、protocol/{mod,wire,surface_delta,surface_reuse,surface_scroll}.rs、ui/{panes,sidebar,tab_surface,text,status}.rs、pane.rs、pane/terminal.rs、terminal/runtime.rs、layout.rs、workspace.rs、detect/{mod,manifest}.rs 及 manifests/claude.toml、persist/{snapshot,writer}.rs、api/{mod,server,wait,event_hub}.rs、input/{keybindings,mouse,parse}.rs、copy_mode.rs、selection.rs、kitty_graphics.rs、config/{theme,keybinds}.rs、crates/ghostty-vt/{lib,build}.rs。
- Apex 对照证据：crates/apex-app/src/{ipc,recovery}.rs、crates/apex-runtime/src/accessibility.rs、crates/apex-terminal/src/{grid,parser,pump}.rs、README 架构段。

---

# 24. pyside-setup

> 范围声明：深度 B（Qt for Python 绑定层）。快照 47M / 318 个 .cpp / 409 个 .h / 109 个 typesystem XML；实读 21 个文件的关键段（§12）。结论均带 `文件:行`；推断标【推演】。未构建、未运行、未修改仓库。

## 0. 快照
- 版本号为模板占位符（sources/pyside6/pyside_version.py:9-11 的 `@pyside_MAJOR_VERSION@` 等），README.md:121 以「Python 3.10+ / Qt 6.11+」描述目标；运行时已处理 Python 3.15 的 lazy import 字节码（sbkmodule.cpp:415-419）→ 应为 dev 分支快照【推演】。
- 三个产品层：sources/shiboken6（运行时 libshiboken + shibokensupport Python 包）、sources/shiboken6_generator（ApiExtractor + CppGenerator）、sources/pyside6（Qt 绑定与 Qt 侧扩展），README.md:20-24。
- 绑定覆盖面：PySide6 下 50+ 模块目录，每模块一份 typesystem XML；本分片聚焦 Core/Gui/Widgets/Quick 与生成器、运行时。

## 1. 定位与架构
- 绑定 = 声明式类型合同 + 机械代码生成 + 薄运行时；API 形状由 XML 与生成规则决定，不由手写 C++ 决定（typesystem.h:29-64；cppgenerator.cpp:7158-7219）。
- 生成流水线：libclang 解析 C++ → AbstractMetaClass/Function/Type 中间模型（abstractmetalang.h:30；typesystem.h:29-55）→ 叠加 typesystem 修改 → CppGenerator 输出 CPython 模块。
- 模块自描述：生成 `cppApi[]`（TypeInitStruct）与 `sbkConverters[]`，`Py_mod_exec` 时 registerTypes/registerTypeConverters；依赖模块先 import 并共享类型表（cppgenerator.cpp:7025-7049、:7166-7190；sbkmodule.cpp:663-691）。
- 运行时不解析 C++：libshiboken 只做类型表查找、转换器分发、所有权与包装表管理（bindingmanager.cpp:52-131；sbkconverter.cpp:192-270）。
- 类型注解不二次解析 C++：.pyi 从运行时签名表反向生成（support/generate_pyi.py:26-37；pyi_generator.py:30-46），实现即文档。

## 2. 核心数据结构
- SbkObject 极薄：`PyObject_HEAD + ob_dict + weakreflist + d`（basewrapper.h:37-45），所有 C++ 侧状态在 SbkObjectPrivate。
- SbkObjectPrivate 六个位域 + 两图：hasOwnership / containsCppWrapper / validCppObject / cppObjectCreated / isQAppSingleton / is_multicpp；parentInfo（父子图）与 referredObjects（引用保持表）（basewrapper_p.h:69-103、:49-57）。
- 转换器 SbkConverter = 双向函数表，区分 value / pointer / reference 语义；releaseOwnership 对 value type 直接跳过（sbkconverter.cpp:192-270、:363-451、:937；basewrapper.cpp:1545-1551）。
- WrapperMap = `unordered_multimap<const void*, SbkObject*>`：同址多包装（结构首字段/多继承）用 multimap；QML 会无 GIL 调 retrieveWrapper，故加 recursive_mutex（bindingmanager.cpp:52-54、:169-189）。
- 类型发现图 Graph：逐层尝试派生边的类型发现函数，把基类指针还原为真实派生类型（bindingmanager.cpp:86-131）。
- 生成侧 TypeEntry 共 19 类（Primitive/Object/Namespace/SmartPointer/Function…），CodeGeneration 三态控制是否为该类型产出代码（typesystem.h:35-64）。

## 3. 帧循环与失效
- 绑定不起循环：QCoreApplication/QEventLoop/QTimer 仅暴露（typesystem_core_common.xml:2779、:2389、:2716）；exec/processEvents 标 allow-thread + blocking，阻塞期间放 GIL（:2391-2400）。
- 信号槽不是自造：QObject 的 `qt_metacall` 被接管，按 id 分派属性读写、信号激活与 Python 槽调用，Python 异常经 handleMetaCallError 打印（signalmanager.cpp:381-410、:331-377、:197-207）。
- Python callable 作槽走 QSlotObjectBase + DynamicSlot；方法接收者用 weakref 追踪，接收者死亡即自动断连（pysideqslotobject_p.cpp:13-49；dynamicslot.cpp:138-207；qobjectconnect.cpp:105-161）。
- 绑定层的“失效”是对象有效性：invalidate 置 validCppObject=false、摘除包装表项并递归失效子对象/引用对象（basewrapper.cpp:1589-1621）。
- 跨线程析构：delete-in-main-thread 的类（QWindow:2834 / QWidget:2001）在非主线程 dealloc 时只入队 + Py_AddPendingCall，主线程统一销毁（basewrapper.cpp:462-478；bindingmanager.cpp:358-365）。
- 循环适配：REPL 的 qAppInputHook 在 stdin 间隙每 50ms processEvents（pyside.cpp:582-609）；QtAsyncio 用 QEventLoop/QTimer 驱动 asyncio（events.py:146-175、:270；__init__.py:25-84）。

## 4. 渲染管线
- 绑定不渲染：QPainter/QPaintEvent 只是暴露的类型（typesystem_gui_common.xml:2089、:1532），实际管线在 Qt/平台后端。
- Python 覆写 paintEvent：生成器产出虚函数 wrapper，调用时先查 hasCppWrapper 再走虚分派（cppgenerator.cpp:2489-2490、:4278-4290、:1344）。
- 长耗时 C++ 调用按 allow-thread 生成 ThreadStateSaver 放锁（cppgenerator.cpp:4294-4348）；默认持锁保证 Python 回调安全。
- Quick 场景图节点（QQuickItem/QQuickWindow/QSG*）原样暴露，updatePaintNode 的 Python 覆写同样走 CppWrapper（typesystem_quick.xml:57、:118、:126；cppgenerator.cpp:1434）。
- 事件下行转型靠 XML 的 polymorphic-id-expression（比较 QEvent::type()），避免依赖 C++ RTTI（typesystem_gui_common.xml:1368-1532）。

## 5. 布局
- 布局算法全在 Qt；绑定仅暴露 QLayout/QBoxLayout/QWidget（typesystem_widgets_common.xml:1215、:1320、:2001）。
- 绑定真正负责父子所有权：setParent 建 ParentInfo、Py_INCREF 并清 hasOwnership；removeParent 摘除并归还 ownership/Py_DECREF（basewrapper.cpp:2094-2128、:2014-2050）。
- 生成器启发式自动挂父：指针返回值为包装类型时生成 `setParentReturnValueHeuristics(self, ret)`（cppgenerator.cpp:7336-7358、:7235-7258）。
- XML 可显式改父子动作，如 QAnimationGroup 的 add/insert parent=add、remove/take parent=remove（typesystem_core_common.xml:3519-3542）——所有权是 API 合同的一部分。
- 父对象失效即级联失效整棵子树（basewrapper.cpp:1601-1614），这是布局容器释放后 Python 包装不悬空的根因。

## 6. 文本
- 文本能力全在 Qt：QTextLayout/QTextDocument/QFont/QPalette 只作为类型暴露（typesystem_gui_common.xml:1809、:1819、:651、:341）。
- 绑定提供值语义转换：QString/QByteArray 等经 converter 在 Python str/bytes 与 C++ 值之间复制（sbkconverter.cpp:363-386；sbkstring.cpp:78-115）。
- 枚举/标志映射 Python Enum/Flag 并可退化为 int（typesystem_enums.h:121-127）；具体转换在 sbkenum.cpp【推演：未逐行读】。
- 重载（drawText 等）由签名表 + 生成的重载选择器决定，参数错误信息带候选签名（signature.cpp:376-409；basewrapper.cpp:209-220）。
- .pyi 统一把 qint64/qsizetype/size_t 等映射为 int（pyi_generator.py:30-46），与运行时签名互为镜像。

## 7. 输入与无障碍
- Python 覆写 event/keyPressEvent/mousePressEvent 即接入 Qt 事件链，靠虚函数 wrapper + GIL 取回（cppgenerator.cpp:1344、:1434；typesystem_gui_common.xml:1504、:1487）。
- 绑定不做命中测试/事件分发；QWidget/QWindow/QQuickItem 只是类型（typesystem_widgets_common.xml:2001；typesystem_gui_common.xml:2834；typesystem_quick.xml:57）。
- 无障碍是纯暴露：QAccessible 值类型 + QAccessible*Interface/Object/Widget 对象类型（typesystem_gui_common.xml:105-143；typesystem_widgets_common.xml:197）。
- typesystem 会裁掉不安全签名：QAccessibleTextInterface 的 `int*` 出参方法全部 `remove="all"`（typesystem_gui_common.xml:136-142）。
- 绑定允许 Python 子类化 QAccessibleInterface，但屏幕阅读器桥在 Qt 平台层，不在绑定层【推演】。

## 8. 主题/材质/视觉
- QPalette 为 value-type（typesystem_gui_common.xml:341），QStyle/QStyleHints 为 object-type（typesystem_widgets_common.xml:1165；typesystem_gui_common.xml:3371）；主题解析全在 Qt。
- Python 可子类化 QStyle 并覆写 drawControl 等虚函数（cppgenerator.cpp:4278-4290），这是绑定提供的唯一主题扩展点。
- 颜色/画刷/字体按值复制，Python 修改副本不影响 C++ 原对象（sbkconverter.cpp:363-386）。
- 绑定层无材质/模糊/阴影实现；需经 Qt 的 QGraphicsEffect 或 Qt Quick 材质能力【推演：相关类是否全量暴露未逐条核对】。
- 系统明暗跟随由 QStyleHints::colorScheme 暴露，绑定不缓存主题方案。

## 9. 动画
- 动画时钟/插值全在 Qt；绑定只暴露 QAbstractAnimation/QPropertyAnimation/QVariantAnimation（typesystem_core_common.xml:3513、:3609、:3613）。
- 绑定让动画能驱动 Python 属性：Python 子类属性经 MetaObjectBuilder 变成 QMetaProperty（dynamicqmetaobject.cpp:57-83、:332-361），属性动画读写走 qtPropertyMetacall（signalmanager.cpp:267-317）。
- 动画组子对象所有权由 XML 声明（add/insert parent=add，remove/take parent=remove），防止 Python 提前回收（typesystem_core_common.xml:3519-3542）。
- 所有 tick 在 Qt 事件循环线程；绑定不提供并行动画合成【推演】。

## 10. 独特能力（可验收）
- 声明式 API 合同：XML 可加函数/删重载/注入代码/改所有权/按版本生效（typesystem_core_common.xml:2714-2730、:3519-3546；typesystemparser.cpp:1988-1993）。验收：不改 C++ 即可修 API 形状，且 .pyi 同步。
- 双位域所有权 + 父子图 + 递归失效（basewrapper_p.h:69-103；basewrapper.cpp:1520-1566、:1589-1621）。验收：C++ 已删对象再访问抛 RuntimeError 而非崩溃，父删子全失效。
- 动态元对象：Python 子类运行期注册信号/槽/属性（dynamicqmetaobject.cpp:208-260、:332-361；pyside.cpp:551-579）。验收：Python 定义的信号可被 QML/C++ 连接，属性可被 QPropertyAnimation 驱动。
- 签名表 + 压缩 + get_signature/.pyi（signature.cpp:345-353、:398-466；generate_pyi.py:26-37）。验收：help()/inspect.signature/.pyi 三处一致，重载错误给出候选。
- GIL/线程边界：allow-thread 放锁、包装表加锁兼容无 GIL 调用、跨线程析构主线程队列（cppgenerator.cpp:4294-4348；bindingmanager.cpp:172-177、:358-365）。验收：worker 调阻塞 C++ 不冻结解释器，跨线程销毁无 UAF。
- 智能指针一等类型：Shared/Unique/Handle/ValueHandle + getter/reset/null-check/实例化（typesystemparser.cpp:1500-1568；typesystem_enums.h:109-119；cppgenerator.cpp:1964-1985）。验收：QSharedPointer<T> 参数/返回值共享所有权且无双重释放。

## 11. 对 Apex 缺口与启示（可验收）
- 缺口1 缺「运行时 + 生成器 + 声明式合同」三件套：Apex 插件仅 Rust trait + 能力 ACL（crates/apex-app/src/plugin.rs:1、:11、:113），无跨语言绑定与自动 stub。验收：脚本语言插件零重编译注册命令/主题/语言，并自动产出类型 stub。
- 缺口2 缺跨边界所有权/有效性模型：Apex 只有 Rc/Weak 作用域（crates/apex-reactive/src/owner.rs:7-70），无 hasOwnership/valid 位、父子图、失效级联、线程亲和销毁。验收：外部对象释放后访问返回错误；父级销毁级联失效；非 UI 线程释放排队到主线程。
- 缺口3 缺运行时可反射签名/类型注册表：组件属性由宏编译期生成（crates/apex-macros/src/component.rs:56、:110），Inspector 只按 Inspect trait 抓快照（crates/apex-inspector/src/snapshot.rs:254）。验收：inspector/CLI 列出全部组件属性/信号/类型，并据此生成 Rust/TS/Python stub。
- 缺口4 信号单线程且无接收者生命周期：apex-reactive 自述 single-threaded（crates/apex-reactive/src/lib.rs:1；reactive.rs:10），无 queued 调度/自动断连。验收：worker 线程 emit 自动 marshal 到 UI 线程；receiver drop 自动 disconnect 且无泄漏。
- 缺口5 缺 API 补丁/裁剪机制：Shiboken 在绑定侧 remove/modify/add（typesystem_gui_common.xml:136-142；typesystem_core_common.xml:2714-2730），Apex 只能改源码。验收：按版本/平台屏蔽或加糖 API，并在文档/stub 同步标注。

## 12. 证据与已读文件
- 生成器/类型系统：ApiExtractor/typesystem.h（全）、typesystem_enums.h（全）、typesystemparser.cpp:1500-1568、:1960-2009、abstractmetalang.h、abstractmetalang.cpp:785-790。
- CppGenerator：cppgenerator.cpp:7025-7049、:7158-7219、:7235-7358、:1344-1520、:1964-1985、:4260-4360；sbkmodule.cpp:660-691；signature/signature.cpp:330-470。
- 运行时：basewrapper.h（全）、basewrapper_p.h:30-188、basewrapper.cpp:397-509、:1440-1630、:2014-2146；bindingmanager.cpp:40-260、:338-380；sbkconverter.cpp:192-270、:363-451、:937；gilstate.cpp、threadstatesaver.cpp（全）。
- PySide 侧：signalmanager.cpp:180-410、:420-530；qobjectconnect.cpp:100-278；dynamicslot.cpp:130-260；dynamicqmetaobject.cpp:57-83、:200-370；pyside.cpp:440-640；pysideqslotobject_p.cpp（全）；QtAsyncio/events.py、__init__.py；support/generate_pyi.py 与 shibokensupport/.../pyi_generator.py。
- 类型合同：QtCore/typesystem_core_common.xml（QThread/QEventLoop/QTimer/QCoreApplication/QAbstractAnimation/QAnimationGroup）、QtGui/typesystem_gui_common.xml（QAccessible/QPalette/QFont/QTextLayout/QTextDocument/QPainter/QWindow/事件）、QtWidgets/typesystem_widgets_common.xml（QStyle/QLayout/QWidget/QTextEdit）、QtQuick/typesystem_quick.xml（QQuickItem/QQuickWindow/QSG*）。
- 对照与声明：Apex 侧 docs/GAP-ANALYSIS.md、crates/apex-app/src/plugin.rs、apex-reactive（lib/owner/reactive）、apex-macros/component.rs、apex-inspector/snapshot.rs；抽样非穷尽，行号基于 2026-12 快照可能漂移，未构建、未运行、未做 ABI 验证。

---

# 25. PyQt6 examples

## 0 快照
- 【事实】源根 `rea/PyQt6-codes`；9 章 + appendix，223 个 `.py`（41,406 行）、21 个 `.ui`、3 个 `.qrc`、186 张图片；无包管理/测试/CI，脚本各自 `app.exec()`（`README.md:31-61`）。
- 【事实】本书是 Qt 6.2.3 的 PySide6/PyQt6 双套源码之一，自带 Windows 免安装环境说明（`README.md:63-72`）。
- 【事实】示例跨度：基础控件 Ch3、对话框/绘图/拖放 Ch4、表树/模型/委托/SQL Ch5、布局/容器/线程/Web/QSS/QML Ch6、信号槽/事件 Ch7、Pandas/Matplotlib/PyQtGraph/Plotly Ch8、量化与爬虫 Ch9（`README.md:35-49`）。
- 【事实】本轮抽样 12 组：basicdrawing/concentriccircles/plot、QTableModel+Delegate、QssDemo、WinStyleDemo、QStackedLayout、QTimer、event、MatplotlibWidget、pyqtgraph、QDockWidget/MDI、QValidator。以下路径均相对源根。

## 1 定位与架构
- 【事实】不是框架，而是 Qt Widgets 用法百科：每个脚本一个 `QApplication` + 顶层 QWidget/QMainWindow + `exec()`（`Chapter04/qt_QPainter.py:94-98`）。
- 【事实】界面与逻辑分离靠 Qt Designer：`.ui` 经 uic 生成 `Ui_MainWindow`，业务类多继承后 `setupUi`（`Chapter02/firstMainWin.py:4-18`；`Chapter02/firstMainWinRun.py:7-10`）。
- 【事实】控件树即所有权树；状态集中在 QWidget 子类字段，布局与信号在 `__init__` 装配（`Chapter05/qt_QTableModel.py:171-208`）。
- 【推演】架构可概括为“对象树 + 信号槽 + 布局器 + 立即模式绘制”，没有独立渲染/调度层；对 Apex 的价值在能力面，不在骨架。

## 2 核心数据结构
- 【事实】基本图元：QRect/QPoint/QPolygon/QPainterPath/QPen/QBrush 直接作为绘制参数，无中间场景节点（`Chapter04/painting/basicdrawing.py:56-64,108-116`）。
- 【事实】表格模型：`Student` 对象列表 + 列常量 `SUBJECT,NAME,SCORE,DESCRIPTION=range(4)`（`Chapter05/qt_QTableModel.py:12,15-39,47`）。
- 【事实】角色映射是数据协议核心：DisplayRole/TextAlignmentRole/ForegroundRole/BackgroundRole 在同一 `data()` 分支返回（`Chapter05/qt_QTableModel.py:75-109`）。
- 【事实】委托持有富文本文档与列编辑器：QTextDocument、QSpinBox/QLineEdit/QTextEdit/QDateEdit（`Chapter05/qt_QTableDelegate.py:20-44,60-73,109-159`）。
- 【事实】图像用 QImage→QPixmap 双表示，QLabel 持有 QPixmap 显示（`Chapter04/qt_QPixmapQImage.py:75-80`；`Chapter03/qt_QLabel.py:54-57`）。

## 3 帧循环与失效
- 【事实】没有框架帧时钟；事件循环独占，绘制回调只在 Qt 认为需要时触发（`Chapter04/painting/basicdrawing.py:348-355`）。
- 【事实】状态 setter 全部以 `self.update()` 结尾，由 Qt 合并重绘；示例未使用显式脏矩形 API（`Chapter04/painting/basicdrawing.py:87-105`）。
- 【事实】定时器即动画时钟：1000ms 时钟（`Chapter06/qt_QTimer.py:28-36,58-60`）、100ms 同心圆（`Chapter04/painting/concentriccircles.py:116-128`）、20ms 行情（`Chapter04/painting/plot.py:62-64,78`）。
- 【事实】切换绘制算法直接替换实例的 `paintEvent` 方法再 `update()`，属 Python 动态方法绑定的非常规用法（`Chapter04/qt_QPainter.py:78-91`）。
- 【推演】失效粒度=整个 QWidget；Qt 内部裁剪/双缓冲兜底，没有局部缓存或逐节点失效概念。

## 4 渲染管线
- 【事实】QPainter 立即模式：setPen/setBrush/renderHint → 变换栈 save/translate/rotate/scale → 图元 → restore（`Chapter04/painting/basicdrawing.py:118-167`）。
- 【事实】13 种图元（Line/Points/Polyline/Polygon/Rect/RoundedRect/Ellipse/Arc/Chord/Pie/Path/Text/Pixmap）由同一 paintEvent 分发（`Chapter04/painting/basicdrawing.py:63-64,134-161`）。
- 【事实】渐变与纹理作为 QBrush：Linear/Radial/ConicalGradient 及多种预置 pattern（`Chapter04/painting/basicdrawing.py:232-254,324-345`）。
- 【事实】实时折线不建场景：固定长度 QPoint 列表 pop(0)+append，`drawPolyline(*points)` 全量重画（`Chapter04/painting/plot.py:67-74,85-98`）。
- 【事实】委托可绕过样式系统自绘：fillRect 背景 + QTextDocument HTML 内容 + 手工选中色（`Chapter05/qt_QTableDelegate.py:29-44`）。
- 【事实】图像显示走 QImage 解码、QPixmap 上屏、QLabel.setScaledContents + QScrollArea 缩放滚动（`Chapter04/qt_QPixmapQImage.py:23-32,75-80`）。

## 5 布局
- 【事实】QGridLayout 的行列/跨列/stretch/行最小高构成主表单（`Chapter04/painting/basicdrawing.py:272-294`）。
- 【事实】自定义控件约定 `minimumSizeHint/sizeHint` + QSizePolicy(Expanding) 参与布局求解（`Chapter04/painting/basicdrawing.py:81-85`；`Chapter04/painting/concentriccircles.py:59-75`）。
- 【事实】QStackedLayout 以索引导航，ComboBox/按钮/`currentChanged` 三路联动，页面内部再嵌 HBox/VBox/Form（`Chapter06/qt_QStackedLayout.py:24-48,59-65`）。
- 【事实】QFormLayout 一行“标签+控件”，适合设置面板（`Chapter06/qt_QssDemo.py:18-60`）。
- 【事实】桌面工作区：QDockWidget 指定停靠区/浮动/允许区域/自定义标题栏（`Chapter06/qt_QDockWidget.py:30-65`）；QMdiArea 子窗口级联/平铺（`Chapter06/qt_QMdiAreaQMdiSubWindow.py:12-40`）。
- 【推演】布局均为命令式一次性配置；无 CSS flex/grid 的响应式重排语义，缩放由 Qt 布局器完成。

## 6 文本
- 【事实】QLabel 同时承担纯文本、HTML 富文本、可悬停/激活链接与图片显示（`Chapter03/qt_QLabel.py:23-57`）。
- 【事实】QPainter.drawText 支持 QFont、对齐、TextAntialiasing 与矩形约束；文本是绘制图元而非独立节点（`Chapter04/painting/basicdrawing.py:156-159`；`Chapter07/event.py:61-66`）。
- 【事实】表格富文本用 QTextDocument 解析 HTML，并按 `idealWidth()` 参与列宽 sizeHint（`Chapter05/qt_QTableDelegate.py:29-57`）。
- 【事实】QSyntaxHighlighter 以正则规则逐块 setFormat，并用 blockState 处理多行字符串（`Chapter03/qt_QSyntaxHighlighter.py:42,122-150`）。
- 【推演】示例未覆盖复杂脚本/换行/字体回退；文本能力完全委托 Qt 文本引擎，只展示表面 API。

## 7 输入与无障碍
- 【事实】事件重写覆盖 close/contextMenu/resize/mouseMove/mouseRelease/mouseDoubleClick/keyPress，以及兜底 `event()`（`Chapter07/event.py:24-146`）。
- 【事实】鼠标交互细节：setMouseTracking 开关、双击互斥、mapToGlobal 坐标换算（`Chapter07/event.py:81-110`）。
- 【事实】Tab 不进入 keyPressEvent（焦点切换），必须在 `event()` 中截获，示例明确记录该坑（`Chapter07/event.py:139-146`）。
- 【事实】输入校验三件套：QIntValidator/QDoubleValidator/QRegularExpressionValidator；QDoubleValidator 不限制输入长度/范围，需 textChanged 手工回滚（`Chapter03/qt_QLineEdit_QValidator.py:40-78`）。
- 【事实】跨线程输入/输出统一走信号：QThread.countSignal→UI 槽，started/finished 更新状态栏（`Chapter06/qt_QThread.py:8-20,46-53`）。
- 【事实】全仓 `setAccessibleName/QAccessible` 命中 0；仅用 QLabel.setBuddy 提供助记符（`Chapter04/painting/basicdrawing.py:195-196`）。【推演】示例集不能作为无障碍范本。

## 8 主题/材质/视觉
- 【事实】QSS 覆盖类型/ID/属性/后代选择器、子控件 `::drop-down/::down-arrow`、伪状态 `:hover/:pressed`（`Chapter06/style.qss:13-27,74-96`；`Chapter06/qt_QssDemo.py:20-60`）。
- 【事实】全局样式在 `__main__` 读文件后 `setStyleSheet`；控件内联 QSS 覆盖父级（`Chapter06/qt_QssDemo.py:40-47,71-74`）。
- 【事实】运行时切换 QStyleFactory、WindowType/WindowHint 与窗口透明度（`Chapter06/qt_WinStyleDemo.py:34-41,57-75,99-104,131-148`）。
- 【事实】背景有 stylesheet/Palette/paintEvent 三条路径，示例演示三者互斥切换（`Chapter06/qt_WinStyleDemo.py:162-178`；`Chapter03/qt_QLabel.py:29-36`）。
- 【事实】第三方 QDarkStyle 整包替换样式表（`Chapter06/darkstyleDemoRun.py:46,83`）。【推演】无材质/模糊/阴影 token，视觉基本是平台原生 + QSS 皮肤。

## 9 动画
- 【事实】全仓 QPropertyAnimation/QEasingCurve/QAbstractAnimation 命中 0；没有属性动画/缓动模型。
- 【事实】动画=定时器采样+update：帧号自增，模 128 计算每圈 alpha 衰减（`Chapter04/painting/concentriccircles.py:77-98`）。
- 【事实】流水行情以 20ms 采样平移数据窗口，属“数据推进式”动画（`Chapter04/painting/plot.py:62-64,85-89`）。
- 【事实】Matplotlib 动态图每秒 clear→plot→draw 全量重绘（`Chapter08/matplotlibDemo/MatplotlibWidget.py:53-68`）。
- 【事实】一次性延迟反馈用 `QTimer.singleShot` 清消息/弹框（`Chapter07/event.py:64-68`；`Chapter06/qt_QTimer.py:69-71`）。【推演】无插值/弹簧/编排，只有离散 tick。

## 10 独特能力（可验收）
- 【事实】角色驱动的表格渲染：同一模型按列返回对齐/前景/背景；验收点是改数据后仅 `dataChanged` 即可变色改对齐（`Chapter05/qt_QTableModel.py:75-109,135-155`）。
- 【事实】委托编辑生命周期：createEditor/setEditorData/setModelData 三件套，按列挂 SpinBox/LineEdit/QTextEdit/QDateEdit；验收点是每列编辑体验不同且回写模型（`Chapter05/qt_QTableDelegate.py:60-106,184-190`）。
- 【事实】SQL 与表单双向绑定：QSqlTableModel OnRowChange + setFilter/select；QDataWidgetMapper addMapping/toFirst（`Chapter05/qt_QSqlTableModel.py:108-126,171-177`；`Chapter05/qt_QDataWidgetMapper.py:65-73`）；验收点：改筛选文本后视图仅显示命中行且表单联动。
- 【事实】第三方图表画布可直接嵌入：Matplotlib FigureCanvas + NavigationToolbar（`Chapter08/matplotlibDemo/MatplotlibWidget.py:10-11,71-85`）；pyqtgraph 多图/柱状/图例/网格（`Chapter08/pyqtgraphDemo/pyqtgraph_pyqt.py:40-80`）；验收点：同一窗口内嵌静态/动态图并保留导航工具栏。
- 【事实】桌面停靠/多文档工作区开箱可用：QDockWidget 停靠区/浮动、QMdiArea 子窗口管理（`Chapter06/qt_QDockWidget.py:30-65`；`Chapter06/qt_QMdiAreaQMdiSubWindow.py:12-40`）；验收点：面板可停靠/浮动且主编辑区自适应。
- 【事实】整站换肤与窗口级视觉开关：QSS 文件 + QStyleFactory + WindowOpacity（`Chapter06/qt_QssDemo.py:71-74`；`Chapter06/qt_WinStyleDemo.py:34-41,99-104`）；验收点：换 QSS/风格后全局控件同步换肤。

## 11 对 Apex 缺口与启示
- 【事实】单元格渲染/编辑协议缺口：Apex `virtual_table(cell=Fn(row,col)->Element)` 只有闭包渲染（`crates/apex-components/src/table.rs:245-279`），无列级角色样式与编辑器生命周期。验收：列可挂 delegate，支持 paint/sizeHint/createEditor/setModelData 四钩子。
- 【事实】QSS 运行时/子控件缺口：Apex CSS 引擎可解析选择器/keyframes，但 StyleSheet::parse 只在测试中端到端使用（`crates/apex-components/tests/css_engine.rs:45`），未见 `::drop-down`/`:pressed` 类部件状态映射。验收：控件暴露 subpart 名，伪状态可驱动主题重绘。
- 【事实】图表坐标轴/图例/交互缺口：Apex 图表函数直接返回 CanvasScene，无 axis/legend/tooltip/缩放（`crates/apex-canvas/src/charts.rs:49-97,159-165,246`）。验收：chart 场景含 axes/legend 命中区与缩放平移事件。
- 【事实】输入期掩码缺口：PyQt 在按键阶段用 Validator/InputMask 拦截非法字符（`Chapter03/qt_QLineEdit_QValidator.py:40-78`）；Apex form.rs 是提交期规则校验（`crates/apex-components/src/form.rs:75-107`）。验收：text_view 支持 mask/validator 且 IME 组合期不误报。
- 【事实】停靠工作区缺口：Apex 有多窗口/分栏，但无 QDockWidget 式四边停靠+浮动+自定义标题（`Chapter06/qt_QDockWidget.py:43-65`）。验收：面板可拖至四边/浮动并持久化布局。
- 【推演】“对象树 + 立即绘制”不适合照搬；Apex 应吸收能力契约（角色/委托/子控件状态/图表交互），不引入 QWidget 生命周期。

## 12 证据与已读文件
- 【事实】全文精读 20 个：`README.md`、`Chapter02/firstMainWinRun.py`、`Chapter03/qt_QLabel.py`、`Chapter03/qt_QLineEdit_QValidator.py`、`Chapter04/qt_QPainter.py`、`Chapter04/painting/basicdrawing.py`、`Chapter04/painting/concentriccircles.py`、`Chapter04/painting/plot.py`、`Chapter05/qt_QTableModel.py`、`Chapter05/qt_QTableDelegate.py`、`Chapter06/qt_QssDemo.py`、`Chapter06/style.qss`、`Chapter06/qt_WinStyleDemo.py`、`Chapter06/qt_QStackedLayout.py`、`Chapter06/qt_QTimer.py`、`Chapter06/qt_QThread.py`、`Chapter06/qt_QDockWidget.py`、`Chapter07/event.py`、`Chapter08/matplotlibDemo/MatplotlibWidget.py`、`Chapter08/pyqtgraphDemo/pyqtgraph_pyqt.py`。
- 【事实】切片抽查 5 个：`Chapter04/qt_QPixmapQImage.py:1-90`、`Chapter06/qt_QMdiAreaQMdiSubWindow.py:1-70`、`Chapter02/firstMainWin.py:1-30`、`Chapter03/qt_QSyntaxHighlighter.py:42-150`、`Chapter09/myQuant/runDemo.py:1-90`；另以 find/wc/grep 统计 223 个 `.py`。
- 【事实】Apex 侧对照：`docs/GAP-ANALYSIS.md:111-120,365-465` 与 `crates/apex-components/src/table.rs`、`crates/apex-components/src/form.rs`、`crates/apex-canvas/src/charts.rs`、`crates/apex-components/tests/css_engine.rs`。

---

# 26. Tauri
## 0. 快照
- 版本：`tauri` 2.13.0，`@tauri-apps/api` 2.13.0；Rust Edition 2024 / MSRV 1.92（Cargo.toml:45-49；packages/api/package.json:2-3）。
- 语言/规模：Rust 337 个 `.rs`、115,983 行；TS/JS 约 15.2k 行；全仓 1,148 个文件（本仓统计，含 examples/bench）。
- 顶层：`crates/`（14 个发布 crate + tests）、`packages/`（api、api-e2e、cli）、`examples/`、`bench/`、`audits/`、`supply-chain/`（Cargo.toml:2-35）。
- 快照：嵌套 git `bd9e9fd08`（2026-12-02）。D 级：模块级，未逐文件；只验证核心运行、IPC、窗口与 API 面。
## 1. 定位与架构
- 【事实】Tauri 是 Rust 桌面应用壳：前端用 HTML/JS/CSS 描述 UI，后端是 Rust 二进制，经消息传递互操作（README.md:14）。
- 【事实】窗口交给 TAO；内容渲染交给 WRY 封装的系统 WebView：WKWebView、WebView2、WebKitGTK、Android System WebView（README.md:16）。
- 【事实】workspace 按 `tauri` 聚合层、`tauri-runtime` 契约、`tauri-runtime-wry` 实现层，以及 macros/codegen/build/utils/CLI/bundler 拆分（Cargo.toml:2-16）。
- 【事实】`App` 用 `Context`（config/assets/icon/tray/pattern/runtime_authority）构建，调用 `Runtime::run` 后由 `RunEvent` 回调驱动（lib.rs:360-374；app.rs:1492-1499）。
- 【推演】主抽象缝是 App/Manager → Runtime trait → WRY/TAO → OS WebView；布局、文本、绘制不归 Tauri 所有。
## 2. 核心数据结构
- `WebviewWindowBuilder` 默认把 `WindowBuilder` 与 `WebviewBuilder` 组合成“单窗单 WebView”对象（webview_window.rs:47-51、101-106）。
- 打开 `unstable` 后，`Window` 与 `Webview` 分离：一个原生窗口可挂多个 WebView，并支持 reparent / set_auto_resize（lib.rs:18-24）。
- `Manager` 以字符串 label 查 `Window`、`Webview`、`WebviewWindow`；label 是运行时对象主键（lib.rs:605-631）。
- 应用事件统一为 `RunEvent`：Exit、WindowEvent、WebviewEvent、MenuEvent、TrayIconEvent 等（app.rs:220-321）。
- 窗口事件只有生命周期/几何/焦点/drag-drop/主题；WebView 事件目前仅 DragDrop（app.rs:111-170、202-205）。
## 3. 帧循环与失效模型
- Tauri 无自绘帧循环；`Wry` 持有 TAO `EventLoop<Message<T>>`，由 `run`/`run_return` 驱动（tauri-runtime-wry/src/lib.rs:2571-2575、3220-3230）。
- 每个事件开始即把 `ControlFlow` 重置为 `Wait`；只在事件到达时回调 `Ready`/`Resumed`/`MainEventsCleared`/`Exit` 等，没有持续 tick 或 vsync 节拍（tauri-runtime-wry/src/lib.rs:4307-4326）。
- `App::run` 永不返回，`run_return` 返回退出码；`run_iteration` 已因忙等被弃用（app.rs:1492、1531、1631-1634）。
- `RedrawRequested` 分支仅在 Windows 透明窗口下重绘窗口/WebView 底色表面，不是内容渲染（tauri-runtime-wry/src/lib.rs:4328-4343）。
- 【未见】公开导出中没有 invalidate/request_redraw/frame scheduler；页面失效与重绘由 WebView 内部决定（lib.rs:96-126、220-248）。
## 4. 渲染管线
- 内容像素完全由系统 WebView 合成；Tauri 只负责窗口、WebView 宿主、脚本注入、资源与 IPC（README.md:16）。
- 生产资源通过 `tauri` 自定义 URI scheme 提供，不建 localhost HTTP 服务（README.md:38；manager/webview.rs:284-295）。
- JS 侧 `invoke` 直接转交 `window.__TAURI_INTERNALS__.invoke`（core.ts:443-449）；初始化脚本安装 `isTauri`、内部对象、当前 window/webview label 与插件脚本（manager/webview.rs:172-230）。
- IPC 走 `ipc://localhost/{cmd}` POST，校验 `Tauri-Invoke-Key`、`Origin`、callback/error 头，再分发到 `webview.on_message`，返回 JSON 或 raw 字节（ipc/protocol.rs:38-141、434-515）。
- data URL 分支会显式注入 CSP（manager/webview.rs:530-544）；Tauri 核心没有自研 GPU/合成器模块（lib.rs:96-126）。
- 【推演】逐帧管线只存在于 OS WebView 内部；Tauri 不暴露 render graph、layer、damage 或 GPU 提交控制。
## 5. 布局
- 原生侧提供窗口/WebView 宿主几何：逻辑坐标位置、尺寸、min/max 约束、resizable（webview_window.rs:862-896）。
- 内容布局由 WebView 的 HTML/CSS 引擎完成；Tauri 无 flex/grid/measure/box-model API（README.md:14-16；lib.rs:96-126）。
- 多 WebView 模式在布局上只提供宿主几何能力：`reparent` 与 `set_auto_resize`；子 WebView 的具体排版仍在各自 WebView 内（lib.rs:18-24）。
- DPI 逻辑/物理类型被重导出，并有 `ScaleFactorChanged` 事件；缩放策略由窗口与 WebView 协同（lib.rs:228-235；app.rs:135-141）。
## 6. 文本
- 窗口标题只是字符串设置，如 `title("...")`（webview_window.rs:906-911）；没有字体加载、字形整形、断行或文本度量 API。
- 文本、IME、选区、复制粘贴均由 WebView 的 DOM/编辑引擎负责，Tauri 不介入（README.md:14-16）。
- 【推演】不同平台 WebKit/WebView2 的文本质量与 IME 行为差异，会原样成为应用差异；Tauri 层无法统一。
## 7. 输入与无障碍
- Tauri 不转发键盘、鼠标、指针、触摸或 IME 事件；`WindowEvent` 只有 resize/move/focus/DPI/theme/drag-drop 等窗口级事件（app.rs:111-170）。
- WebView 级事件只有 DragDrop（app.rs:202-205）；菜单/托盘事件经 `RunEvent::MenuEvent`、`TrayIconEvent` 进入同一循环（app.rs:267-274）。
- 因此交互输入主要由 WebView DOM 消费，Tauri 只暴露窗口、菜单、托盘与原生拖放边界（README.md:14-16；app.rs）。
- 【未见/推演】本次检索未发现 Tauri 级无障碍树或 AccessKit 集成；无障碍语义依赖各系统 WebView 的平台实现（未验证各 WebView 细节）。
## 8. 主题 / 材质 / 视觉
- 窗口主题支持 Light/Dark 或跟随系统（None）；只有跟随系统时才发 `ThemeChanged`，且 Linux 不支持该事件（app.rs:144-151；webview_window.rs:939-947）。
- 材质是 Tauri 的强项：macOS 有语义材质与 Liquid Glass；Windows 有 Mica/MicaDark/MicaLight、Acrylic、Tabbed、Blur（window.ts:2626-2752）。
- 多个冲突效果通常取第一个支持项；macOS 可用 Liquid Glass + 视觉材质做版本降级（window.ts:2783-2787）。Blur/Acrylic 在部分 Windows 版本已知拖动/缩放性能差（window.ts:2726-2739）。
- 材质要求透明窗口；Linux 不支持窗口效果；状态、圆角、着色与 interactive 均为平台特定（window.ts:2789-2800、2992-2999）。
- 原生外观还包括 decorations、shadow、transparent、backgroundColor、titleBarStyle（webview_window.rs:601、673、789、1146、1292）。
- 【推演】Tauri 只统一窗口材质与 chrome，不提供内容主题 token；页面视觉语言仍由 Web CSS 决定。
## 9. 动画
- Tauri 核心与 JS API 没有动画/时间线/弹簧/关键帧 API；内容动画只能交给 WebView 内的 CSS/JS（README.md:14-16；window.ts）。
- 事件循环是 `Wait` 型，不提供帧回调或刷新率契约，不能作为 60/120/180 Hz 动画驱动器（tauri-runtime-wry/src/lib.rs:4307-4326）。
- `setEffects`/`clearEffects` 只是即时原生调用，没有插值或过渡参数（window.ts:1489-1513）。
- 【推演】全屏/最小化等窗口转场由 OS 播放，应用不可编排；Tauri 没有可复用的动画运行时。
## 10. 独特能力（与原生 UI 相关）
- 多 WebView 单窗口：同窗挂多个 WebView，按 label 管理，支持 reparent/auto_resize；验收：一个窗口内两块 WebView 独立导航并可换父窗（lib.rs:18-24、605-631）。
- 原生菜单/托盘事件：点击进入统一 RunEvent，可再按 label 转发 JS；验收：托盘/菜单项事件被 Rust 回调收到（app.rs:267-274；lib.rs:264-271）。
- 原生窗口材质：Mica/Acrylic/Tabbed/Blur 与 macOS 材质/Liquid Glass 可声明式选择；验收：透明窗口在支持平台出材质、不支持平台安全降级（window.ts:2626-2814）。
- 安全 IPC 边界：invoke key、Origin、自定义协议、CSP 与隔离脚本；验收：错误 key 或 origin 的 invoke 被拒绝（ipc/protocol.rs:479-515；manager/webview.rs:210-230）。
- 零本地 HTTP 服务器：嵌入资源经 `tauri://` 自定义协议交付；验收：断网/无端口监听时页面仍能加载（README.md:38；manager/webview.rs:284-295）。
- 桌面/移动宿主 + 打包链：配置驱动安装包，并支持 Windows/macOS/Linux/Android/iOS；验收：打包命令产出桌面安装包，移动宿主可启动（README.md:34-39、42-51）。
## 11. 对 Apex 的缺口与启示
- 缺帧循环/失效模型：Tauri 无帧调度、无 damage/invalidate；Apex 的 FramePacer、RedrawGate、DamageTracker 必须自持，不能向 Tauri 借模型（Tauri `tauri-runtime-wry/src/lib.rs:4307-4326`；Apex README.md:13-14）。
- 缺自绘布局/文本/渲染：Tauri 把布局、文本、绘制全部交给 WebView；Apex 的 Taffy/Parley/SDF/wgpu 路线与其不在同一问题域，Tauri 不可作为渲染器参照（README.md:14-16；Apex README.md:14-15、17）。
- 缺无障碍/IME 语义：Tauri 不建 a11y 树、不转发输入；Apex 必须自己接 AccessKit、焦点、软键盘与 IME（app.rs:111-170；Apex README.md:18、34-36）。
- 可复用：`Window`/`Webview` 分离、label 主键、Manager 查表、Runtime trait、主线程 dispatch 队列是清晰的原生宿主分层，可映射到 Apex 的窗口/表面/后端抽象（lib.rs:18-24、605-631）。
- 可复用：窗口材质“候选列表 + 第一项支持 + 平台降级”的契约值得照搬；Apex macOS 刘海/材质降级链可直接采用同类策略（window.ts:2783-2787；Apex README.md:18）。
- 风险/不可照搬：Tauri 的事件面是窗口级而非输入级，ACL 也是 WebView/origin 导向；Apex 原生 UI 需要命令级权限与完整输入路由，不能照抄其 API 形状（【推演】；app.rs:111-170；ipc/protocol.rs:479-515）。
## 12. 证据与已读文件
- `rea/tauri/README.md`
- `rea/tauri/Cargo.toml`
- `rea/tauri/packages/api/package.json`
- `rea/tauri/crates/tauri/src/lib.rs`
- `rea/tauri/crates/tauri/src/app.rs`
- `rea/tauri/crates/tauri/src/webview/webview_window.rs`
- `rea/tauri/crates/tauri/src/manager/webview.rs`
- `rea/tauri/crates/tauri/src/ipc/protocol.rs`
- `rea/tauri/crates/tauri-runtime-wry/src/lib.rs`
- `rea/tauri/packages/api/src/window.ts`
- `rea/tauri/packages/api/src/core.ts`
- `/Users/nianjiu/Worksapce/apex/README.md`（Apex 对照）

---

# 27. Wails
## 0. 快照
- 版本：Wails v3.0.0 stable（v3/README.md:1-3）；Go 模块 `github.com/wailsapp/wails/v3`，go 1.26.0（v3/go.mod:1-5）；前端运行时 `@wailsio/runtime` 3.2.0-nightly.20261123（internal/runtime/desktop/@wailsio/runtime/package.json:4）。
- 语言：Go（框架/CLI/平台桥）+ TypeScript/JS（前端运行时与生成绑定）；macOS 另有 Objective-C/C（.h/.m），Linux 走 GTK C/purego。
- 源文件规模：v3 内 2214 个 .go、1236 个 .ts/.js（已排除 node_modules/dist/compiled）；整仓另有 v2/、website/（不在本次范围）。最大 Go 文件（examples 除外）为 `pkg/w32/constants.go` 3746 行、`webview_window_windows.go` 3462 行。
- 顶层目录（v3）：cmd / examples / internal / pkg / scripts / tasks / test / tests / wep；仓库顶层还有 v2、website、docs、assets、history、scripts、tools。
- 深度说明：模块级阅读，未逐文件；已读入口、核心 API 文件与运行时导出面，平台实现按抽样。

## 1. 定位与架构
- 【事实】定位是“用 Go + Web 技术构建桌面应用”（README.md:8-10），自我描述为 “The electron alternative for Go”（runtime index.ts:1-10）；不是自绘 UI 框架，UI 由系统 WebView 渲染。
- 【事实】`App` 以 Manager 聚合 API：Window/ContextMenu/KeyBinding/Browser/Env/Dialog/Event/Menu/Screen/Clipboard/SystemTray/Autostart/GlobalShortcut/Updater（application.go:422-475）。
- 【事实】启动序列：`App.Run` 启动服务、拉起 7 条事件 goroutine、重放 pending windows，再调平台 `impl.run()` 进入原生事件循环（application.go:654-805,713-750）；macOS 为 `[NSApp run]`（application_darwin.go:130），Windows 为 `runMainLoop()`（application_windows.go:196-242）。
- 【事实】前端资源由内置 `AssetServer`（http.Handler + 自定义 `wails://` scheme）提供，`/wails/runtime` 承载 RPC（internal/assetserver/assetserver.go:29-60；pkg/application/transport.go:62）。
- 【事实】双形态：默认桌面窗口；`-tags server` 时同一应用以 HTTP/WebSocket 服务运行（application_options.go:123-135）；`-tags mcp` 另起 MCP server（mcp_enabled.go:61）。
- 【事实】绑定层把 Go service 方法暴露给 JS：`Bindings.Add/Get`、`BoundMethod.Call`、JSON 参数、按 call-id 取消（bindings.go:86-177,308+；messageprocessor_call.go:34-80）。

## 2. 核心数据结构
- 【事实】`App`/`Options`：Name/Description/Icon/平台选项/Services/Assets/Flags/Transport/Server/单实例/文件关联/键绑定/错误与警告钩子（application.go:422；application_options.go:13-135）。
- 【事实】`Window` 接口约 90 个方法；`WebviewWindow` 为实现，`WebviewWindowOptions` 含 URL/HTML/JS/CSS/尺寸/无边框/背景/权限/键绑定/隐藏策略（window.go:9-115；webview_window.go:170；webview_window_options.go:80-253）。
- 【事实】`Service` + `ServiceOptions`（Name/Route/MarshalError）与可选生命周期 `ServiceStartup`/`ServiceShutdown`；实现 `http.Handler` 可挂到资产服务器路由（services.go:11-130）。
- 【事实】事件：`ApplicationEvent`/`WindowEvent`/`CustomEvent`（支持 Cancel、Sender、JSON）与 `WailsEventListener` 广播接口（events.go:17-82）；公共事件 ID 30+（pkg/events/events.go:5-80）。
- 【事实】`StreamConn`/`StreamHandler`：双向流、Send/TrySend/Receive、按页会话与字节/块预算背压（stream.go:162-430）。
- 【事实】平台窗口配置：`MacWindow`（backdrop/titlebar/tabbing/window level/collection behavior）、`WindowsWindow`（backdrop/mask/non-client regions）、`Screen`/`Rect` DIP 模型（webview_window_options.go:356-650；screenmanager.go:27-58）。

## 3. 帧循环与失效模型
- 【事实】Wails 不拥有帧循环：平台 `run()` 进入 NSApp/Windows 消息循环/GTK 主循环后，UI 刷新完全由系统 WebView 驱动；公开 API 无 Present/绘制回调。
- 【事实】应用事件用有缓冲全局 channel（容量 5/64/256）+ 每事件一条 goroutine 分发（events.go:36-44；application.go:281,301,367,416,713-750）。
- 【事实】Go→JS 事件默认 `ExecJS`；超阈值 JSON 移入 `eventPayloadStore`，由前端一次性 fetch 取回，避免注入超长 JS（application.go:316,487-489）。
- 【事实】每窗口事件队列 `enqueueEventJS/drainEventQueue` 有高水位背压（webview_window.go:1560-1646）。
- 【事实】唯一逐帧批处理在前端 `appregion`：MutationObserver + ResizeObserver → requestAnimationFrame，每帧测量一次并去重（appregion.ts:139,184-203）。
- 【事实】主线程调度提供 `dispatchOnMainThread`、`InvokeSync`、`InvokeSyncWithResult/Error`（mainthread.go:21-50）。

## 4. 渲染管线
- 【事实】渲染后端是系统 WebView：macOS WKWebView（webview_window_darwin.go:139,196）、Windows WebView2（webview_window_windows.go:23-25）、Linux WebKitGTK（capabilities_linux.go:7-9 暴露 4.1/6.0）。
- 【事实】无 GPU 抽象、着色器、交换链或合成器；Linux 仅有 NVIDIA DMA-BUF 渲染兼容探测（gpu_linux.go:1-40）。
- 【事实】资产管线：`AssetServer` 包装 http.Handler，可加 Middleware、挂 Service 路由、MIME 缓存与默认 index.html 兜底（assetserver.go:29-150；application_options.go:203-228）。
- 【事实】开发模式把请求代理到 Vite dev server（assetserver_dev.go:28；build_dev.go:109,160）。
- 【事实】可注入初始 JS/CSS 或直接 `SetHTML`；窗口背景 Solid/Transparent/Translucent（webview_window_options.go:129-161,285-290）；macOS 透明 webview 需 `-tags private_mac_apis`（同文件 502-517）。

## 5. 布局
- 【事实】无布局引擎；元素布局完全由 HTML/CSS 在 WebView 内完成，Go 侧不暴露盒模型/约束 API。
- 【事实】Go 侧只有窗口几何：SetSize/SetMinSize/SetMaxSize/Bounds/PhysicalBounds/Position/RelativePosition/SetScreen（window.go:29-95；webview_window.go:459-1183）。
- 【事实】屏幕模型 `Screen/Rect/Point/Size` 带 DIP 换算与多屏缓存（screenmanager.go:27-58；application_darwin.go:330-341）。
- 【事实】无边框自定义标题栏：前端 CSS 变量 `--wails-non-client-region: caption|minimize|maximize|close`，按 devicePixelRatio 转物理像素，上报 `{version,regions}` 给原生 hit-test（appregion.ts:20-133）。
- 【事实】Windows 支持 `WindowMask` 异形窗口与 `NonClientRegionSupport`（webview_window_options.go:356-405）；macOS 有 `InvisibleTitleBarHeight` 拖动区、`CornerType/CornerRadius`（同文件 615+）。

## 6. 文本
- 【事实】无文本栈：字体选择、排版、换行、光标、IME 全由 WebView 处理；Go 侧没有字体/字形/段落 API（源码抽样未见，未做全量验证）。
- 【事实】原生控件（菜单、托盘、对话框、通知）直接使用系统文本；框架不提供字号/字体主题 API。
- 【事实】唯一的原生可访问文本设置是 GTK 菜单按钮的 `GTK_ACCESSIBLE_PROPERTY_LABEL`（linux_purego_callbacks.go:646-663）。
- 【事实】缩放 API 作用于 webview 页面：SetZoom/GetZoom/ZoomIn/ZoomOut/ZoomReset（window.go:24-95；webview_window.go:571-1285）。
- 【推演】文本渲染质量与字体回退取决于各平台 WebView，跨平台一致性不在 Wails 契约内。

## 7. 输入与无障碍
- 【事实】键绑定：应用/窗口级 accelerator（“CmdOrCtrl+...”）、`RegisterKeyBinding`、菜单快捷键与 `processKeyBinding`（webview_window.go:1769-1848；key_binding_manager.go）。
- 【事实】文件拖放：`EnableFileDrop` + `WindowFilesDropped`；macOS 用原生 NSDraggingDestination，Linux/Windows 各自实现（webview_window_options.go:186-189；webview_window_darwin_purego.go:225,639-702）。
- 【事实】全局快捷键依赖系统许可（macOS Accessibility/Carbon，global_shortcut_darwin_purego.go:10）。
- 【事实】鼠标穿透 `SetIgnoreMouseEvents`、焦点丢失自动隐藏 `HideOnFocusLost`、Esc 隐藏（window.go:64；webview_window_options.go:242-246）。
- 【事实】编辑命令 cut/copy/paste/undo/redo/delete/selectAll 转发给原生 webview（window.go:110-115）。
- 【事实】无框架级 a11y 树/ARIA 桥；内容可访问性继承 WebView，仅 GTK 菜单有一处 accessible label。【推演】屏幕阅读器支持等于平台 WebView 的水平。

## 8. 主题 / 材质 / 视觉
- 【事实】系统深浅色变更会发 `ThemeChanged`：macOS 监听 AppleInterfaceThemeChangedNotification、Windows SystemThemeChanged、Linux D-Bus color-scheme（application_darwin.go:58；application_windows.go:348；application_linux_dbus.go:100-144）。
- 【事实】Windows 可定制标题栏/菜单文字颜色（ThemeSettings：Dark/Light × Active/Inactive + MenuBar），窗口支持 Mica/Acrylic/Tabbed/Auto（webview_window_options.go:295-303,482-500）。
- 【事实】macOS backdrop：Normal/Transparent/Translucent/LiquidGlass，附 NSVisualEffectMaterial 全枚举与 MacLiquidGlass 配置（webview_window_options.go:506-613）。
- 【事实】`-tags private_mac_apis` 启用私有 AppKit：Liquid Glass 样式与跨窗口分组（mac_private_api_darwin.go:33-61；mac_public_api_darwin.go:41-61）。
- 【事实】无自有材质/阴影/模糊合成器，透明与模糊来自窗口系统 + WebView CSS。

## 9. 动画
- 【事实】无动画/时间线 API；页面动画由 CSS/JS 在 WebView 内完成，框架不介入。
- 【事实】唯一逐帧钩子是 appregion 的 rAF 批处理，用于命中区同步而非动画（appregion.ts:184-191）。
- 【事实】窗口移动/缩放/全屏动画由 OS 执行，Wails 只广播事件（pkg/events/events.go:26-45）。
- 【推演】没有 vsync/帧率/功耗控制 API；高刷与省电策略由 WebView 与 OS 决定。

## 10. 独特能力（与原生 UI 相关）
- 自定义标题栏命中区：CSS 标记→物理像素矩形→原生 hit-test，rAF 合并去重（appregion.ts:31,101,184-203）。
- macOS 刘海窗：`NewNotchWindow`，panel class + popUpMenu level + canJoinAllSpaces（notch_window.go:18,64-96,136）。
- 原生窗口形态与材质：macOS Tab（TabbingModePreferred/Disallowed，examples/mac-window-tabs/main.go:58-69）+ Liquid Glass/NSVisualEffect；Windows Mica/Acrylic/Tabbed。
- 系统集成全套：菜单 reserved roles、托盘、通知（macOS 分类）、Dock 徽标、自动启动、单实例、文件关联、URL scheme（roles.go:9；menu.go:149；systemtray.go:245-267；dialogs.go:287；notifications_darwin.go:108；pkg/services/dock；application_options.go:109-112）。
- 同码多形态：桌面窗口 / `-tags server` HTTP 服务 / `-tags mcp` AI 控制（application_options.go:123-135；mcp_enabled.go:61）。
- 可编程 WebView 权限策略：麦克风/摄像头/定位/通知/剪贴板读（webview_window_options.go:308-334）。

## 11. 对 Apex 的缺口与启示
- Wails 无帧循环/布局/文本/动画/自绘渲染——这正是 Apex 自研 SDF 渲染与高刷运行时的主场，不应为了“像 Wails”而放弃。
- 可验收：Apex 窗口 chrome 矩阵补齐 frameless + 命中区 + 透明/材质 + 圆角 + 标题栏按钮态（对照 webview_window_options.go:80-253,506-650）。
- 可验收：系统服务矩阵补齐托盘/菜单 roles/通知分类/Dock/自动启动/单实例/文件关联/URL scheme（对照 pkg/application 各 manager）。
- 可验收：事件模型含应用/窗口/自定义事件 + 取消语义 + 监听钩子 + 超大负载旁路（对照 events.go、eventPayloadStore）。
- 可验收：绑定层提供按 call-id 取消的双向调用与带预算背压的流式通道（对照 bindings.go、stream.go）。
- 可验收：多形态部署（桌面/服务端/MCP）与前端 dev server 代理；【推演】a11y 与 DPI 不应外包，Apex 已有 AccessKit/DPI 自绘优势，Wails 不能作为对标基线。

## 12. 证据与已读文件
- v3/README.md；v3/go.mod；internal/runtime/desktop/@wailsio/runtime/package.json
- pkg/application/application.go；application_options.go；webview_window.go；webview_window_options.go；window.go；events.go；bindings.go
- internal/assetserver/assetserver.go；internal/runtime/desktop/@wailsio/runtime/src/appregion.ts
- 另抽样（模块级，未逐文件）：平台实现、服务、菜单/托盘/对话框/流、capabilities、pkg/events、examples。

---

# 28. dnd-kit

## 0. 快照
- 【事实】版本：monorepo `dnd-kit-experimental`；10 个发布包均为 0.5.3（`packages/abstract/package.json:3`，其余包同版本）。
- 【事实】语言/工具链：TypeScript + TS 装饰器；bun 1.3.11 + Turborepo 2.9（`package.json:5-30`）。
- 【事实】规模：`packages/` 下 318 个 `.ts/.tsx`，合计 20,355 行；15 个测试文件（find + wc 统计）。
- 【事实】顶层目录：`packages`（abstract/collision/dom/geometry/helpers/react/solid/state/svelte/vue）、`apps`（docs、stories-*）、`config`、`.changeset`、`.github`。
- 【事实】C 级口径：模块级，未逐文件；聚焦 core 数据模型、管理器、传感器、反馈渲染与碰撞。

## 1. 定位与架构
- 【事实】定位：现代、轻量、可访问、可扩展的 Web 拖放工具包；分层为框架无关 core → DOM 实现 → 框架薄适配（`README.md:11-20`）。
- 【事实】`@dnd-kit/abstract` 只依赖 geometry + state；`@dnd-kit/dom` 提供元素/矩形/插件；React 等适配器只封装实例生命周期（`abstract/package.json`，`react/src/core/draggable/useDraggable.ts:26-40`）。
- 【事实】核心四件套：`DragDropManager` 编排、`DragOperation` 状态、`DragActions` 动作、`DragDropRegistry` 注册表（`abstract/src/core/manager/manager.ts:59-128`，`registry.ts:27-50`）。
- 【事实】状态层复用 `@preact/signals-core`，自建 `reactive/derived` 装饰器、`ValueHistory`、`snapshot`（`state/src/index.ts:1-22`）。
- 【推演】这是“无渲染器”架构：不接管绘制，只改 DOM/CSS，因此能跨框架，但能力上限受 DOM 布局与 CSS 变换制约。

## 2. 核心数据结构
- 【事实】`Entity{id, data, disabled}`；id 写入先挂 `pendingIdChanges`，microtask 批量 flush，供排序交换 id 时原子更新（`entity.ts:48-61,117-134`）。
- 【事实】`Draggable{type, sensors, modifiers, alignment, plugins, status}`，状态 `idle|dragging|dropping`，派生 `isDragging/isDropping/isDragSource`（`abstract/src/core/entities/draggable/draggable.ts:44,93-160`）。
- 【事实】`Droppable{accept, collisionDetector, collisionPriority, type, shape}`；`accepts()` 支持类型数组或函数（`droppable.ts:24-33,89-109,119-121`）。
- 【事实】`DragOperation`：`status`（5 态）、`sourceIdentifier/targetIdentifier`、`activatorEvent`、`position`、带历史的 `shape`、`modifiers`、`AbortController`（`operation.ts:23-120`）。
- 【事实】`Position extends ValueHistory<Point>`：initial/current/previous，派生 `delta/direction`，current 写入时计算 velocity（`geometry/src/position/position.ts:6-73`）。
- 【事实】`StatusValue = idle|initialization-pending|initializing|dragging|dropped`（`manager/status.ts:6-17`）。

## 3. 帧循环与失效模型
- 【事实】无全局 ticker，输入事件驱动；`Scheduler` 基于 `requestAnimationFrame`，同帧任务去重并返回 Promise（`dom/src/utilities/scheduling/scheduler.ts:3-42`）。
- 【事实】PointerSensor 在 `pointermove` 记录最新坐标，用 `scheduler.schedule(this.handleMove)` 合并为每帧一次 `actions.move`；起拖后再补一次 flush（`PointerSensor.ts:280-301,414-418`）。
- 【事实】`actions.move` 先派发可取消的 `dragmove`，通过后在 `queueMicrotask` 写 `position.current`，监听者可在写回前改坐标（`actions.ts:192-217`）。
- 【事实】碰撞由 `CollisionObserver` 的 signals `effects` 自动重算，坐标未变复用上次结果；`CollisionNotifier` 仅在首碰撞变化时 `setDropTarget`（`collision/observer.ts:41-72,99-156`，`notifier.ts:28-67`）。
- 【事实】状态机等一帧：`initializing → renderer.rendering.then(...) → dragging + dragstart`（`actions.ts:141-156`）；Feedback 首帧用 rAF 把 source.status 置 dragging（`Feedback.ts:416`）。
- 【推演】失效边界是“输入事件/信号变化”而非脏矩形；DOM 写入靠 CSS 变量与顶层 popover，适合 60fps 拖拽，不适合大规模批量重排。

## 4. 渲染管线
- 【事实】`Renderer` 只暴露 `rendering: Promise<void>` 作为“下一帧已提交”屏障，默认立即 resolve（`abstract/src/core/manager/renderer.ts:8-29`）。
- 【事实】视觉核心 `Feedback`：把拖拽元素改为 `position:fixed; z-index:calc(infinity); pointer-events:none`，位置/尺寸/translate 经 `--dnd-*` 变量注入（`feedback/constants.ts:1-19`，`Feedback.ts:330-345`）。
- 【事实】反馈模式 `default|move|clone|none`；非 move 时插入 hidden/clone placeholder，可指定 overlay 与 rootElement（`Feedback.ts:39,221-224,349-360`）。
- 【事实】Popover 提升：`popover=manual` + `showPopover()` 让拖拽层进入 top layer，绕过 overflow/transform 裁剪（`Feedback.ts:364-370`）。
- 【事实】跨 iframe：按 frameTransform 与 scaleDelta 换算坐标与尺寸（`Feedback.ts:159-176,328-342`）。
- 【推演】每帧成本主要在读 `getBoundingClientRect`/computed style 与写 style；没有 Canvas/WebGL 路径。

## 5. 布局
- 【推演】库不提供布局引擎；几何全部取自 DOM：`DOMRectangle extends Rectangle`，读 bounding rect、反解 transform、处理跨 frame 缩放（`geometry/src/shapes/Rectangle.ts:6-146`，`DOMRectangle.ts:20-103`）。
- 【事实】拖拽 shape 随反馈元素更新：无 modifier 时按上一 shape 平移 delta，否则重读 DOM（`Feedback.ts:539-555`）。
- 【事实】滚动是一等公民：默认插件含 `ScrollListener`、`Scroller`、`AutoScroller`，并识别可滚动祖先与滚动意图（`dom/src/core/manager/manager.ts:27-35,52`，`dom/src/utilities/scroll/*`）。
- 【事实】约束在 modifier 层：抽象 `boundingRectangle/snap/axis`，DOM `RestrictToElement/RestrictToWindow`（`abstract/src/modifiers/`，`dom/src/modifiers/`）。
- 【推演】虚拟列表/多容器要求宿主保证 DOM 与索引一致；sortable 只用 index/group 语义衔接。

## 6. 文本
- 【事实】无文本排版/渲染能力；仅无障碍文本：隐藏说明节点与 live region 文本节点（`accessibility/Accessibility.ts:115-136`，`HiddenText.ts`，`LiveRegion.ts`）。
- 【事实】默认读屏文案：“To pick up a draggable item, press the space bar...”，拖起/悬停/放下按 source/target id 播报（`accessibility/defaults.ts:11-39`）。
- 【事实】文案可整体替换；dragover/dragmove 播报默认 500ms 防抖，其余事件走 rAF 调度（`Accessibility.ts:29-48,60-62,83-113`）。
- 【推演】业务文本（如“第 3 项”）需通过实体 `data` 自定义 announcements；库不内置 i18n。

## 7. 输入与无障碍
- 【事实】`PointerSensor`：鼠标按 handle 立即激活；触屏 250ms/5px；文本输入 200ms；其余“延迟 200ms+容差 10px 或距离 5px”；body 上 setPointerCapture，Escape/pointercancel 取消（`PointerSensor.ts:44-84,351-390`）。
- 【事实】`KeyboardSensor`：Space/Enter 起，方向键按 offset=10 移动（Shift ×5），Space/Enter/Tab 放下，Escape 取消，起拖时禁用 AutoScroller（`KeyboardSensor.ts:57-72,193-285`）。
- 【事实】`Accessibility` 自动加 `tabindex=0`、`role=button`、`aria-roledescription=draggable`、`aria-describedby`、`aria-pressed/grabbed/disabled`（`Accessibility.ts:146-214`）。
- 【事实】激活约束抽象 `ActivationController + ActivationConstraint`，可组合 Delay/Distance，任一约束 activate 即起拖（`abstract/src/core/sensors/activation.ts:1-75`）。
- 【推演】纯 core 键盘只是 2D 位移；改索引的键盘排序由 `SortableKeyboardPlugin` 补足。

## 8. 主题 / 材质 / 视觉
- 【推演】未发现主题/材质/token 模块；视觉完全交宿主 CSS，库只提供行为样式与 `--dnd-*` 变量命名空间（`feedback/constants.ts` 目录清单）。
- 【事实】`StyleInjector` 统一注入/注销 CSS；`Cursor` 在拖拽期注入 `*{cursor:grabbing!important}`（`StyleInjector.ts`，`Cursor.ts:16-35`）。
- 【事实】clone 模式通过复制元素实现，没有滤镜/阴影/圆角等材质能力（`dom/src/utilities/element/cloneElement.ts`）。
- 【推演】Apex 可借鉴“状态属性 + CSS 变量”约定，但不能照搬皮肤系统。

## 9. 动画
- 【事实】放下动画默认 250ms ease：从当前 translate 插值到 placeholder 最终矩形，尺寸变化同时动 width/height（`feedback/dropAnimation.ts:19-27,90-160`）。
- 【事实】排序位移默认 250ms `cubic-bezier(0.25,1,0.5,1)`，按 index/group 变化触发；测量前先取消用户 CSS transform transition（`sortable.ts:34-47,115-119,270-335`）。
- 【事实】键盘拖拽用 250ms translate 过渡，`prefers-reduced-motion` 时退回 0ms（`Feedback.ts:522-526`）；drop/排序动画同样归零（`dropAnimation.ts:149`，`sortable.ts:322-324`）。
- 【事实】动画走 Web Animations API `animateTransform`，`DropAnimation` 可替换为自定义函数（`dom/src/utilities/transform/animateTransform.ts`，`dropAnimation.ts:17-22`）。
- 【推演】这是“DOM 补偿动画”：先锁定视觉原位，再动画回新布局位，与真实布局解耦。

## 10. 独特能力（与原生 UI 相关）
- 可验收：pointer 与 keyboard 共用同一 operation 管线；自定义 Sensor 只需实现 `bind(source, options)`。
- 可验收：可插拔碰撞检测（closestCenter/closestCorners/directionBiased/pointerIntersection/pointerDistance/shapeIntersection）。
- 可验收：任意元素可作 handle，自动补齐角色、tabindex、说明与 live region 播报。
- 可验收：拖拽层经 popover 进入 top layer，可跨 overflow/transform 容器与 iframe。
- 可验收：clone/move/hidden placeholder 三种反馈，drop 动画可替换。
- 可验收：sortable 以 index/group 模型支持多容器与乐观排序（`OptimisticSortingPlugin`）。

## 11. 对 Apex 的缺口与启示
- 可验收：Apex 采用“输入→约束激活→operation 状态机”三段式，不把拖拽写进控件事件；对照 `ActivationController`。
- 可验收：Apex 把几何/命中测试独立成库（Shape/Rectangle/逐帧 shape），交互层只消费碰撞结果。
- 可验收：Apex 必须提供“下一帧已提交”屏障（renderer.rendering），否则 drop/动画与布局更新竞态。
- 可验收：Apex 若无 DOM，需自建拖拽层、占位元素、跨窗口坐标换算；top-layer 与 iframe 两块最难复刻。
- 可验收：无障碍应默认开启（角色、焦点、播报、reduced-motion），而非可选插件。
- 缺口：dnd-kit 无文本/主题/布局引擎，只能作为交互内核参照，不能作为 UI 框架参照。

## 12. 证据与已读文件
- 已读文件（12）：`README.md`；`package.json`；`packages/abstract/src/core/entities/entity/entity.ts`；`.../entities/draggable/draggable.ts`；`.../entities/droppable/droppable.ts`；`.../manager/manager.ts`；`.../manager/operation.ts`；`.../manager/actions.ts`；`.../manager/status.ts`；`.../sensors/activation.ts`；`packages/dom/src/core/plugins/feedback/Feedback.ts`；`packages/dom/src/core/sensors/keyboard/KeyboardSensor.ts`。
- 另读辅助证据（未逐行列出）：PointerSensor、Accessibility/defaults、sortable/OptimisticSortingPlugin、Rectangle/DOMRectangle/Position、collision observer/notifier、state index/snapshot、scheduler、feedback constants/dropAnimation、dom manager；版本与行数由 `grep`/`find`/`wc` 现场核对。

---

# 29. draw.io
## 0. 快照
- 版本 32.8.0【事实】(VERSION:1；git tag v32.8.0)，Apache-2.0。
- 语言：浏览器 JavaScript（ES5 原型式继承）+ Java Servlet + XML/CSS；无根 package.json，依赖见 etc/dependencies/package.json（pako 2.2.0、roughjs 4.6.6、dompurify 3.5.0、mathjax 4.1.3 等）。
- 规模：src 共 3348 文件 / 138M；417 个 .js、24 个 .java、162 个 .xml、1959 个 .svg；mxgraph/src 115 个核心 JS，预构建 app.min.js 12M。
- 顶层：README.md、VERSION、src/（webapp + server/java）、docs/、etc/（build/dependencies）；webapp 含 index.html、js、mxgraph、styles、stencils、shapes、templates、resources、plugins。
- 定位：可配置图表/白板 Web 应用，明确不是 SVG 编辑器，公开版本不支持实时协同【事实】(README.md:27,29)。

## 1. 定位与架构
- 三层：mxgraph/src 图引擎（model/view/handler/shape/io/layout/util）→ js/grapheditor 编辑器 UI（Editor、EditorUi、Actions、Menus、Format、Sidebar、Toolbar、Dialogs、Omnibox、InlineToolbar）→ js/diagramly 应用层（App、Pages、DrawioFile 与各云盘客户端）。
- 启动链：index.html:25 只加载 js/bootstrap.js；dev 再按序加载 PreConfig/Init/PostConfig 与 mxBasePath/mxClient.js:536；release 依次加载 app.min.js、extensions、stencils、shapes 等（bootstrap.js:571-603）。
- 核心组合与扩展：Editor 构造时 createGraph 生成 Graph（mxGraph 子类）并建 undoManager（js/grapheditor/Editor.js:12,15,2015）；EditorUi 持 editor/container 布置 UI（js/grapheditor/EditorUi.js:7）；扩展主要靠原型覆写，Graph.js 达 61994 行，覆盖标签、样式、导出、连接与布局。
- 服务端：24 个 Java 文件（Servlet、OAuth、/export、/proxy、缓存等）；前端默认远程导出 https://convert.diagrams.net/node/export（js/diagramly/Init.js:34）。
- 协作：DrawioFile/DiffSync/DrawioFileSync 有补丁/同步脚手架，但 README 明示本版本不支持实时协同（README.md:29）；生产能力未验证。
- 深度：D 级模块级，未逐文件（3348 文件）。

## 2. 核心数据结构
- mxCell：id/value/geometry/style/vertex/edge/parent/source/target/children/edges 等，树 + 端子边双链；mxTransient 定义克隆时忽略字段（mxgraph/src/model/mxCell.js:67,106,169,176,188）。
- mxGeometry：x/y/w/h + sourcePoint/targetPoint/points/offset/relative/alternateBounds；relative 用于端口与相对定位（mxgraph/src/model/mxGeometry.js:106,125,136,153）。
- 样式是 `key=value;` 字符串：mxStylesheet 按分号解析、合并命名样式、数值化并套默认顶点/边样式（mxgraph/src/view/mxStylesheet.js:217）；Graph 再按 cell 缓存视图样式（js/grapheditor/Graph.js:21695）。
- mxGraphModel：cells 字典 + updateLevel 嵌套事务；execute 原子 change（child/terminal/geometry/style/value/collapse/visible/root）累积为 mxUndoableEdit；mxUndoManager 默认 100 步并监听 model/view 的 undo 事件（mxgraph/src/model/mxGraphModel.js:1928,1978,2003；mxgraph/src/util/mxUndoManager.js:73）。
- 视图态：mxGraphView.states 为 mxDictionary(cell→mxCellState)，保存屏幕/模型坐标、absolutePoints、shape、text（mxgraph/src/view/mxGraphView.js:353；mxCellState.js:513）。
- 页面：DiagramPage 包 `<diagram>` 节点，含 node/root/viewState；切页即换 model root 并保留每页视图态（js/diagramly/Pages.js:12,33,2137）。

## 3. 帧循环与失效模型
- 无固定帧循环：事件驱动，model.endUpdate→graphModelChanged→processChange→view.validate→sizeDidChange（mxgraph/src/view/mxGraph.js:1965；mxGraphModel.js:2003）。
- 失效传播：invalidate 用显式栈遍历后代与相连边，每 cell 只访问一次并置 state.invalid（mxGraphView.js:1023）。
- 验证：validateCells 优先 validateInvalidCells 只走脏集合，失败回退全树；文本背景测量与事件监听移除批量合并（mxGraphView.js:1106,1165,1340）。
- 快速路径：Editor.fastRendering 默认 true，graph.view.modelCoordinates=true；缩放/平移只改 drawPane transform 并更新屏幕态字段，不重绘 cell（Editor.js:323；EditorUi.js:6929；mxGraphView.js:145,621,675）。
- 单形重绘：redraw/redrawShape 按 state 增量创建/配置 shape，仅 force 或样式差异时重画（mxCellRenderer.js:1767,1788）。
- 帧调度：rAF 用于滚动、延迟 UI 等外围路径，动画用 setInterval（mxgraph/src/util/mxAnimation.js:59；EditorUi.js:1540,9649）。

## 4. 渲染管线
- SVG DOM：createSvg 建 svg>g，下含 backgroundPane/drawPane/overlayPane/decoratorPane 四层（mxGraphView.js:4932）。
- 单元渲染：createShape 选构造器→initializeShape/configureShape→doRedrawShape；shape.redrawNode 建 SVG 节点（mxCellRenderer.js:182,166,259,1959）。
- 绘制 API：mxShape.paint 把几何/变换/滤镜/样式写入 mxSvgCanvas2D，统一处理 path、文本、图片、渐变、箭头（mxShape.js:534,1094；mxSvgCanvas2D.js）。
- 形状体系：矩形/椭圆/菱形/泳道/圆柱/连线/箭头/图片/标签等；mxStencil 支持 XML 描述并按需从 STENCIL_PATH 加载（Graph.js:40376,40574；mxStencil.js:303）；公开 stencils/ 仅 clipart，主体是 shapes/*.js 的 mxShape 子类。
- 连线：mxEdgeStyle 计算正交/折线/实体关系路由，mxPerimeter 求端口交点，mxMarker 画端点（mxgraph/src/view/mxEdgeStyle.js:345；mxPerimeter.js:84）。
- 无 Canvas2D 渲染器（全源码/构建无 mxGraphicsCanvas2D）；导出复用同一 SVG canvas，再由浏览器或服务端栅格化；HTML 标签经 foreignObject 嵌入（mxSvgCanvas2D.js:227,2218）。

## 5. 布局
- 默认以用户几何为准；容器可挂 mxLayoutManager，在 CHANGE 事件后重跑布局（mxgraph/src/view/mxLayoutManager.js:36,227）。
- 布局接口：mxGraphLayout.moveCell/resizeCell/execute（mxgraph/src/layout/mxGraphLayout.js:25）；内置 stack/circle/parallel-edge（mxStackLayout.js:370 等）。
- 布局白名单：仅 circle/parallel/stack + ELK（layered/tree/radial/organic/stress/disco/box）；旧 mxHierarchical 等名称映射到 ELK（js/grapheditor/Graph.js:2264,2365）。
- 特殊引擎：libavoid 正交自动路由经 WASM 异步加载（Graph.js:18810 附近）；org chart 布局为独立异步模块。
- 对齐/视口：mxGuide 对齐吸附；fit/zoomToRect/scrollCellToVisible 处理缩放与滚动（mxGraph.js:3043,8820,8904）。

## 6. 文本
- 标签值为字符串或 XML 节点；html=1 走 DIALECT_STRICTHTML，用 foreignObject/div 渲染富 HTML，支持链接/字体/换行（mxCellRenderer.js:624；mxText.js:255,278）。
- 纯文本走 SVG text；自动换行用 Canvas2D measureText 逐词折行，文本背景在 view.validate 中批量测量（mxSvgCanvas2D.js:572,4727）。
- 编辑器：contentEditable div 覆盖在图形上，startEditing 动态定位/缩放，处理 IME、粘贴与空标签提示（mxgraph/src/view/mxCellEditor.js:266,843）。
- 富文本 HTML 经 DOMPurify 白名单清洗，只放行 data-font-src 等少数属性并拒绝 javascript: URI（js/grapheditor/Init.js:9-28）。
- 数学公式由 MathJax 排版；标签支持占位符/数据绑定，getLabel 会替换 placeholder（Graph.js:20638,23242）。
- 文本大纲与选择/图描述供导航与无障碍使用（Graph.js:28564,28620）。

## 7. 输入与无障碍
- 鼠标事件统一入 mxGraph.fireMouseEvent，再分发 graph/vertex/edge/connection/rubberband/panning/tooltip 等 handler（mxGraph.js:14409；handler/*.js:594,949,613,955,166,296）。
- 触摸/手写笔走 gesture listeners；触摸设备用 getCellAt 纠正事件目标，支持 iOS 编辑滚动（mxGraph.js:14124,14158；mxCellRenderer.js:624）。
- 键盘：mxKeyHandler + Actions 快捷键注册；Alt+Shift+D 朗读选择、Alt+Shift+U 文本大纲、Ctrl+Z/Y 撤销重做（EditorUi.js:12937；mxKeyHandler.js:407）。
- 命令面板 Omnibox：role=dialog/combobox/listbox，含 aria-activedescendant/aria-selected（js/grapheditor/Omnibox.js:512-616）。
- 屏幕阅读器：隐藏 liveRegion(role=status)，announce 文本变化；容器 aria-label 为「文件名: shapes N, connectors M」，选择变化自动播报（EditorUi.js:10456,10759,10816,10875；Graph.js:28620）。
- 强制色：index.html:24 按 forced-colors 加载 styles/high-contrast.css；Format 面板 tab/tablist/radio 有 ARIA 角色（Format.js:384,502）。未验证逐图形语义是否暴露给真实屏幕阅读器。

## 8. 主题 / 材质 / 视觉
- UI 主题：classic/simple/fusion/sketch；Fusion 为新主题但公开构建不含其资源（fusionThemeBuild='none'，FusionTheme.js:68），可免重启切换。
- 颜色系统：CSS 变量 + `color-scheme: light dark` + `light-dark()`，暗色面板/文字成套变量（styles/grapheditor.css:135,154,360）。
- 高对比：forced-colors 专用 CSS 强制边框/文字/透明度（styles/high-contrast.css:1；index.html:24）。
- 图形样式：填充/渐变/阴影/玻璃/虚线/圆角/透明度/草图（sketch/comic/hachure 等）由 style 键控制，rough.js 生成手绘线（Graph.js:2250；etc/dependencies/package.json）。
- 页面视觉：网格、分页线、背景图/渐变、导出暗色变量；无原生模糊/材质栈，依赖浏览器 CSS。
- 皮肤由 HTML class（geEditor/geClassic/geSimple）与图标/SVG 资源切换。

## 9. 动画
- mxAnimation 用 setInterval(20ms) 驱动；mxMorphing 默认 6 步、ease=1.5，通过 mxCellStatePreview 的 delta 平移现有 state（mxAnimation.js:59；mxMorphing.js:99；mxCellStatePreview.js:15）。
- mxEffects.animateChanges 对新增/删除/移动做形变/淡入淡出，导出时临时关闭（mxEffects.js:40；Graph.js:47757）。
- 过渡动画：createWipeAnimations/createEdgeWipeAnimation/createVertexWipeAnimation 生成擦除/弹出效果，帧内重算路径（Graph.js:19961,20020）。
- 连续动画：边 flowAnimation 用 CSS stroke-dashoffset/环点遮罩，SVG 内外一致，不占 JS 帧循环（Graph.js:29149）。
- 无全局 vsync/rAF 文档动画循环；动画按需启动，结束即停。

## 10. 独特能力（与原生 UI 相关）
- 多页文件：每页独立 root/viewState，可分组、重命名、移动，切换可撤销（Pages.js）。
- 压缩文件格式：mxfile/diagram 可 deflate+base64；PNG zTXt/tEXt 内嵌可编辑 XML，可「打开图片继续编辑」（Editor.js:1203；Graph.js:6817,6835）。
- 形状生态：shapes/ 40 个条目（JS 形状库+子目录）、templates/ 467 个资源文件、resources/ 58 份 dia_*.txt 语言资源，Sidebar 可搜索/拖出。
- 插件与集成：13 个内置插件 + 自定义插件注册表；Drive/OneDrive/Dropbox/GitHub/GitLab/Trello/Nextcloud/local 文件后端；PWA 离线 service worker（App.js:350；plugins/；service-worker.js）。
- 嵌入/查看器：GraphViewer 只读渲染、URL 参数、postMessage、lightbox；导出 PNG/JPG/SVG/PDF/XML/HTML 并可内嵌 XML（Embed.js:735；Graph.js:47741）。
- 图形智能：数据占位符/数据源、Mermaid/PlantUML/VSDX/Gliffy 导入、自由手绘、MathJax、AI 生成端点（generate/v3）、libavoid 自动布线。

## 11. 对 Apex 的缺口与启示
- 缺口：Apex 无图文档模型（cell/edge/port/style/多页）；apex-canvas 只有 Path/CanvasScene/undo。建议移植「模型事务→视图态→形状」三层，事务组 undo 可复用其原子 undo。
- 缺口：无端口/周长交点/正交—折线路由与自动布线；需在 apex-canvas 增加 edge style+perimeter+port 约束，并以 libavoid 思路做异步路由。
- 缺口：富文本标签/外框 HTML；apex-text 是单文本流，无内联 span/链接/foreignObject 等价物。需内联样式区间 + 可编辑覆盖层 + 链接命中。
- 缺口：增量失效域。Apex 有 RedrawGate/LayoutCache/脏瓦片，但无「cell 失效一次、边随端点失效」的图级传播；可移植 invalidatedCells 单遍栈遍历 + 代际 NodeId。
- 缺口：多页文件格式与查看器/嵌入 API；Apex 有 SettingsStore/Workspace，但无 diagram 文件、XML/PNG 内嵌与只读 GraphViewer 对应层。
- 缺口：图形布局与图形语义无障碍；ELK/orgchart 异步布局、selection/diagram description + liveRegion 可作为 Apex AccessKit 投影与布局引擎的验收清单。

## 12. 证据与已读文件
- 主要已读（12）：README.md、VERSION、src/main/webapp/index.html、js/bootstrap.js、mxgraph/src/model/mxCell.js、mxgraph/src/model/mxGeometry.js、mxgraph/src/model/mxGraphModel.js、mxgraph/src/view/mxGraphView.js、mxgraph/src/view/mxCellRenderer.js、mxgraph/src/shape/mxShape.js、js/grapheditor/Graph.js、js/grapheditor/EditorUi.js。
- 其余文件仅按行号 grep 抽样，未逐文件通读；正文锚点均来自实际读取片段。

---

# 30. Mermaid

## 0. 快照
- 版本：`mermaid` 包 12.4.0（`packages/mermaid/package.json:3`）；根 monorepo 版本仍为 10.2.4（`package.json:4`），二者不一致，发布口径未验证。
- 语言/工具：TypeScript + JS，20 个 Jison 语法文件；pnpm workspace，Node >=22.12（`package.json:7-11`）。
- 规模：`packages/mermaid/src` 1006 个 TS/JS 文件（含测试），非测试 610 个；packages 下 TS/TSX 共 1023 个。模块级分析，未逐文件。
- 顶层目录：`packages/`（mermaid、parser、mermaid-layout-elk、mermaid-layout-tidy-tree、mermaid-zenuml、mermaid-local-editor、tiny、examples 等）、`docs/`、`e2e/`、`demos/`、`scripts/`、`.esbuild/`。
- 关键依赖：d3、dompurify、chevrotain、elkjs、khroma、fastdom、@iconify/utils、@braintree/sanitize-url（`packages/mermaid/package.json:74` 起）。

## 1. 定位与架构
- 定位：Markdown 风格文本→SVG 图的编译与绘制库，官方自称 20+ 图类型、GitHub 原生渲染（`README.md:98-109`）。
- 主管线：`preprocess → detectType → 懒加载 DiagramDefinition → db 解析 → getData()` 生成 LayoutData → 布局渲染器 → SVG（`packages/mermaid/src/mermaidAPI.ts:480-700`、`diagrams/flowchart/flowRenderer-v3-unified.ts:17-46`）。
- 图类型契约：`DiagramDefinition {db, parser, renderer, styles, init}`；renderer 只有 `draw`，db 提供 `getData()`（`packages/mermaid/src/diagram-api/types.ts:124-142`、`flowRenderer-v3-unified.ts:28`）。
- 检测注册：39 个检测器 id（37 个懒加载 + `error` + `---`），顺序敏感、首个命中生效（`diagram-api/diagram-orchestration.ts:80-127`、`detectType.ts:34-49`）。
- 公共 API：`mermaid.render/parse/run/initialize/registerExternalDiagrams/registerLayoutLoaders/registerIconPacks/detectType`；`mermaidAPI` 冻结对象保留 render/parse/initialize/config（`mermaid.ts:458-476`、`mermaidAPI.ts:785-808`）。

## 2. 核心数据结构
- `DiagramCode {raw, cleaned, withComments?, frontmatterLineOffset?}`：原文、清理后文本、保注释文本（`packages/mermaid/src/diagram-api/types.ts:17-28`）。
- `Diagram`：`fromText()` 完成类型检测、懒加载、db.clear/init、实体解码、parser.parse、db.validate（`packages/mermaid/src/Diagram.ts:23-116`）。
- `LayoutData {nodes, edges, config, diagramId?}`，其余字段开放（`packages/mermaid/src/rendering-util/types.ts:255-261`）。
- `Node/Edge` 是可选字段袋：节点含 shape/isGroup/labelBBox/x/y/look/icon/children；边含 arrowType、curve、points、step/stepDuration/showStepNumber、animate/animation（`types.ts:15-254`）。
- `DiagramDB` 统一元数据面：title/accTitle/accDescription/direction/displayMode/diagramId/bindFunctions/validate（`packages/mermaid/src/diagram-api/types.ts:50-95`）。

## 3. 帧循环与失效模型
- 无常驻帧循环：一次 render 走完整管线后即移除临时 DOM（`mermaidAPI.ts:460-475`、`563-580`；全 src grep 无 requestAnimationFrame）。
- DOM 读写在 fastdom 批处理，并把 rAF 换成 `queueMicrotask`；文本测量 `await fastdom.measure(getBoundingClientRect)`（`rendering-util/fastdom.ts:13-26`、`createText.ts:73`）。
- 并发：`mermaid.render/parse` 进入全局 `executionQueue` 串行执行（`mermaid.ts:308-325`、`396-425`）。
- 失效：无脏标记/局部更新；重渲染=删旧元素、重建临时 div、重解析、重布局（`mermaidAPI.ts:460-475`、`563-580`）。【推演】等价全量重绘。
- 动画不占 JS 帧：虚线边用 CSS keyframes，步骤点用 SVG SMIL（`styles.ts:47-66`、`rendering-elements/edgeStepAnimation.ts:491-495`）。

## 4. 渲染管线
- `renderDiagram`：预处理/配置→maxTextSize 截断→临时 div+svg→`Diagram.fromText`→`createUserStyles` 插 style→`renderer.draw`→a11y→序列化→DOMPurify→`attachFunctions`→删临时节点→返回 `{diagramType, svg, bindFunctions}`（`mermaidAPI.ts:480-700`）。
- 布局入口：`render(LayoutData, svg)` 校验布局名、domId 加 diagramId 前缀、`insertLookDefs`、懒加载并调用 `layoutRenderer.render`、`placeQueuedStepBadges`（`rendering-util/render.ts:134-161`）。
- 尺寸：`getBBox()+padding → viewBox`，再 `configureSvgSize(useMaxWidth)`（`rendering-util/setupViewPortForSVG.ts:5-23`）。
- 错误：无 `suppressErrorRendering` 时切换到 error 图并抛原异常（`mermaidAPI.ts:585-630`）。
- 安全：sandbox 级在 iframe 内绘制；strict/antiscript 走 DOMPurify；loose 跳过清洗（`mermaidAPI.ts:536`、`666-673`；`schemas/config.schema.yaml:354-370`）。

## 5. 布局
- 布局注册名：dagre、swimlane、grid、layered 常驻；cose-bilkent、elk 及 6 个 `elk.*` 子算法仅大特性构建（`rendering-util/render.ts:94-124`、`layout-algorithms/elk/algorithms.ts:9-16`）。
- 默认 `layout: elk`，tiny 构建回退 dagre；未知布局按 fallback→dagre 链兜底（`schemas/config.schema.yaml:79-86`、`render.ts:164-187`）。
- 引擎目录：`layout-algorithms/{dagre,elk,layered,grid,swimlanes,cose-bilkent,ddlt,layout-utils}`（`ls`）。
- 节点形状注册表 `shapesDefs` 共 54 个 handler，覆盖矩形/圆角/胶囊/圆柱/云/图标等（`rendering-elements/shapes.ts:116-628`）。
- 边路由拆分为 lineJump、routePath、edgeMarker、edgeCornerRadius 等独立模块（`rendering-elements/` 目录；未深读实现）。

## 6. 文本
- 标签先转 `MarkdownLine[][]`（单行由 normal/strong/em 词组成），再按宽度 `splitLineToFitWidth` 折行；KaTeX 与 sanitizeText 复用 diagram common（`createText.ts:1-17`、`rendering-util/types.ts:1-12`）。
- 双后端：HTML 用 `foreignObject > div > span` 并 `getBoundingClientRect` 实测；SVG 用 tspan 逐行测量（`createText.ts:34-160`）。
- HTML 标签宽度上限 16384px；支持 Iconify 图标（`createText.ts:32`、`15`）。
- 全局文本上限 50000 字符，超限替换为错误提示文本（`schemas/config.schema.yaml:87-91`、`mermaidAPI.ts:513`）。
- 边数上限 500，flowDb/agentflowDb 在插入时检查并报错（`diagrams/flowchart/flowDb.ts:404-411`）。

## 7. 输入与无障碍
- 输入是文本：YAML frontmatter + `%%{}` directive + 各图语法；预处理产出 DiagramCode（`diagram-api/types.ts:17-28`）。
- a11y：svg 设 `role="graphics-document document"` 与 `aria-roledescription=<diagramType>`；可选 `<title>/<desc>` 关联 aria-labelledby/describedby（`accessibility.ts:19-65`、`mermaidAPI.ts:644`）。
- 交互：`attachFunctions` 在序列化后统一下发图注册的点击/回调；`interactionDb` 执行后清空队列（`mermaidAPI.ts:673`、`interactionDb.ts`）。
- 安全边界：链接经 sanitize-url，文本经 DOMPurify/sanitizeText（`README.md:458-464`、`mermaidAPI.ts:666`）。
- a11y 仅语义元数据，未见键盘/焦点/读屏导航实现（`accessibility.ts` 全文；未验证其他模块）。

## 8. 主题 / 材质 / 视觉
- 11 套主题：default/base/dark/forest/neutral/neo/neo-dark/redux/redux-dark/redux-color/redux-dark-color（`themes/index.js:13-56`）。
- 3 种 look：classic/handDrawn/neo；`handDrawnSeed` 控制手绘抖动复现（`schemas/config.schema.yaml:71-78`、`553-559`）。
- neo 通过 `insertLookDefs` 注入 linearGradient 与 filter，供描边渐变与阴影引用（`rendering-util/insertLookDefs.ts:8-71`）。
- 样式表由按图主题函数生成，叠加 themeVariables/themeCSS 与用户 class（`styles.ts:13-42`、`mermaidAPI.ts:329-353`）。
- 视觉状态走 class：nodeLabel/edgeLabel、edge-thickness-*、edge-pattern-*、edge-animation-slow/fast（`styles.ts:47-90`）。

## 9. 动画
- 虚线边：CSS `@keyframes dash`，slow 50s、fast 20s 线性无限（`styles.ts:47-66`）。
- 步骤边：SVG SMIL `<animateMotion>` 驱动光点，`begin/dur/gap` 由 step 与 stepDuration 计算，另有编号 badge（`edgeStepAnimation.ts:432-495`、`types.ts:160-170`）。
- 无 JS 补间引擎、无 rAF；动画由浏览器 CSS/SMIL 驱动（`fastdom.ts:6-20` 注释 + 全 src grep）。
- 【推演】无逐帧回调，动画时序与布局/序列化解耦。

## 10. 独特能力（与原生 UI 相关）
- 文本→SVG：39 个检测器 id（c4 覆盖 5 变体、railroad 覆盖 4 语法），单一 `render()` 返回完整 SVG + bindFunctions（`diagram-orchestration.ts:80-127`）。
- 懒加载插件：图类型与布局均可运行时注册，大依赖按需 import，未知布局自动回退（`mermaid.ts:458-476`、`render.ts:38-70`、`164-187`）。
- 布局可插拔：6 类布局族（dagre/elk/cose-bilkent/grid/layered/swimlane）+ 6 个 ELK 子算法（`render.ts:94-124`）。
- 造型系统：54 形状、3 look、11 主题，另可 themeVariables/themeCSS 覆盖（`shapes.ts:116`、`themes/index.js:13-56`）。
- 富文本标签：Markdown + KaTeX + Iconify，HTML(foreignObject) 与纯 SVG(tspan) 双路径（`createText.ts`）。
- 不可信内容：4 档 securityLevel + DOMPurify + maxTextSize/maxEdges 配额；a11y role/title/desc（`mermaidAPI.ts:536/644/666`、`accessibility.ts:19-65`）。

## 11. 对 Apex 的缺口与启示
- 缺口：无保留场景图、无增量失效/局部重绘、无命中测试与焦点树，交互依赖浏览器 DOM 事件（第 3/7 节证据）。【推演】
- 缺口：文本测量与动画绑定 DOM（getBoundingClientRect、CSS/SMIL），原生端需自建测量与时间轴。【推演】
- 借鉴：`{db,parser,renderer,styles,init}` 图类型契约 + 布局注册表（懒加载 + fallback 链），可映射为 Apex diagram widget 插件协议。
- 借鉴：themeVariables/themeCSS/look + 形状注册表，可作为 Apex 主题令牌与组件视觉层参考。
- 借鉴：不可信 DSL 的净化与配额（50000 字符、500 边、DOMPurify/sandbox）。
- 可验收：Apex 的图 DSL 应具备「解析→LayoutData→布局→绘制」单管线、布局 fallback、a11y role/title/desc、文本/边配额与错误图兜底。

## 12. 证据与已读文件
- 已读（12 个）：`README.md`、`package.json`、`packages/mermaid/package.json`、`packages/mermaid/src/mermaid.ts`、`packages/mermaid/src/mermaidAPI.ts`、`packages/mermaid/src/Diagram.ts`、`packages/mermaid/src/rendering-util/render.ts`、`packages/mermaid/src/rendering-util/types.ts`、`packages/mermaid/src/rendering-util/createText.ts`、`packages/mermaid/src/diagram-api/types.ts`、`packages/mermaid/src/accessibility.ts`、`packages/mermaid/src/styles.ts`。
- 未验证：tiny 实际打包开关、各图类型细节、a11y 之外的屏幕阅读器导航。

---

# 31. simple-mind-map

## 0. 快照
- 版本：simple-mind-map 0.14.0-fix.3（simple-mind-map/package.json:3）；仓库另含同版本 Web 前端 thoughts 0.1.0（web/package.json:3）。
- 语言：纯 JavaScript（ESM，无 TS 源码）；渲染 @svgdotjs/svg.js 3.2.0，事件 eventemitter3，协同 yjs/y-webrtc（package.json）。
- 规模：库 src 下 74 个 .js、25,646 行（find src -name '*.js'）。本分片为模块级，未逐文件。
- 顶层：simple-mind-map/{src,dist,example,scripts,bin}、web/、dist/、assets/（ls）。
- src 子目录：constants、core/{command,event,render,view}、layouts、parse、plugins、svg、theme、utils。
- package.json:6 指向 ./types/index.d.ts，但快照中未见 types/ 目录（ls 未验证）。

## 1. 定位与架构
- 框架无关的 Web 思维导图库；Web 版为 Vue2 + ElementUI，可自部署（README.md:20-26）。
- 分层：MindMap 门面（index.js:39-757）→ Render/View/Event/Command 四核（src/core）→ 布局策略类（src/layouts）→ 插件（src/plugins）。
- 布局策略：CONSTANTS.LAYOUT 14 个 id 映射到 8 个布局类（Render.js:46-75；src/layouts）。
- 插件静态注册：MindMap.usePlugin 写全局 pluginList（index.js:822-827）；full.js 一次注册 21 个插件（full.js:36-57）。
- 命令总线：Render 注册约 45 个命令名，Command.exec 统一分发并触发历史记录（Render.js:242-380；Command.js:60）。

## 2. 核心数据结构
- 节点树 {data:{text,uid,expand,isActive,customLeft,customTop,dir,...}, children:[]}；handleData 补 uid、根节点强制展开（index.js:181-192；MindMapNode.js:204-211）。
- 渲染树 renderer.renderTree；nodeCache/lastNodeCache 以 uid 键控（Render.js:88-98、578-580）。
- 节点实例持有 nodeData、style、shapeInstance、parent/children、left/top/width/height（MindMapNode.js:19-142）。
- 样式四级作用域 root/second/node/generalization，Style.merge 支持向上继承（Style.js:75-130；theme/default.js:73-190）。
- 节点 LRU 缓存，maxNodeCacheCount=1000；超限后不再新增（utils/Lru.js:7-29；defaultOptions.js:116）。
- getData(withConfig) 输出 {layout,root,theme,view} 或纯节点树（index.js:500-518）。

## 3. 帧循环与失效模型
- 无 rAF/时间线；render() 用 setTimeout(0) 合帧，callback/source 列表去重合并（Render.js:510-570）。
- 重入保护：渲染中再请求则置 hasWaitRendering，结束后补一轮（Render.js:571-592）。
- 布局分阶段异步：asyncRun 在任务间 setTimeout(0)（utils/index.js:308-326；layouts/MindMap.js:22-40）。
- 节点脏检：nodeDataSnapshot 为 JSON 快照，比较数据与位置后才动 SVG（MindMapNode.js:528-541；layouts/Base.js:76-89）。
- 视图变换直接写 SVG group 的 scale/translate，无缓动（View.js:223-235）。
- 历史为全量 JSON 字符串，throttle 100ms，上限 500 条（Command.js:20-33、105；defaultOptions.js:97、189）。

## 4. 渲染管线
- 单 SVG 多层：lineDraw 与 nodeDraw 两个 G，节点为 G.smm-node（index.js:194-228；MindMapNode.js:606-622）。
- 节点内容 = Shape（polygon/path/rect）+ foreignObject 内嵌 HTML + 连线 path（Shape.js:10；nodeLayout.js:219-222）。
- 文本测量用离屏 SVG <text> + bbox（nodeCreateContents.js:17-23）。
- 递归渲染，async 选项逐子节点 setTimeout；未开性能模式时全量渲染（MindMapNode.js:606-680）。
- 性能模式默认关；开启后 250ms 节流、padding=100、移出画布即删节点（defaultOptions.js:242-248）。
- 导出：SVG→PNG/PDF(pdf-lib)，XMind(jszip/xml-js)，JSON/Markdown/Txt（Export.js:375-439；src/parse）。

## 5. 布局
- 8 类：MindMap、LogicalStructure、OrganizationStructure、CatalogOrganization、Timeline、VerticalTimeline、Fishbone、Base（src/layouts）。
- MindMap：根居中；子节点按 index 奇偶分左右，祖先 dir 优先（layouts/MindMap.js:41-63）。
- 三阶段：computedBaseValue → computedTopValue → adjustTopValue（layouts/MindMap.js:23-40）。
- Base 负责 createNode、cacheNode、概要/展开按钮钩子与节点数据变更判断（layouts/Base.js:24-120）。
- 支持 customLeft/customTop 与自由拖拽 enableFreeDrag（MindMapNode.js:63-67；defaultOptions.js:335）。
- 切换结构即重建 layout 实例并整树重排（Render.js:124-136）。

## 6. 文本
- 文本在 foreignObject 内按 HTML 渲染，超 textAutoWrapWidth=500 换行（nodeCreateContents.js:141-191）。
- 编辑为 DOM contenteditable 浮层，不在 SVG 内；F2、插入即编辑、编辑中缩放缓存（TextEdit.js:30-90、304）。
- 富文本插件基于 Quill 2 + quill-delta，支持有限样式集（RichText.js:1-40）。
- 公式插件 KaTeX 0.16.9，KaTeX 自带 MathML 供读屏（FormulaStyle.js:144-153）。
- Markdown 双向转换（src/parse/markdown.js、markdownTo.js、toMarkdown.js）。

## 7. 输入与无障碍
- 核心仅鼠标事件：body/el/svg/window 的 mousedown/mousemove/mouseup/wheel/contextmenu/keyup（Event.js:48-63）。
- 键盘靠 KeyCommand + keyMap；KeyboardNavigation 插件补方向键导航（KeyboardNavigation.js:10-35）。
- 多选 Ctrl/Cmd；可选左键框选+右键拖拽或反之（defaultOptions.js:119-121）。
- 触屏由 TouchEvent 插件补单指拖拽/双指缩放（TouchEvent.js:5-25）。
- 无障碍几乎为零：全库仅 KaTeX 读屏 hack，未见 aria/role/tabindex（grep src；FormulaStyle.js:144）【推演】纯键盘建树与读屏导航非一等路径。

## 8. 主题 / 材质 / 视觉
- 库仅内置 default 主题（theme/index.js）；上百主题来自 Web 端依赖 simple-mind-map-plugin-themes（web/src/pages/Edit/components/Theme.vue:34-35）。
- 主题 token 60+：lineStyle(curve/straight/direct)、lineWidth、虚线、渐变、shape/padding/font/align、图片与标签方位（theme/default.js）。
- 9 种内置形状 + extendShapeList 自定义形状与 getPadding 协议（constant.js:42-52；Shape.js:10-80）。
- 视觉插件：RainbowLines、Painter 格式刷、Watermark、NodeImgAdjust、MiniMap、Scrollbar。
- lineFlow 流动线仅见主题字段与注释，未见 LineFlow 插件实现（theme/default.js:19-23；grep src 仅 theme 命中）。

## 9. 动画
- 全库无 requestAnimationFrame（grep 为 0）。
- 唯一显式动画：演示模式高亮框 CSS transition all 0.3s ease-out（Demonstrate.js:14、191）。
- 缩放/平移瞬时生效（View.js）；渲染仅 setTimeout(0) 与异步任务队列。
- lineFlowDuration 字段存在但无实现（同 §8）【推演】接入 Apex 时动画层需自建。

## 10. 独特能力（与原生 UI 相关）
- 14 布局/9 形状，同一棵树切换 layout 即重排。
- 节点内嵌文本、图片、图标、链接、标签、备注、附件、概要、公式、编号、待办、自定义内容。
- 关联线（贝塞尔+控制点拖拽）、外框、概要节点。
- 小地图、画布滚动条、全屏演示（高亮框+填空模式）。
- 搜索替换、格式刷、彩虹线、水印、键盘导航、触屏手势。
- yjs+y-webrtc 协同（节点级并发+感知头像）；XMind/Markdown 导入；PNG/PDF/SVG/XMind/JSON 导出；快照式撤销重做。

## 11. 对 Apex 的缺口与启示
- Apex 需 foreignObject 等价（HTML/富文本入画布）与一致的文本测量，否则换行与尺寸对不齐 【推演】。
- 可借鉴：uid 键控节点缓存 + LRU + 渲染来源脏标记 + 重入合并（Render.js；Base.js）。
- 可借鉴：布局策略类 + 异步分阶段任务队列（layouts/*；utils/index.js asyncRun）【推演】。
- 视口 API 验收项：fit、以鼠标为中心缩放、画布限制在视口内（View.js:303-416）。
- Apex 的 accessibility crate 可反超：源码无 aria/role/tabindex，读屏与纯键盘路径空白。
- 历史为全量 JSON 快照（500 条），大图内存有风险 【推演】；Apex 宜做增量/命令日志。

## 12. 证据与已读文件
- 说明：以下 12 项为实际打开阅读的入口/核心文件；其余（nodeLayout/Shape/Style/theme/插件/utils/web）仅 grep 与片段抽读，未全文。
- simple-mind-map/package.json
- README.md（仓库根）
- simple-mind-map/index.js
- simple-mind-map/full.js
- simple-mind-map/src/core/render/Render.js
- simple-mind-map/src/core/render/node/MindMapNode.js
- simple-mind-map/src/core/render/node/nodeCreateContents.js
- simple-mind-map/src/core/view/View.js
- simple-mind-map/src/core/event/Event.js
- simple-mind-map/src/core/command/Command.js
- simple-mind-map/src/layouts/Base.js
- simple-mind-map/src/layouts/MindMap.js

---

# 32. LiveMD
## 0. 快照
- 版本 `1.0.18`（package.json:3、src-tauri/Cargo.toml:3），MIT；Tauri 2 + Vue 3 + ProseMirror 的本地 Markdown 编辑器（README.md:3、package.json:51-134）。
- 语言：TypeScript/Vue/LESS、Rust（宿主）、ArkTS（鸿蒙壳）、Kotlin/Gradle（Android 工程）。
- 规模：src/ 788 文件（195 ts、109 vue、137 js、22 less，含 216 svg 等资源；ts+vue 共 78,459 行）；src-tauri/src 22 个 rs；46 个 `test/*.test.mjs`。
- 顶层目录：src、src-tauri、android、harmony、lang、public、scripts、test、dist（docs/ 为空）。
- 深度：模块级，未逐文件；实际通读/节选 12 组入口与核心文件（见 §12）。

## 1. 定位与架构
- 定位：Typora 式即时渲染 Markdown 编辑器，覆盖桌面三平台、Android 与 HarmonyOS NEXT（README.md:3、31-38）。
- 分层：Vue 组件+hooks（UI/状态）→ core（schema/parser/serializer/plugins/nodeviews）→ service/platform → Tauri invoke（README.md:44-57）。
- Rust `invoke_handler` 注册文件、对话框、窗口、剪贴板、导出、图片、更新、搜索、工作区、拖拽等约 50 个命令（src-tauri/src/lib.rs:71-120）。
- 内核导出面集中：`LivemdEditor/createLivemdEditor`、schema、parser、serializer、即时渲染/快捷键/装饰/NodeView 等（src/core/index.ts:8-176）。
- 思维导图引擎为 in-tree 移植：`simple-mind-map@0.14.0-fix.3`（src/core/mindmap-engine/package.json）。
- 兼容层保留 Electron 命名：`window.electronAPI`，实际宿主为 Tauri（README.md:59）。

## 2. 核心数据结构
- `livemdSchema`：21 节点（doc/paragraph/heading/blockquote/code_block/table/math_block/html_block/container/image 等）+ 12 mark（含 `syntax_marker`）（src/core/schema/index.ts:742-783）。
- 关键设计：语法符号是真实文本节点，由 `syntax_marker` mark 标注，光标可在标记内移动（src/core/schema/index.ts:711-740、src/core/parser/index.ts:1-12）。
- `ParseResult { doc, markers }`（src/core/parser/index.ts:25-28）；`SerializeOptions { compact, listIndent, codeFence }`（src/core/serializer/index.ts:12-18）。
- `RenderTask { blockKey, kind: interactive|background, run(signal) }`（src/core/scheduler/render-scheduler.ts:26-32）。
- `FileTraits { has_bom, line_ending, has_trailing_newline }`（src-tauri/src/models.rs:5-10、src-tauri/src/file_format.rs:31-38）。
- `Theme { name,label,dark,cssFile,baseTheme,data:{themeProperties,appCssProperties,milkdownCssProperties} }`（src/typings/theme.ts:3-27）。

## 3. 帧循环与失效模型
- 无自研引擎帧循环：依赖浏览器事件循环；`dispatchTransaction` 内同步 `apply` + `updateState`（src/core/editor.ts:406-415）。
- 文档变更即失效：清空 `getMarkdown` 缓存（doc 引用相等才命中）并 `emit("change")`（src/core/editor.ts:207-208、421-431）。
- 输入忙碌协议：`notifyTyping()` 置 busy，300ms 静默后泄洪被挂起的 background 任务（render-scheduler.ts:23、127-131）。
- 双档调度：每 rAF 帧最多执行一个 interactive 任务；background 在 busy 期间排队（render-scheduler.ts:69-108、133-148）。
- 孤儿取消：`cancelBlock(blockKey)` 经 `AbortController` 取消排队任务，防旧渲染回写已删节点（render-scheduler.ts:151-160）。
- 装饰失效：光标/文档变化才重算 activeRegions，并复用装饰插件 `cachedSyntaxRegions`，避免全文重扫（src/core/plugins/instant-render.ts:74-82）。

## 4. 渲染管线
- 解析：自研正则解析器把 Markdown 转为 ProseMirror 文档，同时保留语法标记文本与 `markers`（src/core/parser/index.ts:1-41）。
- 视图：`EditorView` + nodeViews 覆盖 code_block、math_block、html_block、image、列表、table（src/core/editor.ts:228-267）。
- 显隐：即时渲染插件按光标位置过滤语法标记区间，交给 decoration 插件隐藏/显示（instant-render.ts:41-96）。
- 序列化：手写 `MarkdownSerializer` 按节点处理器回写 Markdown；剪贴板走同一序列化路径（serializer/index.ts:30-70、editor.ts:231）。
- 重渲染保护：入队时 `applyRenderPendingMask` 锁定原高度并 `visibility:hidden`，任务落定后幂等释放（render-scheduler.ts:177-188）。
- 公式/图示：KaTeX 与 Mermaid 在 nodeview 渲染，Mermaid 保持模块级串行队列与缓存（render-scheduler.ts:16-18、README.md:11）。

## 5. 布局
- 布局即浏览器 CSS/LESS 文档流，无原生布局引擎；响应式规则在 `src/styles/responsive.less`，移动端独立 `MobileLayout`（src/App.vue:41、499）。
- 侧栏宽度控制器：默认 25%，min 200px、max 600px、上限 50%，拖拽按容器宽 clamp（src/hooks/useSidebarWidth.ts:1-5、28-40）。
- 编辑器缩放共用变换内核：`translate(x,y) scale(scale)`，默认 0.1–8 倍，支持 readable/fit/original/custom（src/core/viewers/zoomView.ts:1-38）。
- 表格布局：table nodeview + `createTableResizePlugin`，Ctrl+拖拽调列宽，光标所在表格显示悬浮工具栏（src/core/editor.ts:326、390-404）。
- 窗口：Rust 按平台创建 chrome，自适应初始 1200×800 并设最小尺寸（src-tauri/src/lib.rs:37-64）。

## 6. 文本
- 行内解析用带负向断言的正则序列，覆盖 strong/emphasis/code/strike/highlight/link 等，按优先级匹配（src/core/parser/index.ts:41-90）。
- 标记保留为文本并用专用 mark 包裹（`span.livemd-syntax > span.livemd-syntax-meta`），避免装饰层做 DOM 结构手术（src/core/schema/index.ts:711-740）。
- 代码块交给 CodeMirror 6，声明 15 个 `@codemirror/lang-*` 语言包，另含 legacy-modes 与 mermaid 语言包（package.json:52-85）。
- 公式：KaTeX 行内/块级（package.json:91）；图示：Mermaid 11（package.json:96）。
- 文档工具：markdownlint、nspell、Prettier、sql-formatter、中英文间距（README.md:12、package.json:93-124；test/pangu.test.mjs 存在）。

## 7. 输入与无障碍
- 键盘：自定义快捷键 → 块级 keymap → `baseKeymap` 的优先级链（src/core/editor.ts:298-316）；输入规则与中文标点自动成对（editor.ts:321-324）。
- 只读语义：`dispatchTransaction` 拦截改文档事务，仅放行 `addToHistory=false` 的内容注入（editor.ts:409-412）。
- IME：主编辑区依赖 ProseMirror 默认 composition 处理（未单独定制，未验证）；代码块与导图富文本显式处理 `isComposing`/composition（src/core/nodeviews/code-block.ts:2612、mindmap-engine/src/plugins/RichText.js:78-80）。
- 无障碍：抽查可见 `aria-pressed`、`role=listbox/option/dialog`、`aria-label/aria-selected`（ThemePage.vue:67-96、OtherSetting.vue:136/212/226、WorkspaceSearchPanel.vue:233）；未做系统审计。
- 触屏：窄屏布局、触屏菜单与系统文件选择器（README.md:26、38）。

## 8. 主题 / 材质 / 视觉
- 主题目录：`builtin-themes.json` 生成内置主题 normal/crepe/dracula/frame（各含 dark），默认 normal（src/styles/themes/catalog.ts:1-6）。
- 应用方式：切 `html` 的 `theme-*` 类、注入自定义 CSS 变量、Typora CSS 主题动态 `<link>`，以 requestId 防竞态（src/hooks/useTheme.ts:49-106）。
- 主题模型是纯 CSS 变量集：themeProperties / appCssProperties / milkdownCssProperties（src/typings/theme.ts:3-27）；无 GPU 材质/着色体系。
- 自定义主题编辑窗口与保存命令 `open_theme_editor`/`save_custom_theme`（src-tauri/src/lib.rs:78-80）。
- 视觉资产为 22 个 LESS，含 responsive/right-edge/sketch/vditor 等（src/styles/）。

## 9. 动画
- animejs 4.5 在 package.json:80 声明，但 src/ 内 0 处引用（grep 结果）【推演】为未使用依赖。
- CSS transition 在 src/styles 与 src/components 的 LESS 中共 5 处（style.less:83、sketch.less:24/61/159、right-edge.less:26），视觉动效克制。
- 帧级动效：打字机模式用 rAF 滚动光标到视口中央（src/core/editor.ts:457-463）；调度器用 rAF 排队（render-scheduler.ts:60-67）。
- Toast/对话框使用 autotoast.js、autodialog.js（package.json:81-82；useTheme.ts:2 引用 toast）。

## 10. 独特能力（与原生 UI 相关）
- 可验收：语法标记是文档真文本，光标可进入 `**`、反引号等标记内部并正常编辑。
- 可验收：同一文档可在即时渲染/源码视图间转换，标记显隐只影响装饰、不改内容。
- 可验收：300ms 输入静默后 background 渲染任务泄洪，interactive 任务不被挂起。
- 可验收：标签页可撕离为新窗口、拖回合并（tear_off_start/end/drop_merge，src-tauri/src/lib.rs:94-99、README.md:19）。
- 可验收：BOM/CRLF/尾部换行在打开-保存往返后保持原样（src-tauri/src/file_format.rs:31-60）。
- 可验收：文件监听限深度 10、条目 20,000，忽略 .git/node_modules/dist 等（src-tauri/src/watcher.rs:19-28）。

## 11. 对 Apex 的缺口与启示
- 缺口【推演】：Apex 尚无 Markdown 编辑器状态机；可移植「标记即文本 + 装饰显隐」模型，避免富文本树与源码双份状态。
- 缺口【推演】：Apex 缺渲染预算调度；可借鉴 busy 协议 + 双档队列 + 按 blockKey 孤儿取消。
- 缺口【推演】：Apex 需补剪贴板三态保真（HTML/纯文本/Markdown）与 CJK 标点、中英文间距习惯。
- 缺口【推演】：Apex 需补文件格式保真（BOM/EOL/尾换行）与外部变更监听上限策略。
- 启示【推演】：主题用扁平 CSS 变量 + 类切换即可覆盖明暗与导入主题，Apex 可用设计 token 表对齐。
- 启示【推演】：侧栏、缩放、表格拖拽可抽成无框架纯函数内核（sidebarWidth/zoomView 均可 Node 单测）。

## 12. 证据与已读文件
- README.md（通读）
- package.json（通读）
- src-tauri/Cargo.toml（通读）
- src-tauri/src/{lib.rs, file_format.rs, watcher.rs, models.rs}（节选 1-120/1-60/1-50/1-15 行）
- src/core/editor.ts（1-80、190-470 行节选）
- src/core/scheduler/render-scheduler.ts（通读）
- src/core/schema/index.ts（1-110、660-783 行）
- src/core/parser/index.ts（1-90 行）
- src/core/serializer/index.ts（1-70 行）
- src/core/plugins/instant-render.ts（1-100 行）
- src/hooks/useTheme.ts（1-110 行）
- 另抽查：src/App.vue、src/events/index.ts、src/typings/theme.ts、src/hooks/useSidebarWidth.ts、src/core/viewers/zoomView.ts、src/styles/themes/catalog.ts（均节选）

---

# 33. OpenMD

## 0. 快照
- 版本 1.0.5（package.json:4；src-tauri/Cargo.toml:3；tauri.conf.json:4），GPL-3.0（README.md:184）。
- 语言/栈：TS + React 19 + Chakra UI v3 + Vite 8；Rust + Tauri 2（README.md:79-83）。
- 规模：主应用 71 个源文件（src 58 TS/TSX + src-tauri/src 13 RS），含 installer/uninstaller 共 91；TS/TSX/RS/CSS 合计 15,236 行（find/wc 实测）。
- 顶层目录：src（renderer/stores/components/theme/lib/tauri/locales）、src-tauri、installer、uninstaller、msix、docs、public。
- 测试：前端仅 2 个 Vitest 文件（markdown.test.ts、liveWysiwyg.test.ts）；Rust 侧 watcher.rs 带模块内单测（watcher.rs:270-355）。
- 平台：Windows 优先（WebView2），README 另给 Linux/macOS 构建步骤（README.md:103-135）。

## 1. 定位与架构
- 本地优先的 Markdown 阅读器/编辑器；解析与渲染全在 WebView JS 内，Rust 只做文件 IO、监听、更新与系统集成（README.md:79-83；lib.rs:189-223）。
- 33 个 Tauri 命令：文件读写/路径/工作区/图片导入/asset 白名单/系统打开/编辑器检测/文件监听/托盘/更新/文件关联/QQ 群组（lib.rs:189-223）。
- 状态层为 Zustand：tabs、settings、workspace、toc、split、update、notice、confirm、recent；settings 存 localStorage（settings.ts:54-83），workspace 键 openmd-workspace（workspace.ts:13）。
- 单实例：第二实例 argv 过滤出 md 文件后转发给首实例缓冲，webview 就绪前不丢（lib.rs:172-181）；macOS 走 RunEvent::Opened（lib.rs:267-273）。
- 安全边界：读写仅限 ALLOWED_TEXT_EXTENSIONS（md/markdown/mdown/mkd/mdx/txt/text，commands.rs:18）；asset 协议按文档目录动态授权（commands.rs:700-717）；CSP 见 tauri.conf.json:31。

## 2. 核心数据结构
- Tab：id/path/name/content/draft/lastSavedAt/diskChanged/scrollY/error；dirty 由 draft!==content 派生（tabs.ts:11-38）。
- RenderResult：html/frontmatter/wordCount/assetPaths/isMarp/warnings（pipeline.ts:26-41）。
- SettingsState：fontSize=17（钳制 13-28）、contentPadding=200（0-480）、backgroundBlur=16（0-60）、viewMode、closeAction、language（settings.ts:22-84）。
- WorkspaceState：root + expanded Set + children Map(path→entries) + fileCount（workspace.ts:43-63）；WatchSet 记录 文件→父目录 引用计数（watcher.rs:13-66）。
- TocEntry {id,text,level}；observerPaused 标志防目录点击的平滑滚动与滚动监听互相打架（toc.ts:3-56）。
- 工作区扫描有上限：深度 12 层、5000 个文件（commands.rs:266-270）。

## 3. 帧循环与失效模型
- 未见 requestAnimationFrame 驱动的持续帧循环，React 状态驱动；rAF 仅用于滚动限流（MarkdownView.tsx:1348），动画交给 CSS/合成器。
- 预览 DOM 只在边界时刻重置 innerHTML：挂载、外部重载、切视图、开关编辑；打字期间不重渲染以保留光标（MarkdownView.tsx:348-375）。
- 外链变更：notify 500ms debounce → file-changed；前端 100ms 合并 + 自身保存后 1500ms 抑制（watcher.rs:96-122；App.tsx:240-274）。
- 预览编辑：MutationObserver + 250ms 去抖，把块级变更批量映射回草稿（MarkdownView.tsx:556-612）。
- TOC 高亮用 IntersectionObserver（rootMargin -80px/-70%）（MarkdownView.tsx:433-496）；scrollY 低频写 store，恢复时按 tab 回填（MarkdownView.tsx:421-424、1293-1355）。

## 4. 渲染管线
- markdown-it（html:true/linkify/typographer）+ hljs 高亮；自定义 source-line 插件给顶层块与 fence 打 data-source-line/end（pipeline.ts:99-124、236-261）。
- 插件面：task-lists、footnote、deflist、mark/sub/sup/ins/abbr、texmath+KaTeX、emoji、GitHub alerts、container admonition、multimd-table、implicit-figures、attrs、link-attributes、wiki、anchor（pipeline.ts:263-321）。
- DOMPurify 定制宽白名单：保留任意 HTML/CSS/SVG/MathML，禁 script/事件/srcdoc；file: 只放行导航、媒体 src 不允许（sanitize.ts:5-47）。
- 本地图片/视频 src、srcset、poster 改写为 convertFileSrc，保留 data-original-src 供回写；assetPaths 先授权再首绘（pipeline.ts:336-439；MarkdownView.tsx:352-375）。
- 后处理异步：Mermaid 两段式占位 + SVG 缓存（mermaid.ts:65-150）；Graphviz WASM / Vega / Vega-Lite / Chart.js 懒加载（richBlocks.ts:9-18、140-221），失败显示错误框。
- 代码视图：整篇 hljs markdown 高亮、按行拆 span、标题行加锚点供 TOC；透明 textarea 叠加在高亮层上（MarkdownView.tsx:392-415、1435-1463）。

## 5. 布局
- 单窗口 1200×800，min 360×300，decorations:false、visible:false，先恢复上次位置再显示（tauri.conf.json:13-25；lib.rs:250-258）。
- 正文：maxWidth 100%，padding `32px min(contentPadding, max(20px, 50%-280px)) 64px`（MarkdownView.tsx:1477-1482）；contentPadding 默认 200、上限 480（settings.ts:12-15）。
- 响应式：<860px 侧栏改浮层并自动收起（App.tsx:148、157-165）；分屏 <600px 转上下（App.tsx:420）；顶栏 900/700/540 三档（TitleBar.tsx:78-80）。
- 统一侧栏在「目录/文件」两个 Tab 间切换（settings.ts:9-10）；分屏左右各自选文档，且同一文档可强制一预览一源码（App.tsx:415-498）。
- 自定义悬浮滚动条不占布局，拇指位置直接写 DOM 样式以避免滚动重渲染（FloatingScrollbar.tsx:4-10）。
- 演示模式为居中 16:9 舞台（PresentationMode.tsx:82-85）。

## 6. 文本
- 默认字体 MiSans 可变字体（theme.ts:3-6、tokens），mono 为 Cascadia/JetBrains；.md-body line-height 1.75（md.css:23-29）。
- 锚点 slugify 保留 CJK，避免中文标题 id 退化为空（pipeline.ts:310-321）。
- KaTeX 经 texmath，支持 dollars/brackets/beg_end，throwOnError:false（pipeline.ts:271-275）。
- RTL：文本块默认 dir=auto，识别 GitHub 风格 `<div dir="rtl|ltr">` 包裹；代码块排除在外（pipeline.ts:126-191）。
- YAML frontmatter 解析并渲染为最多 8 项信息条（pipeline.ts:328-334；MarkdownView.tsx:1464-1477）；只剥离开头 BOM（pipeline.ts:62-64）。
- Windows 绝对路径链接改写为 file:/// 以通过 sanitizer，点击时再还原成本地路径（pipeline.ts:199-234）。

## 7. 输入与无障碍
- 全局快捷键：Ctrl/Cmd+O 开文件、Shift+O 开文件夹、W 关标签、S 保存、Tab 切标签、B 切侧栏、+/-/0 字号（App.tsx:324-381）。
- 编辑模式下普通点击放光标、Ctrl/Cmd+点击打开链接；wiki 链接同规则（MarkdownView.tsx:519-546）。
- 自绘标题栏整条 data-tauri-drag-region，窗口按钮为自定义组件（TitleBar.tsx:240-254；WindowControls.tsx:31-82）。
- 组件内约 39 处 aria-label/aria-hidden/role（grep 统计）；侧栏与全局动效尊重减弱动效（Sidebar.tsx:136；theme.ts:54；shell.css:16）。
- 【推演】正文 article 为 contentEditable 且无 role，工作区树未见方向键导航；无障碍以原生语义+标签为主，未见自绘可访问树。

## 8. 主题 / 材质 / 视觉
- Chakra v3 createSystem + next-themes；语义色 bg.canvas/bg.panel/fg/fg.muted/border.subtle 贯穿组件（theme.ts:8-56）。
- 亮暗切换用 View Transition 交叉淡入（TitleBar.tsx:46-50；utils/viewTransition.ts:3-15）。
- 自定义背景图 + 0-60px 模糊；AppBackground 铺底，根容器转透明（settings.ts:33-36、74-77；App.tsx:392-397）。
- 悬浮元素玻璃感：视图切换胶囊 backdropFilter blur(8px)（MarkdownView.tsx:1366-1373）；代码块复制按钮动态注入（MarkdownView.tsx:498-515）。
- md.css 是独立的 GitHub 风格 Markdown 样式表；frontmatter 条 max-width 820（md.css:23-38）。

## 9. 动画
- 首页↔文档入场：view-in 0.3s 淡入 + 8px 上移 + 0.995 缩放，fill backwards 避免常驻合成层（theme.ts:26-56）。
- 主题切换与预览/代码切换均走 withViewTransition：旧帧截图→flushSync→新帧截图→GPU 交叉淡入（utils/viewTransition.ts:3-15；MarkdownView.tsx:1381-1384）。
- 字号 0.2s、内边距 0.15s 过渡（MarkdownView.tsx:1482）；字号数字有 num-pop 弹跳关键帧（theme.ts:31-33）。
- 三处统一尊重 prefers-reduced-motion：View Transition 降级同步更新（viewTransition.ts:13）、动画 none（theme.ts:54）、shell.css:16。

## 10. 独特能力（与原生 UI 相关）
- 预览即编辑：contentEditable 直接改渲染结果，经 data-source-line 映射回 Markdown 草稿（MarkdownView.tsx:556-630；previewEdit.ts:1-16）。
- MarkText 式输入规则：`#`/`>`/列表/任务/分隔线/``` 块级即时转换，`**` 等行内即时转换，光标处语法显隐（liveWysiwyg.ts:1-7、41、221、261）。
- Marp 演示：frontmatter `marp: true` → 顶层 hr 切页 → 16:9 全屏，方向键/空格/Home/End/Esc（pipeline.ts:43-46；slides.ts:10-32；PresentationMode.tsx:26-62）。
- Obsidian 风格 wiki：`[[target]]`、`![[target]]` 支持工作区解析、图片/文档/章节嵌入、深度 2 与环检测（wiki.ts:3-13；richBlocks.ts:148-201）。
- 富块生态：Mermaid/Graphviz(WASM)/Vega/Vega-Lite/Chart.js，主题感知、懒加载、缓存（richBlocks.ts:67-123；mermaid.ts:65-150）。
- 系统级集成：.md 文件关联、单实例转发、拖拽打开、托盘驻留、GitCode 应用内更新（README.md:39-45；lib.rs:172-223）。

## 11. 对 Apex 的缺口与启示
- Apex 无 WebView DOM：需自研文档滚动容器、命中测试与可编辑文本层；OpenMD 的布局/滚动全部押在 CSS+DOM 上。
- 可借鉴块级源码锚 `data-source-line/end` + patch 漂移累计，实现预览编辑与源码双向同步（previewEdit.ts:72-204）。
- 异步富块采用「同步占位→异步填充→缓存→节点脱离即放弃」，避免旧图闪回；Apex 需等价的代际校验与帧失效。
- 资源安全模型（扩展名白名单 + 每文档 asset scope + sanitizer）可直接映射为 Apex 资源加载器边界。
- 大文档无虚拟化、无增量重排；Apex 应补视口裁剪与增量布局，否则长文档/高频编辑会退化。
- 无障碍与自绘控件是最弱项；Apex 若做原生 UI 应补焦点链、可访问树与全键盘导航。

## 12. 证据与已读文件
- 已读：README.md、package.json、src-tauri/Cargo.toml、src-tauri/tauri.conf.json。
- 已读：src/renderer/pipeline.ts、richBlocks.ts、mermaid.ts、previewEdit.ts（导出+头部）、slides.ts、sanitize.ts（导出+头部）、wiki.ts（头部）。
- 已读：src/App.tsx、src/components/MarkdownView.tsx（290-850、1360-1500）、PresentationMode.tsx（1-120）、TitleBar.tsx（1-80 + 拖拽区）、FloatingScrollbar.tsx。
- 已读：src/stores/settings.ts、tabs.ts、workspace.ts、toc.ts、split.ts；src/theme/theme.ts、md.css（节选）。
- 已读：src-tauri/src/lib.rs、commands.rs（文件 IO/asset/工作区扫描段）、watcher.rs。
- 未读：MarkdownView 其余交互段、SettingsModal、TabBar、Sidebar、updater/editors/file_assoc 细节 —— 模块级，未逐文件。

---

# 34. DBX
## 0. 快照
- 【事实】版本 0.6.77（package.json:3；src-tauri/Cargo.toml:3；src-tauri/tauri.conf.json:4），许可证 Apache-2.0（README:658）。
- 【事实】语言：Rust edition 2021 / rust-version 1.88（src-tauri/Cargo.toml:8-9）+ TypeScript / Vue 3；pnpm 10.34.7（package.json:160），Node 22.23.3（.nvmrc）。
- 【事实】规模：crates/ 下 847 个 .rs，src-tauri/src 113 个 .rs；apps/desktop/src 共 4,342 文件（616 .vue、3,708 .ts）。DataGrid.vue 19,940 行、backend/tauri.ts 7,490 行——本次只读结构与关键片段，属模块级，未逐文件。
- 【事实】顶层目录：apps/、crates/、src-tauri/、packages/、plugins/、docs/、deploy/、agents/、vendor/、scripts/、examples/、skills/、tests/。
- 【事实】Cargo workspace 列出 27 个成员（Cargo.toml:3）；桌面壳 Tauri 2.10.3（src-tauri/Cargo.toml:37），Web 壳 axum（crates/dbx-web/src/main.rs）。

## 1. 定位与架构
- 【事实】产品是数据库管理工具：100+ 数据库、桌面/Web/Docker/CLI/MCP，单二进制约 25 MB、无内嵌 Chromium（README:203-236、302-333）。
- 【事实】前端经唯一桥接面 apps/desktop/src/lib/backend/api.ts 懒加载后端：Tauri 运行时加载 tauri.ts，否则加载 http.ts，二者同签名（api.ts:12-35）。
- 【事实】Rust 命令面在 src-tauri/src/lib.rs:2617 用 tauri::generate_handler! 注册；commands/ 下按领域拆数十个子模块（src-tauri/src/commands/mod.rs:1-60）。
- 【事实】后端按领域拆 crate：dbx-core 聚合 drivers/query/schema/ai/safety 等（crates/dbx-core/src/lib.rs:1-141），dbx-drivers 与各 dbx-driver-* 承担方言与连接。
- 【推演】架构要点是「前端只依赖一份 Backend 类型面，传输层可替换」；新增 UI 能力通常先加 Rust 命令，再分别补 tauri/http 双实现。

## 2. 核心数据结构
- 【事实】网格行是扁平 CanvasDataGridRow（canvasDataGridRenderer.ts:70-80），isNew/isDeleted/isDraft 决定行底色（同文件:220-243）。
- 【事实】一次绘制的输入 DrawCanvasDataGridOptions 打包滚动、列宽/偏移、选中框、搜索匹配、冻结列、布尔列、斑马纹等 40+ 可选参数（:109-167）。
- 【事实】交互态用 editingCell/hoverCell/CanvasSearchMatch 表达；搜索匹配 key 用数值 (displayRow, col)，表头 displayRow=-1（:82-107）。
- 【事实】网格渲染模式是持久化枚举 dom|canvas，默认 canvas（stores/settingsStore.ts:821、1606）；DataGrid.vue:9275 用它派生 useCanvasGridRows。
- 【事实】连接类型等定义由 plugins/connection-types 生成到 apps/desktop/src/types/generated/，package.json:23 生成、scripts/sync-connection-types.mjs:290 做 --check 防漂移。
- 【推演】「行=对象、单元格=按值类型绘制」让同一数据可供 DOM 表格与 canvas 复用；但类型/视觉元数据散在绘制选项而非行模型，扩展新列型成本高。

## 3. 帧循环与失效模型
- 【事实】无全局帧循环；canvas 网格用 useDataGridCanvasRuntime 合并 rAF：scheduleDraw 单帧去重、drawNow 立即画、pause/resume/dispose（useDataGridCanvasRuntime.ts:55-139）。
- 【事实】失效来源两类：显式 watch 视觉设置（列对齐、布尔展示、斑马纹、类型着色等，DataGrid.vue:10129-10140）与交互回调（scheduleCanvasDraw 命中 18 处），并受 dataGridIsActive + canvas 模式双重门控（DataGrid.vue:9495-9500）。
- 【事实】尺寸/DPI 变化由 ResizeObserver 监听，优先 device-pixel-content-box，rAF 内刷新 pixelRatio（useDataGridCanvasRuntime.ts:25-53、88-110）。
- 【事实】DOM 模式由 Vue 响应式 + vue-virtual-scroller 的 RecycleScroller 驱动（DataGrid.vue:12），无手写失效逻辑。
- 【推演】把「何时重绘」收敛为显式 watch 列表是 DBX 的性能关键；新增视觉特性若忘加 watch，会静默不刷新。

## 4. 渲染管线
- 【事实】混合管线：外壳/侧栏/对话框是 DOM + Tailwind + shadcn-vue；大结果集表格是 Canvas 2D drawCanvasDataGrid（canvasDataGridRenderer.ts:443-904）。
- 【事实】Canvas 按 DPR 设 backing store（canvas.width/height 与 CSS 尺寸分离，:509-521），setTransform 缩放、imageSmoothingEnabled=false、线条对齐物理像素（:335-337、363-365）。
- 【事实】单元格文字自绘：fitCanvasText 带截断缓存（:259-288）、tabular-nums 字体、基线偏移缓存（:370-383）、布尔值画 checkbox（:339-361）。
- 【事实】编辑不是画出来的：canvas 上覆盖 DOM textarea/input 做输入（DataGrid.vue:17903-17932），pos/size 随单元格视口矩形同步（:9876-9897）。
- 【事实】编辑器 CodeMirror 6（DOM），图表 ECharts、ER/流程图 Vue Flow+elkjs、地图 Leaflet、图 Cytoscape（package.json:47-112）。
- 【推演】DBX 按表面选后端：canvas 只承担高密度网格，其余全 DOM；不存在通用自绘 UI 渲染器。

## 5. 布局
- 【事实】外壳是单列 flex：App.vue 根 div h-screen w-screen flex flex-col（App.vue:5786-5803），其后接工具栏、侧栏、标签栏、工作区。
- 【事实】可拖拽分栏用 splitpanes ^4.1.2（package.json:117；ContentArea.vue、SqlEditorWorkspace.vue、SchemaDiff 系列等）。
- 【事实】侧栏/面板尺寸由 usePanelResize、useDockResize、useMeasuredWidth 等 composable 管理（composables/ 目录）；UI 缩放另经 appShellMinSizeStyle 换算（App.vue:5795-5804）。
- 【事实】标签可分离为独立窗口；业务「逻辑主窗口」所有权随最近活跃窗口转移（src-tauri/src/lib.rs:77-120 WindowOwnershipState）。
- 【推演】布局完全交给 CSS flex/grid + 第三方 pane 库，无约束求解/布局引擎；多窗口是它的「多工作区」实现方式。

## 6. 文本
- 【事实】内置 Geist Variable 与 Geist Variable Tabular 两套可变字体，按 unicode-range 分片，tabular 变体启用 tnum（styles/globals.css:1-30）。
- 【事实】Canvas 数字单元格切 tabular-nums 变体（canvasDataGridRenderer.ts:247-254），文本按列宽截断且带缓存。
- 【事实】CodeMirror 6 提供 SQL 高亮/补全；主题懒加载 one-dark、vscode、nord、okaidia、material、duotone、xcode 等（lib/editor/editorThemes.ts:782-800），README 称 9 套（README:246）。
- 【事实】i18n 支持 15 种 locale（i18n/index.ts:6-13），en.ts 14,966 行；后端错误另有翻译层（i18n/backend-errors）。
- 【推演】无自研字形光栅化或富文本排版；中英混排依赖 WebView 字体回退，canvas 只做单行居中基线对齐。

## 7. 输入与无障碍
- 【事实】UI 原语基于 reka-ui（Radix Vue 血统），components/ui 下 54 个文件引用（package.json 依赖 reka-ui ^2.10.1），对话框焦点/键盘行为由原语提供。
- 【事实】全局快捷键挂在 window keydown capture（App.vue:5626、5654-5662）；另有 tabSwitcherKeyboard.ts 等独立键盘模块。
- 【事实】318 个 .vue 含 aria-* 或 role 属性（grep 计数）；退出准备时外壳设 inert（App.vue:5801）。
- 【事实】CodeMirror + WebKit 有专门焦点恢复：对话框关闭时用 EditorView.focus 恢复选区和滚动（composables/useDialogEditorFocusRestore.ts:1-40）。
- 【事实】Canvas 网格未见 role="grid"/aria-rowcount/aria-colcount（DataGrid.vue 内 grep 无命中），仅有 tabindex（:16509、:18475）。
- 【推演】无障碍主要覆盖 DOM 外壳；canvas 大数据网格对视障用户是明确缺口。

## 8. 主题 / 材质 / 视觉
- 【事实】设计 token 是 CSS 变量：styles/tokens.css 225 行，含 @custom-variant dark（:38）与 @theme inline（:40）映射到 Tailwind --color-*；浅色 :root:109、深色 .dark:174。
- 【事实】主题 = 系统/浅/深模式 + 调色板 + 浅深各一套自定义颜色 + 圆角风格，持久化与派生在 lib/app/appTheme.ts 与 composables/useTheme.ts:25-60。
- 【事实】applyTheme 切 dark class、colorScheme、强制 reflow 后 rAF 恢复 transition，并调用 Tauri setTheme 同步原生标题栏（useTheme.ts:131-167）。
- 【事实】themeRevision 计数器把解析后 token 推给插件 iframe 桥；根 token 写入统一走 writeRootToken（useTheme.ts:61-100）。
- 【推演】无原生毛玻璃/亚克力材质 API，视觉全为 CSS（可配背景图）；跨平台观感靠 token 统一，窗口级效果依赖 Tauri。

## 9. 动画
- 【事实】动画全部 CSS：@import "tw-animate-css"（globals.css:42）+ 少量 @keyframes，如 settings-search-highlight-breathe 900ms×3（globals.css:46-60）。
- 【事实】动画尊重 prefers-reduced-motion（globals.css:62-66；全前端 13 个文件含该查询）。
- 【事实】Vue <Transition> 仅 7 个 .vue 使用；多数过渡来自组件库与 tw-animate-css（grep 计数）。
- 【事实】主题切换期间给根加 disable-transitions，再在 rAF 移除（useTheme.ts:137-146）。
- 【推演】无自研动画调度/时间线；canvas 网格无补间，滚动与悬停即时重绘。

## 10. 独特能力（与原生 UI 相关）
- Canvas 数据网格：虚拟滚动 + 冻结列 + 单元格框选 + canvas 上覆盖 DOM 编辑器，默认开启、可切回 DOM（settingsStore.ts:1606；DataGrid.vue:17903-17932）。
- 同一前端双传输：桌面 Tauri invoke/event/channel 与 Web HTTP+SSE 同签名（api.ts:12-35；dbx-web 默认端口 4224，crates/dbx-web/src/main.rs:53）。
- 沙箱插件 UI：dbx-plugin:// 固定 host 自定义协议，按插件 id 提供分包资源，配合 CSP 限制来源（src-tauri/src/plugin_ui_protocol.rs:1-8）。
- 多窗口工作区：标签可脱离主窗，逻辑主窗口所有权随最近活跃窗口转移（src-tauri/src/lib.rs:77-120）。
- SQL 工作台：CodeMirror 6、元数据补全、选区执行、SQL 风险检查与执行解锁（README:244-246；crates/dbx-core/src/lib.rs 中 safety/sql_risk 导出）。
- 内建 MCP Server + AI 助手，可把已配置连接暴露给外部编码代理（README:302-333；packages/mcp-server）。

## 11. 对 Apex 的缺口与启示
- 缺口：Apex 缺高密度数据面的 canvas/DOM 双后端；可验收能力=十万行虚拟滚动、冻结列、canvas 上覆盖原生编辑器。
- 缺口：Apex 未暴露「合并帧 + 显式 dirty 门控」的轻量接口；DBX 的 scheduleDraw/drawNow/pause 可作为 API 蓝本。
- 缺口：插件/嵌入 UI 的隔离与主题注入；DBX 用自定义 scheme + themeRevision 推 token，Apex 需等价沙箱与 token 变更通知。
- 缺口：canvas 无障碍；DBX 网格无 grid 语义，Apex 应以原生可访问性树 + 虚拟化实现逐格朗读。
- 启示：19,940 行 DataGrid.vue 是反面教材；Apex 应对单文件体积设 lint 上限，并把网格拆为 runtime/renderer/editor/selection。
- 启示：tabular 字体 + DPI 像素对齐 + 基线缓存是 canvas 文本清晰度的最小必要集，Apex 文本栈宜内置。

## 12. 证据与已读文件
- 完整/片段已读（相对 rea/dbx）：README.md；package.json；Cargo.toml；src-tauri/Cargo.toml；crates/dbx-core/src/lib.rs；src-tauri/src/lib.rs（头部）；src-tauri/src/plugin_ui_protocol.rs（头部）；crates/dbx-web/src/main.rs（头部）；apps/desktop/src/App.vue（模板/键盘区）；apps/desktop/src/lib/dataGrid/canvasDataGridRenderer.ts（outline+绘制核心）；apps/desktop/src/composables/useDataGridCanvasRuntime.ts；apps/desktop/src/composables/useTheme.ts。
- 另以 grep/片段抽读：apps/desktop/src/main.ts、lib/backend/api.ts、lib/backend/tauri.ts、stores/settingsStore.ts、styles/globals.css、styles/tokens.css、lib/editor/editorThemes.ts、lib/backend/http.ts、tauri.conf.json、commands/mod.rs、useDialogEditorFocusRestore.ts。未验证项：运行时内存/帧率实测、各驱动行为。

---

# 35. See

## 0. 快照
- 【事实】版本 0.3.14（mygo.json:4），标识 io.github.wibus-wee.see（mygo.json:3）；无 Cargo.toml，应用语言为 Go。
- 【事实】Go 1.27.3（go.mod:3）；GUI 依赖 MyGo v0.10.0，实际 replace 为 wibus-wee/mygo v0.7.5-0.20261125（go.mod:7,28）。
- 【事实】452 个 .go 文件、117,219 行（含测试）；internal/app 非测试 43,539 行 / 测试 30,619 行。
- 【事实】顶层目录：internal（32 个包）、locales、resources、docs、scripts、website、.github；根入口 app.go:11 仅调用 app.Main。
- 【事实】README 定位：原生绘制的桌面源码阅读器，无 WebView；安装包覆盖 macOS/Windows/Linux（README.md:10 与安装节）。

## 1. 定位与架构
- 【事实】单进程桌面 IDE 型阅读器：文件树、标签、编辑器组、搜索/替换、符号、LSP、Git、终端、预览（README.md Features）。
- 【事实】分层：main.go 管窗口/菜单/单实例/CLI，internal/app 管状态与视图，internal/{lsp,git,workspace,search,langserver,…} 为独立逻辑包（app.go:6-30 导入块）。
- 【事实】框架缝收敛在 internal/platform：Scheduler 只暴露 Post(func())，Desktop 封装窗口、原生对话框、菜单、剪贴板、多窗口（platform.go:19-76）；main 注入 windowHost（window_host.go:14-41）。
- 【事实】并发模型：后台 goroutine 完成后经 a.post.Post 回 UI 线程；poster 用 atomic.Pointer 支持启动后替换 scheduler（app.go:44-79）。
- 【推演】这是“UI 单线程状态 + 后台结果投递”的典型结构，适合作为 Apex 应用侧分层的对照样例。

## 2. 核心数据结构
- 【事实】App 是状态根：workspace 根/多根、docs map、layout、focus、git、LSP、quickHelp 等（app.go:82-163 摘读）。
- 【事实】doc 持有 editor.Buffer、markdown 缓存、hex 状态、磁盘观测 expectation、诊断、gitBase/blame 等（app.go:287-332）。
- 【事实】group 是一组标签与编辑器状态映射（eds/diffs/minimaps）；layout 为二叉分割树（g/vertical/pct/a/b）（groups.go:20-50,244-250）。
- 【事实】主题数据：Palette 28 个颜色槽，Dark/Light 两套（theme/theme.go:14-38）。
- 【事实】编辑器核心类型来自框架：editor.Buffer / editor.State / editor.Snapshot / editor.Language（app.go:1677-1690; syntax.go:15-23）。

## 3. 帧循环与失效模型
- 【事实】窗口 Content 是每帧执行的闭包：ui.View(func(c *ui.Context){ a.view(c); wins.sync(win) })（main.go:149）；测试以 ui.NewTester(a.view,w,h) + tt.Frame() 推进帧（harness_test.go:141,244）。
- 【事实】后台结果统一走 post.set(...win.Update(func(){ fn(); wins.sync(nil) }))（main.go:384），即“在 UI 线程改状态并触发重绘”；应用层另见 win.Update(func(){}) 强制重绘（main.go:181,344,374）。
- 【事实】元素级状态靠 c.Key(...) 与 ui.Handle/Bind 复用（editor_area.go:34,78-80）；动画状态用字符串键 AnimateTo（view.go:152）。
- 【推演】应用假定“每帧重建视图树 + key 复用”是廉价路径，差值/保留由 MyGo 承担。
- 【事实】过期异步结果用 gen/seq 丢弃：workspace gen（app.go:106）、doc.seq（app.go:313）。

## 4. 渲染管线
- 【事实】See 仓内未见自建渲染后端；绘制由 MyGo 原生后端完成（README.md:10；main.go:130-149 只配置窗口）。
- 【事实】自定义绘制走 ui.Painter 回调：Git 图泳道、minimap、正则铁路图、关闭按钮等（gitlog.go:401; minimap.go:195-202; regex_playground_diagram.go:99; tabbar.go:130）。
- 【事实】位图与矢量：doc.image 为 ui.Bitmap（app.go:295）；图标为 ui.SVG + symbolIcon（view.go:363-380）。
- 【事实】材质：glass.Glass{Clarity:0.5} 用于 popover，玻璃按钮 Interactive（app/theme.go:13-17; view.go:369-380）；窗口 VibrancySidebar，透明根背景（main.go:148; view.go:119-122）。

## 5. 布局
- 【事实】Flex 布局：ui.Row/Column + Grow/Fill/FillWidth/AlignItems/Justify；侧栏与编辑区用 ui.Split(c,&shownWidth,…)，拖动结束才落盘 sidebarW（view.go:156-174）。
- 【事实】编辑器组用二叉 layout 树 + ui.SplitPercent / SplitVerticalPercent(c.Key(n),&n.pct,…)，Changed 时 saveConfigSoon（editor_area.go:82-95）。
- 【事实】拖放分屏按 25% 边缘判定四方向，中央为并入（editor_area.go:233-252）；反馈用 Absolute 高亮块（editor_area.go:195-230）。
- 【事实】模态对话框用 ui.Overlay + Absolute 全屏遮罩 + Modal + MaxWidth(400)（view.go:203-229）。
- 【事实】窗口 chrome 自绘：TitleBarHidden、TitleBarHeight、macOS 红绿灯位置（main.go:143-147）；组焦点用 2px accent 顶线 DrawOver（editor_area.go:108-116）。

## 6. 文本
- 【事实】核心编辑器是框架组件 editor.View / editor.DiffView，绑定 editor.State（editor_area.go:479,323/334; app.go:1676-1690）。
- 【事实】语言识别：editor.LanguageForText 为主，失败后按内容正则嗅探 Go/Rust/TS/JS/Python/CMake 等，样本上限 8192 字节（syntax.go:24-110）。
- 【事实】CMake 由应用自定义 Language/Tokenizer 补齐（syntax.go:15-22）。
- 【事实】LSP 语义 token 合并到 tokenizer 之上：delta 解码、类型映射到 editor.TokenKind、越界/零长丢弃（semantic_tokens.go:33-106）。
- 【事实】状态栏列号按 UTF-8 rune 计（editor_area.go:144-147）；README 说明 Go to Line 的列按 UTF-8 字节计。大文件/非 UTF-8 退化为 plain 只读提示（editor_area.go:417-421）。
- 【推演】文本测量、折行、光标/选区/IME 均在 MyGo editor 内，See 只做策略与数据供给。

## 7. 输入与无障碍
- 【事实】快捷键每帧轮询 c.Shortcut(mods,key)，命令表统一分发（view.go:233 起）。
- 【事实】编辑器按键先被应用抢占：editorBindings 对 Cmd+S/W/P/K 等注册 NoCommand，阻止编辑器默认行为（view.go:16-96）。
- 【事实】焦点用 FocusWithin/Bind/Handle 跟踪；终端聚焦时 Ctrl/Alt 键让给 shell（view.go:235-239）。
- 【事实】拖放：泛型 DragOver[*tabDrag]/Drop 与 FileDragOver/DroppedFiles，支持标签与系统文件（editor_area.go:195-218）。
- 【事实】无障碍：普遍 .Label(...) 提供可访问名，特殊控件补 Role（slider/splitter/group/treeitem/image/status）；测试在 zh-Hans 下按 Role+Name 查询（a11y_test.go:18-45; minimap.go:156; terminal_view.go:189）。
- 【事实】菜单/对话框走原生：PopupMenu 在非 UI 线程调用并等待关闭（window_host.go:73-75）。

## 8. 主题 / 材质 / 视觉
- 【事实】palette 以 Xcode 为参照，深/浅两套；分隔线与次级文本取半透明，以同时适配侧栏/工具栏/编辑器（theme/theme.go:1-38）。
- 【事实】accent、contrast、TextScale 继承桌面主题；FontSize = 13*max(1,textScale)，editor.DefaultTheme 派生（theme/theme.go:110-130）。
- 【事实】主题对象内容原地替换而非换指针，使已存在编辑器/预览自动跟随外观（app/theme.go:36-54）。
- 【事实】外观三态 system/light/dark，切换后 SetSource + 刷新菜单（app/theme.go:56-61）。
- 【事实】材质差异由平台提供：macOS 侧栏材质、Windows 11 Mica、Linux 纯色（main.go:135-147 注释）。

## 9. 动画
- 【事实】侧栏展开/收起：root.AnimateTo("sidebar", target, Spring{Duration:250ms}) 求 progress，再驱动宽度（view.go:152）。
- 【事实】导航器指示条：Track.AnimateTo("thumb", …, Spring{260ms,Bounce:0.2})（navigator.go:107,127）。
- 【事实】toast 淡入：AnimateTo("fade", 1, Animation{Duration:toastFade, NonMotion:true})（toast.go:41）。
- 【事实】无独立动画时钟或时间线；动画值由框架逐帧插值，应用每帧读取（【推演】由 AnimateTo API 与帧模型推得）。
- 【事实】切走后暂停隐藏视频播放（view.go:111）——与帧循环绑定的副作用管理。

## 10. 独特能力（与原生 UI 相关）
- 原生无 WebView 的单进程多窗口代码阅读器；第二实例把路径转交已运行实例（main.go:52-55,106-112）。
- LSP 全家桶：定义/引用/调用者/诊断/hover/补全/code action/rename/inlay/folding/语义高亮（internal/lsp 3,173 行非测试 + langserver 723 行）。
- Git 工作流：暂存/提交/丢弃、冲突取边、分支对比、日志图、fetch/pull/push；README 称本地状态 5 秒刷新、每 2 分钟 fetch。
- 编辑器组：标签拖到边缘四向拆分、百分比可拖、布局持久化（editor_area.go:82-95,233-252）。
- 预览矩阵：Markdown（读当前缓冲区）/图片/视频/Hex/Quick Look，另有终端面板（README；doc.kind 分支 editor_area.go:368-380）。
- 可测试性：无头 ui.Tester 逐帧驱动，internal/app 测试 30,619 行（harness_test.go:141）。
- 无障碍验收：可访问名随 zh-Hans 本地化，按角色查询（a11y_test.go:18-45）。

## 11. 对 Apex 的缺口与启示
- 每帧重建 + c.Key 复用元素状态必须是廉价路径；Apex 需提供等价的声明式重建/差分能力（【推演】对照项）。
- UI 线程调度缝：Scheduler.Post + Window.Update 合并“改状态 + 重绘”；Apex 需明确 GUI 线程投递与合并刷新 API。
- 无头帧驱动与 A11y 查询（Tester.Frame / AccessByRole）是 3 万行应用测试的地基，缺它则应用测试成本高。
- Spring 键值动画 API（AnimateTo）与 NonMotion 降级；缺它则侧栏/指示条需手写状态机。
- Flex + 百分比分割 + 持久化 + 边缘拖放判定，是 IDE 型布局的最小组合。
- 原生材质（vibrancy/glass）与“主题对象原地替换”的热更新语义。
- 编辑器级 Buffer/Diff/tokenizer/语义 token 合并体量远大于框架内核，Apex 宜以独立组件承载（【推演】）。

## 12. 证据与已读文件
- 已读文件（12）：README.md；go.mod；mygo.json；internal/app/main.go；internal/app/app.go；internal/app/view.go；internal/app/editor_area.go；internal/platform/platform.go；internal/theme/theme.go；internal/app/theme.go；internal/app/syntax.go；internal/app/a11y_test.go。
- 另以 grep/局部阅读核对：groups.go、navigator.go、toast.go、window_host.go、semantic_tokens.go、harness_test.go、minimap.go、terminal_view.go（未逐文件）。
- 方法：B 级模块抽样，未逐文件通读 452 个 Go 文件；MyGo 框架内部实现未验证。

---

# 36. Pero

## 0. 快照
- 版本：Rust workspace 0.1.0（`Cargo.toml`）；协议 `PROTOCOL_VERSION=1`（`crates/pero-contracts/src/lib.rs:41`）；npm 包 `openpero` 无版本（`package.json`）；Go `github.com/phodal/pero/server`、go 1.26.0（`server/go.mod`）。
- 语言与规模：Rust 846 文件/372,779 行；TS 599/66,739；TSX 331/41,950；Go 1,190/226,140；Python 542/80,674（find 统计，排除 node_modules/target），约 3,508 个源文件。
- 顶层目录：agent、apps、clients、crates、deployment、docs、experiments、packages、pages、products、protocol、resources、scripts、server、tests；另有 Bazel（`BUILD.bazel`/`MODULE.bazel`）。
- 规模判定：超大项目，本报告为模块级分析，未逐文件。

## 1. 定位与架构
- 研究型桌面工作台：论文阅读、研究 App、Agent 会话与证据复核（`README.md`）。
- UI 核心 `crates/pero-ui`（Workbench，native 与 wasm 双目标，`Cargo.toml`；`app.rs:862-895`），共享 `pero-chat-ui`、`pero-theme`、`pero-contracts`、`pero-agent-ui`。
- 三种壳：原生直跑 GPUI（`crates/pero-ui/src/native.rs:141-807`）；Electron 载入 GPUI Web/Wasm 工作台（`clients/electron/README.md`）；Native Shell（NSH 0.7.2）独立研究壳（`clients/native-shell/README.md`）。
- 进程模型：UI ↔ `pero-host --stdio` 的 JSON 行协议；`native.rs` 起 stdin 写线程、stdout 读线程、controller 线程，线程经 `async_channel` 交给 GPUI（`crates/pero-ui/src/native.rs:279-373`）。
- 事件结构 `HostEvent{version,kind,request_id,text,thread_id,data,message_key}`（`crates/pero-contracts/src/lib.rs:52-64`）。

## 2. 核心数据结构
- `Workbench` 巨型根状态：导航、pane、documents、chat `Entity`、preferences、layout、settings、terminal、bounds 探针等（`crates/pero-ui/src/app.rs:43-159`）。
- `ChatPanel` + `ChatAction` 类型化意图；Workbench 以 `cx.subscribe_in(&chat,...)` 转 Host 命令（`crates/pero-chat-ui/src/panel.rs:20-59`；`app.rs:215-310`）。
- 分栏模型：`PaneNode::Leaf/Split{axis,ratio}`、`PaneId`、`PaneBounds`（`crates/pero-contracts/src/workspace_panes.rs:15-33,250,754`）。
- 偏好：`WorkbenchPreferences`/`LayoutPreferences`，侧栏宽 200–480（`crates/pero-contracts/src/workbench.rs:85-132,266`）。
- 外观：`ResolvedAppearance{dark,accent,palette,typography}` 是 GPUI Global 单例（`crates/pero-theme/src/appearance.rs:68-78`）；`Palette` 含 46 个语义色（`palette.rs:15-112`）。
- 测试探针：`ViewBounds` 在 prepaint 记录控件 bounds（`crates/pero-ui/src/view_bounds.rs:9-30`）。

## 3. 帧循环与失效模型
- GPUI 按需渲染；各变更路径末尾 `cx.notify()`（`app.rs:309,600,840`）。
- 观察链：`observe_in`/`subscribe_in` 监听输入、chat 与窗口外观（`app.rs:191-214`；`native.rs:581-584`）。
- 事件驱动：Host stdout 阻塞读 → `async_channel` → `cx.spawn().await` 收事件 → `window.update(view.receive)`；断线发 `disconnected` 后退出（`native.rs:317-373,624-789`）。
- 应用层显式轮询：云 controller `recv_timeout(5s)`（`native.rs:384-389`）；GitHub PR 5 分钟 `ACTIVE_REFRESH`（`crates/pero-contracts/src/pull_request.rs:190`）。
- 帧钩子：`window.on_next_frame` 用上一帧 layout bounds 滚动并 `window.refresh()`（`view.rs:350-353`）；`window.defer/cx.defer` 做打开首终端等后置动作（`terminal.rs:69-77`）。
- 主题变更经 `Theme::update` 后 `cx.refresh_windows()`（`appearance.rs:134-221`）；动画交给 GPUI `with_animation`，应用无自有帧调度器（全仓 grep）。

## 4. 渲染管线
- 每个视图实现 `Render`；`Workbench::render` 先算布局，再组装 `div()` 树与子 Entity（`view.rs:315-520`）。
- 平台入口：macOS 等用 `gpui_kit::application()`，Linux 强制 X11；Windows 设置 `GPUI_DISABLE_DIRECT_COMPOSITION`（`native.rs:130-139,146-149`）。
- 原生子表面：App/Web 用 `lb-wry` WebView 叠在 GPUI 之上（`native_app_surface.rs:100-140`）；弹出菜单/拖拽时按 `SurfaceStacking` 隐藏嵌入表面（`layout.rs:14-30,175-185`）。
- 每帧向宿主页发布 surface bounds、圆角、深浅色与 locale（`workspace_surface_views.rs:470-500`）；WebView 圆角由 `clip_leading_corner` 处理（`native_app_surface.rs:64-70`）。
- 文本用 gpui-kit `TextView`；终端用 `vt100::Parser` 渲染 PTY 网格（`terminal.rs:17-26`）。
- 未验证：GPU 自绘细节在外部 `gpui-kit/gpui-fast`（`Cargo.lock:3655-3676`），且构建需本地修补快照（`clients/electron/README.md`）。

## 5. 布局
- 纯函数 `WorkspaceLayout::resolve(viewport,route,tab,prefs,covered,panes)` 输出侧栏宽、narrow、chat 位置/宽度、内容与嵌入表面可见性（`layout.rs:99-143`），并有表驱动单测（`layout.rs:202-636`）。
- 断点与常量：narrow<1050；侧栏保底 480 内容宽；dock≤可用宽 55%；rail 48；macOS 红绿灯留白 78（`layout.rs:33-39,146-158`）。
- 自适应布局不写回用户偏好（`layout.rs:64-66`；测试 499-527）。
- 分栏：二叉 `Split` 拖拽比例钳制 5%–95%，写回 `PaneLayout::resize`（`workspace_pane_views.rs:300-311`；`workspace_panes.rs:690`）。
- 嵌入表面遮挡是纯函数，区分 Composited / AboveWorkbench 两种平台策略（`layout.rs:175-199`）。

## 6. 文本
- 字体：内嵌 Workbench Regular/Bold 与 JetBrains Mono，启动时 `text_system().add_fonts`（`native.rs:546-559`）；主题字体 `.SystemUIFont`、代码 `JetBrains Mono`（`appearance.rs:146,153`）。
- 富文本：gpui-kit `TextView` 定制 chat 字号、标题、行内代码、代码块、链接与选择色；流式 markdown 增量 append（`pero-chat-ui/src/stream.rs:346-410`）。
- 扩展：数学 `MathPlugin`、图片 `image_source`、链接点击（`stream.rs:397-410`）。
- 输入：`InputState`/`TextareaState`；composer 带 `aria_label` 与 `accessibility_id("chat-input")`（`composer.rs:423-426`）。
- IME：Web/Wasm 为 `gpui-pre-web` 打 IME 补丁；e2e 覆盖 compositionstart 前的 229 keydown、连续拼音、确认/取消（`clients/electron/README.md`；`tests/e2e/ime.mjs`）。
- i18n：默认 zh-CN，`message_key` 映射文案（`native.rs:197`；`app.rs:850-859`）。

## 7. 输入与无障碍
- 键位：`CommandId` 目录 + 平台 overrides + `PeroWorkbench`/`SettingsPanel` 作用域；重建时只替换本目录 binding（`shortcuts.rs:1-120`）。
- 分栏与内容导航走 GPUI Action：1–9 焦点、切 tab、copy/cut/paste 转发 Web（`view.rs:576-680`）。
- 焦点：`FocusHandle`；三条 resize 分隔条带 `tab_stop(true)`（`app.rs:390-392`）。
- 无障碍：GPUI AccessKit 树 + macOS 运行时子类合并 WKWebView 的 children/顺序/hitTest/focused（`native_accessibility.rs:1-65,67-166`）。
- 组件语义：`Role::ListBox/ListBoxOption/Status`、`aria_selected`、`accessibility_label/id` 广泛使用（`composer_picker.rs:102-129`；`composer.rs:423-426`）。
- 未验证：Windows/Linux 无障碍桥；该桥仅 macOS 实现。

## 8. 主题 / 材质 / 视觉
- 单源 token：`DESIGN.md` → `scripts/codegen/theme.mjs` → `clients/web/src/theme.generated.json`，Rust 与 Web 共用并由 `npm run check` 校验（`package.json`；`palette.rs:206`）。
- `Palette` 覆盖 bg/surface/text/action/accent/status/chart1-6/tint，`deny_unknown_fields` 防 token 漂移（`palette.rs:15-112,199-226`）。
- 解析：Appearance(System/Light/Dark)+系统暗色+Accent(Teal/Blue/Neutral)+Typography → `ResolvedAppearance`（`appearance.rs:80-125`），再写入 GPUI Theme 全量色板并 `cx.set_global`（134-221）。
- 视觉常量集中于 `WorkbenchStyle`（ICON16/TAB30/RADIUS4/GAP4 等，`appearance.rs:11-22`）与 pero-theme 组件样式函数（`theme/lib.rs`）。
- 无自研材质/模糊/阴影管线；阴影只有 `edge_shadow` 等组件级导出（`theme/lib.rs`）。

## 9. 动画
- 仅两处显式动画：空态 sparkle 1600ms 循环 `sin` 呼吸（`workspace_surface_views.rs:504-511`）；App 首开 320ms ease-in-out 覆盖层淡出（`native_app_surface.rs:12-26,380-390`）。
- 参数由 GPUI `Animation/Duration/Easing` 执行，无统一动画注册表、时间线或 spring（全仓 grep）。
- resize、侧栏折叠等即时布局，无补间（`workspace_pane_views.rs:300-311`）。
- 【推演】动效策略克制，视觉反馈主要靠即时布局与组件 hover 状态。

## 10. 独特能力（与原生 UI 相关）
- 一套 Rust UI 同时产 native 二进制与 wasm/Electron 页面（`app.rs:862-895`；`clients/electron/README.md`）。
- 同窗叠加原生 WebView App 面板：表面几何发布、圆角裁剪、菜单遮挡避让、跨树无障碍合并。
- 可验收：1–9 键聚焦分栏、拖拽 5–95%、分栏布局恢复（`workspace_panes.rs:45-47`）、tab MRU/预览（`shortcuts.rs`；`workspace_pane_tabs.rs` 头注释）。
- 可验收：prepaint bounds 探针 + 真实指针 e2e（`view_bounds.rs`）、IME 组合边界回归（`tests/e2e/ime.mjs`）。
- 可验收：单源设计 token 经 codegen 在 Rust/Wasm/Web 三端一致。
- 可验收：Host 行协议事件驱动的 ready/error/disconnected 状态机（`app.rs:758-799`）。

## 11. 对 Apex 的缺口与启示
- 需内建细粒度失效（notify/observe/subscribe）与三类帧钩子（next_frame/defer/refresh），Workbench 重度依赖。
- 把“原生子视图合成与 z-order”做成一等能力：现方案靠隐藏 + 发布 bounds，易闪；Apex 应有合成层与裁剪。
- AccessKit 不足以覆盖嵌入原生视图；需定义 WKWebView/NSView 级 a11y 合并接口（macOS 已验证，其他平台未验证）。
- 文本栈验收项：内嵌字体、富文本、流式 markdown、数学/图片插件、IME 229 keydown 早于 compositionstart。
- 布局 API 应纯函数化（viewport+prefs+route→结果，不写回偏好），以 1050/480/55%/5–95% 为回归基线。
- 主题应单源 codegen（DESIGN.md→JSON→Rust/TS）并支持 accent/typography 解析与全窗刷新；动画先做 with_animation+easing/repeat，不必先建时间线系统。

## 12. 证据与已读文件
- 已读（12）：`README.md`、`Cargo.toml`、`package.json`、`server/go.mod`、`clients/electron/README.md`、`clients/native-shell/README.md`、`crates/pero-ui/src/native.rs`、`crates/pero-ui/src/app.rs`、`crates/pero-ui/src/view.rs`、`crates/pero-ui/src/layout.rs`、`crates/pero-theme/src/appearance.rs`、`crates/pero-ui/src/native_accessibility.rs`。
- 其余节选来源见正文锚点（palette/theme/contracts/chat-ui/panes/bounds/IME 等）。

---

# 37. Token Monitor
## 0. 快照
- 【事实】版本 0.103.0；Electron 45.6.0、Node ≥22.22.0、MIT（`package.json`）
- 【事实】纯 JavaScript/CommonJS，无 Cargo.toml；src 内 663 个 .js，共 203,617 行（本机 wc）
- 【事实】顶层：src(748 文件)、tests(777 文件)、worker/site/scripts/docs/plugins/native/assets
- 【事实】测试用 node:test，c8 生成覆盖率；`npm verify` = lint + typecheck + test（`package.json`）

## 1. 定位与架构
- 【事实】Electron 常驻桌面组件，展示 56+ AI 编码工具的 token/成本/配额；表面含主窗、菜单栏/托盘、Notch、Edge Dock、悬浮球、macOS 原生 Widget（`README.md:31-145`）
- 【事实】三入口共享 src/shared：widget `launch.js→main.js`、headless agent、Node hub；Cloudflare Worker 说同一协议（`docs/architecture.md:15-17`）
- 【事实】采集由 `src/shared/collector.js` 驱动 vendored tokscale 二进制，文件监听隔离在子进程（`docs/architecture.md:51-72`；`collector.js:1-25`）
- 【事实】同步模式 local/client/host/icloud：本地 IPC、Hub SSE、内嵌 Hub、iCloud 文件（`docs/architecture.md:194-216`）
- 【推演】不是 UI 框架项目，D 级只能比较「Electron 壳 + 原生外设」的应用层机制；模块级，未逐文件
- 【事实】复杂度集中：main.js 9,791 行、renderer/app.js 20,418 行、i18n.js 19,382 行

## 2. 核心数据结构
- 【事实】周期 `PERIODS=['today','month','allTime']`，另有 yesterday/week/last7/last30 固定范围；token 组件按 input/output/cacheRead/cacheWrite/reasoning 键表归并（`src/shared/usage.js:3,20-46`）
- 【事实】发布快照不可变；presentation 投影以快照对象为 WeakMap 键缓存，避免每个表面重复遍历（`statsPublisher.js:1-18`；`architecture.md:238-246`）
- 【事实】Hub 流协议 v4：revisioned JSON Patch delta + freshness；SSE backlog 上限 1MiB，超限合并为 resync（`src/shared/hubProtocol.js:6-46`）
- 【事实】DeviceRecord / DeviceState 分离，配额历史与用量历史不进 wire；过期设备保留 stale 标记（`architecture.md:117-133,238-264`）
- 【事实】Tray 布局是可序列化 schema：VERSION 3、MAX_ITEMS 12、18 种 STYLE_IDS（`src/shared/trayLayout.js:17-45`）
- 【事实】preload 暴露数十个 invoke/on 面：stats、settings、sessions、pricing、sync、hub、appearance、dashboard（`src/electron/preload.js:1-120` 摘读）

## 3. 帧循环与失效模型
- 【事实】动画走 rAF：`createCardFrameLoop` 按 motionId 持续泵帧，取消即停（`renderer/cardMotion.js:8-30`）
- 【事实】渲染重排有隐藏合并：隐藏时 request 只置 pending，可见时 flush 一次；bubble 作为独立 surface 判定（`renderer/statsRenderScheduler.js:9-48`）
- 【事实】隐藏主窗不发约 2MB 全量 stats push，仅保留托盘/折叠气泡所需；显示时补全量（`statsPushPolicy.js:3-19`；`architecture.md:238`）
- 【事实】watch 失效契约 3–5s 更新：debounce 无额外冷却、mid-tick 重新计时、watchMaxWait 限幅（`architecture.md:72-82`）
- 【事实】活动调度器：文件事件为主，30s lease；原生事件未就绪 3s、续租 10s、否则 60s 对账（`src/shared/sessionActivityScheduler.js:4-50`）
- 【事实】发布批处理 1 次/秒，Hub 事件优先于本地 tick；断开状态投递前先 flush（`statsPublisher.js:31-60`；`architecture.md:197`）

## 4. 渲染管线
- 【事实】所有小窗共享一个 Chromium renderer（process-per-site，8MiB semi-space）；崩溃后 main 统一重载（`architecture.md:20`）
- 【事实】自研 DOM 协调器：WeakMap 记渲染输出，按 data-key 等逻辑身份 patch 属性/样式/子节点；`data-dom-island` 整块替换（`renderer/domReconcile.js:17-78`）
- 【事实】主题/玻璃/字体最终落为 CSS 自定义属性与 class；3D 热图与窗口遮罩走 canvas（`renderer/themePresets.js:13-56`；`dashboard/activitySkyline3d.js`；`cardCanvas.js:1-15`）
- 【事实】macOS 玻璃用 Koffi 直调 AppKit/QuartzCore/libobjc 的 `NSGlassEffectView`，失败回退 SVG（`macLiquidGlass.js:8-45`；`architecture.md:184`）
- 【事实】Windows 原生 Dock 背景是独立 C# 可执行文件（`package.json` extraResources；`src/windows-dock/DockBackdrop.cs`）
- 【事实】macOS WidgetKit 扩展读 App Group 内原子快照（schema v10）；15 分钟 timeline 是请求而非保证（`native/macos/README.md`；`macWidget/bridge.js:1-60`）

## 5. 布局
- 【事实】卡片窗口尺寸贴合实际绘制卡片而非透明画布，弹簧运动期间仍保持；系统截图/窗口选择器不含透明区（`architecture.md:20`；`cardCanvas.js:7-11`）
- 【事实】卡片布局在 paint 后测量：opening 同步测，普通更新等两帧（`renderer/cardLayout.js:8-30`）
- 【事实】Notch 用几何命令插值 + 弹簧，固定页面而非独立 hover 窗；peek/open/close 各自弹簧（`src/electron/notch/controller.js:3-8,30-40`）
- 【事实】主壳是单页 index.html：titlebar、period tabs/menu、settings 折叠节，DOM 手写布局（`renderer/index.html:14-68`）
- 【事实】Tray/气泡布局由用户可视化编排：图标、双条、百分比、重置时间、tokens、cost、liveTokenRate、customText、spacer、plugin（`trayLayout.js:17-45`；`README.md:204`）
- 【推演】未见统一约束求解或 Grid 系统，布局靠 CSS + 每表面手写几何；响应式断点未验证

## 6. 文本
- 【事实】i18n 为 7 语言 + auto（en/zh-TW/zh-CN/ko/ja/pt-BR/es）；平台差异走 `key@<platform>` 优先、英语双键兜底（`renderer/i18n.js:8-17`；`architecture.md:228-236`）
- 【事实】字体设置区分界面/展示字体，font-family 列表拒绝控制字符与 `;{}<>`；字号三档 1 / 1.1 / 1.2（`src/shared/fontSettings.js:8-33`）
- 【事实】溢出文本跑马灯约 100px/s、最短 240ms；reduced-motion 下改为静态可手滚，并移除原生 title tooltip（`renderer/overflowText.js:4-35`）
- 【事实】总 token 数字动画按原生采样：650ms 字形包络 + 250ms 布局；周期切换 32ms/em、wave 150ms（`tokenNumberAnimation.js:8-24`）
- 【事实】数字/金额压缩由 compactTokens/compactMoney/trayText 共享，托盘字体温区单独实现（`src/shared/compact*.js`、`trayText.js`；`renderer/trayTypography.js`）
- 【推演】CJK 有 Windows Han 字体前缀，但无完整 bidi/竖排支持证据（未验证）

## 7. 输入与无障碍
- 【事实】控件主键按下即激活（pointerdown → preventDefault）；键盘 click 以 `detail===0` 区分，避免一次按压触发两次（`renderer/pressActivation.js:9-28`）
- 【事实】HTML 有 ARIA 语义：nav aria-label、role=menu/menuitemradio、aria-expanded、aria-describedby、role=alert、aria-hidden 装饰符（`renderer/index.html:16-68,129-132`）
- 【事实】动效三级偏好 system/on/off，叠加系统 prefers-reduced-motion；动画入口先查该偏好（`src/electron/motionPreference.js`；`renderer/app.js:38`）
- 【事实】原生材质状态把 reducedTransparency/highContrast/liquidGlassSupported 传入渲染层并映射 class（`renderer/glassRendering.js:27-45`）
- 【事实】全局快捷键有可移植加速器语法（CommandOrControl/Alt）与平台显示格式（`src/electron/windowShortcut.js:1-70`）
- 【事实】Notch 滚轮用方向反转/衰减/突增区分触控板惯性，不用系统级鼠标监视（`notch/controller.js:19-28`；`architecture.md:184-192`）
- 【推演】未见屏幕阅读器实测、焦点陷阱或全键盘走查；ARIA 只是覆盖，不具备 WCAG 结论

## 8. 主题 / 材质 / 视觉
- 【事实】主题 5 个可定制色 accent/chart/bg/text/muted 映射 CSS 变量；内置 light/dark/default，chart 色与状态色独立（`renderer/themePresets.js:13-56`）
- 【事实】玻璃透明度 0–100%，mac 透明回退最低 5%；背景图透明度默认 28%（`renderer/glassRendering.js:10-25`）
- 【事实】材质枚举 liquid-glass/vibrancy/transparent/opaque，带 fallbackReason；降透明/高对比转 class 供 CSS 变色（`renderer/glassRendering.js:27-45`）
- 【事实】macOS Liquid Glass 是原生 NSGlassEffectView 叠加，更新失败立即恢复 SVG 回退（`macLiquidGlass.js`；`architecture.md:184`）
- 【事实】厂商色与图标 mask 表由 shared/vendorPresentation 提供，renderer 启动时安装（`renderer/app.js:40-70`）
- 【推演】视觉一致性强依赖 Chromium 合成与 CSS；Apex 无法复用管线，只能借鉴材质/回退状态契约

## 9. 动画
- 【事实】卡片位移用闭式二阶弹簧：response 0.5s、damping 0.86、总 650ms；速度项取初速而非当前采样（`cardSpring.js:3-22`）
- 【事实】Notch 四组弹簧：open .45/.62、close .42/1、peek .32/.68、unpeek .3/1；hover 用更快同款（`notch/controller.js:30-37`）
- 【事实】卡片切换克隆 ghost（inert + aria-hidden、去 id、保留 scrollTop）做交叉淡出（`renderer/cardSwitch.js:7-40`）
- 【事实】窗口淡入淡出 150/120ms，16ms 定时器手动步进 cubic ease-out；reduced-motion 立即切换（`cardWindow.js:3-40`）
- 【事实】数字滚动是多组二阶响应采样后交给 WAAPI 插值，避免逐帧读布局（`tokenNumberAnimation.js:26-60`）
- 【推演】帧驱动以 Chromium rAF/定时器为宿主，应用层只处理语义与取消；无自研合成器

## 10. 独特能力（与原生 UI 相关）
- 可验收：同一不可变 stats 快照投影到主窗、托盘文本/图标、Edge Dock、Notch、Widget 快照五种表面，隐藏表面不阻塞主线程。
- 可验收：菜单栏布局编排器 18 种项样式、12 项上限、拖拽重排与实时预览。
- 可验收：原生材质四态 + 降透明/高对比 + 自动回退（Liquid Glass / vibrancy / 透明 / 不透明）。
- 可验收：非矩形/点击穿透窗口（Notch 静止穿透、悬停接管；卡片只测可见区命中）。
- 可验收：56+ 工具适配器的「用量 / 配额 / 会话明细」分级表；配额含多账号槽位与一键切换。
- 可验收：同步后端可换（内嵌 Node / 独立 Node / CF Worker / iCloud），SSE v4 delta 与 90s 活性判定。

## 11. 对 Apex 的缺口与启示
- 缺隐藏窗口「合并请求 + 显隐补全量」帧语义：Apex 渲染循环应区分 pending/flush 与 surface 可见性。
- 缺以不可变快照对象为键的跨表面投影缓存：Apex 数据/场景层需要不可变提交 + WeakMap 式缓存。
- 缺平台材质状态契约（liquid glass / vibrancy / 透传 / 降透明 / 高对比 / 回退原因）到渲染层的统一映射。
- 缺镂空窗口的遮罩光栅化与命中测试：透明区穿透、按住拖拽保持捕获；Apex 命中需按绘制形状而非矩形。
- 缺动画策略层：闭式弹簧 + 原生节奏校准 + 三态 reduced-motion 应由动画 API 统一，而非散落控件。
- 反面教材：插件 Node 后端不沙箱、与宿主同权限（`README.md:212-216`）；文本侧的平台化 i18n key、字体白名单、跑马灯降级可作 Apex 基线。

## 12. 证据与已读文件
- 模块级，未逐文件；已读 12 个代表文件：
- `README.md`、`package.json`、`docs/architecture.md`、`docs/API.md`、`src/electron/launch.js`、`src/electron/preload.js`、`src/electron/renderer/app.js`、`src/electron/renderer/domReconcile.js`、`src/electron/renderer/statsRenderScheduler.js`、`src/electron/statsPushPolicy.js`、`src/electron/cardSpring.js`、`native/macos/README.md`
- 另抽查 provider/主题/字体/玻璃/动画/Notch 等 30+ 文件（模块级，未逐文件）。

---

# 38. agyrs
## 0. 快照
- 版本 2.0.0（Cargo.toml:18；CHANGELOG.md:7，发布日 2026-12-03）；Rust Edition 2024、rust-version 1.96（Cargo.toml:19-20）。
- 语言 Rust；11 个 workspace crate（Cargo.toml:3-14）；crates/ 下 374 个 .rs、159,724 行（find/wc 实测，含内联测试）。
- 顶层目录：crates/ docs/ plugin/ scripts/ skills/ specs/ tests/ .config/ .github/；docs+skills+specs+tests 文件共 32 个。
- 定位：面向 AI 编码代理的「MCP Server + CLI」双引擎工作台，不是 GUI/UI 框架（README.md:23）。
- 深度 D：模块级，未逐文件（约 16 万行；读构建文件、README 与核心入口）。

## 1. 定位与架构
- 双引擎：便携代码引擎（core/verify/search/outline/edits/snapshot/analyze/mcp）+ Windows 宿主（agyrs-app/shell/win32）合成单二进制 agyrs.exe（README.md:218；CHANGELOG.md:12）。
- 分层：agyrs-core 为 L0，定义 ToolRuntimeConfig、ToolOutput 与 AstAnalyzer trait，下游经依赖倒置消费 AST（crates/agyrs-core/src/lib.rs:19-25, 229-232）。
- 工具单一事实源：ToolSpec 同时映射 MCP 名称与 CLI 子命令，register_tools_with_services 统一挂载（crates/agyrs-mcp/src/tools.rs:42-50, 704-727）。
- 安全边界：workspace 级 unsafe_code = "forbid"；Win32 FFI 仅限 agyrs-win32/src/win32/（Cargo.toml:28；AGENTS.md:25）。
- 入口：Windows 的 agyrs-app::main 调 windows::run；非 Windows 直接退出并提示改用 agyrs-code（crates/agyrs-app/src/main.rs:10-23）。

## 2. 核心数据结构
- ToolRuntimeConfig{inline_max_bytes, call_timeout_secs, workspace_engine} 与 ToolOutput{text,is_error,structured_content}（core/src/lib.rs:20-25, 80-85）。
- OutlineSymbol{name,kind,start/end/decl_line,exported,detail,fields,children}、SyntaxCheckReport、NoiseSpan、ImportedModule（core/src/lib.rs:106-123, 137-204）。
- AstAnalyzer 统一 symbols/syntax/noise/imports，单次解析 analyze_bundle（core/src/lib.rs:232-298）。
- WorkspaceEngine{ast_cache, registry, diff_cache}；进程级 OnceLock 单例，256 MiB 总预算、64 MiB AST、32 条 diff 缓存（workspace/mod.rs:27-31, 108-118）。
- RepoHandle/RepoState/IndexedFile 携带 FileFingerprint，用于内容与 AST 缓存校验（workspace/repo.rs:49-67）。

## 3. 帧循环与失效模型
- 无图形帧循环；常驻 tokio 多线程运行时服务 MCP stdio，按 JSON-RPC 消息驱动（agyrs-shell/src/main.rs:31-35；agyrs-mcp/src/framing.rs:1）。
- 失效模型：notify OS watcher + 分片 trigram 索引；编辑/回滚后 notify_paths_mutated 同步写穿（README.md:132；workspace/mod.rs:223；repo.rs:531）。
- 指纹校验：IndexedFile.fingerprint 用于判定缓存内容是否过期（workspace/repo.rs:49-53）。
- 空闲回收：默认 10 分钟释放非活跃目录 watcher，可用 AGYRS_WATCHER_IDLE_SECS 覆盖（workspace/watcher_idle.rs:7-16）。
- 内存回收：RepoRegistry 超预算时按访问时钟 LRU 驱逐可回收仓库（workspace/mod.rs，enforce_memory_budget）。
- 单次 MCP 调用预算 150 s（core/src/limits.rs:16）。

## 4. 渲染管线
- 无 GPU/图形渲染；仅有文本输出管线，本节记录其「渲染」等价物。
- 统一出口 ToolOutput.text + structured_content，受 inline 字节上限裁剪；默认 9,800 B，范围 1,024–65,536（limits.rs:4-8）。
- verify 输出压缩器：长行压缩、退出码分类、可选源码上下文（agyrs-verify/src/compactor.rs:388-620）。
- exec/exec_batch/log_read 支持 verify_compact 与动态紧凑屏幕预算（CHANGELOG.md:15）。
- 未验证：输出压缩对最终宿主客户端的实际渲染保真度（无 UI 端到端可测）。

## 5. 布局
- 无 UI 布局引擎：没有约束求解、盒模型或排版器。
- 结构性「布局」仅指 AST 符号树与依赖图输出：quick_outline、dep_graph 的路径/SCC（tools.rs:448, 580）。
- 输出排版受字节预算与行数分页约束：maxChars、分页 read_hint（README.md:145-150）。
- 未验证：CLI 表格列宽是否有独立布局代码（未读 search/render.rs 全文）。

## 6. 文本
- 编码：UTF-8/BOM、UTF-16 BOM、GB18030 自动回退；decode/encode_text_buffer 与 bounded 读取（core/src/encoding.rs:186, 269, 370, 528）。
- 行尾：EolInfo + normalize_crlf_cow，编辑保持 BOM/CRLF 无损（encoding.rs:41, 321）。
- 噪声过滤：AST 抽取注释/字符串的行内字节区间 NoiseSpan，供搜索排除（core/src/lib.rs:179-189）。
- 搜索基于 ripgrep 系 crates（grep-searcher/regex/matcher）外加 ignore/globset（Cargo.toml:44-48）。
- 进程输出按 UTF-8/GB18030/UTF-16LE 分片解码（core/src/process.rs:167）。

## 7. 输入与无障碍
- 输入面为 JSON-RPC：NDJSON 与 Content-Length 双 framing；协议 2026-07-28，默认 2025-03-26（protocol.rs:20-23；framing.rs:1-21）。
- 参数校验：parse_tool_arguments + 单源 schema 生成 + --read-only 过滤（protocol.rs:911；tools.rs:704-723）。
- 会话根：MCP roots/list、--workspace 静态根、1 s roots 超时（protocol.rs:347-399）。
- 写入约束：AGYRS_ALLOW_OUTSIDE_CWD 逃逸开关，工作区外写入默认拒绝（agyrs-edits/src/parse/validation.rs:374）。
- 无障碍：不适用（无图形交互层，无屏幕阅读/键盘焦点概念）。

## 8. 主题 / 材质 / 视觉
- 不适用：无主题、材质、颜色令牌或视觉资源系统。
- 最接近的「呈现元数据」是 MCP ToolAnnotations 四提示与 schema 文案（tools.rs:52-66）。
- 上下文预算可视为视觉预算等价物：3 个 eager + 9 个 lazy 工具、13.2 KB 固定足迹（README.md:195）。
- 未验证：README 徽标/SVG 仅是文档素材，非运行时视觉。

## 9. 动画
- 不适用：无动画、补间、时间线或插值系统。
- 最接近的时序能力：后台 job 生命周期 job_start/wait/list/kill 与 ready.text/ready.port 等待（README.md:157）。
- 进度通知经 MCP progress 模块输出（crates/agyrs-shell/src/mcp/progress.rs 存在，未细读）。
- 未验证：进度节流频率与顺序保证。

## 10. 独特能力（与原生 UI 相关）
- 前提：本项目无原生 UI；以下为可验收的系统能力，而非 UI 能力。
- 持久工作区加速：watcher + trigram + 指纹 AST 缓存，热搜索 p50 1.6 ms（README.md:27, 108）。
- 原子多文件编辑：两阶段 CAS + 跨进程写锁 + Tree-sitter 增量语法闸门 + 逆序回滚（edits/src/lib.rs:236-300）。
- AST 覆盖：18 种 Tree-sitter + 12 种轻量语言，含符号/签名/噪声/导入（core/src/lang.rs:9-35）。
- Git 影响分析：gix-odb 纯 Rust 读提交，输出调用方爆炸半径与依赖环（snapshot/git_log_fast.rs:1；README.md:148-149）。
- Windows 原生治理：Job Object、句柄白名单、4 运行时、端口/文件锁诊断、审计脱敏（README.md:135；win32/job.rs:34-96）。

## 11. 对 Apex 的缺口与启示
（本节均为【推演】）
- 缺口：无帧循环、渲染、布局、文本排版、输入法、无障碍、主题、动画，不能作为 Apex UI 的参考实现。
- 可借鉴：9.8 KB 硬内联上限 + 分层字节预算，可直接约束 Apex 调试/传输面板输出。
- 可借鉴：watcher + 指纹 + 写穿失效链，适合 Apex 资源/着色器热重载失效模型。
- 可借鉴：两阶段 CAS + 语法预检 + 逆序回滚，适合 Apex 编辑器/资产管线的事务化写入。
- 可借鉴：ToolSpec 单一事实源同时生成 MCP schema 与 CLI，适合 Apex 工具链/命令面板同源。
- 风险：agyrs 仅 Windows 提供统一宿主；macOS/Linux 只有 agyrs-code，Apex 跨平台引用需接受能力缺口。

## 12. 证据与已读文件
- 方法：find/wc/grep 只读扫描；未修改仓库任何文件。已读 README.md（1-240 行）、Cargo.toml、CHANGELOG.md（1-30 行）、AGENTS.md（25 行附近）。
- crates/agyrs-core/src/lib.rs（全 313 行）、limits.rs（1-80）、lang.rs（1-120）。
- crates/agyrs-core/src/workspace/mod.rs（1-140）、repo.rs（导出/指纹/写穿节选）、watcher_idle.rs（全 50 行）、sync.rs（函数索引）。
- crates/agyrs-mcp/src/tools.rs（1-170、689-752）、protocol.rs（1-80、340-470、900-971）、framing.rs（1-60）。
- crates/agyrs-shell/src/main.rs（全 53）、lib.rs、mcp/server.rs（180-230）；crates/agyrs-win32/src/win32/job.rs（1-120）。
- crates/agyrs-edits/src/lib.rs（1-60、225-300）、parse/validation.rs（374）；agyrs-search/src/lib.rs；encoding.rs、process.rs、compactor.rs、git_log_fast.rs 导出索引。

---

# 39. Motty
## 0. 快照
- 版本 0.4.55（internal/buildinfo/buildinfo.go:6）；模块 `motty`、Go 1.27.0（go.mod:1-3）；UI 框架 Viva `v0.0.0`，`replace => ../viva`（go.mod:15,40）。
- Go 项目。`*.go` 共 2750 个（含 third_party/测试）；cmd+internal 非测试 1107 个，internal 非测试 366,065 行；workbench 包 1,384 个 Go 文件（多为测试）。【事实，find/wc 统计】
- 顶层：cmd、internal（66 个一级包）、tools、website、docs、assets、third_party、artifacts；uTLS/x-crypto/hwmediacodec 由 third_party replace（go.mod:42-46）。
- 深度 B：模块级，未逐文件；下文以 12 个核心文件为证据。

## 1. 定位与架构
- 【事实】桌面 SSH 客户端：终端、SFTP、端口转发、远程桌面与 AI 助手共享一个窗口（README:26-33、186-372）。
- 【事实】无 Electron/内嵌浏览器/JS；Go on Viva，后者经 Metal/Direct3D/Vulkan 绘制（README:464-466）。
- 【事实】职责明确：Motty 管 SSH/认证/SFTP/终端仿真/转发/远程桌面/持久化/产品流程；Viva 管窗口、输入、文本/IME、焦点、布局、组件与渲染（README:468-475）。
- 【事实】入口 cmd/motty：app.RunApplication（main.go:118）→ application.OpenWindow（main.go:691），窗口回调直连 workbench.State（main.go:644-663）。
- 【事实】State 是单窗口 UI 根：sessions、deck、ai、theme 等集中于此（workbench.go:465、1083、1247、1300；New 见 1421）。
- 【推演】“垂直应用 + 通用 UI 框架”分层；帧循环/渲染/文本栈不在 Motty 内，相关分析只能到 Viva 边界为止。

## 2. 核心数据结构
- 【事实】workspace 用 uint32 句柄：SessionID/NodeID；Node 是只读视图，Layout 为 slab 槽位+空闲链+generation，防旧 ID 复活（layout.go:10-16、64-99）。
- 【事实】Deck 管标签页、每页独立分割树与 pane/session 绑定；上限 32 workspaces、12 panes，分割比钳制 0.15–0.85（deck.go:17-20、106-110）。
- 【事实】term.Terminal 持有主/副屏、滚动历史环、光标、模式、超链接与图片；Cell=rune+FG/BG+Attr，Row 带 ID+Version 供渲染缓存（terminal.go:156+；cell.go:64-110）。
- 【事实】State 是巨型聚合体：sessions 切片（workbench.go:545）、deck（1247）、ai（1300）与各面板 UI 状态同处一个结构。
- 【推演】扁平数组+不可变视图利于持久化、跨窗迁移与 bench；代价是 workbench.go 4102 行、State 数百字段的维护成本。

## 3. 帧循环与失效模型
- 【事实】帧循环归 Viva；README 明示“未被触碰的窗口不绘制”（README:464-467）。
- 【事实】后台 goroutine 调 Options.Invalidate，窗口线程随后 Wake；Options 注释写明“connection goroutines call it, the window then calls Wake”（connection.go:199-201；main.go:444-446、644-646）。
- 【事实】Wake 在窗口线程解析 shell 输出：每帧预算 1/240 s、32 KiB 切片、1 MiB 背压上限，未吃完即再次 Invalidate（terminal.go:1408-1424、1478-1519）。
- 【事实】定时重绘用 canvas.RequestFrameIn：spinner 125 ms、find 扫描、选区滚动、输出脉冲（terminal_paint.go:20、71、528-531；output_alert.go:158）。
- 【事实】PostAfter 可在延迟后回到窗口线程，隐藏/最小化窗口状态也能推进（connection.go:209-214）。
- 【推演】模型是“保留状态 + 立即模式绘制”；Viva 内部是否保留控件层未验证。

## 4. 渲染管线
- 【事实】Viva 负责 GPU 绘制（Metal/D3D/Vulkan）；Motty 的 Paint 只拿 gfx.Canvas 发绘制命令（README:464-465；paint.go:173）。
- 【事实】每次 Paint 先 canvas.SetTree(&tree) 重建命中树，再在绘制结束后派发点击（paint.go:176、191-194）。
- 【事实】终端行按背景 span 用 canvas.Fill、文字用 canvas.LabelRunsWithIdentity(identity, text, runs) 绘制（terminal_paint.go:576-635）。
- 【事实】终端行有 prepared-line 缓存：以行 ID/版本、光标、覆盖区、palette epoch 为键，未变行零成本重绘（termview.go:33-58）。
- 【事实】无头实测稳定窗口绘制 30–100 µs、0 alloc；该数字不含 CoreText 字形栅格化与 Metal 呈现（docs/performance-audit.md:13-14、57）。
- 【推演】Motty 只拥有绘制命令生成；合成/裁剪/GPU 上传在 Viva，无法据此评价其渲染器内部。

## 5. 布局
- 【事实】应用级布局与控件布局分离：workspace.Layout 只存分割树/比例，不依赖任何 UI 控件（layout.go:64-99）。
- 【事实】窗口/页面布局在 Paint 内用 ui.Column/ui.Row/ui.Slot 声明，经 ui.Page.Draw 执行（paint.go:333、529、746-771）。
- 【事实】外壳 rect（workspaceSlot、lockup、toolbar dock）每帧手算；Fill 对齐设备像素网格（paint.go:320-356）。
- 【事实】网格布局按行优先构建，末行占满宽度，最多 3 列（grid.go:9-12、20-31）。
- 【推演】分割树与视图解耦，是“恢复标签不重连、跨窗移动标签”的底座（README:199-201）。

## 6. 文本
- 【事实】internal/term 为 VT/xterm 仿真器：5000 行回滚、256/真彩、宽字符与组合字符、DECSET 2026、Kitty 键盘协议（README:188-195；terminal.go:156+）。
- 【事实】Cell 含 rune/FG/BG/Attr，WideHead/WideTail 标双宽；Mark 挂组合符；Row 暴露 ID/Version（cell.go:44-56、64-110）。
- 【事实】等宽度量来自 canvas.MonoCellSize(fontSize, face)，按 pixelScale 换算 PTY 像素尺寸（terminal_line_height.go:73-103）。
- 【事实】行缓存产出 text + gfx.TextRun + 背景 span；连字可关；未变行不重新整形（termview.go:39-70；terminal_paint.go:534-535）。
- 【事实】IME 组合文本作为 covered cells 从行文本中抠除，并在光标处画 preedit surface（termview.go:130-136；terminal.go:2078-2113）。
- 【推演】文本排版以“行身份+版本”为失效单位，而非每帧重排，这比逐字符 draw call 更接近 Apex 所需模型。

## 7. 输入与无障碍
- 【事实】命中身份是命名树 gfx.Tree：Feature/Sub/Name/At/Index；分割 pane 经 paneMount 挂载，使同一控件在不同 pane 有不同身份（hit_ids.go:4-36、62-66）。
- 【事实】单击由 Paint 取 canvas.ClickTarget，并用 canvas.AfterPaint 延迟到绘制结束后执行 state.Click，避免 Paint 内重入（paint.go:191-194）。
- 【事实】输入入口：Pointer（workbench.go:2971）、Key（3395）、Shortcut（shortcuts.go:480）、Scroll（terminal.go:2558）、Resize（2018）；EventResult 携带 Handled/Focus/Blur/Repaint。
- 【事实】焦点恢复也写在 Paint 里：RequestFocusOnce、pendingFocus、AI 面板关闭归还终端焦点（paint.go:220-262）。
- 【事实】无障碍语义挂在命中项：RoleButton/RoleCombobox/RoleTerminal 等 + Label/Hint/Expanded/Selected/Disabled；测试断言 RoleButton/Selected/Expanded（workspace_accessibility_test.go:19-23）。
- 【事实】a11y 树由 Viva 产出，VIVA_ACCESSIBILITY=0 可整体关闭 UI Automation（docs/troubleshooting.md:28）。

## 8. 主题 / 材质 / 视觉
- 【事实】palette 是语义 token 集：shell/workspace/surface/line/text/muted/faint/focus/accent/success/warning/danger/cursor/ansi[16]（theme.go:91-145）。
- 【事实】darkPalette 与 lightPalette 两套常量；外观模式为“默认钉死深色/浅色/跟随系统”（theme.go:10-58、151、192-197）。
- 【事实】radius 也是 token，并从框架 metrics 派生（theme.go:253-274）；开关用 success 绿覆写 Primary，避免与主按钮同色（theme.go:73-88）。
- 【事实】终端配色独立：16 色 ANSI、200+ 方案、关键字高亮；palette epoch 变化使 prepared line 失效（theme.go:139-145；README:228-231）。
- 【事实】窗口为 custom titlebar（main.go:639），Paint 读取 TitlebarInsets（paint.go:185-186），透明窗口按 CapabilityTransparentWindow 开启（main.go:502）。
- 【推演】Motty 没有自建材质/阴影系统，视觉原子来自 Viva components；Viva 的材质清单未验证。

## 9. 动画
- 【事实】canvas.Animate(id, 0, value, motion) 以命中 ID 为键保存动画值，时钟由 canvas 驱动（settings_paint.go:163-164；workspace_draft.go:1056）。
- 【事实】使用 duration/easing、gfx.SpringMotion、自定义 CubicBezier 曲线，并有图标多段状态机（workspace_library.go:479；icon_motion.go:52、182-187）。
- 【事实】脉冲类动画只在可见标题上 RequestFrameIn(pulseStep)，注释言明“动画帧只由可见标题请求”（output_alert.go:82、158）。
- 【事实】canvas.ReduceMotion() 为真时直接画静态结果（output_alert.go:154）。
- 【推演】按语义 ID 保存动画标量，避免每控件对象分配，适合立即模式重建。

## 10. 独特能力（可验收）
- 单窗 ≤12 pane 分割/网格布局；标签可拖出成新窗，带原生 drag-preview 窗口（main.go:520-521；deck.go:17-20）。
- 多窗+tray 驻留；每窗独立保存/恢复标签、位置、最大化状态（main.go openWorkbenchWindow/RestoreWindowCount）。
- 终端 IME/preedit、等宽 cell 像素上报、Nerd Font 图标回退、200+ 配色与行内高亮（main.go:124；terminal_line_height.go:73-103）。
- 语义命中树可被无头驱动按路径寻址；`-tags vivahead` 构建可跑 e2e（README:419-423；hit_ids.go:24-26）。
- 同窗内 VNC/RDP-over-SSH、SFTP/SCP、端口转发、AI/MCP 审批门（README:274-368）。
- 性能验收线：空闲 <0.01% CPU、~50 MB RSS、稳定帧 30–100 µs/0 alloc（无头口径，docs/performance-audit.md:13-14、68-69）。

## 11. 对 Apex 的缺口与启示（可验收）
- 提供与绘制解耦的稳定语义 ID 树，并支持分区挂载（同控件在多 pane 有不同身份）。
- 支持帧后事件派发（ClickTarget/AfterPaint 式）与跨线程 invalidate + 定时 RequestFrameIn。
- 动画值按 ID 持久化，内建 duration/spring/bezier/ReduceMotion，不得逐帧分配控件对象。
- 文本 API 暴露 mono cell 度量、glyph run、行级 ID/version 缓存和 IME covered-cell 语义。
- 原生窗口面：custom titlebar insets、drag preview、多窗 tear-off、tray、每窗状态恢复。
- 明确性能门：空闲零帧、稳定帧零 alloc、输出解析预算与 MiB 级背压；a11y 角色/名称与命中树同源声明。

## 12. 证据与已读文件
- 已读核心（12）：README.md、go.mod、cmd/motty/main.go、internal/workbench/workbench.go、internal/workbench/paint.go、internal/workbench/terminal_paint.go、internal/workbench/termview.go、internal/workbench/hit_ids.go、internal/workbench/theme.go、internal/workspace/layout.go、internal/workspace/deck.go、internal/term/cell.go。
- 另选读：internal/term/terminal.go、internal/workbench/connection.go（Options）、settings_paint.go、output_alert.go、workspace/grid.go、docs/performance-audit.md、docs/troubleshooting.md、cmd/motty/main_web.go；其余模块级，未逐文件。

---

# 40. xterm.js
## 0. 快照
- 版本 6.0.0（package.json `"version": "6.0.0"`），MIT，TypeScript。
- 规模：src 173 个 .ts / 49,183 行；加 addons 共 321 个 .ts / 77,921 行；其中 .test.ts 99 个（find 统计）。
- 顶层目录：src（browser/common/headless）、addons（14 个）、headless、css、typings、demo、test、bin、images（ls）。
- 运行时零依赖：package.json 无 `dependencies` 字段；README 声明 core library has zero dependencies。
- 本报告为模块级分析，未逐文件；重点读公共内核 + 默认 DOM 渲染器。

## 1. 定位与架构
- 浏览器/Node 终端组件而非终端程序，需经 node-pty 类库接 PTY（README）。
- 三层：src/common 共享内核（解析、缓冲、状态）、src/browser 浏览器实现（DOM/输入/视口）、src/headless 无 DOM 变体（AGENTS.md）。
- 公共 API `Terminal` 只做包装，内部委托 TerminalCore（src/browser/public/Terminal.ts:25,36）。
- `CoreTerminal` 用 InstantiationService 组装 Options/Buffer/Core/Unicode/Charset/OscLink 服务与 InputHandler（src/common/CoreTerminal.ts:61,120-145）。
- 渲染后端抽象为 IRenderer，默认 DomRenderer，WebGL 由 addon 提供（src/browser/renderer/shared/Types.ts:53；CoreBrowserTerminal.ts:665）。

## 2. 核心数据结构
- `Buffer`：CircularList<IBufferLine> 行容器；y/ydisp/ybase 表光标与视口；scrollTop/Bottom、tabs、markers、savedX/Y（src/common/buffer/Buffer.ts:29-46）。
- `BufferLine`：每格 3 个 uint32（content/fg/bg），content 编 wcwidth(2)/comb(1)/codepoint(21)；组合字符与扩展属性走稀疏对象（src/common/buffer/BufferLine.ts:12-16,69-72）。
- AttributeData/CellData：fg/bg 为 32 位（8 位标志 + 24 位色），色模式 CM_DEFAULT/P16/P256/RGB（buffer/Types.ts:29-38；buffer/Constants.ts:100-105）。
- `BufferSet` 持有 normal/alt 两块 Buffer，激活时切换并清空（buffer/BufferSet.ts:16,80-95）。
- 脏行跟踪 `DirtyRowTracker` 只维护 min/max 行，不做逐行位图（src/common/InputHandler.ts:3653-3692）。

## 3. 帧循环与失效模型
- `WriteBuffer` 时间片写入：单次最多 12ms 后 setTimeout(0) 让出，50MB 安全水位，用户输入可插队（src/common/input/WriteBuffer.ts:20-27,276）。
- 失效链：InputHandler.parse 清空脏行→解析中 markDirty→换算视口坐标→fire onRequestRefreshRows{start,end}（InputHandler.ts:469-513）。
- CoreBrowserTerminal 转调 refresh→RenderService.refreshRows；RenderDebouncer 把请求合并到下一次 requestAnimationFrame（CoreBrowserTerminal.ts:186；RenderDebouncer.ts:34,51-70）。
- 渲染后 fire onRender；DEC 2026 同步输出期间暂存刷新，上限 1000ms，结束后合并提交（RenderService.ts:25,164-223）。
- IntersectionObserver 检测不可见时暂停，恢复时整屏刷新（RenderService.ts:133-160）。

## 4. 渲染管线
- IRenderer 协议：dimensions、renderRows(start,end)、handleResize/CharSizeChanged/SelectionChanged/CursorMove、clear（renderer/shared/Types.ts:53-76）。
- DomRenderer：每行一个 div，行工厂产出 span；主题色注入为 CSS；选区独立层；光标/闪烁为 CSS 类（src/browser/renderer/dom/DomRenderer.ts:39-98,168-266）。
- RenderService 维护 paused/fullRefresh/redrawOnly/selectionState，并为渲染器提供 onRequestRedraw 回接（RenderService.ts:38-60,255-270）。
- WebGL addon：webgl2 + GlyphRenderer/RectangleRenderer 分层，TextureAtlas 按 fg/bg/扩展属性栅格化字形，支持上下文丢失恢复（addons/addon-webgl/src/WebglRenderer.ts:35,97-161；TextureAtlas.ts:57,306,471）。
- 尺寸区分 css 与 device 两套，DPR 变化触发整屏刷新（shared/Types.ts:21-33；RenderService.ts:90）。

## 5. 布局
- open() 建 `.terminal` > `.xterm-viewport`（滚动条）+ `.xterm-screen` > `.xterm-helpers`（textarea/测量元素）（src/browser/CoreBrowserTerminal.ts:438-505）。
- `CharSizeService` 用 "W"×32 的 TextMetrics 测量，失败退回 DOM span；尺寸变化触发 onCharSizeChange（services/CharSizeService.ts:11-49,76-90）。
- Viewport 移植 VS Code 的 SmoothScrollableElement：AUTO 竖滚动条、隐藏横条、可选箭头、平滑滚动时长（src/browser/Viewport.ts:17,37-63）。
- resize 先 flush 未处理写入，避免旧数据按新尺寸解析；行列有最小值钳制（CoreTerminal.ts:187-196）。
- 对外暴露 css/device 的 canvas/cell/char 尺寸（CoreBrowserTerminal.ts:151-167）。

## 6. 文本
- print 逐 codepoint：软连字符忽略、ASCII 字符集替换、Unicode 宽度 + shouldJoin、宽字符回退、DECAWM 自动换行（src/common/InputHandler.ts:517-600）。
- 宽度由 UnicodeService 活动 provider 提供（默认 UnicodeV6），另有 unicode11 / unicode-graphemes addon（services/UnicodeService.ts:63-68；README）。
- 解析缓冲固定 4K uint32，超长输入分块；字符串与 UTF-8 各有解码器（InputHandler.ts:100,462-500）。
- 组合字符/emoji 存 BufferLine._combined 稀疏缓存；整行文本有字符串缓存（BufferLine.ts:59-72）。
- 解析器为 VT500 风格状态表（Uint16Array），状态含 GROUND/ESCAPE/CSI/OSC/DCS/APC（parser/EscapeSequenceParser.ts:47-57,113-201）。

## 7. 输入与无障碍
- 隐藏 textarea 捕获键盘/粘贴/组合输入，keydown 走捕获阶段；IME 由 CompositionHelper 处理（CoreBrowserTerminal.ts:415-430,490-505）。
- KeyboardService 优先 Win32 input mode，其次 kitty keyboard 协议，否则 legacy evaluateKeyboardEvent（含 applicationCursorKeys）（services/KeyboardService.ts:14,38-56）。
- 输出侧 onData/onBinary/onKey/onBell；鼠标协议编码由 MouseService 负责【文件级，未细读】。
- 无障碍：screenReaderMode 可选；aria-live=assertive 的 live region，最多播报 20 行，超出提示 tooMuchOutput（AccessibilityManager.ts:18,83-87,142-163）。
- 可访问树按行给 role=listitem/aria-posinset，并提供上下边界聚焦元素（AccessibilityManager.ts:190-260）。
- 选项 minimumContrastRatio + 对比度缓存用于可读性（ThemeService.ts:33-68；README）。

## 8. 主题 / 材质 / 视觉
- ThemeService 维护 foreground/background/cursor/cursorAccent、选区前景/背景（透明 + 与背景混合的不透明版）、滚动条滑块三态、overviewRulerBorder、16 个 ANSI（services/ThemeService.ts:51-68）。
- 派生色用 Color 工具 blend/opacity，另有 contrastCache/halfContrastCache（ThemeService.ts:88-94）。
- DOM 渲染器以 CSS 变量/类名消费主题，主题变更触发整屏刷新（DomRenderer.ts:168-266；RenderService.ts:131）。
- 【推演】无独立材质/阴影体系；视觉全部为字符格子 + 字体 + 颜色 + 光标/选区。

## 9. 动画
- 光标闪烁：CSS 动画 + JS 空闲计时器，空闲后加 xterm-cursor-blink-idle 类停止（DomRenderer.ts:664-719）。
- 平滑滚动：Viewport 构造 SmoothScrollableElement 并传入 smoothScrollDuration 与 rAF 调度；滚动同步用 _queuedAnimationFrame 合并（Viewport.ts:20-25,37-63）。
- 文本闪烁有独立状态管理（renderer/shared/TextBlinkStateManager.ts）【文件级，未细读】。
- DEC 2026 synchronized output 把短窗口内刷新合并为一帧，防撕裂（InputHandler.ts:2036,2285；RenderService.ts:344+）。

## 10. 独特能力（与原生 UI 相关）
- 浏览器/Node 双端同一公共 API，headless 复用同一解析与 buffer。
- 可插拔渲染后端：IRenderer 抽象，DOM 保底、WebGL2 加速。
- 运行时可注册 CSI/ESC/DCS/OSC/APC 处理器（CoreTerminal.ts:252-280）。
- 自带平滑滚动条与 overview ruler（Viewport.ts；decorations/OverviewRulerRenderer.ts:36）。
- 屏幕阅读器模式 + 逐行可访问树 + 最小对比度。
- 零运行时依赖。

## 11. 对 Apex 的缺口与启示
- 数据模型：定长 Uint32Array cell + 循环行链表 + 稀疏组合字符缓存；Apex 终端控件可直接借用。
- 失效：必须实现“脏行 min/max + rAF 合并”，否则每字符重绘整屏。
- 渲染抽象：定义等价 IRenderer（dimensions/renderRows/resize/dpr），DOM 与 GPU 后端可切换。
- 字形缓存：图集 key 至少含 (码点, 前景, 背景, 扩展属性)；Apex 文本栈需对齐该粒度。
- 输入法：隐藏 textarea + 组合视图跟随光标是浏览器侧最稳方案；Apex 原生窗口需等价 IME 桥。
- 可验收：256 色/真彩、宽字符折行、脏行渲染、平滑滚动条、屏幕阅读器播报、DEC 2026 合帧。

## 12. 证据与已读文件
根：/Users/nianjiu/Worksapce/apex/rea/xterm
- README.md
- package.json
- AGENTS.md
- src/common/CoreTerminal.ts
- src/common/buffer/Buffer.ts
- src/common/buffer/BufferLine.ts
- src/common/InputHandler.ts
- src/common/parser/EscapeSequenceParser.ts
- src/common/input/WriteBuffer.ts
- src/browser/CoreBrowserTerminal.ts
- src/browser/services/RenderService.ts
- src/browser/renderer/dom/DomRenderer.ts

---

# 41. CodeMirror 5

## 0. 快照
- 版本 5.65.21；语言 JavaScript（ES modules，rollup + buble 打包 UMD，rollup.config.js）
- 源文件 301 个 JS：src 67 个 / 10,374 行；mode 156 个（121 目录）；addon 57 个；theme 65 个 CSS；git 跟踪 582 文件
- 顶层目录 addon/ bin/ demo/ doc/ keymap/ lib/ mode/ src/ test/ theme/；lib/ 仅有 codemirror.css，codemirror.js 需构建产物
- 定位：浏览器 DOM 上的通用代码编辑器；README 自述 "versatile text editor implemented in JavaScript for the browser"，并明确 CM6 更移动友好、更可访问
- 深度 C：模块级，未逐文件；精读核心 12 件，其余为片段抽查（§12）

## 1. 定位与架构
- 入口 src/codemirror.js → src/edit/main.js；main.js 把 Doc.prototype 方法代理到 CodeMirror.prototype（排除 iter/insert/remove/copy/getEditor/constructor），并注册 inputStyles（src/edit/main.js:20-32）
- 分层：edit（实例/命令/DOM 事件）、model（Doc 树/Selection/marks/history）、line（行对象与增量高亮）、display（视口视图/测量/滚动）、input（textarea 或 contenteditable）、measurement、util
- Doc 与 Display 分离，构造时 `new inputStyles[inputStyle](this)` 与 `new Display(...)` 解耦输入后端和视图（src/edit/CodeMirror.js:39-42）
- 模式系统：defineMode/defineMIME/getMode，mode.token(stream,state) 逐行推进，overlay 可叠加（src/modes.js:9-59）
- 渲染直接操作 DOM，无虚拟 DOM；视觉契约全在 CSS 类（lib/codemirror.css）

## 2. 核心数据结构
- Doc 本身是 B 树根，原型继承 BranchChunk；>50 行叶拆成 25 行块、>10 子节点分裂、<25 行塌缩为单叶（src/model/chunk.js:5-16, 92-100, 107-154）
- 树节点缓存 size/height，支持行号↔行对象↔像素高度双向查找（src/model/chunk.js:63-74）
- Line {text, markedSpans, height}，另缓存 styles/styleClasses/stateAfter/order/widgets/gutterMarkers（src/line/line_data.js:16-24; src/model/Doc.js:249-263）
- Pos {line, ch, sticky} 为不可变坐标；Selection 不可变，含升序 ranges[] 与 primIndex；Range {anchor, head}（src/line/pos.js:4-9; src/model/selection.js:4-60）
- 标记：Line.markedSpans 记录 markText/bookmark/widget；collapsed span 把多条逻辑行合并为一个 LineView（src/line/line_data.js:326-338）
- 高亮缓存 line.styles = [modeGen, end, style, ...]，以模式代际号整体失效（src/line/highlight.js:59-66）

## 3. 帧循环与失效模型
- 无 rAF 主循环；同步 Operation 批处理：startOperation 建 curOp，endOperation 按 R1→W1→R2→W2→finish 五段执行（src/display/operations.js:23-69）
- curOp 即失效位集合：viewChanged/forceUpdate/scrollTop/updateMaxLine/selectionChanged/updateInput（src/display/operations.js:24-41）
- R1 判定 mustUpdate 并快照 DisplayUpdate，W1 才调 updateDisplayIfNeeded，读写交错以压低 layout thrash（src/display/operations.js:71-86）
- 行级四类失效 text/gutter/class/widget 存入 lineView.changes；跨行变更走 regChange 维护 display.view 切片（src/display/view_tracking.js:13-89）
- 异步高亮 worker：setTimeout + workTime=100ms 预算，超时以 workDelay=100ms 续跑，单轮最多处理到 viewTo+500 行（src/display/highlight_worker.js:10-55）
- 高亮前沿 highlightFrontier/modeFrontier + stateAfter 复用；retreatFrontier 从变更行回退重算（src/line/highlight.js:122-137, 269-284）

## 4. 渲染管线
- 视口由 scrollTop 经 heightAtLine 求得，上下加 viewportMargin=10 行；小范围移动 <20 行不重算边界（src/display/update_display.js:115-122; src/edit/options.js:156）
- 无变化且无脏行时提前返回：visible 已覆盖且 countDirtyView()==0（src/display/update_display.js:101-106）
- patchDisplay 对齐 display.view 与 .CodeMirror-code 子节点：缺则 buildLineElement，脏则按 changes 局部更新，多余节点移除（src/display/update_display.js:214-254）
- 行 DOM：pre.CodeMirror-line > span > 文本节点/样式 span；整块行区用 mover.style.top=viewOffset 对齐滚动（src/line/line_data.js:63-72; src/display/update_display.js:128-131）
- 每次更新清空 cursorDiv/selectionDiv 后重绘；脏行 >4 先把 lineDiv 设为 display:none 提速（src/display/update_display.js:140-151）
- 新行构建顺序 buildLineContent → classes → gutter → widgets（src/display/update_line.js:137-147）

## 5. 布局
- 原生滚动容器 .CodeMirror-scroll + sizer 撑全高 + relative mover 承载视口行；文档高度用 heightForcer/sizer.minHeight 伪造（src/display/Display.js:31-50）
- 行高懒测量：首绘后 getBoundingClientRect 实测回写 Line.height，差异 >0.005px 才更新，并补偿滚动漂移（src/display/update_lines.js:9-45）
- 测量缓存 cachedCharWidth/cachedTextHeight/cachedPaddingH，隐藏 measure 节点取基准（src/display/Display.js:27,92; src/measurement/position_measurement.js:588,608）
- 换行：lineWrapping 用 getClientRects 记录分段高度；空格替换为 NBSP 防止尾随空格塌缩（src/measurement/position_measurement.js:37-58; src/line/line_data.js:195-208）
- 非换行时跟踪 maxLine/maxLineLength 稳定横向滚动条（src/display/Display.js:94-98; src/display/operations.js:94-103）
- gutter 宽度变化触发 resetView + 重新 getDimensions（src/display/update_display.js:108-111）

## 6. 文本
- 行文本为 JS string；lineSeparator 可指定，否则 splitLinesAuto 自动识别（src/model/Doc.js:418-422）
- 索引↔坐标：posFromIndex/indexFromPos 遍历行树累加行宽+分隔符（src/model/Doc.js:348-367）
- 编辑入口 makeChange：beforeChange 可 cancel/改写 → 只读 span 自动拆分 → 写 history → 传播 linked docs → 登记视图失效（src/model/changes.js:23-87）
- 增量高亮：getContextBefore 从最近 stateAfter 或最小缩进行重放；行长 >maxHighlightLength=10000 只推进状态不产样式（src/line/highlight.js:106-137, 252-267; src/edit/options.js:157）
- token 守卫：mode.token 连续 10 次不推进即抛 "failed to advance stream"（src/line/highlight.js:160-167）
- 折叠：collapsed marked spans 经 visualLine 把多逻辑行变一个可视行，gutter/measure 按 rest[] 逐行处理（src/line/line_data.js:326-349）

## 7. 输入与无障碍
- 双输入后端：inputStyle 默认桌面 textarea、移动 contenteditable，运行中不可切换（src/edit/options.js:77-79; src/edit/main.js:32）
- 统一输入语义 applyTextInput：多选区粘贴、overwrite、删除、electricChars 缩进、ensureCursorVisible（src/input/input.js:23-69）
- IME：compositionstart/update/end 跟踪；contenteditable 路径用 readFromDOMSoon 回读并合并 DOM 变更（src/input/ContentEditableInput.js:56-70）
- 键位：state.keyMaps → extraKeys → options.keyMap 链式查找；多键序列 50ms 超时（src/edit/key_events.js:34-57）
- 无障碍薄：无 ARIA 网格/tree 语义，仅 aria-label(screenReaderLabel)、gutter aria-hidden、特殊字符 aria-label；补全 addon 额外加 aria-activedescendant（src/edit/options.js:136-138; src/display/update_line.js:107; addon/hint/show-hint.js:277-279）
- 真实 DOM 选区是屏幕阅读器主通道；TextareaInput 用隐藏 textarea 的选区同步输入（src/input/TextareaInput.js:118-129）

## 8. 主题 / 材质 / 视觉
- 核心 CSS 类契约：.CodeMirror / -scroll / -sizer / -lines / -line / -cursor / -selected / -gutters（lib/codemirror.css:3-120）
- token → class：mode 样式串按空白转 cm-<token>，主题用 .cm-s-<name> .cm-keyword 等覆盖（src/line/line_data.js:50-56; lib/codemirror.css:104-160）
- 65 个纯 CSS 主题，无 JS 主题对象；default 主题内置（theme/; lib/codemirror.css:104）
- 视觉层：光标=1px border div，选区=绝对定位 div 片段而非原生高亮，支持 fat cursor（src/display/selection.js:37-60; lib/codemirror.css:46-60）
- 行级视觉钩子：bgClass/textClass/wrapClass/gutterClass 与模式 line-* 类；行背景是独立 div（src/display/update_line.js:34-102）
- 无材质：核心无 canvas/WebGL（src 内 grep 为 0），绘制全部交给浏览器排版

## 9. 动画
- 无通用动画/补间系统；光标闪烁由 setInterval 切换 cursorDiv.visibility，间隔 cursorBlinkRate（src/display/selection.js:159-172）
- 交互动效只能靠主题 CSS transition；核心不写动画属性（lib/codemirror.css）
- 延迟调度器 Delayed：单 setTimeout 持有最早截止时间，可重设（src/util/misc.js:31-55）
- 核心无 requestAnimationFrame；仅 addon/hint 用 rAF 做去抖（addon/hint/show-hint.js:70,127）

## 10. 独特能力（与原生 UI 相关）
- 虚拟化行渲染：只维持 viewFrom..viewTo 的 LineView 与 DOM，可打开超大文件（§4）
- 单 Doc 多视图：linkedDoc 共享历史/标记，可拆分子视图（src/model/Doc.js:382-412）
- 多光标/多选区：ranges 升序、selectionsMayTouch、多选区粘贴（src/model/selection.js:54-83; src/input/input.js:30-42）
- 行内/行间 widget、bookmark、collapsed range（代码折叠基础）（src/model/Doc.js:294-309; src/line/line_data.js:232-246）
- 可插拔 mode + overlay 叠加 + 后台增量高亮（src/modes.js; src/line/highlight.js:73-101）
- bidi/RTL：getOrder 分段、sticky Pos、双光标（src/util/bidi.js; src/display/selection.js:37-52）

## 11. 对 Apex 的缺口与启示
以下为从 CM5 反推的编辑器能力项，Apex 现状本次未核查【推演】。
- 视口化文本渲染：viewFrom/viewTo、行缓存、脏行计数三项可验收
- 调度：显式一帧一绘，操作内 R/W 分离，禁止逐行触发 layout
- 失效按行四类传播（text/gutter/class/widget），拒绝全量重绘
- 行高先估后测、实测回写并补偿滚动漂移；主题用 token 类契约映射设计 token
- 不可变 Pos/Selection + 多选区 + 历史 rebase，支撑协同与撤销
- 输入与无障碍：IME 组合期/读回、键位序列超时、真正的 ARIA 语义（CM5 仅 aria-label）

## 12. 证据与已读文件
- rea/codemirror5/package.json
- rea/codemirror5/README.md
- src/edit/main.js
- src/model/Doc.js
- src/model/chunk.js
- src/model/changes.js
- src/display/operations.js
- src/display/update_display.js
- src/display/update_line.js
- src/display/view_tracking.js
- src/line/line_data.js
- src/line/highlight.js
另对 Display/selection/input/measurement/modes/options/keymap/CSS 做了片段抽查，锚点见各节。

---

# 42. ProseMirror

## 0. 快照
- 版本：元仓 0.0.0/private，npm workspaces="*"；子包独立版本 model 1.25.4、state 1.4.4、transform 1.12.0、view 1.41.7、commands 1.7.1、history 1.5.0（package.json:3,27-30；各子包 package.json）。
- 语言：TypeScript（strict，target es6/module es2020）；另有 3 个包级 CSS（view/menu/gapcursor）与 demo CSS（tsconfig.json:8-10）。
- 规模：65 个 src TS、18,233 行；含测试共 110 个 TS（find 统计）。
- 顶层：model/state/transform/view/commands/keymap/history/collab/inputrules/menu/markdown/schema-basic/schema-list/gapcursor/dropcursor/changeset/search/demo/bin/assets；search/src 为空（仅 .rea_ok）。
- README 自述为“issue tracker + 检出脚本”，但本快照含全部模块源码（README.md:9-13；无 .gitmodules）。

## 1. 定位与架构
- 基于 contentEditable 的富语义文档编辑器，支持协同编辑与自定义 schema（README.md:5-7）。
- 依赖分层：model（schema/doc/DOM 解析序列化）→ transform（Step/Mapping）→ state（EditorState/Transaction/Selection/Plugin）→ view（DOM 视图与输入）；commands/keymap/history/collab/menu 为上层插件（各 package.json dependencies）。
- 模块解耦：model 仅依赖 orderedmap；transform 仅依赖 model；state/view 依赖前三者（同上）。
- 真源是 state.doc，DOM 只是投影；view 负责双向同步与事件翻译（view/index.ts:153-233）。
- 【推演】文档内核与浏览器渲染解耦，但渲染实现仍强绑定 DOM/contentEditable，无法直接移植到原生渲染。

## 2. 核心数据结构
- Node/Fragment：持久化不可变树；nodeSize 叶子=1、非叶=2+content.size；Fragment 为 readonly Node[]+size，append 合并相邻同标记文本（model/src/node.ts:11-53；fragment.ts:10-17,73）。
- Schema：NodeType/MarkType 单例；content 表达式编译为 ContentMatch，marks 白名单为 markSet，必须有 text 类型（schema.ts:60-121,236-245,596-621）。
- 位置：整数索引；ResolvedPos 提供 depth/node/start/before；Slice 携带 openStart/openEnd（resolvedpos.ts:12；replace.ts）。
- EditorState：doc/selection/storedMarks/scrollToSelection 四个内建字段 + 插件 state field（state.ts:21-41,90-105）。
- Transaction：Transform 子类，追加懒映射 selection、storedMarks、meta、time（transaction.ts:42-77）；Step 提供 apply/getMap/invert/map/merge/JSON 注册（step.ts:16-66）。
- 装饰：Decoration（widget/inline/node）与 DecorationSet（create/map/add/remove）独立于文档（decoration.ts:108-132,141,207,229,286-301）。

## 3. 帧循环与失效模型
- 无自建帧循环：view/src 未发现 requestAnimationFrame；dispatch→updateState 同步更新（index.ts:153,510-514）。
- 反向输入：MutationObserver 回调内同步 flush；IE11/Safari 特例经 flushSoon 以 20ms 兜底（domobserver.ts:52-72,83-86）。
- 失效分级：ViewDesc.dirty=NOT_DIRTY/CHILD_DIRTY/CONTENT_DIRTY/NODE_DIRTY；matchesNode 比较 dirty、node.eq 与内外装饰（viewdesc.ts:132,754-757）。
- 触发条件：doc 不匹配或 selection 变化才更新 DOM，否则只更新插件/滚动（index.ts:178-233）。
- 滚动锚定：更新前 storeScrollPos、必要时 reset，防止 DOM 重写跳屏（index.ts:182,226-232；domcoords.ts:73,105）。
- 【推演】无独立渲染调度与时间片，长文档的 DOM diff 成本直接落在输入事件路径。

## 4. 渲染管线
- 初始/重建：docViewDesc 建 NodeViewDesc 树；NodeViewDesc.create 优先自定义 nodeViews，否则 schema toDOM + DOMSerializer.renderSpec（viewdesc.ts:690-723,906-912）。
- 增量：matchesNode → update → updateInner → updateChildren（viewdesc.ts:856-869）。
- 子节点复用：从尾部 preMatch，最多前探 5 个候选；失败则 updateNextNode/recreateWrapper/addNode（viewdesc.ts:1242-1325,1409-1448）。
- 标记渲染为嵌套 MarkViewDesc，syncToMarks 复用/增删包裹层（viewdesc.ts:1200-1238）。
- iterDeco 按装饰边界切分文本并插入 widget；renderDescs 只对 DOM 子节点做增删对齐，不重建已匹配节点（viewdesc.ts:1039,1458-1529）。
- composing 时 protectLocalComposition 把组合节点移入 CompositionViewDesc，更新不覆盖（viewdesc.ts:815-852）。

## 5. 布局
- 无布局引擎：换行/尺寸/对齐全交给 CSS；要求 white-space:pre-wrap，否则告警并启用 Gecko hack（domobserver.ts:308-316；view/style/prosemirror.css:5-12）。
- 坐标→位置：posAtCoords 用 caretRangeFromPoint/元素矩形；位置→矩形：coordsAtPos 用 Range.getClientRects（domcoords.ts:275,348）。
- 文本块边界：endOfTextblock 用 Range 矩形探测（domcoords.ts:509）。
- 滚动：scrollRectIntoView 按 scrollThreshold/scrollMargin 计算（domcoords.ts:32-51；index.ts:792-799）。
- DOM↔位置：domAtPos/posAtDOM 经 ViewDesc.localPosFromDOM/domFromPos，支持 border 与 bias（viewdesc.ts:211-256,308-339）。

## 6. 文本
- 文本是唯一内联叶子，按字符数计长；块节点前后各占 1 个位置 token（node.ts:45-53）。
- textBetween 支持 blockSeparator/leafText，选区文本与剪贴板共用（node.ts:104-107；fragment.ts:54-70）。
- whitespace 二态 pre/normal，code 默认 pre；解析阶段折叠或保留空白（schema.ts:124-126,414-423）。
- IME：InputState 记录 compositionNode/ID；protectLocalComposition 保留组合期 DOM 文本（input.ts:19-44；viewdesc.ts:815-852）。
- beforeinput 仅处理 Chrome Android 退格兼容，不是主输入路径（input.ts:806-830）。
- 【推演】无自有 shaping/bidi/断行算法，跨平台文本一致性依赖浏览器。

## 7. 输入与无障碍
- 主链：DOM 事件 → handleDOMEvents/handleKeyDown → captureKeyDown（退格/删除/Enter 等）→ keymap → 浏览器默认（input.ts:106-136；capturekeys.ts:322；keymap.ts:1-63）。
- DOM 变更回读：readDOMChange 截取变更范围，用 DOMParser 按 schema 重解析成 Slice 再提交事务（domchange.ts:12-66,81）。
- 选区双向同步：selectionFromDOM/selectionToDOM/syncNodeSelection；SelectionBookmark 供历史与协同恢复（view/selection.ts:9,55,166；state/selection.ts:9）。
- 剪贴板：serializeForClipboard/parseFromClipboard + transformPasted* 钩子，HTML/纯文本双通道（index.ts:439-456,663-723；clipboard.ts:5,43）。
- 无障碍：view/src 未见 aria/role，仅 contenteditable 与默认 translate="no"（index.ts:519,532）；屏幕阅读器行为「未验证」。
- gapcursor 用自定义 Selection 表达块间隙光标（gapcursor/src/gapcursor.ts:7-50）。

## 8. 主题 / 材质 / 视觉
- 无主题系统/token；视觉 = toDOM 产出标签 + 宿主 CSS（viewdesc.ts:704-707）。
- 内置 CSS 仅编辑器必需样式与状态类：ProseMirror、focused、selectednode、hideselection、separator（view/style/prosemirror.css）。
- menu/gapcursor 各自附带 CSS（menu/style/menu.css 3.2KB；gapcursor/style/gapcursor.css 450B）。
- 可编程视觉层：Decoration（class/style/data-*、widget、node 包裹）+ nodeViews 自定义渲染（decoration.ts:141-230；viewdesc.ts:690-723）。
- 无材质/GPU/阴影/暗色模式（源码未发现）。

## 9. 动画
- 无动画系统：无 tween/spring/CSS transition 注入，也无 rAF 驱动（view/src grep 未命中 requestAnimationFrame）。
- 更新即时写 DOM；仅滚动做阈值/边距同步滚动（domcoords.ts:32）。
- 选区/装饰以 class/属性切换呈现，可由宿主 CSS 自行过渡（viewdesc.ts:885-899）。
- dropcursor 只定位一个绝对/固定线元素，无时间线动画（dropcursor/src/dropcursor.ts:57-90）。
- 【推演】协作光标平滑、滚动惯性等需上层自建。

## 10. 独特能力（与原生 UI 相关）
- Schema 内容表达式 + createChecked：构造/插入即校验结构（schema.ts:160-201）。
- Step 可逆 + Mapping：undo、rebase、协同共用一套位置变换（step.ts:30-35；map.ts:231；history.ts:24-83；collab.ts:14）。
- 不可变文档树结构共享：新旧 state 共存，支持快照/时间旅行（node.ts:11-20）。
- DOM 投影尾部 preMatch 复用 + IME 组合保护（viewdesc.ts:1409-1448,815-852）。
- 装饰/widget 可插入不进入文档的 UI（协作光标、搜索高亮）；插件可注册 state field、filter/append transaction、view、props（decoration.ts:141-230；plugin.ts:7-60,71）。
- 选择支持 Text/Node/All/Gap 与多 range；剪贴板 HTML 往返且 parser/serializer 可插拔（state/selection.ts:9,229,325,399；clipboard.ts:5,43；gapcursor.ts:7）。

## 11. 对 Apex 的缺口与启示
- 模型缺口：Apex editor 是 Rope+ChangeSet 行/字节模型，无统一富文档 schema；GAP 文档判定需新增 document crate 而非在 Rope 上叠（docs/GAP-ANALYSIS.md:319-344,649）。
- 缺口：可校验的内容表达式（NodeSpec content），Apex 未发现等价物。
- 缺口：结构化 Step 的可逆 JSON 协议 + rebase；Apex ChangeSet 有映射但无 step/协同层（crates/apex-editor/src/{changeset,state}.rs）。
- 缺口：DOM/场景树“投影 desc 树”的失效分级与尾部复用；Apex 需在 scene/layout 层重建等价机制。
- 启示：保留不可变 state+事务与装饰层；IME 组合期需局部节点保护（Apex 有 ImeComposition，保护逻辑「未验证」）。
- 可验收：非法插入被 schema 拒绝；undo 后位置精确；本地未确认 step 可 rebase；组合输入不丢字；装饰可 map 过编辑。

## 12. 证据与已读文件
- 根：README.md、package.json、tsconfig.json。
- model/src：schema.ts、node.ts、fragment.ts（另 resolvedpos.ts 仅符号级）。
- state/src：state.ts、transaction.ts、selection.ts、plugin.ts。
- transform/src：transform.ts、step.ts、map.ts（符号级）。
- view/src：index.ts、viewdesc.ts、domobserver.ts、domchange.ts、input.ts、decoration.ts、selection.ts、domcoords.ts；view/style/prosemirror.css。
- 上层与对照：keymap.ts、history.ts、collab.ts、gapcursor.ts、dropcursor.ts、schema-basic.ts、commands.ts、markdown/src/{from_markdown,to_markdown}.ts；docs/GAP-ANALYSIS.md、crates/apex-editor/src/{lib,state,changeset,decoration}.rs。

---

# 43. KaTeX
## 0. 快照
- 版本 0.19.1（`package.json:3`），npm 包名 `katex`，MIT；描述“Fast math typesetting for the web”。
- 语言 TypeScript + 3 个生成式 JS 数据文件；`src/` 下 94 个 TS/JS 文件约 2.02 万行（含 `fontMetricsData.js` 2,077 行），入口 `katex.ts` 250 行。
- 顶层：`src/ contrib/ fonts/ test/ docs/ website/ static/ types/` + webpack/rollup 配置；`src/functions/` 47 个函数定义，`src/environments/` 仅 array、cd。
- 运行时依赖仅 `commander` 用于 CLI（`package.json:197-199`）；浏览器端无依赖，产物为 `dist/katex.js|mjs` + CSS + 60 个字体文件。
- 深度级别 C：模块级，未逐文件；未运行测试（`test/` 409 个文件、另有截图对比套件）。

## 1. 定位与架构
- 定位：同步排版 TeX 数学的渲染库，主打速度、印刷质量、自包含与 SSR（README）。
- 单向前端管线：字符串 → `Lexer` 令牌 → `MacroExpander` 宏展开 → `Parser` 产出 `AnyParseNode[]` → `buildTree` → HTML 树 + MathML 树 → `toNode()`/`toMarkup()`（`katex.ts:114-133`, `src/buildTree.ts:34-54`）。
- TeX 器官隐喻：`MacroExpander`（gullet）持有 Lexer，Parser 用 `fetch()` 取已展开令牌，支持任意起点回溯（`src/Parser.ts:56-105`）。
- 三张注册表：`_functions`、`_htmlGroupBuilders`、`_mathmlGroupBuilders`，`defineFunction` 一次注册解析器与双端构建器（`src/defineFunction.ts:148-190`）。
- 默认同时输出 HTML+MathML，`Settings.output` 可切 html/mathml/htmlAndMathml（`src/buildTree.ts:38-52`）。

## 2. 核心数据结构
- `Token { text, loc }`；`SourceLocation` 引用 lexer.input 与起止偏移，错误可回指原文（`src/Token.ts:18-24`）。
- 解析树是 `type` 判别联合 `AnyParseNode`，所有节点含 `mode` 与可选 `loc`（`src/types/nodes.ts:13-68`）；如 `array` 节点存 `body: AnyParseNode[][]`、`rowGaps`、`hLinesBeforeRow`（`src/types/nodes.ts:100-115`）。
- 原子类：bin/close/inner/open/punct/rel；非原子：mathord/textord/op-token/accent-token/spacing（`src/atoms.ts:9-25`）。
- `Style` 固定 8 种（D/Dc/T/Tc/S/Sc/SS/SSc），持 size 0..3 + cramped，提供 sup/sub/fracNum/fracDen/cramp/text 转移表（`src/Style.ts:13-105`）。
- `Options` 以 `having*/with*` 返回新实例，携带 style/size/color/font/strict/maxSize 与惰性 fontMetrics（`src/Options.ts:58-110`）。
- `Namespace` 用 undefStack 实现宏分组作用域（`src/Namespace.ts`）；MacroExpander 用反向 token 栈，`maxExpand` 防死循环（`src/MacroExpander.ts:18-39,249-257`）。

## 3. 帧循环与失效模型
- 无帧循环、无脏标记、无增量更新：`render()` 同步完成，先清空 `baseNode.textContent` 再 append（`katex.ts:44-56`）；README 明确“同步渲染、无需 reflow”。
- 每次调用新建 Settings/Parser/Options 与整棵树；输入变化只能整体重渲。【推演】集成方需自行缓存 parseTree 或输出串。
- 全局缓存仅字符度量：`metricMap`、`fontMetricsBySizeIndex` 与 `setFontMetrics`（`src/fontMetrics.ts:184-201`）。
- 跨调用泄漏靠删宏：parseTree 前后删除 `\df@tag`、`\current@color`、`\color`（`src/parseTree.ts:16-27`）。
- 构建期有原地变换：`tryCombineChars` 合并相邻 SymbolNode 并改写 text/height/depth/italic（`src/buildCommon.ts:296-316`），非响应式失效。

## 4. 渲染管线
- `buildTree` 生成 `span.katex`，默认先 MathML 后 HTML，display 模式外包 `span.katex-display`（`src/buildTree.ts:20-54`）。
- `buildExpression` 逐节点 `buildGroup` 查表分派；做二分符消歧（mbin 依左右邻降为 mord）、原子间距、按 mrel/mbin/allowbreak 切不可断块（`src/buildHTML.ts:63-140,259-318`）。
- 每块插 `.katex-strut` 撑出 height+depth 以锁定基线（`src/buildHTML.ts:300-318`）；最终 `span.katex-html` 标 `aria-hidden="true"`（`src/buildHTML.ts:398`）。
- MathML 输出 `math > semantics > (mrow|mtable, annotation encoding="application/x-tex")`，display 时 `display="block"`（`src/buildMathML.ts:283-318`）。
- 两套节点均实现 `toNode()`/`toMarkup()`；SymbolNode 用 `margin-right` 表达 italic correction，非拉丁字符加 script fallback class（`src/domTree.ts:370-470`）。

## 5. 布局
- TeX 字体参数表 `sigmasAndXis`（num1/denom1/axisHeight/rule thickness 等）按 3 个字号档取值（`src/fontMetrics.ts:41-90`）。
- 字符度量由 `make metrics` 生成，含 height/depth/italic/skew/width；text 模式缺字回退到 'M' 的度量（`src/fontMetrics.ts:201-239`）。
- 垂直堆叠统一走 `makeVList`：pstrut + vlist/vlist-r/vlist-t 表格技巧，按 top/bottom/shift/firstBaseline 算 depth 并写 top 偏移（`src/buildCommon.ts:552-640`）。
- 分数按 TeXbook 规则 15：numShift=num1、denomShift=denom1、清距取 ruleSpacing 的 3/7 倍（`src/functions/genfrac.ts:37-79`）。
- 上下标用 supDrop/subDrop/sup1/sup2/sub1/sub2 + 最小间距，再 makeVList 叠放（`src/functions/supsub.ts:88-181`）。
- 水平间距用 mu（1em/18，`src/styles/katex.scss:15`）与 atom×atom 间距表（`src/spacingData.ts:20-70`）；尺寸换算覆盖 pt/mm/cm/in/bp/pc/px 与 em/ex/mu（`src/units.ts:9-80`）。
- 字号 11 档（\tiny…\HUGE），script/scriptscript 自动降档（`src/Options.ts:13-36`）。

## 6. 文本
- Lexer 一条大正则处理空白、控制词/控制符、组合重音、`\verb`、代理对（`src/Lexer.ts:33-63`）；`%` 注释与 `~` active 走 catcode（`src/Lexer.ts:76-82`）。
- Parser 维护 math/text 双模式并在 `\text` 等环境切换（`src/Parser.ts:97-100`）；`\text/\textrm/\textbf/\textit/\emph` 映射到字体族/字重/字形（`src/functions/text.ts:11-60`）。
- 相邻 SymbolNode 合并成单文本节点减少 DOM（`src/buildCommon.ts:296`）；连字与 `symbols.replace` 在 MathML 构建时按字体条件替换（`src/buildMathML.ts:30-45`）。
- 非拉丁脚本按 Unicode 区间打 `cjk_fallback/hangul_fallback/brahmic_fallback` 类以选字体（`src/domTree.ts:405-420`）。

## 7. 输入与无障碍
- 公共 API 只接受字符串、输出 DOM 或字符串：`render`、`renderToString`、`__parse`、`__renderToDomTree` 等（`katex.ts:144-210`）；无光标、无编辑态。
- `throwOnError:false` 时错误渲染为红色 `span.katex-error`，title 为错误信息（`katex.ts:95-112`）；ParseError 带 position/length 并在消息中用下划线标出片段（`src/ParseError.ts`）。
- auto-render 扫描 DOM 文本节点、合并相邻文本、按分隔符切分后逐个 `render`，支持 ignoredTags/ignoredClasses/errorCallback（`contrib/auto-render/auto-render.ts:5-100`）。
- 无障碍双轨：视觉用 HTML，语义用 MathML；CSS 将 `.katex-mathml` 视觉隐藏但留给读屏（`src/styles/katex.scss:48-60`），HTML 侧 aria-hidden（`src/buildHTML.ts:398`）。
- `render-a11y-string` 把公式转口语串，如 \frac{1}{2} → “start fraction, 1, divided by, 2, end fraction”（`contrib/render-a11y-string/render-a11y-string.ts:1-15`）。
- copy-tex 拦截 copy：选区若落在公式内则扩到整条公式，text/plain 回写 TeX，text/html 保留结构（`contrib/copy-tex/copy-tex.ts:6-60`）。

## 8. 主题 / 材质 / 视觉
- 无运行时主题系统；视觉由 `katex.scss` + 每节点内联样式决定。根 `.katex` 为 `font: normal 1.21em KaTeX_Main, math, Times New Roman, serif`（`src/styles/katex.scss:22-25`）。
- 布局原语靠 CSS：`.katex-base` inline-block + nowrap + width:min-content；`.katex-display` 块级居中、margin 1em 0（`src/styles/katex.scss:62-75,644-660`）。
- 公式颜色走 `\color` 写入 Options，再落到 span.style（`src/domTree.ts` initNode）；字体族由 builder 查 fontMap 决定（`src/buildCommon.ts:697-710`）。
- 字体资产 60 个（Main/Math/AMS/Caligraphic/Fraktur/SansSerif/Script/Size1-4/Typewriter，各 woff2/woff/ttf）；含高对比度与 Chrome \vec 位移的 CSS 修补（`src/styles/katex.scss:28-43`）。

## 9. 动画
- 无动画、无过渡、无 requestAnimationFrame（全仓 grep 0 命中）；仅 SVG stretchy 与静态盒模型。
- 交互增强全在 contrib：copy 事件与 auto-render 一次性扫描；库本体不监听输入事件。
- 动态变形动画需宿主在两次静态输出间自行插值。【推演】

## 10. 独特能力（与原生 UI 相关）
- 同步 SSR：renderToString 在 Node 生成与浏览器一致的 HTML+MathML。
- TeX 级数学排版：字体度量表、8 样式、atom 间距、可伸缩定界符与 SVG 宽帽。
- HTML 与 MathML 双输出，MathML 内嵌 TeX 源注解。
- 运行期可扩展：defineFunction / defineMacro / defineSymbol。
- 无障碍三件套：MathML 语义、口语化 a11y 字符串、复制即得 TeX。
- 宏作用域 + maxExpand 防死循环；trust 回调管控 href/includegraphics/html*。

## 11. 对 Apex 的缺口与启示
- Apex 原生文本栈需补数学排版：字形 height/depth/italic/skew 度量 + 基线堆叠原语（vlist 等价物）。
- 若文档/聊天要渲染公式：短期可嵌入 KaTeX 输出；长期需移植度量表与间距规则到原生布局。
- KaTeX 无增量渲染；Apex 应在 parse 树与输出树两层缓存，避免滚动/重排时重复 build。
- 原生无障碍需自建“公式→朗读文本”映射，不能依赖 MathML。
- 60 个字体文件体积大，Apex 需子集化、按需加载并定义 CJK 回退策略。
- 安全面：\href、\includegraphics、\html* 由 trust 回调集中管控，Apex 渲染管线应有同类白名单。
- 公式编辑（光标/选区/IME）完全缺失，Apex 编辑器需独立实现数学输入模型。

## 12. 证据与已读文件
已读（≤12 主证据）：`README.md`, `package.json`, `katex.ts`, `src/Lexer.ts`, `src/Parser.ts`, `src/buildTree.ts`, `src/buildHTML.ts`, `src/buildMathML.ts`, `src/buildCommon.ts`, `src/fontMetrics.ts`, `src/Style.ts`, `src/Options.ts`。另节选：domTree/mathMLTree/defineFunction/spacingData/units/parseTree/Namespace/MacroExpander/Settings、genfrac/supsub/text、katex.scss、auto-render/a11y-string/copy-tex。

---

# 44. Element Plus
## 0. 快照
- 版本：`packages/element-plus/package.json` 为 `0.0.0-dev.1`（开发占位）；`CHANGELOG.en-US.md` 最新为 2.14.9（2026-11-27）；快照 git `2.8.3-2195-g3645a6b`（2026-11-30）。
- 语言：TypeScript + Vue 3 SFC + SCSS；pnpm 12.23.0 workspace 单仓（`package.json`），peer 依赖 `vue ^3.3.7`。
- 规模：`packages` 下 1434 个 ts/vue/tsx/scss 文件、190,951 行；.vue 165 个、.ts 980 个；components 下 122 个子目录，`components/index.ts` 87 条 export，`hooks/index.ts` 33 条 export。
- 顶层目录：packages、docs、play、internal（build/build-utils/eslint-config/metadata）、scripts、ssr-testing、typings、breakings、patches。
- 边界：模块级分析，未逐文件（组件 122 个，仅抽样核心入口与基础设施）。

## 1. 定位与架构
- Vue 3 企业级组件库（`README.md`：A Vue.js 3 UI library）；根入口 `packages/element-plus/index.ts` 重导出 components/constants/directives/hooks、install、version，并再导出 dayjs。
- 安装器：`defaults.ts` 执行 `makeInstaller([...Components, ...Plugins])`；`make-installer.ts` 用 `INSTALLED_KEY` 防重复安装，逐项 `app.use`，有 options 时 `provideGlobalConfig`。
- 领域分包：components / constants / directives / hooks / locale / theme-chalk / utils / test-utils / element-plus（聚合包），均为 workspace 子包。
- 组件面：`components/index.ts` 导出 affix 到 splitter 的 87 个模块，含 table-v2、tree-v2、select-v2、virtual-list、splitter、tour、mention、segmented、input-otp。
- 产物：main `lib/index.js`、module `es/index.mjs`、style `dist/index.css`、unpkg `dist/index.full.js`；sideEffects 保留 `es|lib/components/*/style/*` 与 theme-chalk（`packages/element-plus/package.json`）。
- 全局配置入口：ConfigProvider 的 locale/size/zIndex/namespace/button/message（`config-provider-props.ts:29-86`），默认 namespace `el`。

## 2. 核心数据结构
- Props 统一用 `buildProps`/`buildProp`/`definePropType` 建模，运行时校验并导出类型（`components/col/src/col.ts`、`components/virtual-list/src/props.ts:1-25`）。
- ConfigProviderContext：locale、size、zIndex、namespace 及组件域 button、message 配置（`config-provider-props.ts`）。
- BEM 命名器 `useNamespace` 返回 b/e/m/be/em/bm/bem/is 与 cssVar/cssVarName/cssVarBlock（`hooks/use-namespace/index.ts`，默认前缀 `el`、状态前缀 `is-`）。
- 层级计数：`useZIndex` 用模块级 ref + 注入 `{current}`，`defaultInitialZIndex = 2000`，`nextZIndex` 自增（`hooks/use-z-index/index.ts:15-45`）。
- 虚拟列表契约：required `total`、`itemSize`（number|function）、可选 `estimatedItemSize`、`cache` 默认 2、layout 默认 vertical、direction ltr/rtl（`virtual-list/src/props.ts:10-58`）。
- i18n 契约：`{ name, el: { breadcrumb, colorpicker, datepicker, ... } }`，68 个语言包由 `packages/locale/index.ts` 具名导出。

## 3. 帧循环与失效模型
- 无自建帧循环：更新由 Vue 3 响应式调度器驱动，库只提供 CSS 过渡类与事件钩子（`theme-chalk/src/common/transition.scss`）。
- 浮层位置更新：`onMounted` 内 `watchEffect` 调 floating-ui `computePosition` 并回写 x/y/placement（`hooks/use-floating/index.ts:82-87`）。
- 提供 rAF 工具 `utils/raf.ts`、`utils/throttleByRaf.ts` 与 `hooks/use-throttle-render`（文件与出口存在，内部未逐行核对）。
- 模态失效：`useModal` 维护 modalStack，全局 keydown 时 ESC 只关闭栈顶（`hooks/use-modal/index.ts:8-22`）；focus-trap 另有焦点栈（`focus-trap/src/utils.ts` 被引）。
- 滚动锁：`useLockscreen` 监听 visible ref，加 `popup-parent--hidden` 并按滚动条宽度补偿，关闭后 200ms 清理（`hooks/use-lockscreen/index.ts:30-95`）。

## 4. 渲染管线
- 标准 Vue SFC → 渲染函数 → 浏览器 DOM；库不接管合成/绘制，只输出 DOM+CSS（`README.md` 定位）。
- 浮层：dialog 用 `<teleport>` + `ElOverlay` 遮罩 + `ElFocusTrap`（`dialog/src/dialog.vue:2,87-89`）；Overlay 有 mask（默认 true）、zIndex、click（`overlay/src/overlay.ts:9-27`）。
- 定位：popper/tooltip 走 `@floating-ui/dom` 的 computePosition + arrow middleware（`hooks/use-floating/index.ts`），同时保留 @popperjs/core 依赖（`packages/element-plus/package.json`）。
- 虚拟化复用：select-v2 `select-dropdown.tsx:15,29`、tree-v2 `tree.vue:51`（FixedSizeList）、table-v2 `table-grid.tsx:15,31`、`row.ts:2` 均从 virtual-list 导入。
- 列表按 `index * itemSize` 计算偏移，固定尺寸与动态尺寸由 buildList/createList 分派（`virtual-list/src/components/fixed-size-list.ts:16-22`）。
- SSR：仓库含 `ssr-testing/`，代码有 `isClient` 守卫；useZIndex 无注入时告警需 SSR z-index provider（`hooks/use-z-index/index.ts:50-57`）。

## 5. 布局
- Row/Col 24 栏栅格：Col 支持 span/offset/pull/push 与响应式 xs/sm/md/lg/xl（断点注释 768/992/1200/1920px）；Row 有 gutter/justify/align（`col/src/col.ts:10-44`、`row/src/row.ts:25-33`）。
- 容器组件：ElContainer/ElHeader/ElAside/ElMain/ElFooter（`packages/element-plus/component.ts`）。
- 页面骨架：Affix、Anchor/AnchorLink、Backtop、PageHeader、Space、Divider（`components/index.ts`）。
- 可拖拽分栏：Splitter 的 layout horizontal|vertical、lazy，emits resizeStart/resize/resizeEnd/collapse（`splitter/src/splitter.ts:7-35`）。
- DOM 几何基础：`utils/dom/position.ts`、`scroll.ts`、`style.ts`、`element.ts`（目录清单）。

## 6. 文本
- 68 个 locale 包；`useLocale` + ConfigProvider locale 注入；key 按组件分命名空间（`locale/lang/en.ts:1-45`）。
- 日期/时间文案依赖 dayjs（依赖声明），locale 内有 datepicker 专用段（`lang/en.ts`）。
- 颜色选择器含读屏提示文案（如 “current color is {color}. press enter...”），本地化覆盖无障碍播报（`lang/en.ts:8-15`）。
- 文本组件：ElText、ElLink、ElDivider、ElStatistic（`components/index.ts`）。
- 表单错误文案由 async-validator 产生（依赖声明；规则接入未逐文件读）。

## 7. 输入与无障碍
- A11y props：ariaLabel/ariaOrientation/ariaControls 由 `useAriaProps` 挑选注入（`hooks/use-aria/index.ts`）；另有 `constants/aria.ts`、`utils/dom/aria.ts`。
- 焦点陷阱：props loop/trapped/focusTrapEl/focusStartEl（默认 first），维护焦点栈并派发 trap/release 事件（`focus-trap/src/focus-trap.vue`）。
- 指令：ClickOutside、vRepeatClick、TrapFocus、Mousewheel（`packages/directives/index.ts`）。
- 键盘：`EVENT_CODE` 常量（`constants/key.ts`）与 `use-escape-keydown`；modal ESC 只处理栈顶（`hooks/use-modal/index.ts:10-18`）。
- Dialog 开关：modal/lockScroll/closeOnPressEscape/trapFocus/appendToBody/alignCenter，默认 lockScroll=true、modal=true（`dialog/src/dialog.ts:26-90,249-256`）。
- 输入家族：Input、InputNumber、InputOtp、InputTag、Autocomplete、Mention、Select/Select-v2、Cascader、DatePicker、Upload；IME 由 `use-composition` hook 导出（`hooks/index.ts`）。

## 8. 主题 / 材质 / 视觉
- SCSS token 根：6 类语义色 primary/success/warning/danger/error/info，base 为 #409eff/#67c23a/#e6a23c/#f56c6c/#909399（`theme-chalk/src/common/var.scss:12-38`）。
- 由 base 混白/混黑生成 light-i/dark-i 色阶，输出 `--el-color-*-light-i` 等 CSS 变量（`var.scss` 的 set-color-mix-level 段）。
- 运行时变量：`useNamespace.cssVar` 生成 `--el-*`（`use-namespace/index.ts`），namespace 可由 ConfigProvider 改前缀。
- 暗色主题：`theme-chalk/src/dark/css-vars.scss` 设 `color-scheme: dark` 并覆盖 bg/text/border/fill/mask，`dark/var.scss` 提供暗色 token。
- 样式分发：theme-chalk 按组件分 SCSS；包 sideEffects 保留 per-component style，支持按需引入（`packages/element-plus/package.json`）。
- 【推演】颜色运算依托 `@ctrl/tinycolor`（依赖声明可见），具体调用点未读。

## 9. 动画
- CSS 类 + Vue `<Transition>`：fade-in-linear、fade-in、zoom-in-center、zoom-in-top 等（`common/transition.scss:4-50`）。
- popper 按 `data-popper-placement^='top'` 切换 transform-origin，保证缩放入射方向（`common/transition.scss:45-50`）。
- 时长/缓动走 CSS 变量（transition-duration、transition-fade）；`utils/easings.ts` 提供 JS 缓动（文件存在）。
- ElCollapseTransition 是独立组件，提供高度折叠动画（`packages/element-plus/component.ts` 导入）。
- 【推演】无 JS 动画引擎/物理弹簧；复杂序列由组件 transition + 定时器编排，未逐一核对。

## 10. 独特能力（与原生 UI 相关）
- 单点全局配置：size/zIndex/locale/namespace/button/message 一次注入全库生效。
- 浮层组合件：Teleport + 遮罩 + focus-trap + ESC 栈 + 滚动锁 + 单调 z-index。
- 虚拟化原语 FixedSizeList/FixedSizeGrid/DynamicSizeList/DynamicSizeGrid，被 table-v2/tree-v2/select-v2 复用。
- 68 套 locale 的按组件命名空间文案，可运行时切换。
- CSS 变量双主题（light/dark），支持命名空间与按需样式。
- 87 条组件导出覆盖表单、表格、树、日期、上传、导航、反馈等企业后台全谱。

## 11. 对 Apex 的缺口与启示
- 失效模型：Apex 需自建调度与重绘边界；Element Plus 把帧循环完全交给浏览器/Vue（Apex 侧未读源码，属【推演】）。
- 层级与模态：需要统一 layer manager（单调 z + modal 栈 + focus trap + scroll lock），否则浮层互踩。
- 无障碍：Apex 需 aria 等价语义树、焦点栈、键盘分发；Element Plus 用 DOM aria 属性 + focus-trap 达成。
- 文本与主题：locale 资源按组件命名空间外置并热切换；设计 token 落为运行时变量表，支持 dark 覆盖与前缀。
- 大列表：先沉淀 Fixed/Dynamic 虚拟化原语，再供表格/树/下拉复用。
- 验收项：① 全局 size/zIndex/locale 可注入；② ESC 只关模态栈顶；③ 1 万项虚拟列表滚动稳定；④ locale 热切换免重启；⑤ dark 切换无残留色。

## 12. 证据与已读文件
- README.md；package.json；CHANGELOG.en-US.md（前 40 行）
- packages/element-plus/package.json；packages/element-plus/index.ts；defaults.ts；make-installer.ts；component.ts（前 60 行）
- packages/components/index.ts；packages/components/col/src/col.ts（前 60 行）；row/src/row.ts（grep 摘读）；splitter/src/splitter.ts（前 40 行）
- packages/hooks/index.ts；hooks/use-namespace/index.ts；use-z-index/index.ts；use-lockscreen/index.ts；use-modal/index.ts；use-floating/index.ts（前 110 行）；use-aria/index.ts
- packages/components/virtual-list/src/props.ts；virtual-list/src/components/fixed-size-list.ts（前 50 行）
- packages/components/dialog/src/dialog.ts（grep 摘读）；dialog.vue（grep 摘读）；overlay/src/overlay.ts（前 50 行）；focus-trap/src/focus-trap.vue（前 60 行）
- packages/components/select-v2/src/select-dropdown.tsx、tree-v2/src/tree.vue、table-v2/src/table-grid.tsx、row.ts（grep 导入行）
- packages/theme-chalk/src/common/var.scss（前 80 行）；common/transition.scss（前 50 行）；dark/css-vars.scss（前 30 行）
- packages/utils/index.ts；packages/constants/index.ts；packages/directives/index.ts
- packages/locale/index.ts；packages/locale/lang/en.ts（前 45 行）
- packages/components/config-provider/src/config-provider-props.ts（grep 摘读）；use-global-config.ts（前 80 行）
- 计数与版本：find/wc/git describe 命令输出（2026-12-06 执行）

---

# 45. Naive UI

## 0. 快照
- 【事实】版本 2.45.3，MIT，Vue 3 peer `^3.0.0`，Node `>=20`，pnpm 11.10.0（package.json:3,7,35-37,75-76；LICENSE）。
- 【事实】语言 TS/TSX：生产代码 0 个 `.vue`，1697 个 `.vue` 全在 demos；生产 1358 文件 / 117,054 行，含 demo/test/snapshot 共 3489 文件 / 221,554 行（find/wc）。
- 【事实】`src/` 顶层 109 个目录，`components.ts` 100 个 `export *`；README 称 90+ 组件、可 tree-shake（src/components.ts:1-100；README.md:42-44）。
- 【事实】仓库顶层：src、demo、playground、scripts、build、design-notes、generic、themes、esm-test、umd-test；`sideEffects:false`（ls；package.json:20）。
- 【事实】快照 commit `ce8dc4d`（2026-11-14）。模块级，未逐文件：只读入口、主题、配置、虚拟列表、按钮、网格等核心文件，其余按 grep 抽查。

## 1. 定位与架构
- 【事实】Vue 3 声明式组件库，不是渲染引擎；组件用 `defineComponent` + TSX render 函数实现（src/button/src/Button.tsx:587-619）。
- 【事实】单一入口聚合 components / composables / create / locales / preset / styles / themes（src/index.ts:1-22）。
- 【事实】安装器 `create({ componentPrefix='N', components })` 幂等注册并支持 alias；preset 注入全量组件（src/create.ts:17-53；src/preset.ts:4-11）。
- 【推演】分层：组件层 → `_mixins/_styles`（主题与样式）→ `ConfigProvider` provide/inject → 外部基座 vueuc / treemate / seemly / evtd。

## 2. 核心数据结构
- 【事实】`Theme<N,T,R> = { name, common?, self(vars), peers? }`；合并结果为 `{ common, self, peers, peerOverrides }`（src/_mixins/use-theme.ts:12-17,64-72）。
- 【事实】`ConfigProvider` 通过 InjectionKey 下发 mergedTheme / ThemeOverrides / Locale / Breakpoints / Rtl / Icons / ClsPrefix 等 ref（src/config-provider/src/ConfigProvider.ts:184-224）。
- 【事实】props 用 `as const` 对象声明，`ExtractPublicPropTypes` 生成公开类型；buttonProps 含主题三件套与 20+ 视觉/行为开关（src/button/src/Button.tsx:41-93）。
- 【事实】虚拟列表数据：`items: VirtualListItemData[]`，`keyField` 默认 `'key'`，`itemSize` 必填，`itemResizable` 支持动态高度（src/virtual-list/src/VirtualList.tsx:16-51）。
- 【事实】树数据由 treemate 管理（45 处 import），表单规则来自 async-validator（src/form/src/FormItem.tsx:1,30；grep）。

## 3. 帧循环与失效模型
- 【事实】无全局帧循环：`_utils/_mixins/virtual-list` 内无 requestAnimationFrame；失效由 Vue computed/watchEffect 驱动（grep；src/_mixins/use-theme.ts:114-165）。
- 【事实】虚拟列表靠 scroll 事件 + ResizeObserver 回调，不做每帧轮询（src/virtual-list/src/VirtualList.tsx:34-36,68-80）。
- 【事实】Grid 用 VResizeObserver + `beforeNextFrameOnce` 批处理响应式宽度（src/grid/src/Grid.tsx:5,14,96-102）。
- 【事实】生产代码仅 3 处 rAF：number-animation 补间、Carousel 挂载标记、Modal 定位（grep：src/number-animation/src/utils.ts:24；src/carousel/src/Carousel.tsx:778；src/modal/src/composables.ts:138）。
- 【推演】dirty 边界由组件局部 state 决定；主题变化通过 computed 重算 CSS 变量，无全局失效标记。

## 4. 渲染管线
- 【事实】Vue VDOM → DOM，无 canvas/GPU 路径；所谓“渲染”是浏览器布局绘制加上 CSS-in-JS 样式生成。
- 【事实】样式在 onBeforeMount 经 css-render 挂到 head，可改 clsPrefix、指定 styleMountTarget、接 SSR adapter（src/_mixins/use-theme.ts:84-113）。
- 【事实】主题按“默认主题 → ConfigProvider common/组件覆盖 → 局部覆盖”合并；builtinThemeOverrides 位于默认与全局覆盖之间（src/_mixins/use-theme.ts:138-153）。
- 【事实】以 Button 为例，默认把 `--n-*` CSS 变量内联到节点；`inlineThemeDisabled` 时改成 hash class 挂载同样变量（src/button/src/Button.tsx:226-499,617；src/_mixins/use-css-vars-class.ts:32-62）。
- 【推演】浮层定位、虚拟化滚动、焦点陷阱几何都交给 vueuc，组件层只维护状态与样式契约。

## 5. 布局
- 【事实】布局原语：NGrid / NLayout / NFlex / NSpace / NSplit / NDivider / NAffix（src/components.ts:1,10,37,43,53,80,82）。
- 【事实】Grid 默认 24 列，cols/xGap/yGap 支持响应式字符串，响应基准可选自身宽度或全局断点（src/grid/src/Grid.tsx:24,30-52,82-100）。
- 【事实】默认断点 xs 0 / s 640 / m 1024 / l 1280 / xl 1536 / xxl 1920，可经 ConfigProvider.breakpoints 覆盖（src/config-provider/src/config.ts:1-8；ConfigProvider.ts:45）。
- 【事实】Flex 提供 align / justify / inline / vertical / reverse / size / wrap（src/flex/src/Flex.tsx:15-29）。
- 【推演】没有自研布局引擎，最终依赖浏览器 flex/grid；与 Apex 的 Taffy 保留式布局是两条路线。

## 6. 文本
- 【事实】排版原语 NH1-NH6 / NP / NText / NUl / NOL / NLi / NBlockquote / NHr / NA（src/typography/index.ts:1-29）。
- 【事实】字体 token：v-sans/v-mono 回退栈，字号 12/14/15/16，行高 1.6，字重 400/500（src/_styles/common/_common.ts:2-24）。
- 【事实】NEllipsis 支持 lineClamp（-webkit-line-clamp）与溢出 tooltip；NEquation 接 KaTeX，NCode 接 highlight.js（src/ellipsis/src/Ellipsis.tsx:32,66-93；src/equation/src/Equation.tsx:3-27；src/code/src/Code.tsx:53）。
- 【事实】i18n 资源：locales/common 与 locales/date 各 79 个语言文件，经 ConfigProvider.locale/dateLocale 注入（目录计数；ConfigProvider.ts:31-32）。
- 【推演】文本测量、断行、字形栅格全部交给浏览器；对照 Apex 的 Parley/Swash 自绘文本，能力边界不同。

## 7. 输入与无障碍
- 【事实】生产代码 aria-* 47 处 / 28 个文件，role= 63 处，32 个文件含 keydown 处理（grep，排除 tests/demos）。
- 【事实】Modal/Drawer/Popover 用 vueuc 的 VFocusTrap 包裹内容（src/modal/src/BodyWrapper.tsx:30,318-394；src/drawer/src/DrawerBodyWrapper.tsx:19,249-342）。
- 【事实】Button 提供 focusable / keyboard / nativeFocusBehavior，并有 keydown/keyup 分支（src/button/src/Button.tsx:47-63,563-565）。
- 【事实】表单校验用 async-validator；输入族覆盖 Input / InputNumber / InputOTP / Mention / DatePicker / TimePicker / Cascader / TreeSelect（FormItem.tsx:1,30；src/components.ts:15,25,50-52,60,90-91,95）。
- 【事实】7 个生产文件处理 composition/IME（grep）；【推演】中日韩输入路径有专门分支。

## 8. 主题 / 材质 / 视觉
- 【事实】lightTheme / darkTheme 由每组件 light/dark 主题拼装，commonLight/Dark 提供全局 token（src/themes/index.ts:1-3；src/_styles/common/light.ts:85-202）。
- 【事实】视觉 token：primary #18a058、info #2080f0、error #d03050、warning #f0a020，圆角 3px/2px，三档阴影（light.ts:41-68,193-198；_common.ts:13-14）。
- 【事实】override 支持 common / 组件 self / peers 三级，并可经 ConfigProvider、局部 props、builtinThemeOverrides 多层合并（use-theme.ts:114-164）。
- 【事实】NThemeEditor 运行时遍历主题变量生成调色面板，并持久化到 localStorage（src/theme-editor/src/ThemeEditor.tsx:81,116,183-187）。
- 【推演】纯 CSS 视觉，无材质、模糊、透明合成概念，与 Apex 的 SDF/材质降级链不可直接类比。

## 9. 动画
- 【事实】`_styles/transitions` 有 11 个 cssr 过渡（fade/slide/icon-switch 等）；58 个生产 TSX 文件引用 Transition（目录计数；grep）。
- 【事实】内置 NCollapseTransition、NFadeInExpandTransition、NIconSwitchTransition、NBaseWave 波纹等动画原语（src/_internal/index.ts:1-20）。
- 【事实】NNumberAnimation 用 rAF + `easeOut(t)=1-(1-t)^5` 做数值补间（src/number-animation/src/utils.ts:1-24）。
- 【事实】Carousel 用 rAF 标记挂载后再启动切换；Modal 用 rAF 更新位置（Carousel.tsx:778；modal/src/composables.ts:138）。
- 【推演】CSS transition 主导、JS 只处理数值与几何特例，符合“低 JS 帧循环”取向。

## 10. 独特能力（与原生 UI 相关）
- 【事实】90+ 组件、100 个入口导出、`sideEffects:false`，且无需 import CSS（README.md:42-56；src/components.ts）。
- 【事实】类型安全主题系统：组件 self/peers + 全局/局部 overrides + builtin overrides + NThemeEditor 实时编辑。
- 【事实】ConfigProvider 19 个全局旋钮：locale/dateLocale/theme/themeOverrides/componentOptions/icons/breakpoints/rtl/namespace/clsPrefix/bordered/hljs/katex/preflightStyleDisabled/styleMountTarget/abstract/tag/inlineThemeDisabled/as（ConfigProvider.ts:24-61）。
- 【事实】数据组件默认虚拟化：SelectMenu、DataTable Body、Tree 直接用 vueuc VirtualList 并同步自定义 Scrollbar（README.md:60；_internal/select-menu/src/SelectMenu.tsx:39；data-table/src/TableParts/Body.tsx:26）。
- 【事实】79+79 语言、SSR 样式注入、focus trap、RTL 样式导出（unstableXxxRtl）（src/styles.ts；use-theme.ts:82-113）。
- 【推演】能力边界在 DOM/CSS 内：无 GPU 渲染、无自绘文字与命中测试。

## 11. 对 Apex 的缺口与启示
- 【事实】组件广度差：Naive 约 100 个组件模块导出（README 称 90+ 组件）vs Apex README 的 40+ 控件（src/components.ts；README.md:42；Apex README）。
- 【推演】可验收：产出 Naive→Apex 组件差距矩阵，按使用频次排 P0/P1，不一次性补齐 100 项。
- 【推演】可验收：主题优先级单测 default < provider common < provider 组件 < 局部（use-theme.ts:138-153）。
- 【推演】可验收：主题变量两种下发模式（内联 `--n-*` / hash class），对 10 万节点做 style 体积与帧耗基准。
- 【推演】可验收：Select/Table/Tree 默认虚拟化并复用 apex-virtual 的 KeyedAnchor；Apex 组件接入面未验证。
- 【推演】可验收：控件级 aria/键盘/焦点陷阱清单 + 79 语言覆盖表；Apex 已有 AccessKit/RovingFocus/I18n，覆盖面未验证。

## 12. 证据与已读文件
- README.md；package.json
- src/index.ts；src/components.ts
- src/_mixins/use-theme.ts；src/_mixins/use-css-vars-class.ts
- src/_styles/common/light.ts；src/_styles/common/_common.ts
- src/config-provider/src/ConfigProvider.ts；src/virtual-list/src/VirtualList.tsx
- src/button/src/Button.tsx；src/grid/src/Grid.tsx
- 另以 find/grep 取得计数：locales 79+79、transitions 11、aria 47/28、role 63、keydown 32、IME 7、导出 100、生产 rAF 3，未逐文件。

---

# 46. Naive UI Pro
## 0. 快照
- 版本 `0.0.0`（private，非库发布）；Node ≥22；最后提交 `53b9266`（2026-03-13，升级 naive-ui/pro-naive-ui）。【事实】`package.json:4-8`、git log
- 技术栈：Vue 3.5 + TypeScript 5.8 + Vite 6.3 + Pinia 3 + vue-router 4.5 + vue-i18n 11 + naive-ui 2.44 + pro-naive-ui 3.2 + UnoCSS 66。【事实】`package.json:18-60`
- 规模：`src/` 119 文件（62 vue / 54 ts）；`packages/router` 25 文件；src+packages+mock 合计 154 个 vue/ts/tsx，14,164 行。【事实】find/wc 实测
- 顶层目录：`src/ packages/ mock/ public/ typings/`；pnpm workspace 内含 `@pro/router`。【事实】目录实测、`pnpm-workspace.yaml`
- 定位：中后台 admin 模板，以“基于路由的插件化架构”搭积木，并提供 pro-naive-ui 组件库；不是渲染引擎。【事实】`README.md:3-14`

## 1. 定位与架构
- 两段式引导：`prepareCreateApp`（预置首屏 loading/主题）→ `createApp` → `prepareMount`（Pinia→Router→i18n→全局组件→指令）。【事实】`src/prepare.ts:16-23`
- 核心创新：路由即插件容器。`createRouter` 接收 `plugins[]`，先经 `resolveOptions` 链式改写 vue-router 配置，再逐个安装。【事实】`packages/router/src/create-router.ts:14-31,111-131`
- 插件生命周期三钩子：`runWithApp`（拿到 Vue app 后再跑）、`onUnmount`、`onCleanup`；app 卸载时停止 effectScope 并清理路由扩展。【事实】`packages/router/src/plugin.ts:9-53`、`create-router.ts:84-101`
- 所有钩子与插件 install 都包在独立 `effectScope(true)` 内，卸载时一次性 stop。【事实】`create-router.ts:22,41-71,91-93`
- `@pro/router` 实现 13 个插件（12 个对外导出 + 内置 normalizeRoutes），覆盖进度条、标题、面包屑、访问路由、外链、keepAlive、刷新、过渡、自动重定向、RBAC、菜单、嵌套渲染。【事实】`packages/router/src/index.ts:1-15`、`create-router.ts:111-113`
- admin 侧再加 3 个业务插件：layout-falsy、state-cleanup、tabs，共约 16 个插件组装。【事实】`src/router/index.ts:62-205`（README 宣称 14+，`README.md:14`）
- RBAC 双模式：frontend 用本地 `accessRoutes` + roles；backend 拉 `/menus/all`，把字符串 component 解析为页面，未命中回退 404。【事实】`src/router/index.ts:124-168`

## 2. 核心数据结构
- `ProRouterPlugin = ProRouterObjectPlugin | ProRouterFunctionPlugin`；object 版含 `install` 与 `resolveOptions`。【事实】`packages/router/src/plugin.ts:24-53`
- `ProRouterPluginContext = { router, runWithApp, onUnmount }`，插件只依赖这三者。【事实】`plugin.ts:9-22`
- 偏好配置三段：`app`（title/transitionName/accessMode/lang）、`layout`（布局模式、各栏尺寸、折叠、tabs 持久化）、`theme`（mode/primaryColor/grayscale/colorWeakness）。【事实】`preference.ts:1-124`
- `RouteMeta` 被插件持续扩展：`transitionName`、`hideInTabs`、`fixedInTabs`、`titleI18nKey`、`icon`。【事实】`transition-plugin.ts:8-22`、`tabs-plugin.ts:9-20`、`src/router/routes.ts:49-56`
- 访问路由插件暴露 `routes/guards/activeIndex/move`，guards 含 `beforeAdd/beforeRemove/afterAdd/afterRemove` 四个拦截点。【事实】`src/router/plugins/tabs-plugin.ts:32-80`、`visited-routes-plugin.ts:142`
- 布局态与主题态均为 Pinia store，用 `preference.pick` 声明持久化白名单。【事实】`src/store/use-layout-store.ts:13-27`、`src/store/use-theme-store.ts:103-107`

## 3. 帧循环与失效模型
- 不适用：纯 DOM/CSS 应用，本仓库源码无自建帧循环/脏区/合成器；更新由 Vue 响应式调度驱动。【事实】grep 无 rAF/setInterval 自有调用
- 失效范围由 reactive/ref 依赖图 + 路由守卫决定；插件副作用被 effectScope 隔离并支持整体停止。【事实】`create-router.ts:22,41-71,91-93`
- 持续动画只有 CSS transition（路由过渡 300ms）和一次性 View Transition（主题切换 400ms），由浏览器合成。【事实】`transition-plugin.ts:44-72`、`use-theme-store.ts:46-83`
- 缓存失效：关标签后等下一次路由钩子再剔除 keep-alive 组件名，避开 keepAlive 立即重加。【事实】`tabs-plugin.ts:67-80`

## 4. 渲染管线
- 管线：Vue 虚拟 DOM → naive-ui/pro-naive-ui 组件 → 浏览器 DOM/CSS；原子类样式由 UnoCSS 生成。【事实】`package.json`、`uno.config.ts`
- 客户端 SPA，history 模式，无 SSR/水合；首屏先注入静态 loading HTML，再由 Vue 接管。【事实】`src/router/index.ts:56`、`src/prepare.ts:41-60`
- 图标为 `@iconify/vue` 运行时按需 SVG；无 canvas/GPU 渲染路径（canvas 仅用于图片转 dataURL）。【事实】`src/components/iconify-icons/index.vue:4,60`、`src/utils/file.ts:56-68`
- 无自绘渲染管线可借鉴；对 Apex 的价值在应用外壳与状态契约，不在绘制。【推演】

## 5. 布局
- 布局外包给 `pro-layout`，7 模式：vertical/horizontal/mixed-two-column/sidebar/mixed-sidebar/full-content/two-column。【事实】`src/components/preference-drawer/layout-preference.vue:36-44`（grep）、`README.md:8`
- 响应式断点用 `breakpointsTailwind`，≤md 视为移动端并弹侧栏抽屉。【事实】`src/store/use-layout-store.ts:6-11`
- 尺寸全部配置化：nav 50 / sidebar 224 / 折叠 58 或 80 / tabbar 38 / footer 32。【事实】`preference.ts:56-96`
- 布局插槽化：logo/nav-left/nav-center/nav-right/tabbar/sidebar/sidebar-extra/default/footer。【事实】`src/components/layout/index.vue:166-247`
- 折叠侧栏可切换“显示菜单标题”及对应折叠宽度；菜单分组/分割线在渲染前做结构变换。【事实】`src/components/layout/index.vue:68-131`
- Safari `height:100%` 有专门 scrollbar 修补样式。【事实】`src/components/layout/index.vue:256-270`

## 6. 文本
- i18n 用 vue-i18n（legacy:false），zh-CN/en-US 两套，fallback en-US；路由标题优先 `titleI18nKey`。【事实】`src/locales/locales.ts:14-34`、`src/router/index.ts:46-52`
- 用 type-fest `Paths<typeof zhCN>` 生成类型安全 key（`I18nKeyPath`），`$t` 导出供非组件代码使用。【事实】`src/locales/locales.ts:39-50`
- 组件库与日期 locale 由 app-provider 统一注入 pro-config-provider 族。【事实】`src/components/app-provider/index.vue:44-62`
- 无自绘字形/排版引擎；字体、行高、截断全部交给 CSS。【事实】

## 7. 输入与无障碍
- 自身代码几乎无 a11y 实现：grep `aria-|role=|tabindex|prefers-reduced-motion` 仅 1 命中，即主题切换的 reduced-motion 降级。【事实】`src/store/use-theme-store.ts:49`
- 键盘、焦点、语义全部依赖 naive-ui 组件内建行为；本仓库未验证其覆盖度。【推演】/未验证
- 菜单交互：`update:value` → `router.push`，跳转失败回滚 activeKey；外链可用 iframe 容器承载。【事实】`src/components/layout/index.vue:133-139`、`src/router/index.ts:94-98`
- 表单输入校验在 pro-naive-ui（ProForm/ProDataTable），本仓库只做全局预设。【事实】`src/components/app-provider/index.vue:27-43`

## 8. 主题 / 材质 / 视觉
- 主题流水线：种子色 → @ant-design/colors 生成色阶 → 覆写 naive-ui 的 primary/hover/suppl/pressed 与 6px 圆角。【事实】`src/store/use-theme-store.ts:17-40`
- `mode:auto` 跟随系统 `usePreferredDark`；dark 类挂 `<html>` 并切到 naive-ui 暗色主题对象。【事实】`use-theme-store.ts:10-15,91-93`
- 灰度/色弱用全局 CSS `filter: grayscale/invert` 作用于 documentElement。【事实】`use-theme-store.ts:85-89`
- 偏好持久化在 localStorage `preference`，beforeunload 全量写入；提供 reset（初始值）/restore（配置文件默认）/copy 三个全局方法。【事实】`src/store/plugins/preference-plugin.ts:63-99`
- 主题切换用 View Transition 圆形扩散：clipPath 0→半径，400ms ease-in，亮暗方向相反。【事实】`use-theme-store.ts:46-83`

## 9. 动画
- 路由过渡是 UnoCSS 类驱动的 `<Transition>` 配置，内置 fade/fade-down/fade-up/fade-slide/none，默认 out-in + appear。【事实】`packages/router/src/plugins/transition-plugin.ts:44-108`
- 过渡期间锁父容器滚动，enter/leave/cancel 三路均解锁，避免卡死。【事实】`transition-plugin.ts:88-106,131-139`
- 路由级可覆盖 `meta.transitionName`，非法名回退默认并告警；全局偏好也能指定 transitionName。【事实】`transition-plugin.ts:116-129`、`preference.ts:10`、`src/router/index.ts:110-114`
- 除主题切换外无自绘动画系统；无物理/弹簧/时间轴能力。【事实】

## 10. 独特能力（与原生 UI 相关）
- 【事实】路由插件容器：插件可改写 router options、挂路由钩子、随 app 卸载清理。
- 【事实】RBAC 前端/后端双模式 + 路由自动生成 n-menu 菜单数据。
- 【事实】多页签：固定页、隐藏页、持久化、关闭后精准剔除 keep-alive 缓存。
- 【事实】偏好中心：7 布局、种子色、灰度/色弱、tabs 样式可切换，可持久化/导出/恢复。
- 【事实】远程 Iconify 图标选择器（300ms 防抖、远程搜索、回显补查）。
- 【事实】嵌套路由渲染插件 + 外链 iframe 容器 + 刷新插件 + 路由进度条。
- 【推演】这些全是应用外壳能力，不是像素/渲染能力，不能直接证明任何原生 UI 机制。

## 11. 对 Apex 的缺口与启示
- 缺口：Apex 无插件化应用外壳。可验收 = 定义 AppPlugin（install/resolveOptions/cleanup）并随根作用域统一 dispose。
- 缺口：无 RBAC/动态路由数据模型。可验收 = 前端静态与后端下发两种权限源可切换，解析失败回退错误页。
- 缺口：多页签/窗口缓存语义弱。可验收 = 关闭页签只丢弃对应视图缓存，并有守卫可拦截固定页。
- 缺口：主题只有单种子色手工配置（未验证）。可验收 = 种子色自动生成 hover/pressed/弱化多态色板。
- 缺口：偏好无统一持久化与导出。可验收 = 布局/主题偏好落盘、重置、恢复默认、复制 JSON。
- 缺口：A11y 可借鉴点仅为 reduced-motion 降级与过渡期滚动锁，不是 ARIA 实现（Apex 已有 accessibility 测试）。
- 不可迁移：DOM/CSS 布局、UnoCSS、Vue 响应式调度、View Transition API 均依赖浏览器；Apex 只能借鉴架构与状态契约。【推演】

## 12. 证据与已读文件
- 已读（12）：`README.md`、`package.json`、`src/prepare.ts`、`src/router/index.ts`、`packages/router/src/create-router.ts`、`packages/router/src/plugin.ts`、`preference.ts`、`src/store/use-theme-store.ts`、`src/store/use-layout-store.ts`、`src/router/plugins/tabs-plugin.ts`、`src/store/plugins/preference-plugin.ts`、`packages/router/src/plugins/transition-plugin.ts`
- grep/片段佐证（未通读全文）：`layout-preference.vue:36-44`、`locales.ts`、`layout/index.vue`、`app-provider/index.vue`、`menu/props.ts`、`iconify-icons/index.vue`、`utils/file.ts`、`uno.config.ts`
- 未验证：naive-ui/pro-naive-ui 内部的 a11y 与渲染实现（node_modules 未读）；7 种布局的像素级行为未运行验证。

---

# 47. Pinia

## 0. 快照
- 版本：pinia 4.1.0（packages/pinia/package.json）；@pinia/testing 2.0.2、@pinia/nuxt 1.0.3（各自 package.json）。
- 语言/运行时：TypeScript + ESM；peer 依赖 vue ^3.5.11、@vue/devtools-api ^8.2.1、typescript >=5.6（packages/pinia/package.json）。
- 源文件规模：全仓 161 个 .ts/.vue/.js（排除 node_modules/dist）；pinia 核心包 src 共 19 个 TS 文件、4246 行（含 devtools 6 文件）。
- 顶层目录：packages/{pinia,nuxt,testing,docs,playground,online-playground,size-check}、scripts、.github；pnpm workspace（pnpm-workspace.yaml）。
- 声明：D 级模块级阅读，未逐文件；`packages/docs` 130 个文档文件未逐篇读。

## 1. 定位与架构
- 【事实】定位是 Vue 的 Store 库（README："Intuitive, type safe and flexible Store for Vue"），不是 UI/渲染框架；无 DOM、无布局引擎。
- 【事实】Pinia 容器三件套：根 `state: Ref<Record<string, StateTree>>`、`_e: EffectScope`、`_s: Map<string, StoreGeneric>`，外加插件数组 `_p`（packages/pinia/src/rootStore.ts:74-124；packages/pinia/src/createPinia.ts:10-63）。
- 【事实】`defineStore` 同时支持 options（state/getters/actions）与 setup 函数两种写法；options 会被转成 setup store 复用同一实现（packages/pinia/src/store.ts:153-216、213、875-1001）。
- 【事实】store 实例本身是 Vue `reactive()`；setup 返回的 ref/reactive 提升为 state，函数包装为 action（packages/pinia/src/store.ts:490-502、517-597）。
- 【事实】实例获取双通道：显式传 pinia 或 `inject(piniaSymbol)`，否则回退全局 `activePinia`（packages/pinia/src/rootStore.ts:27-58；packages/pinia/src/store.ts:930-947）。
- 【事实】插件在 store 构建末尾统一执行，返回对象 `assign` 进 store（packages/pinia/src/store.ts:763-801）。

## 2. 核心数据结构
- 【事实】Pinia 接口字段：`install/state/use/_p/_a/_e/_s/_testing`（packages/pinia/src/rootStore.ts:74-124）。
- 【事实】Store 公共面：`$id/$state/$patch/$reset/$subscribe/$onAction/$dispose`（packages/pinia/src/store.ts:443-488）。
- 【事实】state 扁平挂载：每个 store 以 id 为 key 存进 `pinia.state.value`（packages/pinia/src/store.ts:166-181、275-282）。
- 【事实】两套订阅集合：state 订阅 `subscriptions` 与 action 订阅 `actionSubscriptions`（packages/pinia/src/store.ts:272-273）。
- 【事实】变更类型枚举 `MutationType = direct | 'patch object' | 'patch function'`（packages/pinia/src/types.ts:43-67）。
- 【事实】DEV 下维护 `_hmrPayload`（actions/getters/stateKeys/hotState）供 HMR 与 devtools（packages/pinia/src/store.ts:435-441）。

## 3. 帧循环与失效模型
- 【事实】无自建帧循环；失效由 Vue reactivity 驱动（store 是 reactive、state 是 ref）（packages/pinia/src/store.ts:490-502、545-547）。
- 【事实】`$subscribe` 内部 `watch(state, deep:true)`，支持 `detached` 与 `flush:'sync'`；sync 模式靠 `isSyncListening` 闸门（packages/pinia/src/store.ts:450-486、246-267、319-331）。
- 【事实】`$patch` 先暂停监听、再手动 `triggerSubscriptions` 汇总为一次通知（packages/pinia/src/store.ts:289-332）。
- 【事实】action 包装器同步触发 action 订阅；返回 Promise 时在 then/catch 触发 after/onError（packages/pinia/src/store.ts:372-433）。
- 【事实】生命周期用 EffectScope：pinia 一个根 scope，每 store 一个子 scope，`$dispose` 停 scope 并清订阅（packages/pinia/src/createPinia.ts:11、72-79；packages/pinia/src/store.ts:353-365、513）。

## 4. 渲染管线
- 【事实】不适用：库无渲染器/绘制代码，渲染由 Vue runtime 消费 reactive store（README 定位；src 无 renderer 文件）。
- 【事实】唯一可视化输出是 Vue Devtools timeline 与 inspector（packages/pinia/src/devtools/plugin.ts:31-33、55-80）。
- 【事实】组件侧桥接靠 `storeToRefs`：state→可写 ref，getter→computed，忽略方法（packages/pinia/src/storeToRefs.ts:92-116）。
- 【事实】SSR 水合：以 payload 的 initialState 回填 setup store，Set/Map 先 clear、数组先清空再合并（packages/pinia/src/store.ts:526-547），options store 可走 `hydrate` 钩子（packages/pinia/src/store.ts:813-823）。

## 5. 布局
- 【事实】不适用：无 measure/layout/constraint 代码，全仓 src 无布局算法；布局完全属于 Vue 宿主应用。
- 【推演】对 Apex 的映射只能是「状态变化→布局失效」的触发源，而非布局实现。

## 6. 文本
- 【事实】不适用：无字体/排版/文本整形模块；store 可承载任意字符串状态，但不处理显示。
- 【事实】devtools 仅做状态格式化展示（packages/pinia/src/devtools/formatting.ts，215 行），与 UI 文本栈无关。

## 7. 输入与无障碍
- 【事实】不适用：无事件系统、焦点管理、ARIA 或键盘处理代码。
- 【推演】可访问性责任落在 Vue 应用层；Pinia 仅在状态层保证订阅回调可预测（`$subscribe` 顺序与 flush 语义）。

## 8. 主题 / 材质 / 视觉
- 【事实】不适用：无主题/材质/视觉 token 任何概念。
- 【推演】主题状态可由 store 持有，但切换逻辑与渲染无关，不能算 Pinia 能力。

## 9. 动画
- 【事实】不适用：无动画/插值/时间线模块；唯一的「时间」概念是 `nextTick()` 用于恢复订阅监听（packages/pinia/src/store.ts:320-324、706-708）。
- 【事实】Devtools timeline 只是事件记录，不驱动动画（packages/pinia/src/devtools/plugin.ts:31-33）。

## 10. 独特能力（与原生 UI 相关）
- 双语法 Store：options 与 setup 同构，类型从返回值推导。
- `storeToRefs` 精确区分 state（可写）与 getter（computed），支持插件注入状态。
- `$patch` 深合并：Map/Set/普通对象递归、数组整体替换，并把变更聚合为单次订阅。
- `$subscribe`：deep watch + `flush:'sync'` + detached + 同回调去重（含诊断 PINIA_R1007）。
- `$onAction`：按 action 名触发，提供 `after`/`onError` 钩子，兼容同步与 Promise。
- SSR：`skipHydrate`/`shouldHydrate` 标记非状态对象，`hydrate` 钩子定制恢复。
- 测试：`createTestingPinia` 支持 initialState、stubActions/stubPatch/stubReset/fakeApp、createSpy（packages/testing/src/testing.ts:21-104）。
- 工具链：devtools 插件、HMR `acceptHMRUpdate`（packages/pinia/src/hmr.ts）、Nuxt 自动导入 storesDirs（packages/nuxt/src/module.ts:22-80）。

## 11. 对 Apex 的缺口与启示
- Apex 已有 `apex-reactive`：Reactive/Signal/Computed/Effect/Owner，含 batch/flush（crates/apex-reactive/src/lib.rs:1-7；reactive.rs:76-161、218-319）。
- 缺口 1：命名 store 注册表 + 按 id 惰性创建（Pinia `_s` + `useStore`），Apex 无对应层。
- 缺口 2：统一 patch/merge 语义（Map/Set 递归、数组替换）与变更类型标签（direct/patchObject/patchFunction），Apex 只有 signal 级 set/update。
- 缺口 3：订阅与 action 生命周期（after/onError、detached、sync flush 去重），Apex 只有 effect 回调粒度。
- 缺口 4：插件扩展点、devtools timeline、测试替身（stub/spy）与诊断码目录（PINIA_R1001-R1008）。
- 缺口 5：SSR 水合协议（skipHydrate/hydrate/initialState 回填）。
- 启示：在 `apex-reactive` 上做一层薄 store API，用 `Owner` 承担生命周期；不做动态模块（README FAQ：非类型安全，改用组合 store）。
- 可验收：store 注册/惰性创建、`patch` 聚合通知、`subscribe` flush 选项、action after/onError、测试替身、5 条以上结构化诊断。

## 12. 证据与已读文件
- 已读文件（完整）：packages/pinia/package.json、README.md、packages/pinia/src/index.ts、store.ts、rootStore.ts、createPinia.ts、subscriptions.ts、storeToRefs.ts、diagnostics.ts。
- 已读文件（部分，标注行段）：packages/pinia/src/types.ts（1-120 及导出索引）、hmr.ts（1-60）、packages/pinia/src/devtools/plugin.ts（1-80）、packages/testing/src/testing.ts（1-120）、packages/nuxt/src/module.ts（1-80）。
- 抽样命令：`find packages/pinia/src -name '*.ts' | xargs wc -l`；`grep -n '^export' mapHelpers.ts`；全仓文件计数 161。
- 未验证：docs 130 个文件的内容、devtools 其余 500+ 行、playground/online-playground 示例行为、实际运行时性能。

---

# 48. mitt

## 0. 快照
- 版本 3.0.1（package.json name/version；git describe 为 3.0.1-1-g6b41670）。
- 语言 TypeScript；运行时零依赖、无 dependencies 字段（package.json）。
- 源文件：src 仅 1 个文件 123 行；test 2 个文件共 282 行（204+78，find/wc 实测）。
- 顶层目录：src/、test/、.github/；根文件 package.json、README.md、tsconfig.json、.eslintrc。
- 体量极小，核心源码已全量阅读，不适用「模块级，未逐文件」标注。
- 产物：microbundle 打包 es/cjs/umd 三格式，source 指向 src/index.ts（package.json scripts.bundle/source）。

## 1. 定位与架构
- 定位「Tiny 200b functional event emitter / pubsub」，浏览器为主、任意 JS 运行时、支持 IE9+（README）。
- 默认导出工厂 `mitt(all?)` 返回 `Emitter<Events>`；函数式，方法不依赖 `this`（README；src/index.ts:46-54）。
- 架构即一个闭包：`all` 为闭包内 Map，返回对象字面量暴露 all/on/off/emit（src/index.ts:52-122）。
- 导出面：默认 mitt，以及 Emitter/EventType/Handler/WildcardHandler/EventHandlerMap/EventHandlerList/WildCardEventHandlerList 类型（src/index.ts:1-39）。
- 无插件、无中间件、无生命周期；全部行为约 70 行实现（src/index.ts:54-122）。

## 2. 核心数据结构
- `EventHandlerMap<Events> = Map<keyof Events | '*', Handler[] | WildcardHandler[]>`（src/index.ts:18-21）。
- 值为 handler 数组；`on` 追加，`off(type)` 置为空数组而非 delete 键（src/index.ts:66-91；test/index_test.ts:148-157）。
- 事件键为 `string | symbol`，大小写敏感、不做归一化（src/index.ts:1；test/index_test.ts:79-96,176-187）。
- 允许同一 handler 重复注册，对齐 Node EventEmitter 语义（test/index_test.ts:98-105）。
- `off(type, handler)` 用 `splice(indexOf(handler) >>> 0, 1)`：找不到时 -1>>>0 变为超大下标，splice 自然 no-op（src/index.ts:86）。
- Map 可由调用方注入并可预置 handler，`all` 对外可枚举（src/index.ts:46-52；test/index_test.ts:12-22）。

## 3. 帧循环与失效模型
- 不适用：无帧循环、无调度器、无时间驱动，全库仅 src/index.ts 一个源文件。
- `emit` 同步执行：先同类型 handler，再 '*' handler（src/index.ts:103-120；README API 说明）。
- 每次派发先 `.slice()` 再遍历，避免遍历期间增删监听器影响本次调用（src/index.ts:106-110,115-119）。
- 【推演】无 try/catch：某 handler 抛错会中断本次 emit 的剩余回调（含 '*'），错误向调用方传播；测试未覆盖。
- 无失效/脏标记/批处理概念，事件即调即达（src/index.ts 全量）。

## 4. 渲染管线
- 不适用：无 DOM、无 canvas、无渲染器，不产出任何 UI（README 与 src/ 仅事件库）。
- README 示例以 console.log 演示事件消费，无任何渲染路径（README Usage）。

## 5. 布局
- 不适用：无布局、几何、尺寸计算代码；devDependencies 仅测试与构建链（package.json）。

## 6. 文本
- 不适用：无文本测量、排版、字体或输入法处理，全库无相关符号（src/index.ts 全量）。

## 7. 输入与无障碍
- 不适用：无键盘/指针/无障碍语义，仅为通用事件通道，事件名与载荷由调用方定义（src/index.ts:5-9）。
- 可承载自建输入事件（如 on('keydown', ...)），但库不做输入语义或 ARIA 处理（【推演】；README 示例仅 'foo'）。

## 8. 主题 / 材质 / 视觉
- 不适用：无主题、样式、材质、颜色或视觉状态；零运行时依赖（package.json）。

## 9. 动画
- 不适用：无补间、时间轴或缓动实现，无相关符号（src/index.ts 全量）。

## 10. 独特能力（与原生 UI 相关）
- 通配订阅：`on('*', (type, evt) => ...)`，在同类回调之后触发（src/index.ts:113-119；README API）。
- 整体清空：`emitter.all.clear()` 一句即可移除全部监听（README Usage）。
- 事件键支持 symbol 与任意大小写字符串，不做归一化（src/index.ts:1；test/index_test.ts:92-96）。
- 重复监听合法；`off` 只移除首个匹配，`off(type)` 清空该类型（test/index_test.ts:100,138-157）。
- 注册表可注入、可枚举，便于测试预置与跨模块共享（src/index.ts:46-52）。
- 体积契约：README 宣称 gzip <200B、零依赖、IE9+，并有 compressed-size CI（.github/workflows/compressed-size.yml）。

## 11. 对 Apex 的缺口与启示
- Apex 已有 apex-reactive 的 signal/computed/effect/flush（crates/apex-reactive/src/reactive.rs:76-149）与平台事件循环代理 Dispatcher（crates/apex-platform/src/dispatcher.rs:23；multi_window.rs:337），但抽查 apex-reactive/apex-runtime 未发现以 `"*"`/wildcard 命名的通配订阅通道——缺口是可观察全部事件的旁路总线。
- 可验收：Apex 事件总线在 typed 订阅之后调用 '*' 观察者，实参为 (event tag, payload)。
- 可验收：重复订阅允许；按 handler 身份退订只移除首个匹配；另提供按 tag 清空。
- 可验收：事件 tag 大小写敏感，并支持符号/枚举标签（Rust 侧以 Tag 枚举或 &'static str 承载）。
- 可验收：注册表可注入、可快照、可整体清空，供测试与 Inspector 录制。
- 差距警示：mitt 无退订令牌、无弱引用，忘退订即泄漏（【推演】自源码）；Apex 应绑定 Owner/dispose（crates/apex-reactive/src/owner.rs:40-49），不要照搬。
- 以上 Apex 结论为跨仓抽查，非全仓证明；标注为【推演/未全面验证】。

## 12. 证据与已读文件
- README.md；package.json；tsconfig.json（全文）。
- src/index.ts（123 行，全文）。
- test/index_test.ts（204 行，全文）；test/test-types-compilation.ts（78 行，全文）。
- 交叉核对：crates/apex-reactive/src/reactive.rs、crates/apex-reactive/src/owner.rs、crates/apex-platform/src/dispatcher.rs（Apex 侧）。
- 仓库元信息：git log / git describe（3.0.1-1-g6b41670）。

---

# 49. vue-router

## 0. 快照
- 版本 5.6.1（`packages/router/package.json`）；MIT；TypeScript + Vue 3 组件；安装示例为 `vue-router@5`（README.md）。
- 源码规模：`packages/router/src` 共 186 个 `.ts`（含 tests），51,583 行 TS；目录文件合计 193 个。
- 仓库为 pnpm workspace monorepo：`packages/{router,docs,playground,playground-file-based,experiments-playground}` + `perf-checks/`、`scripts/`（根 package.json workspaces）。
- 深度 D：模块级，未逐文件；精读 10 个核心文件、部分浏览 8 个。

## 1. 定位与架构
- Vue 3 官方路由器（src/index.ts:1-4）；本身不做 UI 绘制，渲染完全交给 Vue 运行时（DOM/Vapor）。
- 分层：`router.ts` 编排；`matcher/` 纯路径匹配（tokenize → 评分/正则 → matcher）；`history/` 三种历史后端；`RouterView`/`RouterLink` 组件；`typed-routes/`；`experimental/`；`unplugin/`、`volar/`。
- 公共 API 面（src/index.ts）：`createRouter`、`createWebHistory/HashHistory/MemoryHistory`、`createRouterMatcher`、`useRouter/useRoute`、`RouterLink/RouterView`、`onBeforeRouteLeave/Update`、`isNavigationFailure`、`START_LOCATION`、注入键与大量类型。
- 经典与实验实现并存：`Router` 类型可被 `TypesConfig` 整体替换（router.ts:175-180），`experimental/index.ts` 另导出 `experimental_createRouter`、`ScrollRestoration`、`createFixedResolver`、`onRouteRendered`。
- 构建产物含 ESM/CJS/global、Node 变体，以及 unplugin 的 vite/rollup/webpack/esbuild/rolldown 适配（packages/router/package.json；src/unplugin）。

## 2. 核心数据结构
- `normalizeRouteRecord` 产出：path、components、children、redirect、aliasOf、beforeEnter、`instances{}`、`leaveGuards`/`updateGuards`（Set）、`enterCallbacks{}`、不可枚举 `mods`（matcher/index.ts:419-455）。
- 匹配单元 `RouteRecordMatcher`：`record`、`score: number[][]`、`keys`、`children`、`parent`、`alias`（matcher/pathMatcher.ts:11-46）。
- 路径 token：Static / Param / Group；Param 带 `regexp`、`optional`、`repeatable`（pathTokenizer.ts:6-30）。
- `RouteLocationNormalized(Loaded)`：path/fullPath/query/hash/params/matched/meta/name/redirectedFrom；`matched` 是父→子记录链，驱动嵌套视图、守卫裁剪与 meta 合并（types 导出；matcher/index.ts:246-375）。
- `HistoryState` 仅允许 JSON 类值（string/number/boolean/null/undefined/递归数组），pushState 不接受 symbol/function（history/common.ts:7-26）。

## 3. 帧循环与失效模型
- 无帧循环；导航是 Promise 管线，由 `push/replace`、`routerHistory.listen` 回调或 `install` 首次导航触发（router.ts:485、813、1088）。
- 守卫顺序固定：beforeRouteLeave → 全局 beforeEach → beforeRouteUpdate → 路由 beforeEnter → beforeRouteEnter → 全局 beforeResolve → afterEach（router.ts:636-775）。
- 取消模型：新导航改写 `pendingLocation`，旧管线在每个阶段后执行 `checkCanceledNavigation`，身份不等即抛 NAVIGATION_CANCELLED（router.ts:417-424、618-634）。
- 响应式失效：`currentRoute` 与 `routesVersion` 均为 `shallowRef`；addRoute/removeRoute/clearRoutes 自增版本，使依赖 `resolve()` 的 computed 重新计算（router.ts:200-205、240-260、274-283）。
- 就绪状态一次性：`isReady()` 挂起直到 `markAsReady()`；错误也会标记就绪并拒绝（router.ts:984-1005）。
- RouterView 以 `watch(..., { flush: 'post' })` 在渲染后触发 `beforeRouteEnter` 回调（RouterView.ts:117-145）。

## 4. 渲染管线
- RouterView 的 render 函数取 `route.matched[depth].components[name]`；无组件则渲染默认 slot（RouterView.ts:212-224）。
- 用 `h(ViewComponent, {...routeProps, ...attrs, onVnodeMounted/Updated, ref})` 渲染，不包裹额外 DOM；`inheritAttrs:false` 手动透传（RouterView.ts:195-230）。
- 路由 props 三态：`true` 传 params、函数以 route 调用、对象原样传入；按命名视图独立配置（RouterView.ts:249-257）。
- slot 可完全接管：`<RouterView v-slot="{ Component, route }">` 返回自定义渲染（RouterView.ts:305-310）。
- `onVnodeSettled` 逐层下探异步组件 subTree，确认根节点在 app 容器内且 Suspense 落定后才回调 `onRouteRendered`（RouterView.ts:232-266）。
- 无自绘、无绘制命令列表；VDOM 与 Vapor 共用同一状态机（RouterView.ts:42-56 注释）。

## 5. 布局
- 布局=组件嵌套，无盒模型/约束/定位系统；嵌套深度即 RouterView 层级（RouterView.ts:88-100）。
- 空 `components` 的透传记录会被跳过，深度沿 matched 链前移，再经 `viewDepthKey` provide 给子视图（RouterView.ts:88-104）。
- 命名视图实现同层多出口：`components:{default,sidebar}` 与 `<RouterView name="sidebar">` 按 name 取用（RouterView.ts:42-50、216-219）。
- 实例复用：同一组件实例跨路由复用时，旧记录的 leave/update 守卫迁移到新记录（RouterView.ts:120-140）。
- 无滚动容器/虚拟化；仅有 scrollBehavior 的滚动坐标与元素锚点（scrollBehavior.ts:1-90）。

## 6. 文本
- 手写路径词法：`:param`、`?` 可选、`*`/`+` 可重复、括号自定义正则、转义；非法路径抛 `ERR (state)/buffer`（pathTokenizer.ts:49-180）。
- 手写 URL 解析/序列化，刻意不用 URL/URLSearchParams，注释称后者慢 2-5 倍；parseURL 处理 ?/# 次序、相对路径、hash 解码（location.ts:54-119）。
- 查询串独立 `parseQuery/stringifyQuery/normalizeQuery`，可通过 options 替换为 qs 等（query.ts:56-152；router.ts:80-110）。
- 路径优先级评分：Root=90、Segment/Static=40、Dynamic=20、自定义正则 +10、通配 -50、可重复 -20、可选 -8、strict +0.7、大小写敏感 +0.25（pathParserRanker.ts:103-116）。
- 匹配器按 score 二分插入；同分时后代先于祖先，仍同分时新路由后插（matcher/index.ts:658-705）。
- 编码层 encodePath/encodeParam/encodeQueryKey/encodeQueryValue/encodeHash/decode 以内部 API 导出（src/index.ts:141-150）。

## 7. 输入与无障碍
- RouterLink 默认渲染原生 `<a href>`；仅 exact active 时设 `aria-current`（默认 `page`，可配置），并加 active/exact-active class（RouterLink.ts:67-75、299-335）。
- `shouldHandleLinkClick` 放行：修饰键（meta/alt/ctrl/shift）、`defaultPrevented`、非左键、`target="_blank"`（RouterLink.ts:401-419）。
- `custom` 模式不渲染 `<a>`，语义与键盘完全由调用方负责（RouterLink.ts:319-321）；源码无键盘/焦点管理【推演】依赖原生锚点。
- 滚动恢复：浏览器 `scrollRestoration='manual'`；savedPosition 仅在首次或非 push 时读取；scrollBehavior 在 nextTick 后执行并校验导航仍为当前（router.ts:207-210、776-810、1007-1028）。
- 实验版已将 scrollBehavior 标记 deprecated，改为 `ScrollRestoration` + `useScrollRestoration()`（experimental/router.ts:145-147；experimental/index.ts:22-34）。

## 8. 主题 / 材质 / 视觉
- 无主题/材质/颜色/字体系统；唯一视觉契约是两个 CSS 类钩子，可经 props 与全局 options 覆盖（RouterLink.ts:299-317；experimental/router.ts:161-167）。
- `meta` 沿 matched 链浅合并（子覆盖父），供宿主做标题/权限/主题，路由器自身不消费（matcher/index.ts:494-500）。
- View Transition API：链接导航可把 push 的 Promise 交给 `document.startViewTransition`（RouterLink.ts:208-223）。
- 滚动 `behavior` 透传给 scrollTo，可 `smooth`（scrollBehavior.ts:9-24、90+）。
- 无任何视觉绘制代码；DOM 输出只有 `<a>` 与视图组件根节点（RouterLink.ts:319-335；RouterView.ts:212-310）。

## 9. 动画
- 无动画引擎；路由切换动画由 Vue `<Transition>`/`<KeepAlive>` 包裹 RouterView 完成，源码仅做误用告警（RouterView.ts:344-358）。
- View Transition 为唯一内建过渡钩子，时长/曲线交由 CSS/宿主（RouterLink.ts:208-223）。
- 异步组件/Suspense：先等 vnode settle 再报告渲染完成，避免过渡期间误触发（RouterView.ts:239-266）。
- 平滑滚动仅是 scrollTo 的 `behavior` 参数，无路由级时间线（scrollBehavior.ts:9-24）。
- 未发现手势、惯性或物理动画代码。

## 10. 独特能力（与原生 UI 相关）
- 三套历史后端（web/hash/memory）+ 可自定义 `RouterHistory`，能映射到原生窗口/页面栈。
- 声明式路由表：嵌套、别名、命名视图、动态 addRoute/removeRoute、记录级重定向、空组件透传。
- 数据化评分匹配器：静态 > 参数 > 通配，二分插入，支持增量增删。
- 可取消异步守卫管线 + 明确失败分类（aborted/cancelled/duplicated/redirect/matcher-not-found）。
- `matched` 链同时驱动嵌套视图、守卫裁剪、meta 合并与链接 active 判定。
- 类型安全路由（RouteMap）+ 文件式路由 unplugin + volar；实验数据加载器与 resolver。

## 11. 对 Apex 的缺口与启示
- 缺口（Apex 侧是否已有待验证）：无 Location 值对象与匹配器、无导航取消令牌、无嵌套 outlet 的 depth/matched 注入、无链接修饰键放行与 aria-current 语义。
- 可验收能力：①Location 纯值对象 + 纯函数 resolve()；②导航返回 Promise 且可被取消；③matched 链驱动嵌套视图；④锚点链接语义（href/aria-current/修饰键）；⑤scrollBehavior(to,from,savedPosition)。
- 可移植设计：用 `routesVersion` 版本号使依赖 resolve() 的 computed 失效，适合 Apex 的脏标记/响应式层（router.ts:200-205）。
- 评分表把路由优先级数据化（PathScore 整数比较器），可原样移植，无字符串排序歧义。
- 明确不属于路由器职责、Apex 不应照搬：主题、排版、布局引擎、动画时间线，均由宿主承担。
- 若 Apex 只有单视图，则整套路由属过度设计，先评估是否只需“视图栈 + 可恢复状态”【推演】。

## 12. 证据与已读文件
- 全读/精读：`README.md`、`package.json`、`packages/router/package.json`、`packages/router/src/index.ts`、`packages/router/src/router.ts`、`packages/router/src/RouterView.ts`、`packages/router/src/RouterLink.ts`、`packages/router/src/matcher/index.ts`、`packages/router/src/history/common.ts`、`packages/router/src/useApi.ts`。
- 部分读：`matcher/pathTokenizer.ts`(1-120)、`matcher/pathParserRanker.ts`(1-150)、`matcher/pathMatcher.ts`(grep)、`errors.ts`(1-120)、`location.ts`(1-120)、`scrollBehavior.ts`(1-100)、`query.ts`(grep)、`experimental/index.ts`、`experimental/router.ts`(140-172)、`unplugin/index.ts`、`route.schema.json`。
- 未读：`docs/`、`playground/`、`perf-checks/`、其余测试；故 E2E/性能结论未验证。
- 计数：`find src -name '*.ts' | wc -l` = 186；`wc -l` 合计 51,583（含测试）。

---

# 50. anime.js

## 0. 快照
- 版本 5.0.0（package.json:3）；MIT；ESM JavaScript（package.json:50），源码用 JSDoc + tsconfig 做类型检查。
- 规模：src/ 共 72 个 .js、15,439 行（find src -name '*.js' + wc -l）；dist/ 为构建产物（约 2.9MB）。
- 顶层目录：src、dist、examples、tests、scripts、assets、.github（ls）。
- 定位：浏览器动画引擎，README 自述支持 CSS/SVG/HTML/WebGL/WebGPU/Canvas2D；examples/tests/dist 未逐文件。

## 1. 定位与架构
- 单一入口 src/index.js 汇总导出 timer/animation/timeline/animatable/draggable/scope/events/engine/easings/layout/utils/svg/text/waapi/types。
- 分层：Engine（主循环）→ Timer/JSAnimation/Timeline（可嵌套时钟）→ Tween（属性级补间）→ core/values 解析 + core/render 写入；播放控制与渲染分离。
- core 提供时钟、目标解析、值分解、颜色/单位、transform 缓存；adapters 允许外部类注册属性 getter/setter（src/adapters/registry.js:1-10）。
- 【推演】无虚拟 DOM、无布局树、无独立合成器；状态挂在 DOM/JS 对象与 Timer 双向链表上。

## 2. 核心数据结构
- Clock：双向链表 _head/_tail + _next/_prev，所有 Tickable 共用一条调度队列（src/core/clock.js:28-56）。
- Timer：_startTime/_currentTime/_iterationTime/_duration/_iterationDuration/_delay/_fps/_speed/_priority/_running/_cancelled（src/timer/timer.js:173-305）。
- Tween：普通对象，含 _ease/_fromNumber/_toNumber/_fromNumbers/_toNumbers/_strings/_unit/_modifier/_tweenType/_valueType/_composition/_isOverridden/_keyStart/_keyEnd（src/animation/animation.js:677-707）。
- 枚举：tweenTypes、valueTypes、tickModes、compositionTypes（replace/none/blend/muted）（src/core/consts.js:17-66）。
- 目标元数据用 Symbol 缓存 isDom/isSvg/transforms/replaceLookups；replace 归属用逐目标 lookups（src/core/consts.js:68-95；src/core/targets.js:45-151）。
- 值统一分解为 {t,n,u,o,d,s}：类型/数值/单位/操作符/数字数组/字符串数组（src/core/values.js:215-255）。

## 3. 帧循环与失效模型
- 单例 Engine 继承 Clock；浏览器用 requestAnimationFrame，Node 用 setTimeout（src/engine/engine.js:39-40, 161-176）。
- update 遍历链表，按每个 tickable 的 _fps 调 requestTick；帧槽=1000/fps，半帧容差，提前帧最多回拨 1%；跳过的帧累计到 _skippedTime，下次渲染补上（src/engine/engine.js:70-104；src/core/clock.js:87-101；src/core/render.js:200-201）。
- 失效门：只有 forcedTick、跨越可见时间区间、或回退到起点才写值；被覆盖/关键帧区间外的 tween 将 _currentTime 设为 NaN，重新拥有属性时必写（src/core/render.js:246-264）。
- 长帧或手动跳转超过 globals.tickThreshold=200ms 时强制全量渲染（src/core/render.js:219-220；src/core/globals.js:81）。
- 文档隐藏自动 pause/resume；resume 用 holdLateTimers 校正迟到计时器，避免时间倒退（src/engine/engine.js:172-187）。
- 每帧末尾 additive.update() 汇总 additive 补间（src/engine/engine.js:101；src/animation/additive.js:41-46）。

## 4. 渲染管线
- render 先算迭代/循环/方向/缓动，再分发；全为对象数值的动画走 renderSimpleTweens 快路径，其余走通用循环（src/core/render.js:63-105, 108-425）。
- 按 valueType 组装：数值、单位、颜色（RGB 平方插值再开方，伪线性空间）、复杂字符串（src/core/render.js:258-310）。
- 写入分发：adapter setter → JS 对象赋值 → SVG setAttribute → transform 缓存 → CSS style → CSS 变量 setProperty（src/core/render.js:315-355）。
- transform 每目标每帧只拼一次字符串，最后统一刷 style.transform（src/core/render.js:331-372；src/core/transforms.js:87）。
- 第二条后端：waapi.animate 把属性写成 keyframes，经 $el.animate 交给 Web Animations API；transform 用 CSS.registerProperty 注册的自定义属性（src/waapi/waapi.js:205-220, 329；src/waapi/composition.js:70）。
- 【推演】Canvas/WebGL/three.js 不内建，需要 adapter 或示例自行接入。

## 5. 布局
- AutoLayout 是 FLIP：record() 记录旧快照，DOM 变更后 animate() 对比 old/new 状态（src/layout/layout.js:1100, 1215, 1239）。
- 快照保存盒模型、内联样式、transform，支持节点复用与状态还原（src/layout/layout.js:423-440, 740-833）。
- 默认 350ms、inOut(3.5)；支持 swapAt/enterFrom/leaveTo 三类状态动画，默认 opacity（src/layout/layout.js:1111-1132）。
- 记录 display/visibility/position/left/top/width/height/maxWidth 等布局属性；IMG/VIDEO/CANVAS 用 scale 过渡（src/layout/layout.js:1127-1162, 386-398）。
- 动画期间静音 CSS transition；transform 交给 WAAPI，其余属性用 Timeline，最后 timeline.sync(transformAnimation, 0)（src/layout/layout.js:250-286, 1749-1771）。

## 6. 文本
- TextSplitter 用 Intl.Segmenter 做词/字素切分；按行切分时克隆节点并测量 getBoundingClientRect（src/text/split.js:41, 213-235, 430-470）。
- 模板 {value}/{i}，生成 span 并打 data-line/data-word/data-char；支持 lines/words/chars、includeSpaces、debug（src/text/split.js:46-49, 167-205）。
- accessible 默认 true：插入视觉隐藏的原文 span，并给所有拆分 span 加 aria-hidden（src/text/split.js:81, 246, 475-486）。
- 生命周期：字体 ready 后自动重拆，支持 addEffect/refresh/revert（src/text/split.js:265-310）。
- scrambleText 用种子随机与字符集做乱码过渡（src/text/scramble.js:43-75）。

## 7. 输入与无障碍
- Draggable 监听 touch/mouse 事件；按 (pointer:fine) 选择 3px/7px 拖拽阈值（src/draggable/draggable.js:687-710, 950-954）。
- 支持容器/滚动边界、snap、释放弹簧、速度/摩擦、cursor 与 grab/drag/release/settle 回调（src/draggable/draggable.js:220-330）。
- onScroll 以滚动进度驱动 seek/play/pause，含阈值、enter/leave、双向同步；容器用 ResizeObserver 刷新（src/events/scroll.js:423-477, 857-960, 232）。
- Scope 的 mediaQueries 会在媒体查询变化时 refresh 并重跑构造器（src/scope/scope.js:87, 107-150）。
- 缺口事实：全库 grep 未发现 keydown/keyup 与 prefers-reduced-motion；Draggable 无键盘路径，a11y 仅文本拆分的 aria-hidden。

## 8. 主题 / 材质 / 视觉
- 无主题/材质/token 系统（src 文件树无对应模块）；视觉参数直接来自每个动画的参数与 CSS。
- 颜色解析/插值、CSS 变量、transform 组合、复杂字符串（filter/clip-path 等）是主要视觉能力（src/core/values.js:215-255；src/core/render.js:258-310）。
- additive 组合支持多动画叠加（src/animation/additive.js:41-46）。
- 可切换 WAAPI 后端；WebGL/three.js 视觉需 adapter/示例接入，不在核心包（src/adapters/registry.js:1-10）。

## 9. 动画
- animate(targets, params) 是主入口；参数含 duration/delay/ease/loop/alternate/reversed/frameRate/playbackRate/composition/modifier/各回调（src/animation/animation.js:841；src/core/globals.js:39-65）。
- 关键帧支持数组帧与百分比帧，统一转换为属性级 tween 序列（src/animation/animation.js:146-237）。
- 时间线位置支持数字、标签、`<`/`<<`、+=/-=/*=；sync() 可把子时间线挂到其他动画（src/timeline/position.js:42-77；src/timeline/timeline.js:394-435）。
- 缓动：eases 注册表、cubicBezier、steps、WebKit 弹簧求解器；stagger 支持 grid/axis/from/random/seed（src/easings/spring/index.js:55-59；src/utils/stagger.js:90-120）。
- 播放控制：play/pause/reverse/alternate/seek/restart/complete/revert/cancel/stretch，then 可 await（src/timer/timer.js:385-572）。
- 组合 replace/none/blend/muted；Timeline 用 takeover 决定重叠属性归属（src/core/consts.js:50-66；src/timeline/timeline.js:522-600）。

## 10. 独特能力（与原生 UI 相关）
- 布局：FLIP 自动布局，含进入/离开/交换；验收宽高与位置连续过渡无跳变。
- 文本：splitText 行/词/字拆分 + 可访问原文；验收 aria-hidden 与字体加载后重拆。
- 图形：SVG drawable/morphTo/motionPath 沿路径与形变（src/svg/drawable.js:111；src/svg/morphto.js:21；src/svg/motionpath.js:88）。
- 交互：Draggable 惯性/弹簧/吸附/容器，onScroll 滚动进度同步；验收 release 后 settle 与双向滚动回调。
- 运行时：Animatable 按属性独立补间，Scope 根/默认值/媒体查询隔离，可整体 revert（src/animatable/animatable.js:41-161；src/scope/scope.js:107-150, 229）。
- 集成：Promise 化播放、WAAPI 委托、adapter 注册、时间线位置 DSL；验收 await 完成与多动画同属性合成。

## 11. 对 Apex 的缺口与启示
- 【推演】Apex 若无非 DOM 的属性级 Tween/值分解管线，需补 number/unit/color/complex 与 setter 抽象；验收任意 UI 属性可插值且不侵入渲染器。
- 需核对 Apex 是否已有帧槽调度：per-animation fps、跳帧累计、迟到帧防倒退；验收 120Hz 屏跑 60fps 动画不抖动。
- 需组合/归属语义：replace/blend/mute + takeover；验收多动画同属性时写入顺序确定、可中断恢复。
- 需 FLIP 布局动画：布局前后快照与 enter/leave/swap；验收列表重排、增删无跳变。
- 需文本拆分与无障碍策略；anime 缺 reduced-motion 与键盘路径，Apex 应补（当前仅 aria-hidden/隐藏原文）。
- 需 seek/refresh/stretch/revert/Promise 生命周期；验收热重载与中断动画可干净恢复。【推演】anime 的 DOM 写入层不可移植，可移植的是模型与调度算法。

## 12. 证据与已读文件
- 已读：README.md；package.json。
- 已读：src/engine/engine.js；src/core/clock.js。
- 已读：src/core/render.js；src/core/consts.js；src/core/values.js。
- 已读：src/timer/timer.js；src/animation/animation.js。
- 已读：src/timeline/timeline.js；src/layout/layout.js。
- 已读：src/text/split.js；其余 src 模块（targets、draggable、scroll、WAAPI、scope、animatable、SVG、easing 等）为接口级抽读，未逐文件。

---

# 51. Vue core
## 0. 快照
- 版本 3.5.47（`package.json:3`）；git HEAD `ce70d74e9`，`git describe` = `v3.5.47-1-gce70d74e9`。【事实】
- 语言 TypeScript + pnpm monorepo（`package.json:4-5`、`pnpm-workspace.yaml`）；engines Node ≥20（`package.json`）。
- 源文件 234 个 .ts/.tsx（`packages/*/src`，find 统计；packages-private 另有 9 个）；packages 约 6.2 MB。
- 顶层目录：`packages/`、`packages-private/`、`scripts/`、`changelogs/`；公共包 12 个：vue、runtime-dom/core、reactivity、shared、compiler-core/dom/ssr/sfc、server-renderer、vue-compat、runtime-test。
- 规模大，按模块级分析，未逐文件；D 级只读入口、调度器、渲染器与 DOM 运行时节选。

## 1. 定位与架构
- Vue 3 Web UI 框架核心：响应式运行时 + 模板编译器 + DOM 渲染器 + SFC 编译 + SSR（包结构与 README）。
- 分层：`reactivity` 可独立复用；`runtime-core` 宿主无关；`runtime-dom` 注入 `nodeOps`+`patchProp`；`vue` 全量入口把 `compiler-dom.compile` 注册进运行时（`packages/vue/src/index.ts:7-13,30-33`）。
- 宿主无关证据：`createRenderer`/`createHydrationRenderer` 由 runtime-core 导出（`packages/runtime-core/src/index.ts:130`）；runtime-dom 懒创建渲染器以利 tree-shaking（`packages/runtime-dom/src/index.ts:74-93`）。
- SFC 管线独立：`parse`/`compileScript`/`compileTemplate`/`compileStyle`（`packages/compiler-sfc/src/index.ts:4-9`）；SSR 另有 `renderToString`（`packages/server-renderer/src/index.ts:6`）。

## 2. 核心数据结构
- VNode：type/props/key/ref/scopeId/children/component/dirs/transition/el/anchor/target/shapeFlag/patchFlag；特殊类型 Fragment/Text/Comment/Static（`packages/runtime-core/src/vnode.ts:65-73,149-215`）。
- ShapeFlags：ELEMENT/FUNCTIONAL_COMPONENT/STATEFUL_COMPONENT/TEXT_CHILDREN/ARRAY_CHILDREN/SLOTS_CHILDREN/TELEPORT/SUSPENSE/KEEP_ALIVE（`packages/shared/src/shapeFlags.ts:1-13`）。
- PatchFlags：TEXT/CLASS/STYLE/PROPS/FULL_PROPS 等位掩码（`packages/shared/src/patchFlags.ts:19+`）。
- 组件实例：uid/type/parent/root/appContext/vnode/subTree/effect/update/job/render/provides/ids/scope/propsOptions（`packages/runtime-core/src/component.ts:326-416`）。
- 响应式：ref/computed（链式 Dep+版本号）、reactive（Proxy+targetMap）、ReactiveEffect+EffectFlags（`packages/reactivity/src/index.ts`、`dep.ts:67,240`、`effect.ts:41,87`）。
- EffectScope 归组可停副作用；AppContext 持有 components/directives/provides/mixins（`packages/runtime-core/src/apiCreateApp.ts:174-177`）。

## 3. 帧循环与失效模型
- 无帧循环：帧由浏览器拥有，Vue 以事件→微任务批处理驱动；唯一 rAF 用于 Transition 双帧等待（`packages/runtime-dom/src/components/Transition.ts:364-366`）。
- 写入触发 Dep.notify→effect.scheduler→`queueJob`；组件 job 为 `effect.runIfDirty`、id=uid（`packages/runtime-core/src/renderer.ts:1647-1655`、`scheduler.ts:110`）。
- 队列按 uid 二分插入（父先子后、pre watcher 紧邻组件）、QUEUED 位去重；postFlushCbs 独立；`Promise.resolve()` 微任务 flush（`scheduler.ts:54-64,89-132,136`）。
- `nextTick` 返回当前 flush Promise；递归更新上限 100（`scheduler.ts:64-78`）。
- 无时间片/优先级通道；只按组件树顺序与 pre/post 两类相位调度。

## 4. 渲染管线
- 模板→render 函数：`baseCompile` = parse + transform + codegen（`packages/compiler-core/src/compile.ts:67`）；预设含 once/if/memo/for/expression/slotOutlet/element/text（同文件 32-56）。
- 编译期优化：元素 transform 打 PatchFlags、收集 dynamicProps；静态提升与 `stringifyStatic`（`compiler-core/src/transforms/transformElement.ts:756-775`、`compiler-dom/src/index.ts:20`）。
- 运行时 createVNode/h→mount/patch；patchElement 按 PatchFlags 走 class/style/props/text 快路径；块树只 patch 动态子节点（`renderer.ts:849,997,1043`）。
- 子节点 diff：无 key 顺序 patch；有 key 双端 + 最长递增子序列最小移动（`renderer.ts:1853,2055-2057,2633`）。
- 宿主操作由 RendererOptions 提供；DOM 实现含 SVG/MathML 命名空间、Trusted Types policy、template 克隆（`runtime-dom/src/nodeOps.ts:9-42`）。
- patchProp 分派 class/style/事件/DOM prop/attr；支持 `.`/`^` 前缀、custom element、true-value/false-value（`runtime-dom/src/patchProp.ts:25-81`）。
- 水合复用 SSR DOM；异步组件支持 idle/visible/media/interaction 四种水合时机（`runtime-core/src/hydrationStrategies.ts:29+`）。

## 5. 布局
- 无布局引擎：不算盒模型/坐标/约束，全部交给浏览器 CSS（包结构无 layout 模块）。
- 仅透传 class/style（`patchProp.ts:34-37`）；Scoped CSS 与 `v-bind()` CSS 变量由 SFC 编译器生成（`compiler-sfc/src/compileStyle.ts:114`）。
- `v-show` 通过写 `el.style.display` 参与布局（`runtime-dom/src/directives/vShow.ts:52`）。
- 无 measure/虚拟化/滚动锚定原语。【推演】Apex 必须自建布局与测量，Vue 无可移植实现。

## 6. 文本
- 编译期 `transformText` 合并文本/插值；`v-text`/`v-html` 为编译指令（`compiler-core/src/compile.ts:55`、`compiler-dom/src/index.ts:35-36`）。
- 运行时 Text vnode 对应 DOM Text 节点；无字体整形/断行/度量/双向文本。
- input/textarea 的编辑、IME、选区由浏览器原生控件负责，Vue 只做值同步。
- 【推演】Apex 文本栈需完全自持；可借鉴的只有插值 AST、转义与显式 `v-html` 逃逸口。

## 7. 输入与无障碍
- v-model 四套实现：text/checkbox/radio/select + dynamic 分派；text 支持 lazy/trim/number 与 compositionstart/end（`runtime-dom/src/directives/vModel.ts:61-95,150,216,232,365`）。
- 事件修饰符：stop/prevent/self/once/passive/capture + ctrl/shift/alt/meta/exact/按键别名（`runtime-dom/src/directives/vOn.ts:11,52,76`）。
- 事件 patch 用 invoker 复用 add/removeEventListener，并解析 Once/Passive/Capture 后缀（`runtime-dom/src/modules/events.ts:36-85`）。
- 无障碍仅有 WAI-ARIA 属性的 JSX 类型声明（`runtime-dom/src/jsx.ts:49+`）；ARIA 作为普通 attr 透传；无焦点管理/语义树/屏幕阅读器桥。
- 【推演】Vue 依赖浏览器原生 a11y；原生框架不能沿用，需自建语义树与焦点系统。

## 8. 主题 / 材质 / 视觉
- 无设计令牌/主题/材质系统；视觉由 CSS、类名与内联样式及浏览器合成决定。
- CSS 变量桥：`useCssVars` 订阅并写内联 `--var`（`runtime-dom/src/helpers/useCssVars.ts:16,21,202`）；SFC `v-bind()` 编译为 CSS 变量。
- 无阴影/模糊/材质降级与颜色空间管理；仅 class/style 字符串或对象 diff。
- 【推演】Apex 的 SDF/材质/主题管线与 Vue 无可比层。

## 9. 动画
- BaseTransition 定义钩子与模式（default/out-in/in-out），由平台渲染器实现动画（`runtime-core/src/components/BaseTransition.ts:34,63,317`）。
- DOM Transition 用 CSS 类阶段 `*-enter-from/active/to`、`*-leave-*`，双 rAF 保证起始帧（`runtime-dom/src/components/Transition.ts:139-147,221,364-366`）。
- 支持 JS 钩子、appear、持久化模式（v-show）与 TransitionGroup（文件存在，未逐行读）。
- 无时间线/弹簧/关键帧引擎；复杂动画交给 CSS 或用户代码。

## 10. 独特能力（与原生 UI 相关）
- 编译期 VDOM 优化：PatchFlags + dynamicProps + block tree + 静态提升/字符串化，可按位跳过无关 diff。
- 宿主无关 custom renderer：非 DOM 目标可复用整套 runtime（runtime-test 以测试 nodeOps 验证，`packages/runtime-test/src/index.ts:16-29`）。
- 细粒度响应式：Dep 链 + 版本号 + computed 懒求值 + effectScope 生命周期归组。
- 内建异步编排：Suspense/Teleport/KeepAlive/defineAsyncComponent（`runtime-core/src/index.ts:115-122`）。
- SFC 编译宏：`<script setup>`、defineProps/Emits/Model/Options/Slots、响应式 props 解构（`compiler-sfc/src/compileScript.ts:123-127,168`）。
- 选择性水合四策略（`hydrationStrategies.ts:29+`）与 Web Components 封装（shadow DOM，`apiCustomElement.ts:55,65`）。

## 11. 对 Apex 的缺口与启示
- 缺口候选（Vue 有、Apex 待核对）：KeepAlive 缓存、Teleport 跨层挂载、Suspense 异步边界；Apex 现状未验证。
- 可借鉴：invalidation→微任务单次 flush、按组件深度排序、QUEUED 去重、runIfDirty 跳过未脏效应；Apex 的 Signal/Effect 可加同构批处理门。
- 可借鉴：PatchFlags/dynamicProps 用于“单控件属性级脏字段列表”，在 Apex 脏瓦片之上再细化重绘粒度。
- 不可照搬：无帧循环/VSync，微任务 flush 不等于帧节拍；Apex 的 FramePacer/RedrawGate 更完整（Apex README）。
- 不可照搬：布局/文本/IME/无障碍/主题在 Vue 全由浏览器提供；Apex 必自研（Apex README 已列 layout/text/AccessKit/CSS 引擎）。
- 验收项：①父先子后批量更新一帧只 flush 一次；②未变依赖组件 0 次重渲染；③跨层 Teleport 后事件与焦点顺序正确；④异步组件挂载/水合策略可配置。
- 验收项：⑤KeepAlive 切换保留状态并触发 activated/deactivated；⑥SFC 宏级 props 解构保持响应性。

## 12. 证据与已读文件
- 已读（节选，12 个）：`rea/core/README.md`、`rea/core/package.json`、`packages/vue/src/index.ts`、`packages/runtime-core/src/index.ts`、`packages/runtime-core/src/scheduler.ts`、`packages/runtime-core/src/renderer.ts`、`packages/reactivity/src/dep.ts`、`packages/runtime-dom/src/index.ts`、`packages/runtime-dom/src/patchProp.ts`、`packages/runtime-dom/src/directives/vModel.ts`、`packages/runtime-dom/src/components/Transition.ts`、`/Users/nianjiu/Worksapce/apex/README.md`。
- 其余（vnode/component/shapeFlags/patchFlags/compile.ts/compileScript/BaseTransition/useCssVars/apiCustomElement 等）仅 cat/grep 关键行，未全文读；标【推演】处为判断非实测。
- 未验证：Apex 各项能力现状与 Vue 行为对照；测试与基准未运行。

---

# 52. Less.js
## 0. 快照
- 版本 4.9.1（根 `package.json:4`、`packages/less/package.json:3`）；语言 JavaScript ESM（`"type": "module"`），Node >=18（`packages/less/package.json` 的 engines）。
- 规模（实测）：`packages/less/lib` 下 113 个 JS、约 16003 行；全仓排除 node_modules 的 JS/TS 共 253 个（含 test/scripts）；`packages/test-data` 647 个文件（约 2.9MB）。
- 顶层：`packages/`（less、test-data、test-import-module）、`scripts/`、`config/`、`.github/`、`.husky/`、`.vscode/`；单包工程，pnpm workspace。
- 定位：【事实】CSS 预处理器/编译器，产物为 CSS 文本 + source map，不是 UI 运行时（`README.md`、`packages/less/package.json` 的 keywords/bin）。

## 1. 定位与架构
- 【事实】工厂式组合根：`lib/less/index.js:20-32` 组装 Environment、SourceMap、ParseTree、ImportManager，再派生 render/parse。
- 【事实】三段式编译：`render` 内部调 `parse`，完成后 `new ParseTree(root, imports).toCSS(options)`（`lib/less/render.js:26-39`）。
- 【事实】平台分叉：`lib/less-node/index.js:13-24` 挂 FileManager/UrlFileManager/PluginLoader/fs；`lib/less-browser/index.js` 提供 DOM 样式表加载、缓存、watch。
- 【事实】插件是横切扩展点：PluginManager 收集 visitors、pre/postProcessors、fileManagers（`lib/less/plugin-manager.js:5-16`，getter 见 :104-134）。
- 【推演】架构本质是「递归下降解析器 + AST 求值器 + 多趟访问者 + 序列化器」，与 UI 引擎共享 AST/Visitor 模式，但不含布局与绘制。

## 2. 核心数据结构
- 【事实】AST 基类 Node 持有 `parent`、`rootNode`、`fileInfo`，反向父指针用于作用域查找与报错定位（`lib/less/tree/node.js:80-102`）；序列化入口 `toCSS`/`genCSS(context, output)`（:136-160）。
- 【事实】节点 40+ 种，统一从 `lib/less/tree/index.js:46-56` 导出：Ruleset、Selector、Declaration、MixinCall/Definition、Media、Extend、Color、Dimension、Unit、DetachedRuleset 等。
- 【事实】Ruleset 是作用域单元，缓存 `_variables/_properties/_lookups`（`lib/less/tree/ruleset.js:57`）；`variables()` 顺序归并规则（:351-376），`variable()` 取声明后惰性求值（:401）。
- 【事实】EvalContext 携带 `frames` 作用域链、math/parens 栈、媒体栈等（`lib/less/contexts.js:58-63`；类型定义见 `tree/node.js:27-52`）。
- 【事实】ImportManager 用 `contents`、`files`、`queue` 三张表去重并缓存导入（`lib/less/import-manager.js:24-31`）。

## 3. 帧循环与失效模型
- 【不适用】无帧循环/调度器：一次 render 完成 parse→eval→toCSS 即结束（`lib/less/render.js`，全文无 requestAnimationFrame/tick）。
- 【事实】Node 与 CLI 无内建 watch；仅浏览器端 `less.watch()/unwatch()` 用 `setInterval` 轮询（`lib/less-browser/index.js:154-185`）。
- 【事实】浏览器增量靠缓存：以路径 + lastModified + modifyVars 命中 CSS（`lib/less-browser/index.js:112-130`）。
- 【推演】失效粒度是整文件重编译，无脏节点级失效；Apex 若做样式热更新需自建依赖图与局部重算。

## 4. 渲染管线（本项目为编译管线）
- 【事实】递归下降解析器 2998 行，`parsers` 表驱动（`lib/less/parser/parser.js:425`）；解析期即启动 ImportVisitor 处理 @import（:388-389）。
- 【事实】求值阶段：`root.eval(evalEnv)`，变量/混入/运算在此展开（`lib/less/transform-tree.js:85`）。
- 【事实】访问者固定顺序：JoinSelector → MarkVisibleSelectors → Extend → ToCSS（`transform-tree.js:45-48`）；插件 visitor 可按 pre/post 插入（:49-84）。
- 【事实】输出阶段：`genCSS` 拼 CSS；sourceMap 分支交 SourceMapBuilder，支持内联 base64 与 `sourceMappingURL` 注释（`lib/less/source-map-builder.js:4-66`）。
- 【事实】后处理：pluginManager 的 postProcessors 依次改写 `result.css`（`lib/less/parse-tree.js:104-109`），并汇总 imports 列表供依赖输出。

## 5. 布局
- 【不适用】Less 不做盒模型、测量或排版；Dimension 只是数值参与运算。
- 【事实】最接近「布局扁平化」的是 JoinSelectorVisitor：`joinSelectors` 将嵌套选择器展开为完整路径并生成 `paths`（`lib/less/visitors/join-selector-visitor.js:22-40`）。
- 【事实】@media 冒泡/合并由 ToCSSVisitor 处理（`lib/less/visitors/to-css-visitor.js:121`、:225）。
- 【推演】对 Apex 可借「路径展开」生成控件组合选择器，但几何布局仍须依赖引擎自身 Flex/Grid。

## 6. 文本
- 【不适用】无字体、字形、shaping、换行与行高度量；文本仅作为字符串/关键字节点。
- 【事实】字符串能力仅 `e/escape/replace` 等少量函数（`lib/less/functions/string.js:6-17`），无排版能力。
- 【事实】UnicodeDescriptor 节点表示 `U+` 范围（`lib/less/tree/index.js:46-52`）。
- 【推演】Apex 文本栈无法从 Less 复用；可参考的只是「函数注册表 + 类型判定」的扩展与报错模式。

## 7. 输入与无障碍
- 【不适用】无事件、焦点、键盘、语义树或 ARIA 概念。
- 【事实】可参考错误链路：LessError 包装 AST 位置与文件信息（`lib/less/less-error.js`，imports 传入见 `parse-tree.js:19`）；浏览器另有 ErrorReporting/LogListener。
- 【推演】Apex 可复用「文件:行:列 + 源片段」的诊断格式，用于样式/主题编译错误。

## 8. 主题 / 材质 / 视觉
- 【事实】颜色是数值模型：Color 支持多通道与压缩输出（`lib/less/tree/color.js:75-83`），注册 mix/contrast/argb/tint/shade 等（`lib/less/functions/color.js:337-447`）。
- 【事实】主题覆盖路径：`globalVars`/`modifyVars` 注入变量（`lib/less/default-options.js` 注释），实现见 `transform-tree.js:30-41`；浏览器 modifyVars 参与缓存键（`less-browser/index.js:112-130`）。
- 【事实】单位代数：Dimension 支持跨单位运算与换算（length→px、duration→s、angle→rad，`dimension.js:94-162`）。
- 【推演】token 编译 + 变量覆盖可迁到 Apex 主题构建；材质/着色器/合成仍属引擎侧，Less 无对应物。

## 9. 动画
- 【不适用】无时间轴、缓动、插值或合成器；`transition`/`animation` 仅作为普通声明透传。
- 【事实】插件层唯一的「过程」是 visitor 与 pre/post 处理器，能改写声明但不驱动时间（`plugin-manager.js:104-134`）。
- 【推演】Apex 动画模块无法从 Less 获得实现，最多借变量/函数做参数化生成。

## 10. 独特能力（与原生 UI 相关）
- 惰性变量：先用后定义、递归定义显式报错（`lib/less/tree/variable.js:29-71`）。
- 混入即函数：MixinDefinition 支持默认参数/可变参数/@arguments，以 frames 注入求值（`mixin-definition.js:213-244`）。
- 作用域链：Variable 顺序扫描 `context.frames`，同名近作用域优先（`variable.js:55-72`）。
- 选择器展开与 extend：join-selector-visitor + extend-visitor 完成嵌套扁平化与继承。
- 单位代数：Dimension 可做 px/em/%/时间/角度运算与换算（`dimension.js:94-162`）。
- 可插拔函数表：functionRegistry 支持 inherit/create，全局注册 12 组函数（`functions/index.js:16-30`；`function-registry.js:1-38`）。
- 导入与 URL 重写：ImportManager + rewriteUrls/rootpath/urlArgs（`default-options.js:52-70`）。
- source map 与 postProcessor：可作为样式编译器诊断与扩展基线。

## 11. 对 Apex 的缺口与启示
- 【推演】缺口 1：Less 无布局/绘制/事件/无障碍，不能补 Apex 的 UI 能力；只能补「样式语言与编译期求值」。
- 【推演】缺口 2：无增量失效；Apex 做热重载需在 Rust 侧建 AST 依赖图，按变量/规则局部失效。
- 可验收 1：给定嵌套选择器，输出扁平化后的完整选择器列表。
- 可验收 2：给定变量覆盖（modifyVars），输出重编译后的主题 CSS 且缓存键区分。
- 可验收 3：实现可继承的函数注册表与单位/颜色运算，覆盖 mix/tint/shade 与 px/em/% 换算。
- 可验收 4：编译错误返回 `文件:行:列` 结构化诊断，并可导出 source map。
- 【推演】不建议照搬：2998 行递归下降 + JS 单线程整文件编译，与 Apex 实时帧预算模型冲突。

## 12. 证据与已读文件
- 已读清单（≤12 个代表文件；其余为 grep/片段抽读，模块级未逐文件）：
- `README.md`
- `packages/less/package.json`（根 `package.json` 同阅）
- `packages/less/lib/less/index.js`
- `packages/less/lib/less/parse.js`
- `packages/less/lib/less/render.js`
- `packages/less/lib/less/parse-tree.js`
- `packages/less/lib/less/transform-tree.js`
- `packages/less/lib/less/tree/ruleset.js`
- `packages/less/lib/less/tree/node.js`
- `packages/less/lib/less/plugin-manager.js`
- `packages/less/lib/less-browser/index.js`
- `packages/less/lib/less/default-options.js`

---

# 53. Galaxy（视觉集合）

## 0. 快照
- 【事实】`rea/galaxy` 为 11 个平铺分类目录、3802 个 HTML，无子目录/构建脚本/JS；MIT（README.md:5,24；LICENSE:1-3）。
- 【事实】find 实测：Buttons 1231、Cards 726、loaders 718、Toggle-switches 260、Inputs 226、Forms 180、Checkboxes 171、Patterns 103、Radio-buttons 102、Tooltips 62、Notifications 23，合计 3802（与 docs/GAP-ANALYSIS.md:763 一致）。
- 【事实】文件即元素：0 个 `<link>`、0 个 `<script>`；3369 个含内联 `<style>`，433 个无 `<style>`（抽查均为 Tailwind 工具类，仓库无运行时）；平均 93 行/文件，555 个 <30 行、112 个 >300 行，最大 loaders/Praashoo7_stale-bat-2.html 1468 行。
- 【事实】每文件首行统一注释 `<!-- From Uiverse.io by <author> ... Tags: ... -->`，文件名 `<author>_<形容词-动物-数字>.html` 全局唯一；抽样 55 个（每类 4–6 个 + 跨类专项）深读内联 CSS，另抽查 4 个无样式 Tailwind 样本。

## 1. 定位与架构
- 【事实】README 自述为 Uiverse.io 自动策展的 “collection of over 3000 unique UI elements”，PR 不受理、浏览回流官网（README.md:5-8,13-23）。
- 【事实】无框架、无组件 API、无状态机代码；元素 = 单文件 HTML + 内联 CSS（或 Tailwind 原子类）。【推演】它是“视觉招式库”，不能作为架构参照，只能做技法映射。
- 【事实】唯一元数据是 Tags 注释：button 1265、loader 704、card 704、simple 463、animation 385、hover 308、input 259、switch 248、gradient 193、tailwind 155、material design 139、minimalist 133、3d 114、neumorphism 112。
- 【推演】深度 C 的合理产出：把 3802 个招式压缩为 30–50 个交互/形态模式，再映射到 Apex token 与图元。

## 2. 核心数据结构（元素/分类）
- 【事实】分类 = 顶层目录名，元素 = 目录下平铺 HTML；无 manifest、无 index、无版本字段。
- 【事实】类名/关键帧名带随机数字后缀（`spin_51`、`load89234`、`glitch_4011`），降低与宿主 CSS 冲突（loaders/AbanoubMagdy1_hungry-elephant-87.html:15 等）。
- 【事实】433 个无 `<style>` 文件抽查均为 Tailwind 类名，如 Forms/Shamaun-Nabi_sour-fireant-94.html；仓库不含 Tailwind 运行时，裸打开无样式。【推演】此类元素不可直接使用，只能作布局意图参考。
- 【事实】与 Apex 的可对接面是 Apex 自带 CSS 子集（selector/伪类、--var、@media、@keyframes）；Galaxy 的类名并非契约。

## 3. 帧循环与失效（N/A）
- 【事实】静态 HTML/CSS 集合，无 JS、无帧循环、无渲染管线、无损伤/失效模型；本节 N/A。
- 【事实】“动画”完全交给浏览器 CSS 引擎：@keyframes 1356 文件、animation 1609、transition 2386、infinite 1145。
- 【推演】可迁移的是视觉状态机（hover/active/focus/checked），不是调度模型；Apex 的 css/stylesheet.rs:271-283 已能按 elapsed_ms 采样 @keyframes 并响应 reduced_motion。

## 4. 渲染管线（CSS 技法）
- 【事实】全量技法占比（/3802）：border-radius 2732（71.8%）、transform 2435（64.0%）、transition 2386（62.7%）、box-shadow 1823（47.9%）、animation 1609（42.3%）、@keyframes 1356（35.7%）、linear-gradient 998（26.2%）、::before 825（21.7%）、::after 613（16.1%）、filter:blur 290（7.6%）、radial-gradient 262（6.9%）、perspective 152（4.0%）、backdrop-filter 117、clip-path 119（均 3.1%）、conic-gradient 75、@property 3。
- 【事实】分类差异极大：loaders @keyframes 694/718（96.7%）、Notifications 23/23（100%）；Forms 16/180（8.9%）、Toggle-switches 37/260（14.2%）。
- 【事实】招式族：iOS 式 thumb 位移开关、border-color+rotate 旋转环、SVG stroke-dasharray 进度、mask/clip-path 揭幕、background-position 扫光、backdrop-filter 玻璃卡、preserve-3d 翻牌（Cards/vamsidevendrakumar_soft-shrimp-94.html:24-29）、inset 多阴影拟物与硬阴影 neubrutalism（Buttons/0xnihilism_quiet-dog-6.html:43,80）。
- 【推演】Apex 图元仅 Quad（SDF 圆角+feather，Solid/Vertical Fill）、Image、Path（crates/apex-scene/src/quad.rs:5-23；bitmap.rs:200-207）；无 transform/多层阴影/任意方向渐变/背景模糊，以上多数招式需降级或新增图元。

## 5. 布局
- 【事实】演示件普遍 250–400px 固定宽 + 页面居中；flex 为主，grid-template 仅 52 文件；clamp() 仅 3 文件。
- 【事实】尺寸单位混用 px/em/rem，em 多用于开关、点阵 loader 等比例缩放（如 Toggle 3.5em×2em）。
- 【推演】不能照搬固定尺寸与魔法值；Apex 接 4px 网格与 Comfortable/Compact 两档密度，只取元素内部比例关系。

## 6. 文本
- 【事实】排版技法：letter-spacing 417、text-transform 375、text-shadow 228、font-family 641（文件数），多为 system-ui/sans-serif/monospace，少量 Montserrat/Poppins 等 Web 字体但无 @font-face/link，实际不可保证加载。
- 【事实】字号直接写 px/em，无阶梯、无行高 token。
- 【推演】Apex 只吸收大写标签、字距、等宽数字（tabular_numbers）等手法；字号必须落 11/13/15/18/22 阶梯，字体统一走平台字体链。

## 7. 输入与无障碍
- 【事实】语义基础存在：`<button>` 1539 文件、`<input>` 974、`<label>` 696；但 checkbox 478/radio 121 多为隐藏 input + 装饰 span。
- 【事实】a11y 覆盖极低：aria-* 仅 95、role 42、tabindex 12；`outline: none` 477；prefers-reduced-motion 7、prefers-color-scheme 18；focus-visible 52 对 :focus 460。
- 【推演】Galaxy 不能作为无障碍范本；Apex 必须保留 2px+1px focus ring、完整状态矩阵（rest/hover/pressed/selected/focus/invalid/disabled）与 reduced-motion 折叠。

## 8. 主题/材质/视觉
- 【事实】颜色全部硬编码：25913 处 hex（6585 个唯一值）+13407 处 rgb/hsl；仅 553 文件用 CSS 变量；无运行时换主题机制。
- 【事实】材质/风格：box-shadow 1823、blur 290、backdrop-filter 117；Tags 中 neumorphism 112、3d 114、gradient 193；brutalist 硬阴影（4px 4px 0 + hover 8px 位移）。
- 【事实】Apex 侧：Theme 49 个 ColorToken + Mica/Acrylic/Smoke；ThemeMetrics 现为 radius 4/6/10、font 13/15/18、space 4/8/16、line-height 1.4（crates/apex-components/src/theme.rs:87-180,245-269）；docs 的 Theme v2 口径是 radius 4/8/10、字号 11/13/15/18/22、动效 150/250/400ms（docs/GAP-ANALYSIS.md:1189-1203）。
- 【推演】总体风格倾向：高饱和渐变 + 大圆角 + 漂浮阴影/玻璃 + 弹性动效，“作品集式”视觉优先，一致性与可访问性让位。
- 【推演】Galaxy 只贡献“效果意图”（玻璃、拟物、硬阴影、3D、渐变），不贡献色板/圆角/间距；高饱和渐变与私有圆角必须替换为 Apex token。

## 9. 动画
- 【事实】动画模式：rotate 360 旋转、scale+opacity 脉冲、translateY 弹跳、background-position 扫光、stroke-dashoffset 描边、rotateY 翻转；常见时长 0.3s(761)/0.5s(514)/1s(703)/2s(990)/3s(1182)，infinite 1145，弹性 cubic-bezier 常见。
- 【事实】loaders/Notifications 几乎全部依赖 @keyframes；Buttons/Cards/Toggle 以 transition 微交互为主。
- 【推演】落地时归并到 150/250/400ms + 4 条语义曲线，保留“节奏意图”而非原始时长；所有周期动画必须有 reduced-motion 静态替代。

## 10. 独特能力（视觉模式）
- 【事实】可归纳模式：neubrutalism 硬阴影、玻璃渐变卡（Cards/aadium_foolish-vampirebat-5.html:264 backdrop-filter: blur(50px)）、3D 翻牌、发光/脉冲 loader、mask 揭幕按钮（Buttons/barisdogansutcu_average-chipmunk-44.html mask SVG）、SVG 描边 spinner、拟物 iOS switch、conic 边框动画（Inputs/Akshdeep74644_dry-mouse-37.html:45 @property --angle）、103 个纯 CSS 纹理 Patterns。
- 【推演】它们是零依赖单文件形态资产；对 Apex 的价值是交互语法库（悬停位移、按压回弹、加载节奏、卡片层级），不是样式表。

## 11. 对 Apex 的缺口与启示
- 【事实】Apex 现状：css 子集支持 :hover/:active/:focus/:checked、--var、@media(prefers-color-scheme/reduced-motion)、@keyframes 采样（crates/apex-components/src/css/mod.rs:1-16；stylesheet.rs:271-283）；Element 仅暴露 background/foreground/radius/clip；Scene 仅 Quad/Image/Path。
- 【推演】零额外 draw call 可落地（单 Quad 内完成）：圆角、Solid/Vertical 渐变、feather 近似发光/阴影、alpha 透明度、hover/pressed/focus 换 token、文本字距/大写/等宽数字、单层 focus ring 变体。
- 【推演】需新增图元/shader 再评审：多重 box-shadow、backdrop-filter 玻璃、clip-path/mask 揭幕、conic/repeating 渐变、3D preserve-3d、SVG dashoffset 描边、逐帧渐变扫光。
- 【推演】≤10% 代表技法（30–50 个）建议：按钮位移+硬阴影回弹、卡片 hover 抬升、switch thumb 位移、输入下划线展开、checkbox 勾选缩放、radio 弹跳、tooltip 淡入、notification 摇摆/弹跳、loader 旋转/脉冲/描边。
- 【推演】风格偏差 ≤10% 三项判定（对齐 docs/GAP-ANALYSIS.md:1189-1203 与现有测试）：① 令牌合规率 ≥90%，视觉声明 token 引用占比，颜色硬编码 0 容忍（Galaxy 6585 个唯一 hex 不得进入），token linter <90% 即失败；② 数值偏差 ≤±10%，圆角/间距/字号/时长逐项对比最近 token（12px vs 10px=20% 失败；16px vs 15px=6.7% 通过但须 snap），覆盖值审计 + 1px 对齐；③ 截图 golden 像素差 ≤10%，LIGHT/DARK × 3 标签 × HUD 折叠/展开共 12 张，用 GoldenDiff::new(3) 通道容差 + 文本/动画 mask，mismatch_pixels/compared_pixels ≤10%（crates/apex-test/src/golden.rs:59-98）；另加 theme-tokens.txt 快照与 meets_wcag_aa 双门槛（crates/apex-components/tests/theme_tokens.rs:6-24,43），新增 token 必须登记评审。

## 12. 证据与已读文件
- 【事实】全量统计：find/wc -l/grep -rl 覆盖 3802 文件；技法计数与分类分布见 §4/§8。
- 【事实】抽样代表（每类）：Buttons 0xnihilism_quiet-dog-6、212004ALJI_strange-bat-74；Cards 1osm_little-insect-93、aadium_foolish-vampirebat-5；loaders aadium_friendly-puma-64、AbanoubMagdy1_hungry-elephant-87；Toggle Admin12121_strong-penguin-65；Inputs adamgiebl_hot-cat-14、Akshdeep74644_dry-mouse-37；Forms mi-series_spotty-goose-56、Praashoo7_brave-moose-56；Checkboxes adamgiebl_new-dingo-22；Patterns adamgiebl_curvy-earwig-79；Radio adamgiebl_hard-vampirebat-36；Tooltips escannord_spotty-jellyfish-36；Notifications Gianluks90_funny-impala-78。共 55 个深读 + 4 个 Tailwind 抽查。
- 【事实】Apex 锚点：theme.rs:87-180,245-269；css/mod.rs:1-16；css/animation.rs:1-60；css/media.rs:7-46；css/stylesheet.rs:271-283；scene/quad.rs:5-23；scene/bitmap.rs:200-207；apex-test/src/golden.rs:59-98；tests/theme_tokens.rs:6-24,43；docs/GAP-ANALYSIS.md:763,1039,1165-1224；docs/PERFORMANCE-OPTIMIZATION.md:700-760。
- 【推演】抽样覆盖约 1.4%（55/3802），未读文件以同质技法为主；无 JS 故无运行时/帧分析需求。

---

# 附录：图集审计报告（原独立审计文档，已合并）

> 原文内容完整保留；为统一目录，标题层级下移一级，原 TOC 锚点可能不再对应。

## REA 图集审计报告

> 审计对象：`docs/REA-ATLAS.md`（53 项目、5,332 行、317 条独特能力、315 条缺口）。
> 审计日期：2026-12-06。
> 方法：11 个子代理分组，每组 5 个项目；每条分片抽 4 条参考项目强事实 + 2 条「Apex 缺口/已有」断言，回到参考源码与当前 Apex 工作树逐条核对；另做跨文档一致性核对。
> 边界：静态源码与文档核对，未构建、未运行参考项目或 Apex 测试；强事实为抽样（约 225 条），不是 531 条全量；行号对当前快照有效。

### 0. 结论

1. **事实偏差存在且是系统性的**：抽样约 225 条参考强事实，约 **45 条**存在事实或数量偏差；抽样约 115 条 Apex 断言，发现约 **70 处假阴性/过度缺口**（Apex 已实现却被写成「无/缺」）、约 **4 处假阳性**（把可选能力写成默认/已有）。偏差集中在版本/计数口径、Apex 现状过期、G 编号误用三类。
2. **Apex 功能覆盖没有达到 100%**：按 GAP §16 自己的 134 条「100% 要求」能力，仅 **44 条完全实现（约 32.8%）**，54 条部分、36 条缺失；而图集 317 条能力里只有 **1 条**带 Apex 状态标记、**0 条**带 G 编号，无法从图集追溯覆盖。即使修正本文列出的过期状态（damage、49 token 等），仍远未达到 100%。
3. **图集不能直接当施工清单**：至少 8 个 G 编号在 Vello/ZMark 分片中被赋予与 §17 完全不同的含义；G24/G25/G1 等缺口状态已落后于代码；多处「Apex 无 X」未查当前代码。按图集施工会重复实现已完成能力，或漏掉真实缺口。

### 1. 覆盖率判定

#### 1.1 两个「100%」不是一回事

- **参考侧能力清单覆盖率**：是否把 53 个项目里与原生 UI 相关的能力枚举出来。图集有 317 条独特能力，名义上覆盖了各项目；但每项目只列 4–6 条，且 Galaxy 为 1.4% 抽样（55/3802），不能称为逐文件 100%。
- **Apex 实现覆盖率**：这些能力在 Apex 中「有/部分/无」。图集的 §10 几乎不写 Apex 状态，§11 只列部分缺口，因此**无法从图集判定实现覆盖率**；只能回到 GAP §16 和能力清单。

#### 1.2 GAP §16 的现状（文档自评，未逐条复测）

| 能力域 | ✅ | ◐ | ❌ | 合计 |
|---|---:|---:|---:|---:|
| 窗口与合成 | 5 | 6 | 1 | 12 |
| 渲染 | 6 | 4 | 7 | 17 |
| 布局 | 5 | 4 | 0 | 9 |
| 文本 | 6 | 3 | 3 | 12 |
| 输入与交互 | 6 | 3 | 1 | 10 |
| 控件目录 | 6 | 16 | 2 | 24 |
| 主题与视觉 | 0 | 6 | 8 | 14 |
| 动画 | 1 | 4 | 5 | 10 |
| 文档/编辑器/终端 | 3 | 5 | 7 | 15 |
| 状态/路由/事件/工程 | 6 | 5 | 9 | 20 |
| **合计** | **44** | **54** | **36** | **143** |

其中标为「100% 要求」的 134 行：**44 完全 / 54 部分 / 36 缺失**。混合状态行按行首符号计，换用「主状态」口径可能得到 44/51/39，差异不影响结论：**约 90/134 未达完全实现**。

#### 1.3 可追溯性

- 图集 §10 共 **317 条能力**：带「Apex 有/部分/无」或 G 编号的只有 **1 条**；带 G 编号的 **0 条**。
- §11 共 **315 条缺口**：215 条提到 Apex 或 G，但全图集只引用了 **8 个 G 编号**（G1–G5、G8、G21、G22），§17 共有 **54 个** G，**46 个从未在图集出现**。
- 结论：图集证明了「参考侧看过」，没有证明「Apex 侧逐项判定过」。100% 原生覆盖目前只是目标口径，不是已达成事实。

### 2. 参考项目侧：事实偏差（抽样）

以下为高/中置信、可直接复核的代表项；未列出的不代表无偏差。

| 项目 | 原文 | 实际 / 修正 | 证据 |
|---|---|---|---|
| Fluent-QT | 组件头 133 个 | 非 private 组件头 139 个 | `rea/Fluent-QT/src/components/**/*.h` |
| KerneTile | 355 个头/源、src 33,942 行 | 354 个；src 35,152 行 | `rea/KerneTile` find/wc |
| EUI-NEO | release 全部 `-fno-exceptions -fno-rtti` | vcd_viewer/gpu_image_probe 例外 | `CMakeLists.txt:127,137` |
| Jalium.UI | CssState≈StyleTrigger、CssBase≈StyleSetter | 层级更高，且缺 VisualState 映射 | `DependencyValueStore.cs:19-45,565-620` |
| Flutter | material 182 文件/175,947 行 | 顶层口径；递归 198/210,546 | `packages/flutter/lib/src/material` |
| iced | 38 个 pub mod；方法列表 | 37 个；漏 `title`（12 个方法） | `rea/iced/widget/src/lib.rs`；`program/src/lib.rs:60` |
| Slint | 快照缺版本/commit | 1.20.0 / MSRV 1.95 | `rea/slint/Cargo.toml:84-85` |
| Lapce | 语言 140 个 | `LapceLanguage` 128 个 | `lapce-core/src/language.rs` |
| ZMark | 7 个内置调色板；src 3.2 万行/116 .rs | 8 个（7 curated+Default）；src 46 .rs/38,086 行，全仓 116/57,183 | `zmark_app/src/theme.rs:100-109`；find 实测 |
| herdr | 24 种 agent 有声明式屏幕清单 | 24 种 agent，其中 22 种有清单 | `src/detect/mod.rs:71-120` |
| PySide | 109 个 typesystem XML | 103 个 | `find sources -iname '*typesystem*.xml'` |
| Tauri | 1,148 文件；14 个发布 crate | 1,119 文件；12 发布 + 2 内部 | `rea/tauri` find；`tauri-schema-*/Cargo.toml:5` |
| Mermaid | src 1006 个 TS/JS；非测试 610 | 987（887 ts+100 js）；约 603–606 | `packages/mermaid/src` |
| draw.io | 证据行号 | 抽查通过；§11 对 apex-canvas 描述过窄 | `crates/apex-canvas/src/lib.rs:10-19` |
| mind-map | 14 布局 id → 8 类 | 14 常量 / 12 映射 / 7 实现类（+Base） | `Render.js:46-71`；`constant.js:9-23` |
| LiveMD | 4 个内置主题 | 18 条（11 基名 × 明暗） | `builtin-themes.json`；`catalog.ts:6` |
| OpenMD | 58 TS/TSX + 13 RS = 71 | 58 + 12 = 70 | `src-tauri/src` find |
| Pero | Palette 46 色；仅两处动画 | 47 色；pero-agent-ui 另有 477 行动画 | `palette.rs:15-111`；`pero-agent-ui/src/diff_timeline.rs` |
| Motty | workbench 1,384 个 Go 文件 | 1,402（579 非测试 + 823 测试） | `internal/workbench` find |
| CodeMirror 5 | 301 个 JS | 含 test 301；源码 285 | `rea/codemirror5` find |
| ProseMirror | `search/src` 为空 | 该目录不存在，仅 `search/.rea_ok` | `rea/prosemirror/search` |
| KaTeX | 47 个函数定义 | 47 文件 / 69 次 `defineFunction` | `src/functions` 统计 |
| Element Plus | 版本未收敛 | 包 0.0.0-dev.1；CHANGELOG 2.14.9；快照 git 2.8.3-2195 | `package.json:3`；`CHANGELOG.en-US.md:5` |
| Naive UI | Tree/DataTable 默认虚拟化 | 仅 Select 默认 true；Tree/DataTable 默认 false | `Select.tsx:158-161`；`Tree.tsx:278`；`interface.ts:96` |
| Naive UI | 3489 文件 / 221,554 行 | 全文件 241,015 行；221,554 是 ts/tsx/vue 口径 | find/wc |
| Naive UI Pro | 154 个 vue/ts/tsx | 145（全文件 150） | `src+packages+mock` |
| Pinia | 161 个源文件 | 163 | `rea/pinia` find |
| vue-router | 错误也会标记 ready | 源码 `ready = !err`，出错不置 ready | `router.ts:984-1005` |
| Galaxy | 每文件首行统一注释；6585 hex；112 个 >300 行 | 注释位置不固定；按值归一小写 6335；>300 行为 111 | `rea/galaxy` 统计 |

### 3. Apex 侧：已实现却被写成缺口（假阴性）

这是最危险的偏差：会诱导重复开发。以下均以当前工作树为准。

| 图集断言 | 实际 | 证据 |
|---|---|---|
| 损伤区「❌ 未接/实现未接」（G1、Qt/cpui 分片） | 已端到端接入：`scene.damage()` → presenter `draw_with_damage` → GPU/软件/headless | `apex-runtime/src/desktop.rs:246-249`；`presenter.rs:105-115,170-181`；`apex-render/src/surface.rs:357-439`；`headless.rs:90` |
| Apex「仅 11 色 token」（Qt/Slint/ELY/cpui 等） | `ColorToken` **49** 个（29 语义 + 20 灰阶） | `apex-components/src/theme.rs:87-186`；`tests/theme-tokens.txt` |
| 「缺双环焦点 token」 | 已有 `FocusInner`，绘制 2px + 1px 双环 | `theme.rs:127,210`；`paint.rs:404-412` |
| 「缺闭式解弹簧」 | 已有临界/欠/过阻尼 `Spring` + Clock/ManualClock | `apex-runtime/src/animation.rs:73-124` |
| 「缺 stagger / FLIP / 时间线 / seek」 | 已有 `stagger`、`FlipAnimator`、`Timeline/Track/Player`、`Player::seek` | `animation.rs:204-355,429`；`transition.rs:117-236`；`lib.rs:26,74` |
| 「缺全局 MotionPolicy / reduced-motion」 | 已有 `reduced_motion`、CSS `prefers-reduced-motion`、Presence 降级 | `config.rs:172,296,375`；`css/media.rs:24`；`presence.rs:26-34` |
| 「缺惰性语义树/三平台桥」 | 已有增量 AccessKit TreeUpdate + accesskit_winit Adapter | `runtime/accessibility.rs:34-65`；`platform/desktop.rs:128` |
| 「缺 Relayout/Repaint Boundary」 | 已定义并导出 `DirtyBoundary(is_relayout/is_repaint)` | `apex-scene/src/damage.rs:16-62` |
| 「缺 16×16 脏瓦片」 | `DamageTracker` 即 16×16、3 矩形预算并被消费 | `damage.rs:6-12,68-110` |
| 「缺 GPU/CPU 自动降级」 | `Backend::Auto` 默认，GPU 失败自动落软件，另有恢复状态机 | `presenter.rs:15-22,61-83`；`recovery.rs:58-119` |
| 「缺下划线/删除线图元」 | 已有 `TextDecoration`、`decoration_rects` 并以 Quad 绘制 | `apex-text/src/shape.rs:139-182`；`paint.rs:392-397` |
| 「缺 SetValue」 | 已实现并声明 action；仅 `SetSelectionOffsets` 缺 | `accessibility.rs:95,231,279` |
| 「Apex 须自接 IME/软键盘/AccessKit」 | 已有 IME preedit/commit、`set_ime_cursor_area`、AccessKit、SoftKeyboardState | `platform/window.rs:247-256`；`runtime/input.rs:128-151`；`mobile_web.rs:27` |
| 「Apex 无插件化应用外壳」 | 已有 `Plugin`/`PluginCapability`/`PluginHost`（ACL、install/uninstall）；缺路由 resolveOptions 链与统一 dispose | `apex-app/src/plugin.rs:11,113,127,145-177`；`lib.rs:38` |
| 「Apex 无命名 store 注册表/插件扩展点」 | 已有 `StoreRegistry`、`StorePlugin`、`on_mutation` | `apex-app/src/store.rs:10-16,49-58,89-111` |
| 「Apex 无导航取消令牌/Location 值对象」 | 已有 `NavToken`、`GuardOutcome::Superseded`、`NavTarget/NavSnapshot`；缺 tokenized 路径匹配器 | `apex-app/src/navigator.rs:1-130,183-203` |
| 「Apex 无合并帧 + dirty 门控」 | 已有 `RedrawGate`、`FramePacer`、DamageTracker 且公开 | `pacer.rs:76-96`；`apex-runtime/lib.rs:68` |
| 「Apex 无 Markdown 编辑器状态机 / 渲染预算」 | 已有 EditorState + 增量 Markdown SourceBlock + 帧内 4ms 预算 + deferred 续跑 | `markdown_studio.rs:1-3`；`apex-markdown/src/incremental.rs`；`view.rs:16-18,391` |
| 「大文档无虚拟化 / 无增量重排」 | 已有 1000 万行 SizeTable、视口列表、脏区间重解析 | `apex-virtual/src/size_table.rs:3-6`；`virtual_list.rs:108-128`；`incremental.rs` |
| 「缺无头测试/A11y 查询」 | 已有 Harness + SceneQuery（role/label/hit_test） | `apex-test/src/harness.rs:28-34`；`query.rs:63-70` |
| 「Apex 需借用 xterm cell 模型」 | 已有 12B packed Cell、CircularList、ExtendedCell、DirtyRows、IME 桥 | `apex-terminal/src/cell.rs:50-136`；`grid.rs:105-196`；`circular.rs` |
| 「Apex 缺终端 bounded pump」 | 已有 `TerminalPump` 与 `PipeSession`，已解析 OSC 0/8/52 | `apex-terminal/src/pump.rs:1-5,43-197`；`parser.rs:146-152,378-398` |
| 「缺原子持久化」 | 已有 `.tmp` + `fs::rename` 原子写 | `apex-app/src/persist.rs:443-449` |
| 「缺偏好持久化」 | 已有 SettingsStore 原子落盘/schema/迁移/加密 | `persist.rs:118-298` |
| 「缺统一 layer manager」 | 已有 OverlayRoot：z-index、modal 栈、focus trap、scroll lock、ESC 顶层 | `apex-components/src/overlay.rs:252-377` |
| 「表单仅提交期校验」 | `ValidationTrigger` 有 Change/Blur/Submit 且已接线 | `form.rs:13-22,214-234` |
| 「Apex 无数学排版」 | 已有 MathMetrics/MathBox/layout_math 盒模型雏形，仅未接渲染、缺 vlist | `apex-markdown/src/math.rs:1-120` |
| 「Apex 无父子图/生命周期自动断连」 | Owner 有 children Weak 图、递归 dispose；Effect 随 Owner cancel；Subscription Drop 退订 | `apex-reactive/src/owner.rs:13-18,49-64`；`reactive.rs:102-121`；`apex-app/src/bus.rs:20-27` |

**假阳性代表**：
- Naive UI 分片称 Tree/DataTable 默认虚拟化，实际默认关闭。
- egui 分片称 TextSystem 全局 LRU 会跨窗口抖动，实际每个窗口独立 `TextSystem`。
- 「pacer 每帧推进两次」在 GAP/PERF/图集 floem 分片仍作为现状；当前 `view.rs` 每帧只取一次 deadline，telemetry 每帧一次 `pacer.schedule`，需复测而不能继续引用旧数字。

### 4. 逻辑错误与踩坑

1. **G 编号语义冲突（高）**：Vello 分片把 G1 当「覆盖表示」、G2 当「离屏合成」、G3 当「共享光栅 IR」、G4 当「每帧数据复用」；ZMark 分片把 G1 当「Mermaid 兼容」、G2 当「同步滚动」、G3 当「同帧测量」。这些与 §17 的 G1 损伤区、G2 合批、G3 视图失效、G4 布局缓存完全不同。引用 G 号前必须写全称。
2. **过期状态被多处分片复制（高）**：11 token、damage 未接、pacer 双推进、无插件、无 NavToken、无 Store、G24/G25。根因是分片以 `docs/GAP-ANALYSIS.md` 为 Apex 事实源，而该文档本身过期，且未回查代码。
3. **主语缺失导致「参考项目缺口」被读成「Apex 缺口」（中）**：Mermaid §11 前两条写「缺口：无保留场景图、无增量失效」，按章节标题会被理解为 Apex 缺口，实际 Apex 四项都有。
4. **模块级抽查写成全量结论（中）**：Qt/Flutter/Jalium 等分片自称模块级，但 §10/§11 用全称判断；Galaxy 仅 1.4% 抽样，却被用于 100% 视觉能力清单。建议每条能力标注「已读/抽查/推断」。
5. **证据标记不一致（中）**：§14.2 要求【事实】/【推演】；15 个 A 级分片【事实】计数为 0，只标【推演】；全图集 531【事实】、227【推演】、36「未验证」。读者无法区分「读过源码」与「从架构推断」。
6. **行号与路径漂移（中）**：GAP 锚点大量偏移（375→377、379→381、973→976 等）；14 处绝对路径 `/Users/nianjiu/...` 写进正文，换机器/换目录即失效；部分引用文件不存在（ProseMirror `search/src`、LiveMD `docs/` 为空、Mermaid shapes 路径缺 `rendering-util/`）。
7. **计数口径混用（中）**：Flutter material 顶层 vs 递归、MyGo ui 顶层 vs 全树、Naive UI 全文件 vs ts/tsx/vue、ZMark src vs 全仓、Tauri 文件数、Mermaid src 含 .jison。数字必须写「范围 + 命令口径」。
8. **版本口径未收敛（低-中）**：Element Plus 包 0.0.0-dev.1 / changelog 2.14.9 / git 2.8.3-2195；Mermaid 根 10.2.4 / 子包 12.4.0；Wails stable 3.0.0 + 前端 runtime nightly；Winc toolchain 1.99.1 vs MSRV 1.89。应写「快照版本 + 包版本 + 提交」。
9. **语义反向（低）**：vue-router 分片称「错误也会标记 ready」，源码是 `ready = !err`；这类反向错误比数字错误更难发现。
10. **能力域标题误导（低）**：47–50 篇沿用「与原生 UI 相关」，内容却是状态/事件/路由/动画库；应改为「应用工程能力」。
11. **「不适用」与「缺口」混淆（低）**：agyrs 等非 UI 项目按模板写 12 节，部分节以「不适用」代替；应明确标「不纳入 100%」而非算作缺口。
12. **施工风险（高）**：GAP §17 的 G1/G5/G12/G24/G25 已含过期状态；直接按 G 号施工会重复实现 damage、Spring、Store、stagger 等已完成项。修图集前必须先修 GAP 的状态源。

### 5. 修正优先级

#### P0（先修事实源，否则图集修了还会再错）

1. `docs/GAP-ANALYSIS.md`：ColorToken 11→49，并重判「令牌分层 ❌」；damage 全部改「已接入」，G1 关闭或改为「路径/透明场景回退全绘」；删除 pacer 双推进现状并复测性能表；插件/路由/Store/G24/G25 状态按当前代码更新。
2. 统一「Apex 事实源」规则：任何「Apex 无/缺」必须附当前工作树 `rg` 证据与日期；禁止只引 GAP 文档。
3. 修 G 编号：Vello/ZMark 的本地编号改为 `V-G1`…`Z-G1`… 或直接写全称；图集只允许引用 §17 的 G1–G54。

#### P1（图集可读性与可追溯性）

4. §10 每条能力增加三列：`Apex 状态（有/部分/无）`、`证据（文件:行）`、`G 编号`；317 条全部补齐，否则「100%」不可判定。
5. §11 重写已确认的假阴性（本报告 §3），把「缺口」收窄到真实剩余（PTY/selection/reflow/真彩色、富文档 schema/协同、语法折叠/补全、DataGrid 编辑、导图模型、数学 vlist/接入、PDF/媒体、图表族等）。
6. 为每篇加「快照口径」：参考项目版本/commit、读取深度（全读/模块级/抽样）、未读范围；模块级分片不得使用全量否定句。

#### P2（计数、引用与格式）

7. 按本报告 §2 重算计数；所有统计写命令与范围；统一用相对路径。
8. 修失效锚点（GAP 行号、Mermaid shapes 路径、ProseMirror search、LiveMD docs），并把「未验证」保留在结论旁而不是只放文末。
9. 统一标题与模板：`## 0 快照` vs `## 0. 快照`；47–50 的能力域标题；非 UI 项目的「不适用」标记。

### 6. 审计统计（分组）

| 组 | 项目 | 抽查强事实 | 事实/数量偏差 | 假阴性 | 假阳性 |
|---|---|---:|---:|---:|---:|
| G1 | 01–05 | 20 | 4 | 9 | 0 |
| G2 | 06–10 | 33 | 5 | 7 | 1 |
| G3 | 11–15 | 20 | 3 | 5 | 0 |
| G4 | 16–20 | 20 | 2 | 4 | 0 |
| G5 | 21–25 | 20 | 6 | 5 | 0 |
| G6 | 26–30 | 20 | 5 | 4 | 0 |
| G7 | 31–35 | 20 | 5 | 9 | 0 |
| G8 | 36–40 | 20 | 2 | 10 | 0 |
| G9 | 41–45 | 20 | 4 | 3 | 1 |
| G10 | 46–50 | 20 | 5 | 8 | 0 |
| G11 | 51–53 + 跨文档 | 12 | 4 | 6 | 2 |
| **合计** | **53** | **约 225** | **约 45** | **约 70** | **约 4** |

> 计数为抽样审计的保守估计；同一问题在不同分片重复出现时按分片计一次。假阴性含「完全假」与「部分成立但表述过度」两类。

### 7. 审计边界

- 未构建/运行 53 个参考项目，也未跑 Apex 测试；运行时性能、像素一致性、平台行为未复测。
- 只抽查约 225 条强事实，未覆盖图集全部 531 条【事实】；未抽查项仍可能有同类偏差。
- GAP §16 状态本身可能过期（已确认 damage、token、pacer、plugin、router 等），因此「44/134」是**文档自评**，不是最终实测覆盖率。
- 行号与文件树对 2026-12-06 工作树有效；参考项目或 Apex 更新后需重跑审计。

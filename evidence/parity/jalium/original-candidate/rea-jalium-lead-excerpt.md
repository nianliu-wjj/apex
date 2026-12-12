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


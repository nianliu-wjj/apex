# Apex 全量对标验收

**总门禁未通过；连续全面复检通过 0/3。**

> **2026-12-17 Windows 补记（不改判三平台总门禁 0/3）**：当前工作区已演进至 **28 个库/工具 crate + 3 个独立应用（`apps/*`）+ 根工作台**。本轮在 Windows 11 x86_64 实机完成了 T1–T3 修复、U1 AppKit FFI 条件隔离、U2 平台能力诚实化与 `apex-windows`/`PlatformRuntime` 主链路接线、U3 soak 预热与 fuzz CI 配置、U4 78 组件全量矩阵与 3 个独立应用无头验收、U5/U6 发布策略与 Storybook/Migration、U7 希伯来语 `he-IL` 与 6 语种 68 键 `.ftl` 资源、U8 缩放归一化测试、U9 Windows Release 体积翻案（`apex-workbench.exe` `7,459,328 B ≤ 7,830,000 B`，`hello.exe` `830,464 B`，45s 稳态 `20.28 MiB` +0.019%，`apex bench` `passed=true`）、U10 严格 `checklist-verify` 元数据校验以及生态缺口补强（Pinia Setup 零半成品残留/SSR 注水、Vue Router 优先级与锚点、Anime 嵌套/单位/回调、QR SVG+Alpha+Icon、Less import/guard/extend）。十框架完整上游范围、Galaxy 3,802 样例、60 分钟完整 soak、端到端冷启动 ≤95 ms、180 Hz 物理显示、三平台真机读屏录屏以及 macOS/Linux 真机复测仍未完成，故整体完整复检维持 **0/3**。

[MirUI Q24.8 核心](mirui/fixed-point-windows/README.md)已实现私有定点表示、比例与普通算术、舍入、双向整数比较、Debug 和既有 Point/Rect 的精确坐标桥接。Windows 实际 core debug 全目标/全特性、release fixed_point、私有表示 doctest 与 Clippy 均通过，两个默认 profile 分别执行 9 项 fixed 测试，另有 1 项 doctest。正式归档 121 个文件，保留原 35 项候选、28 项修订、首次格式和审计语法失败、同轮 Dock 失败与最终实际 core 结果；离线审计核验原字节、观察的完整 692 文件守卫和四份实际 Git 源码。该阶段未实现 Fixed64、高级数学、MRVM/live 绑定，未进行原生 UI、macOS/Linux、像素或性能验收，不计完整 MirUI 或整体通过。

[Floem 作用域频道与 Windows 双窗](floem/scoped-windows/README.md)已接入作用域 Signal、可取消的后台频道、弱回调和外部唤醒。冻结 682 文件源码下，最终六项检查全部通过，四 crate 回归 535 通过、1 已有忽略；五次先前编译或 Clippy 失败完整保留。作用域频道 GPU/软件及共享 Fluent GPU/软件共四组真实原生运行通过，验证同时可见的两个窗口、FIFO 重复值、第一窗关闭后另一窗继续更新及关闭后的弱句柄拒绝。归档保留原 115 项候选与最终原始记录，不包含 EXE 文件。该阶段只证明所列功能，完整 Floem、十框架、组件生态、像素、性能和物理显示仍未通过；后续 Dock 与水印改动不刷新该冻结源码结论。

[Jalium.UI 26.11.2 全仓](jalium/README.md)已固定全部 5,491 个 blob、348 个官方 Git tree 和完整源码 ZIP 身份，保留官方元包、第三方与生成源码、完整导航及原始失败。旧 34 份源码审查失效的记录继续保留，新 revision2 独立捕获 34 份源码与 44 处定位。词法声明与八组选定能力不作为完整功能分母；属性 metadata/coerce、JALXAML/live 结构补丁、CSS 高级选择器、DataGrid 实际编辑和窗口化接线、LSP 进程、vertical/ruby 与全部原生、平台和性能仍待实现及验收。

[Watermark Windows 两轮原生](watermark/native-windows/README.md)已保留全部原始截图、RGBA 图集、窗口与点击记录、失败日志和固定 677 文件源码身份。第二轮六案例 × GPU/软件全部 12 次有效并完成 clicks 0→1，但八个文字案例仍有严格 frame/tile 像素差异；四个 empty/alpha0 案例通过。第一轮 GPU default 被遮挡而拒绝，其余 11 次有效。完整原严格比较结果均为 false；新只读审计通过只表示归档与独立重算一致。[后续进程观察](../validation/windows-2026-12-12-process-observation/README.md)澄清 Chromium 窗口信息不足以认定遮挡者为 Chrome 浏览器，历史完整身份仍未证实。字体文件等价、完整 Watermark 属性、其他原生 DPI、物理显示及性能仍待验收。

[Windows 窗口 ID 边界](../validation/windows-2026-12-12-window-ids/README.md)已接入检查式分配、排队/存活 ID 预留、关闭后复用和清理。676 路径稳定源码下，最终三 crate 回归为 339 通过、3 已有忽略，Clippy、格式和构建通过；另有隐藏窗口 1 组、GPU/软件动态双窗 8 组及共享 Fluent 双窗 2 组原生通过。首轮 rustc 访问违例与归档准备失败完整保留。该阶段不证明全部多窗口行为、像素或性能达标。

[Fluent-Qt 1.13.2 全仓](fluent-qt/README.md)已固定 2,255 个文件、350 个官方 Git tree 和 12 份官方声明清单，完整 ZIP、逐文件源码与历史 Apex 定位分别复核。五项正式只读审计通过；完整 QML 范围继续保留，旧台账的十三项排除不继承。词法候选与重叠声明清单不作为完整功能分母，原生材质、QML、Python 绑定、WebAssembly 和完整组件行为仍待实现与验收。

[Windows 六十秒逐帧配对诊断](../performance/windows-2026-12-11-paired-frames/README.md)已冻结六次 GPU/Software 原生采集及历史 674 路径 release 身份。仅一组 Software 满足完整采集和无遮挡要求，原预算仍失败；其余五组保留遮挡、实际尺寸变化或缺少完整记录的拒绝结果。三份完整 CSV 已独立重算严格连续判据，不把被拒绝样本转换为通过。显示器 165 Hz，180 Hz 物理显示仍未通过；后续功能改动尚需新的 release 全场景实测。

2026-12-11 用户确认新增 MirUI 后的[十框架完整范围](acceptance-scope-2026-12-11.md)，`ui` 指 `shadcn/ui`；对标版本继续截至 **2026-12-11 的各项目最新稳定版**。MirUI 沿用裸机 MCU、NuttX、ESP32、MIRX 格式四项旧排除，其余完整覆盖。[原九框架](framework-versions-2026-12-11.md)、[MirUI](mirui/README.md)与[组件/生态](ecosystem-versions-2026-12-11.md)的官方版本和源码身份已核对冻结。Galaxy 没有稳定发布，用户明确批准 `adbd2adde0a299a3956ea288fb444ec01891ca41` 公开快照为完整基线。版本冻结不证明功能覆盖；下面收录的旧固定版本差分是独立子项证据，不能替代最新稳定版全量验收，也不缩减验收范围。

- 十个框架均须完整验收：**GPUI、CPUI、Floem、Fluent-Qt、NSH、MyGo、Viva、egui、Jalium.UI、MirUI**。当前没有一个框架具有覆盖完整上游范围的验收证据。[GPUI 0.3.0 全仓](gpui/README.md)已核对 533 个文件身份与公共 API 候选，图像剪贴板已完成 Windows 原生读写及原格式恢复验收；[CPUI 0.2.1 全仓](cpui/README.md)已核对 451 个文件并确认软件多缓冲损伤追补、Fluent 国际化和触摸文本选区缺口。[Floem 0.2.0 全仓](floem/README.md)已核对全部 243 个文件与官方完整 Git tree，建立 19 行选定定位并确认 ICO、作用域跨线程唤醒、终止回调等实际边界；原生 Reopen 在冻结上游是空分支。三者仍须展开宏、检查可达性和平台条件，再逐项建立行为与 Apex 映射；词法候选不是功能分母。其他项目继续补齐完整上游清单，不得用已实现的 Atlas 子集折算全量覆盖。
- 组件与生态：Element Plus、Naive UI、**shadcn/ui**、Pinia、mitt、Vue Router、Less、Anime.js、Galaxy。须分别补齐公开组件、变体、状态、交互及适用的辅助功能，或生态库的完整可观察行为。同一个 Apex 实现可复用，但须逐项证明各参考契约。[Crema 台账](../crema/README.md)只证明其独立范围；不替代各上游组件目录。Less 已补嵌套与局部变量，并通过 [4.9.1 父选择器与变量插值差分](less/README.md)；复杂函数、mixin、guard、import、extend 等仍未完整覆盖。[mitt 原生同步派发](mitt/README.md)已与冻结源码完成 38 行差分；TS 类型/API 和浏览器发行未覆盖。[Pinia 4.1.0 选项式 store](pinia/README.md)已通过 6 步状态与补丁通知差分、9 步同步/异步动作订阅差分；已补动态状态工厂与可重入重置，官方 22 个基本场景中原生核对 21 个投影场景，另 7 个工厂副作用场景完整核对；首次抛错后保留半成品注册实例、共享根状态、hydrate/SSR、Setup store、销毁与 Vue 集成仍未完整覆盖。[Vue Router 5.7.0](vue-router/README.md)已复跑 63 步 URL/重定向、59 步记录与嵌套别名身份、82 步斜杠/大小写选项及 44 个链接激活与 ARIA 差分，补齐 46 步动态注册、移除、替换及历史重匹配差分；完整路径语法与优先级、完整 RouterLink 与对象/函数重定向、锚点滚动与浏览器/Vue 集成仍待验收。[Anime.js 5.0.1 时间轴定位](animejs/README.md)已复跑 16 组原定位差分，补齐 80 组有符号分数定位与 28 组数值边界差分；嵌套、时间单位、属性、回调及浏览器后端等尚未完整覆盖。
- [Galaxy](galaxy/README.md)：先逐个复刻并验收 Atlas §53 的 **3,802 个样例**；全部通过后再验收互不相同的视觉与交互能力。目前 Windows 样例通过 1/3,802、三平台通过 0/3,802。不把抽样、样式原语命中或文件收录计为复刻通过。

[最新稳定版组件入口清单](component-catalog/README.md)已核对 Element Plus / Naive UI 完整发布包、公共入口及局部 Apex API 映射；没有组件功能通过结论。[二维码标准编码与原生图像子集](qr-code/README.md)已替换伪矩阵和占位文字，105 份矩阵/错误与四份完整 RGBA 差分、场景 ImageQuad/可访问角色及缓存验证通过；随后 [Windows 原生全像素](qr-code/native-windows/README.md)四例 × GPU/软件共八次最终核验全部零差异，并修复 opaque/透明软件与 GPU 的分数 DPI 图像采样。Naive 精确 size/padding、alpha、SVG/icon、外部扫描等仍未完成。旧组件目录是 `755523e` 的源码定位快照，二维码声明路径已变化，不将旧 hash 用于新实现。水印与上传仍有实际缺口，其他组件须逐项提取属性、事件、插槽、模型与无障碍契约并验收。

[Naive UI 文本水印](watermark/text-tiles-windows/README.md)已从占位文字接入实际字形、透明 RGBA 重复图集、原点旋转、gap/offset、分数 DPI、挂载节点缓存和叶节点命中透传。九项聚焦测试通过，最终组件回归为 191 通过，应用回归为 93 通过、1 已有忽略，Clippy/格式检查通过；该应用回归在后续 Fluent binding 应用之前执行。完整 Naive 水印、浏览器像素对照、原生显示与性能仍待验收。

[Naive 水印真实浏览器参考](watermark/browser-reference-windows/README.md)已运行未经修改的 Naive 2.45.3 / Vue 3.5.34，六案例 × 五档 deviceScale 共 30 组，173 次 CLI 操作成功。原 PNG、浏览器解码 RGBA、截图、trace、身份和失败记录完整保存；514 项原记录检查及 1,178 项正式 artifact 核验通过。底层点击、空/零 alpha 和 gap 墨迹都有实际参考，Canvas 最终字体文件仍未独立确认；CLI 传递工具链含 alpha。该 deviceScale 为浏览器仿真，尚未比较 Apex、验收原生五 DPI、物理显示或帧率。

[Windows Edge debug 水印参考](watermark/debug-browser-windows/README.md)于 2026-12-12 完成八组案例和 37 次真实 CLI 操作，使用截至 2026-12-11 冻结的 Naive UI 2.45.3 / Vue 3.5.34。空内容在 0° 时透明，在 ±90° 时保留边框，45° 时部分清除；cross 复用同一 PNG 并保留两层相位。原 215 项 artifact、PNG、浏览器解码 RGBA、截图、trace、命令和首次失败原字节保存，正式归档为 222 个文件；只读审计支持实际工作树、Git index 与 HEAD。netstat 仅保存筛选后的端口行，未保存完整输出，不能离线重做筛选。该参考尚未与 Apex 对照，不计组件、像素、原生显示或性能通过，整体完整复检仍为 0/3。

[NSH 0.9.0 全仓](nsh/README.md)已核对全部 3,894 个文件与 495 个官方 Git tree，保存完整多语言源码清单、43 个 Cargo manifest 与 32 个选定语义定位。实际缺口包括 QuickJS/TSX 运行链、字符终端 UI 宿主、Ed25519 证书和持久撤销、平台嵌入与 cssVars/theme 导入；词法候选不作为功能分母。原始 dirty 源码快照与日志保留不变，三个正式只读审计通过。

[Viva 0.6.12 全仓](viva/README.md)已核对全部 3,320 个文件与 277 个官方 Git tree，保存 Go/原生/构建元数据和 43 个选定源码定位。原始候选与正式归档的 whole/review/artifact 审计均通过，14 份 dirty Apex 源码快照及准备期失败记录保持原字节。Dock、Table 输入与排序、worker 热更新、Web、秘密存储和 WebView 生命周期仍有实际缺口；现有路径几何缓存不再沿用旧 REA 文档列为缺失。源码文件和公开 API 候选不是功能分母。

[egui 0.38.0 全仓与独立发布 crate](egui/README.md)已核对官方仓库全部 936 个文件、175 个 Git tree，以及 registry 包的 152 个文件。仓库标签和发布 crate 的源 commit 不同，分别固定，不推断行为等价。27 个选定文件、41 个定位和 15 份 Apex 原字节快照已归档；四项正式只读审计通过，统计及 CRLF 检查器的准备失败原样保留。嵌入视图遮挡与输入、GPU callback、AccessKit 原生消费者、完整 WebRunner、隐藏逻辑和 dirty atlas 上传仍待验收；词法候选不作为全功能分母。

[Floem 对应的 ICO 解码核心](floem/ico-windows/README.md)已接入静态及动画静态入口、异步加载复用路径和安全扩展名白名单；继续使用锁定 image 0.25.10，不新增包、不放宽内存与尺寸预算。独立 PNG/DIB ICO 完整像素、损坏及超轴边界等测试通过，assets 最终 17 通过、0 忽略，Clippy/格式检查通过。首次 Bitmap 身份比较断言失败完整保留，正式 85 项 artifact 与十一个所属源码/fixture 的 200 项只读复核通过；原生/GPU 显示、完整 Image/Floem 和性能仍待验收。

[MyGo 0.11.1 全仓](mygo/README.md)已核对完整 3,308 个文件、379 个 Git tree，以及 253 份 Markdown 契约页，保留 33 文件/45 定位与 15 份 Apex 原字节快照。四项正式只读审计通过，七个 MPEG-TS 媒体夹具误作 TypeScript 的首次失败及两次准备失败均保留。完整 UTF-16 输入法文本客户端、WebView 混合布局与 typed bridge、通用 shader、真实音视频、分发更新流程、移动/浏览器和辅助技术验收仍有精选差距；Apex 既有周边文本、live region、文本选择及签名/delta 能力未重报为全缺。源码与文档页数不作为功能分母。

[MirUI 0.61.1 完整身份](mirui/README.md)已固定截至 2026-12-11 的官方稳定版、完整 3,323 个 blob 与 550 个 linked tree，原始 ZIP 和逐文件 Git SHA1/SHA256 独立核验成功。正式归档保留 133 项原始 artifacts、六份历史 Apex 快照、六项精选源契约和十四组待审入口；两项只读审计与九项离线测试通过，默认正式审计不重新读取 target 内的整仓源码或 ZIP。用户四项排除仅适用于专属裸机 MCU、NuttX、ESP32、MIRX 格式；通用渲染、布局、输入、信号、音频、MRVM、语言编译器、live 与其他范围仍须完整实现和验收。功能分母与性能未通过，旧四十行不作为本轮完整分母。

[Windows 全工作区测试](../validation/windows-2026-12-11-workspace/README.md)在生产源码 `10f10fb` 的全目标/全功能运行退出 0，输出累计 905 通过、9 忽略；另补测原生 GPU 5/5、隐藏桌面窗口 1/1。Pinia 工厂另行测试，不含之后的 QR/CPUI 补丁；这些正确性结果不替代全功能或性能验收。

[新 release 的 120 Hz 严格提交基线](../performance/windows-2026-12-11-strict-120/README.md)已取得 GPU/软件各五轮有效 60 秒样本，全部未通过；GPU 间隔 p95 为 11.005–11.916 ms、软件 10.286–10.556 ms，最长连续超预算分别为 6–9 / 7–28。二进制 14,041,088 字节，仍超过体积门槛；[REA 静态体积复核](../performance/windows-2026-12-11-release-size/README.md)确认无节区间隙、overlay 或 PE 资源，未由公共符号推算 crate 字节，体积候选尚未构建。物理显示器 165 Hz，不作为 180 Hz 显示验收。

随后已补 [CPUI 软件 presenter 损伤历史](cpui/damage-history.md)：仅成功提交计龄、四帧历史支持 age1..5、失败/不可绘/状态变化后全绘恢复，41 项局部测试与三 crate Clippy 通过；Windows age>1 仍仅模拟，局部 BitBlt 尚未实现。[事件批次开始时到期重绘](../performance/windows-2026-12-11-new-events/README.md)已接入单/多窗口，平台 27 项测试、Clippy 和原生 1/1 通过；性能收益待新 release 实测。完整框架与组件分母、Fluent、触摸选区和其他已列缺口继续执行。

[上述补丁与图像采样修复后的新 release 诊断](../performance/windows-2026-12-11-fresh-120-diagnostic/README.md)已完成 GPU/软件各两次有效 60 秒样本，均未达严格门槛：GPU 间隔 p95 为 11.936–12.577 ms、软件 9.780–9.787 ms，最长连续超预算分别为 10–20 / 5–6。新 EXE 为 14,045,696 字节，仍超体积门槛。此两轮诊断不替代每后端五轮验收，不能把变化归因于单一补丁，全部档位和完整性能仍待达标。

[逐帧提交记录实现](../performance/windows-2026-12-11-aligned-frames/README.md)已接入可选 CSV，在原 whole60 采样结束后一次写盘；逐项记录同一真实提交的 interval 与 render/prepare/present/view-sync，缺样或窗口帧号跳跃均拒绝完整范围。完整预算函数身份保持不变。最终工作台 49 通过、0 忽略，Clippy/格式和十个分析器合成边界检查通过，首次公开字段限制失败保留。该阶段尚无原生采样或性能通过结论，实际 source/binary/Hz/VSync 必须由独立采集驱动关联。

[CPUI Fluent 核心](cpui/fluent-core/README.md)已接入真实 FTL、多文件与 namespace、数值复数、消息/词项/属性、源语言回退和诊断、共享语言与资源替换，15 项聚焦测试通过；九个新增包的完整 139 文件及许可证身份已核对。`apex-app` 核心阶段回归为当时依赖快照的 93 通过、1 已有忽略，Clippy 通过。

[Fluent 真实 UI 绑定](cpui/fluent-binding/README.md)随后接入本地 Reactive Signal、弱订阅和 FrameRequester，后台语言与资源替换更新实际挂载标签，并处理注册竞态及关闭后的弱句柄。稳定阶段应用回归 103 通过、1 已有忽略，41 个测试程序；Clippy、示例构建和格式检查通过。Windows GPU/软件 × 普通/注册竞态最终四组全部通过，先前两组竞态示例断言失败原样保留。该证据使用后续多窗口改动之前的固定源码与二进制；多窗口语言传播、系统语言/日期/RTL、完整组件消息 API、像素和性能继续验收。

[共享 Fluent 真双窗](cpui/fluent-multi-view/README.md)随后完成独立响应图共享语言/资源、登记竞态补偿、第一窗局部关闭后第二窗继续更新、200 ms 无额外回调及关闭后的弱句柄验证。675 路径源码下，应用回归为 103 通过、1 已有忽略，42 个测试程序，Clippy/构建/格式均通过；Windows GPU/软件两组原生运行通过。首轮法文测试资源缺失导致的真实 catalog 拒绝原样保留。该阶段没有证明完整 Fluent/CPUI 功能、像素、物理显示或性能。

[原生弱帧请求](../validation/windows-2026-12-11-frame-requester/README.md)已接入 runtime，195 项测试及最终 Clippy 通过；Windows GPU/软件各一轮均验证后台请求、回调再次请求、三次实际呈现与关闭后的 Weak 失效。随后已用于上述 Fluent tracked binding；Floem 的 scope/channel、多窗口、像素或性能仍需独立验收。

[真实动态多窗口 ViewHost](../validation/windows-2026-12-11-multi-view/README.md)已接入共享原生事件循环，每窗保留独立输入、响应图、可访问性、帧请求器及窗口级关闭。两 crate 稳定回归 224 通过、2 已有忽略，Clippy/构建/格式检查通过；Windows GPU/软件各四模式共八组通过，两窗实际创建、关闭第一窗后另一窗继续、三类首错误返回并清理弱句柄。同一 672 路径源码下，应用回归 103 通过、1 已有忽略和 Fluent 四组原生复测通过。四轮先前 Clippy 失败原样保留；生命周期日志有同标签重复呈现，不能证明实际软件 Idle 分支或零重复呈现。逻辑 ID 耗尽、真实遮挡/最小化、共享 Fluent 双窗、像素、物理显示及性能仍待完成。

[原 REA 台账](../../REA-COVERAGE.md)仅对应 Atlas §10/§11 的 632 条选定陈述，不是本轮验收分母。每个通过项须关联冻结的参考身份、对应 Apex 实现、可复跑步骤和实际结果。未实现、未验证、失败与环境暂跳都不计通过；VMWare 兼容性问题可留证暂跳，但仍须补测。最终三轮均须复检全部功能及性能场景，而不是重复点验一个子项。

## 既有性能门槛

[门禁正确性修复](../performance/windows-2026-12-11-bench-validation/README.md)拒绝无效 CLI 观测，并接入工作台实际刷新率的 FPS 下限与提交间隔 p95；软件/GPU 均按实际后端检查。这组通过不代表下列原生性能门槛已通过。

沿用 `docs/ui-docs/apex/MISSING-FEATURES-REQUIREMENTS.md` §5.2 / §16、`docs/ui-docs/apex/PERFORMANCE-OPTIMIZATION.md` §0.5.2 与 [Winc 实测台账](../performance/windows-2026-12-08/README.md)。测试记录源码版本、硬件、系统、后端、分辨率、场景与原始数据，软件和 GPU 分开；离屏冒烟不能替代可见首帧、原生帧率、峰值 RSS 或输入到像素。

| 门槛 | 已知证据与尚缺验收 |
| --- | --- |
| 冷启动到可见首帧 ≤95 ms；空闲 RSS ≤35 MB（35,000,000 B） | [Windows 工作台](../performance/windows-2026-12-09-workbench-idle/README.md)软件/DX12 屏幕匹配观测上界 p95 为 441.51/708.37 ms；启动峰值工作集 p95 为 36,884,480/112,173,056 B。这不等于冷启动扫描输出、稳定空闲 RSS 或 100 MB 完整编辑器峰值。 |
| 100 MB 完整编辑器打开后 RSS ≤35 MB，同时记录峰值 | [Windows 磁盘分页窗口](../performance/windows-2026-12-11-disk-code-editor/README.md)首屏软件/DX12 RSS p95 为 24,940,544/99,614,720 B，峰值 25,014,272/99,614,720 B；软件仅在分页场景低于门槛，非完整编辑器。 |
| 3.9 GB / 4100 万行 ≤154 ms 且可编辑 | [Windows 磁盘分页窗口](../performance/windows-2026-12-11-disk-code-editor/README.md)软件/DX12 首屏着色可见观测上界 p95 为 533.27/564.65 ms，实测了可见光标、编辑、页内滚动及翻页；[字节跳转](code-editor/jumps/README.md)在软件及 DX12 验证了直接跳末页和返回首屏保留修改。全文件随机滚动、精确行定位及 ≤154 ms 未验收。[逐步索引](../performance/windows-2026-12-11-progressive-text/README.md)及[首次内核编辑](../performance/windows-2026-12-11-large-edit/README.md)是独立的内核数据。 |
| 120 / 144 / 165 / 180 Hz，FPS ≥ 目标的 90%，p95 帧时间 ≤ 1/刷新率 | FPS 下限为 108 / 129.6 / 148.5 / 162；2026-12-11 用户另确认连续两个提交间隔均超过目标帧预算即失败，[连续掉帧门禁与两种压力场景](../performance/windows-2026-12-11-consecutive-gate/README.md)已接入，旧记录缺该计数，不能验收此子项。[Windows 165 Hz 滚动](../performance/windows-2026-12-08/README.md)软件/DX12 的帧间隔 p95 跨五轮 p95 为 65.74/11.66 ms，均超过 6.061 ms。[同尺寸软件优化对照](../performance/windows-2026-12-11-opaque-spans/README.md)由 30.91 提交/s、38.302 ms 到跳过非角区距离计算后的 77.22–79.86 提交/s、16.067–17.569 ms；与圆角填充复测相比，准备时间下降、帧间隔改善不稳定，仍未过门禁。[原生缓冲分带复测](../performance/windows-2026-12-11-software-bands/README.md)两轮为 158.02/105.28 提交/s、间隔 p95 8.345/14.300 ms，皆未达间隔门槛。[截止时间修复复测](../performance/windows-2026-12-11-frame-deadlines/README.md)两轮达 163.50/148.60 提交/s，但间隔 p95 7.128/9.702 ms，仍未通过。[sRGB 查表复测](../performance/windows-2026-12-11-srgb-lut/README.md)两轮达 164.42/159.93 提交/s，间隔 p95 7.013/8.642 ms，仍未通过。[字形连续采样 A/B](../performance/windows-2026-12-11-mask-spans/README.md)四轮有效采样均超 6.061 ms，候选未显示可重复的帧间隔收益，未合入生产代码。其余档位和物理刷新仍待测。 |
| 输入到像素 p95 ≤1 帧；p99 ≤3 帧 | [键盘消息到合成屏幕采集校准](../performance/windows-2026-12-11-input-collector/README.md)已驱动旧 release 软件后端 100 次主题切换；含编译负载和采样开销，不纳入性能验收。输入设备、物理显示、正式五轮与其他场景仍未实测，保留更严的既有 p95 口径。 |
| 完整 release ≤7,830,000 B | [Windows 工作台](../performance/windows-2026-12-09-workbench-idle/README.md) 13,986,816 B；[sRGB 查表复测产物](../performance/windows-2026-12-11-srgb-lut/binary.json) 14,049,280 B，未通过。 |
| 空闲零帧 | [Windows 工作台](../performance/windows-2026-12-09-workbench-idle/README.md)软件/DX12 各五次均零新增帧、零提交；仅该环境的空闲子项通过。 |

[两台 VMware 主机补测](cross-platform-2026-12-11.md)：Ubuntu 通过 43 项运行时和 1 项 Galaxy 离屏测试；无被测用户图形会话，未跑原生性能。macOS 已登录，但源码写入失败且无图形会话，暂跳留证，未计为通过。

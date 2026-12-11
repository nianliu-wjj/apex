# Element Plus / Naive UI 组件入口验收清单

基线为用户指定的截至 **2026-12-11 最新稳定版**：Element Plus **2.14.9**、Naive UI **2.45.3**。本阶段完成官方公共入口、来源身份和 Apex 局部 API 的静态核对，**没有组件功能、帧率或性能通过结论**。已有同名模型或视图仍须按上游契约逐项实现和差分。

## 冻结来源与完整字节验证

来源为 [npm-inspection.json](../../../target/reference/latest-2026-12-11/ecosystem/npm-inspection.json) 中冻结的官方 registry 元数据，以及 [npm-artifacts.json](../../../target/reference/latest-2026-12-11/ecosystem/npm-artifacts.json) 登记的完整 tarball。脚本重新读取全部压缩字节，校验长度、SHA-256、registry SHA-1 / SHA-512 SRI、原始 registry 元数据 SHA-256、latest 标签、发布时间和包内 `package.json` 的名称、版本、类型入口。tar 路径、重复文件、链接和特殊文件检查也须通过。读取使用内存 tar 流，不解压、不运行上游代码或安装脚本。

| 包 | 发布时间（UTC） | 压缩字节数 | tarball SHA-256 |
| --- | --- | --- | --- |
| Element Plus 2.14.9 | 2026-11-27 14:37:42.368 | 7,866,466 | `d7e5c51b0283137c2972eaab5b1703c68136e61281da66020d426a2cdd61acd4` |
| Naive UI 2.45.3 | 2026-08-27 20:02:50.366 | 9,353,666 | `66d5641c5a47ef3422cad2fa427f404c89392a3ea5e7184f43ebe1cf01be7709` |

完整 SRI 和每份包内来源文件的 SHA-256 均保存在 [catalog.json](catalog.json) / [source-files.tsv](source-files.tsv)。`docs` 的 REA 文档仅提供寻找实现的线索；本清单以冻结官方包的实际入口、声明及实现为依据。

## 清单边界与分类

审计 `package/es/index.mjs`、`package/es/index.d.ts` 和组件 family 的运行时/声明入口。Element Plus 还包括 `es/hooks/*/index`、`es/directives/*/index`；Naive UI 包括 `es/<family>/index` 和有入口的 `_directives/<family>/index`。根入口中的重导出和类型 star 导出均展开。每条记录保留入口、入口哈希、导出名、运行时/类型属性、追踪后的来源名/路径/哈希、直接声明路径/哈希及 Apex 对应 API。

| 静态核对项 | Element Plus | Naive UI |
| --- | --- | --- |
| ESM 与类型入口文件 | 258 | 210 |
| 根 ESM 导出名 | 539 | 588 |
| 根 ESM 组件名（同源别名单列） | 119 | 153 |
| 根 ESM 组件同源别名 | 1 | 3 |
| 全入口导出记录（含重复入口、类型及工具） | 3,866 | 2,976 |

这些数量只用于检查入口没有被遗漏，**不能作为全部功能的分母或通过率**。根组件包含子组件；入口还公开了服务、指令、组合函数、类型、props/emits 常量、locale/theme 数据和构建辅助工具。不同分类不可相加得出 UI 功能覆盖。

同一运行时来源与局部标识符的别名明确关联，例如 `TableV2 → ElTableV2`、`NEl → NElement`、`NGi → NGridItem`、`NFormItemGi → NFormItemGridItem`。默认导出也保留在原始入口记录中，不另计一个组件。`NxButton` 的来源标识符为独立 `XButton`，因此保留为独立公开组件，不能因小写 `x` 忽略。

Element Plus 的 `ElFocusTrap`、`ElOnlyChild`、`ElRovingFocusGroup`、`ElRovingFocusItem`、`CommonPicker`、`TimePickPanel` 和 `OnlyChild` 别名保留为公开子路径/基础内部组件；部分也由根入口公开，不能据此当成新的独立终端 UI 功能。类型声明不计运行时组件。工具或类型公开并不说明 Apex 已实现对应能力。

## 可复核文件

- [components.md](components.md)：全部公开组件、子组件、同源别名和公开内部组件的 Apex 映射及状态。
- [capabilities.md](capabilities.md)：全部入口公开的指令、组合函数和服务，保留缺项。
- [public-exports.tsv](public-exports.tsv)：每个根/family 运行时与类型导出，含来源路径、哈希、分类与状态。
- [catalog.json](catalog.json)：完整结构化记录，包括每组件 `props/events/slots/model/a11y` 五类契约的来源和定位线索。
- [source-files.tsv](source-files.tsv)：每份实际读取的包内模块的完整字节数与 SHA-256。
- [apex-map.json](apex-map.json)：人工核对的局部原生 API 对应关系及已确认实现缺口。

每个 Apex 映射均重新核对 `pub` 声明及公开模块/重导出，并记录可用的公共 Rust 路径、声明/导出位置和源码哈希。映射是复用候选：例如 `OverlayRoot` 能作为多个弹层组件的基础，仍须分别实现其属性、状态、事件、插槽、焦点及无障碍行为。映射缺失标为“待实现”；映射存在统一标为“待验收（仅有局部原生 API）”。

五类契约的定位线索采用冻结组件实现、声明及直接相关同 family/hook/mixin 模块中的有界匹配。每来源最多列出 8 个定位行，超出时标注 `anchors_truncated`，完整文件哈希仍保留。这些线索不是自动提取后的完整属性或语义规范；无匹配也不能解释为上游没有该契约，须继续读取 `fallback_declarations` 和关联实现。默认值、验证器、事件顺序、插槽参数、受控/非受控模型、继承行为和键盘/焦点状态仍待逐项人工提取与运行差分。

## 接下来优先实现的三个源码确认缺口

1. **二维码编码与真实图形（Naive UI `NQrCode`）**。Apex [QrCodeModel::encode](../../../crates/apex-components/src/widgets/catalog_v2.rs:929) 将载荷位重复填充至任意 21–65 方阵，缺少合法版本尺寸、编码模式、纠错、格式、掩码选择；[qr_code_view](../../../crates/apex-components/src/widgets/catalog_v2.rs:965) 只显示 `QR NxN` 文字。官方 `package/es/qr-code/src/QrCode.mjs` 引入 `qrcodegen.mjs`，公开 `value/errorCorrectionLevel/size/padding/type/color/backgroundColor/icon*` 等属性并生成 canvas/SVG，声明见同路径 `.d.ts`，无障碍图形角色来自渲染实现。下一步须采用完整标准编码算法、明确错误/尺寸/纠错规则，按真实矩阵绘图，验证 quiet zone、颜色/图形标签及实际模块像素，不能用文字替代图形验收。
2. **水印平铺渲染（Element Plus `ElWatermark` / Naive UI `NWatermark`）**。Apex [watermark_view](../../../crates/apex-components/src/widgets/catalog_v2.rs:914) 显式丢弃 `angle_deg` 和 `opacity`，只显示文字。Element Plus `package/es/components/watermark/src/watermark.mjs` 定义 `rotate/width/height/image/content/font/gap/offset/zIndex`，实际渲染位于 `watermark.vue_vue_type_script_setup_true_lang.mjs`；Naive UI `package/es/watermark/src/Watermark.mjs` 定义并渲染 `xGap/yGap/xOffset/yOffset/rotate/imageOpacity/globalRotate/fullscreen/cross` 等行为。下一步须补内容/图片瓦片、旋转/透明度、间距偏移、DPI、容器/全屏尺寸与点击穿透，分别验证更新和实际平铺像素；两包没有共用同一默认参数表。
3. **上传选择与请求生命周期（Element Plus `ElUpload` / Naive UI `NUpload`）**。Apex [UploadModel](../../../crates/apex-components/src/widgets/catalog_v2.rs:49) 仅有内存队列和进度/取消标记，[upload_view](../../../crates/apex-components/src/widgets/catalog_v2.rs:103) 的选择按钮是空回调。Element Plus `package/es/components/upload/src/upload.mjs`、`use-handlers.mjs`、`upload-content.vue_vue_type_script_setup_true_lang.mjs` 和 `ajax.mjs` 提供选择/请求、自定义 `httpRequest`、`beforeUpload/beforeRemove`、进度/成功/失败/超限和 `fileList` 生命周期；Naive UI `package/es/upload/src/Upload.mjs`、`public-types.d.ts`、`interface.d.ts` 提供 `customRequest/onBeforeUpload/onFinish/onError/onRemove`、受控文件列表及 submit/abort。下一步须以可注入文件选择器与 transport 实际接通交互，测试拒绝/异步钩子、失败重试、取消、列表回写和回调顺序，再完成 Windows 原生文件选择/请求验收。

上述三项在本阶段均未修改生产代码、未宣称实现完成。其他组件还须继续执行五类契约提取和差分；`marquee/equation/gradient-text/float-button/popselect/link` 等已确认的简化或空回调也保留在清单中。两个组件包、其余七个生态项目和九个框架的全部功能及性能/帧率仍未达到完整验收状态。

## 本阶段验证

使用 Python 标准库执行，未新增依赖、运行 npm 包代码、编译 Rust 或重建性能测试 EXE：

```powershell
python scripts/audit-component-catalog.py --write
python scripts/audit-component-catalog.py
```

默认模式重新生成内存结果并逐字节比较证据文件；自检包含导出/类型/别名展开、未知语法拒绝、字符串/正则边界和同源别名归一。完整 tarball 的身份和哈希校验每次执行都必须通过。脚本拒绝 `python -O`，避免关闭校验断言。证据文件的 Apex 源码哈希会随生产修改变化，后续实现完成后需重新生成并审查；一致性通过仅证明本静态清单可复现。

生成清单和人工映射禁用 Git 换行转换，保持逐字节验证；Apex 文件摘要对应本次 Windows 工作树，其他系统须重新核对其实际源码字节。

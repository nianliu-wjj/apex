# Naive UI 2.45.3 文本水印：Windows 实现与回归证据

2026-12-11，本阶段接入 Apex 的文本水印栅格、重复背景、每个挂载节点的缓存与命中行为。最终 Windows 组件回归为 191 项通过、0 失败；应用回归为 93 项通过、0 失败、1 项忽略。严格 Clippy 与格式检查通过。这里记录的是文本子集和内存场景回归；Naive Watermark 的全部功能、浏览器像素一致性、原生显示及帧率尚未验收。

## 固定参考与实现合同

参考为冻结的 `naive-ui@2.45.3` npm 包，包与四份原始 Watermark 文件的身份见 [reference/identity.json](reference/identity.json)。原始文件保持包内字节；SHA-256 为 `66d5641c5a47ef3422cad2fa427f404c89392a3ea5e7184f43ebe1cf01be7709` 的 tarball 位于工作区 `target/reference/latest-2026-12-11/ecosystem/naive-ui-2.45.3.tgz`，不包含在本证据目录内。

[probe-watermark.mjs](probe-watermark.mjs) 复放冻结组件的 `watchEffect` 和渲染调用；[reference-contract.json](reference-contract.json) 保留默认值、旋转、空内容、多行、gap/offset、字体大小以及 DPI 1.25/1.5/1.75/2 的八组记录。Canvas、字体测量和 VNode 为受限替身，因此这些调用记录没有浏览器像素或实际字体的验证效力。该记录由接入前的 target 候选阶段生成，正式目录保留其相同字节，未在最终 Cargo 窗口重新运行浏览器或 Node。

已实现的合同：

- 保留 `WatermarkSpec::new(text, angle, opacity)` 与现有 `watermark_view` 调用；默认 tile 32×32、字号 14、独立行高 14、字重 400、左对齐、RGB(128,128,128)。旧构造器的 opacity 是显式透明度；传入 0.3 对应 Naive 的默认字体 alpha，显式值不再乘以 0.3。
- 使用当前 `Ui` 的 `TextSystem` 字形图集生成透明 RGBA 图片；绕 Canvas 原点旋转，保留字体 tint、字形 alpha 和空行基线。gap 是完整 Canvas 尺寸的一部分，允许长文本、offset 或旋转后的墨迹进入 gap。
- 遵循冻结组件只设置 CSS `background-size` 宽度、高度为 auto 的映射。令含 gap 的逻辑周期为 W×H、DPI 为 d，物理 cell 为 floor(Wd)×floor(Hd)，显示周期为 W×[W·floor(Hd)/floor(Wd)]；没有用 authored H 假装两轴完全一致，也没有加入 epsilon。最终绘制使用 Apex 的 f32 背景几何，非整数浏览器像素一致性仍待对照。
- 用同一 cell 组成最多 16×16 的重复图集；单个 bitmap 的物理轴限 4096，复用背景组上限 400。4K/8K 测试检查实际绘制矩形覆盖边界，典型默认案例分别为 40/135 组。超预算和 f32 步进导致的实际覆盖不足均返回既有 `RasterBudget`，不截断后宣称覆盖。
- 缓存归属每个挂载节点，键包含完整 spec 和 DPI；相同逻辑尺寸的 DPI 变化也使绘制失效并重建实际图片。同一 DPI 下调整视口复用 bitmap，不在不同 `Ui` 间复用字体结果。测试检查真实 source 尺寸、alpha、paint 次数、缓存字节与身份。
- 水印叶节点透传命中，已有子节点优先遍历保留，底层按钮和水印内子按钮均可激活。其他 `Presentation` 元素的命中规则不变。清空文本、透明度为零、删除 spec、实际零宽/高布局清理绘制缓存；既有物理零视口保留场景行为未改变。

## 生产改动与身份

仅修改以下八条生产路径，未修改 Cargo、运行时或应用代码：

| 路径 | 用途 |
| --- | --- |
| `crates/apex-components/src/element.rs` | 水印 paint 字段及唯一初始化 |
| `crates/apex-components/src/tree.rs` | 每挂载节点缓存、DPI 失效、专用叶命中透传 |
| `crates/apex-components/src/paint.rs` | 透明图片绘制、clip 和空 bounds 清理 |
| `crates/apex-components/src/widgets/mod.rs` | 独立模块接入 |
| `crates/apex-components/src/widgets/catalog_v2.rs` | 兼容公共类型与构造器出口 |
| `crates/apex-components/src/widgets/watermark.rs` | 字形采样、旋转、重复、预算与缓存 |
| `crates/apex-components/src/widgets/watermark/tests.rs` | 九项实际字形/场景回归 |
| `crates/apex-components/src/tokens.rs` | `WATERMARK_TEXT_COLOR` 固定参考颜色，遵守原 token linter |

[source-final.json](source-final.json) 记录八个最终源文件的 raw/LF SHA-256、字节数与 CRLF 数；[source-final/](source-final/) 保存实际 raw 字节。[initial/](initial/) 保存应用前身份、第一份七路径 patch、应用结果和 token 修改前字节；[candidate-to-final.patch](candidate-to-final.patch) 保存从该候选到最终实现的修复。后者为规范 LF patch，不作为 raw 源身份的替代。

最终 `watermark.rs` 的 raw SHA-256 为 `457dca63f573383347da65a254e37ec98b20c59e402a45de921473aea352be14`，LF SHA-256 为 `1bf0a9b747d0924feeb6014880f538cba24f068e9483cbbe2990cbd2443a1fea`。汇总和只读一致性检查见 [verification.json](verification.json)。

## 执行与失败保留

[run-check.py](run-check.py) 为每次实际检查单独保留 `stdout.log`、`stderr.log`、`exit.txt`、开始/结束 UTC 时间及完整执行前后源码身份。最终 013–017 的源身份均未变化。017 在最终八路径稳定后全新执行，不能用数量相同的 012 代替。**017 发生在后续 Fluent binding 六路径应用之前**，其完整源码快照保留当时身份，后续应用代码变更不能刷新该快照。

| 记录 | 结果与范围 |
| --- | --- |
| [006-watermark](checks/006-watermark/result.json) | 九项水印测试全部通过；最终 014 再次包含这些测试 |
| [007-old-caller](checks/007-old-caller/result.json) | 两项原 catalog 调用回归通过 |
| [012-apex-app-all](checks/012-apex-app-all/result.json) | token 修改前应用 93 通过、1 忽略；保留为中间检查 |
| [013-token-linter](checks/013-token-linter/result.json) | token 修改后的原规则测试通过，规则未改 |
| [014-components-all](checks/014-components-all/result.json) | `cargo test -p apex-components --all-targets --all-features`：42 个目标合计 191 通过、0 失败 |
| [015-clippy](checks/015-clippy/result.json) | `cargo clippy -p apex-components --all-targets --all-features -- -D warnings`：exit 0 |
| [016-fmt-check](checks/016-fmt-check/result.json) | `cargo fmt -p apex-components -- --check`：exit 0 |
| [017-apex-app-all](checks/017-apex-app-all/result.json) | `cargo test -p apex-app --all-targets --all-features`：39 个目标合计 93 通过、0 失败、1 忽略 |

应用中忽略的是已有 `nested_alias_link_resolution` 本机计时 probe（没有独立于机器的阈值），该忽略不算性能通过。

保留的失败与修复：001 是证据 runner 首次根路径计算错误，尚未启动 Cargo；002/010 是实际格式化。003 编译错误来自测试对不可 Clone 的 `Element` 调用 clone，修复为分别构造元素并显式共享同一 `Rc` spec。004/005 揭示裁剪字体样本没有 A/f 的可见轮廓，改用其真实存在的 `ill` 并增加非空字形及像素 alpha 检查；004 大型原始断言输出完整保留。008 原 token linter 拒绝水印模块直接构造颜色，随后按原合同将具名颜色加入既有 tokens 源；009 严格 Clippy 拒绝数字分组，修复为同值分组。所有失败的 Cargo exit 101 与原始输出均保留；后续通过日志另开编号。

## 尚未验收

- Naive Watermark 的 image/imageOpacity/imageWidth/imageHeight、cross/globalRotate/fullscreen、selectable/slots/zIndex/debug、center/right textAlign、完整 CSS 字体属性与选择、相关反修改行为。
- 真实 Naive 浏览器 Canvas/CSS 像素对照，包括非整数周期、角度、offset/gap、字体、DPI 和采样差异；Apex 字形采样与浏览器 Canvas 栅格不能由本阶段测试证明等价。
- 原生 GPU/software 水印六案例及独立 Windows capture。候选 native 例子只在 target，未新增生产例子，也没有在本阶段运行原生捕获。
- 水印原生帧率、连续两个提交间隔超过目标预算的严格判据、物理显示刷新率；未运行 macOS/Linux 测试。
- 九个框架与完整组件/应用生态总体覆盖，仍由主任务继续实施。本阶段没有三个连续完整达标复检，也不构成总体完成。

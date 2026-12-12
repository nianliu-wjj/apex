# 选定行为的实际 Apex 差距

34 原始源、44 片段均由 `source-review.json` 固定到 HEAD `3312087` 的 dirty snapshot。以下 8 组都是 **pending**，不充当全功能分母、不宣称静态定位等于 Windows 通过；完整 CSS authoring、公开 API/assembly conditions、所有组件/输入/平台/生成管线还需建立语义验收清单。

| ID | 已有 Apex 能力 | 真实待实现 / 待验证边界 |
| --- | --- | --- |
| J01 | Property/PropertySlot 继承；ValueStore 六级与入栈/移除；Binding 常量/one-way/two-way/derived；资源字典/模板/ContentPresenter | owner/type/read-only/attached metadata 与验证/coerce；模板/触发器/CssState/CssBase/VisualState 精细优先级和 source introspection；MultiBinding/PriorityBinding 与实时树接线 |
| J02 | Element/模板；HotPatchSession 原子 styles/labels map、回滚和 preserved state；HotSwap ABI/module 交接 | JALXAML/resource/pack URI/Razor/code-behind/编译生成等价；对 live Element 结构/Binding/template/所有权的增量补丁及状态保持 |
| J03 | 8 个 CSS 模块；selector/specificity/media/inheritance/vars/important/keyframes；Less；layer/container helper | 主 Selector 只有7 pseudo，缺 functional/relational/advanced structure/general sibling；主 compute_style 仅 important/spec/order，完整 layer/revert/container 与 live layout 集成需验证 |
| J04 | TextSystem/runs/shaping/RTL-bidi/caret/selection/line-height/viewport/font/atlas | writing-mode/text-orientation、ruby annotation/merge/inter-character/换行的 measure/layout/paint/caret 全流水线和实际像素 |
| J05 | DataGridModel stable-key selection/details state/frozen/reorder/range；CellDelegate 编辑协议；virtual_table_windowed 真二维窗口+pin；DataGridView roles/highlights | DataGridView.view 实际遍历全部行并格式化 key/Debug 两格、frozen仅header标签；与 windowed renderer 的编辑事务/commit/cancel/validation/details/clipboard/列命令完整接线 |
| J06 | CompletionList/search/indent/symbol/syntax/Vim/BidiSticky；LspPipeline revision/request/cancel/stale/diagnostics | 真实 JSON-RPC process transport/restart/shutdown；typed WorkspaceEdit/CodeLens/InlayHint/FoldingRange 与 editor实时集成 |
| J07 | inspector/profiler/9tabs/workspace/record_property_source/property grid/hotpatch models | 自动观察 live dependency/source/binding、typed editor 写回/read-only/validation 与订阅释放；手工 source string不能代替该行为 |
| J08 | windows/GPU/software/FrameRequester/retained ViewHost/Scene已有，根另有 Windows native 证据 | 全 native/backend/shader/input/platform/packaging 公共行为矩阵、真实 Windows 功能/像素/物理显示/严格120/144/165/180Hz；macOS/Linux后续逐平台实测 |

定位中的 upstream API 是行为参考而非逐名迁移要求。`DependencyValueStore.Layer` 的枚举声明不直接等于完整优先顺序；CssState/CssBase/VisualState 的精确组合应由当前实现与测试推导，旧 REA 的近似映射不能使用。官方测试源码和 API verifier 源只作导航，本阶段没有执行它们。

下一步可从 J03 的主 selector 或 J05 的真实 grid renderer 开始最小实现，然后由根串行做 Windows 回归与实际 native 验证。每一项都需覆盖边界和真实调用；完成单项不会自动通过 Jalium、CSS 或 DataGrid 全部功能。

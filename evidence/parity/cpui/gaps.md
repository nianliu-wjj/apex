# CPUI 0.2.1 对照 Apex：三个确认缺口

2026-12-11 静态确认。上游位置相对固定提交 `4715737c9184addf1b7f8532bb0166b3d21c8ff3` 的完整仓库根；Apex 位置相对本仓根、字节身份见 `apex-reviewed-source.sha256`。以下是可实施的缺口子集；本次未修改生产代码、编译或运行上游。未做前一 CPUI 稳定版差分，不声称这些是 0.2.1 新增功能。

## 1. 软件呈现器没有按实际 buffer age 追补历史损伤

上游 `crates/cpui-render/src/renderer.rs:318` 的 `HISTORY=4` 保存成功绘制的 Change；`:336` 的 `plan` 从 buffer age 减一求遗漏帧并合并它们的损伤。未知 age、历史缺失等情况返回 None 全绘。`:1146` 的真实 draw 路径调用 plan；`:1263` 的 `if drawn` 内轮转并提交历史。它还处理同矩形滚动搬移、壁纸和不同搬移区域等分支。

Apex `crates/apex-runtime/src/desktop.rs:245` 将 `ui.damage()` 传到 `Presenter::draw`，最终调用 `SoftwarePresenter::draw`。`crates/apex-runtime/src/presenter.rs:135` 仅保存上一帧尺寸/背景/scale；`:163` 在 `buffer.age()==1` 且上一帧状态一致时传入损伤，否则整帧绘制。因此当前 age>1 是正确但较昂贵的全绘回退，没有上游的多缓冲局部追补。

现有 `crates/apex-scene/src/paint_cache.rs:135` 的 `MultiBufferDamage` 提供 `commit_frame` 与 `resolve_for_age`，`crates/apex-scene/src/damage.rs` 提供有界损伤合并，但全 crates 搜索显示 MultiBufferDamage 的外部调用只有 `crates/apex-scene/tests/v5_paint_cache_and_damage.rs`。这些数据结构测试不能代替真实 presenter 接入。`crates/apex-software/src/framebuffer.rs` 的 `Framebuffer::draw_to` 已接收可选损伤。

最小完整路线：在现有 SoftwarePresenter 层保存固定容量的成功呈现历史；求“当前损伤 + age-1 个已呈现历史损伤”，继续复用 DamageTracker 和 Framebuffer，呈现成功后才提交。尺寸/背景/scale 变化、age=0、超历史年龄、buffer 获取/绘制/呈现失败必须失效并全绘，不能把失败帧计入已呈现历史。已有 MultiBufferDamage API 的提交/查询顺序需审查，避免提前 commit 当前帧或额外虚构 content hash；如调整已有 API，应只增加真实 presenter 所需操作。

必要验证：模拟双/三缓冲轮转、age 1..4 和未知/超龄、连续无变化帧、失败后重试、resize/scale/background，逐帧比较局部路径与整帧像素；Windows 软件真实呈现记录返回 age 和局部绘制面积。完整 CPUI plan 的滚动像素搬移能力仍需后续单独实现/核验，不能以损伤历史接入宣称全部 renderer parity；同样不能从静态差异推导性能已达标。

## 2. 现有国际化不是 Fluent 资源与语言选择语义

上游 `crates/cpui/src/i18n.rs:33` 使用并发 FluentBundle、FluentResource/Args/Value 和语言协商。`Translations::add` (`:114`) 可按语言注册多份 FTL；`check` (`:165`) 校验解析错误、message/attribute 集合及变量一致性；`install` (`:224`) 构建资源 bundle，关闭复制文本中的隔离控制符并选择系统首选语言。`choose` (`:332`) 按 Lookup 规则协商；`Message::new/arg` (`:444`) 接收字符串/数值，Display 查当前语言、源语言回退，支持 `message.attribute` 和 Fluent select/plural/数字语义。

本功能有 `i18n` feature 门控：`crates/cpui/Cargo.toml:47`、`crates/cpui/src/lib.rs:122` 和 `:185` 的 `t!`。`Ui::set_language` (`crates/cpui/src/ui.rs:551`) 更新框架 locale；`Context` (`crates/cpui/src/context.rs:1177`) 用 revision 获取语言变化，因此不是单独格式化工具。

Apex `crates/apex-app/src/i18n.rs:107` 的 LocaleCatalog 仅存字符串和 PluralForms；`:198` 的 validate_catalogs 比较 keyset，`:250` 的 set_locale 只查精确注册键，`:318` 的 tr_interpolated 顺次替换 `{name}`。PluralForms (`:65`) 按 count==0/1/其他选模板，不能表达俄语 few/many 等语言类别、数值/字符串 select、FTL term/reference/attribute 或变量签名一致性。`crates/apex-app/src/lib.rs:30` 已导出这些接口；实际示例 `crates/apex-app/examples/markdown_studio.rs:50` 通过 LocaleCatalog 和 I18n 使用它们。NamespacedI18n (`crates/apex-app/src/shell_ext.rs:896`) 也是字符串目录，没有替代上述 FTL 能力。

最小完整路线：在现有 apex-app 国际化层增加可选 Fluent 资源后端，保留现有字符串目录调用者；支持多资源/语言、可诊断解析与 id/attribute/变量签名检查、数字和文本参数、FTL 格式化、语言协商与源语言回退。真实 UI 语言切换还需把 revision 或变更通知接到应用重绘/框架内置编辑菜单文字，不能只添加孤立数据类型。实现必须依赖真实 Fluent 解析/运行语义，不能用更多字符串替换宣称 FTL 覆盖。

必要验证：FTL message/attribute/term/reference、数字和文本 selector、英语/俄语等 CLDR 类别、区域语言协商与大小写、多资源覆盖、缺失键/属性/参数/解析错误和源语言回退；检查语言切换后已有 UI 与内置文字更新，复制输出的方向控制符行为明确。此阶段没有新增依赖或测试这些行为。

## 3. 触摸文本选区缺少双端手柄与编辑菜单闭环

上游 `crates/cpui/src/context/touch.rs:12` 维护 owner、双端屏幕几何、editable/collapsed、theme、menu、handle drag。`:58` 的 touch_begin 从触摸长按和命中状态启动选区、维护手指到端点的偏移；`:96` 的 move_end 不允许两个端点交叉或重合。`crates/cpui/src/context/text.rs:389` 对可选文本长按选词、`:433` 更新拖动端点；`crates/cpui/src/ui/text_input.rs:775` 及 `text_input/editor.rs:564` 对输入执行长按与选区调整，并在 composition 等情况下管理显示。

`crates/cpui/src/ui/touch_select.rs:22` 构造两个带扩大命中区的手柄，保持所选文本主题/焦点；`:70` 的 edit_menu 按 editable/collapsed 决定 Cut/Copy/Paste/SelectAll，放置到选区上/下方并将命令返回原 owner。`crates/cpui/src/context.rs:1213` 启动触摸流程、`:1346` 在实际帧构建中调用 touch_selection；不是只在移动平台配置下存在的孤立类型。上游 `context/touch/tests.rs:150`、`:231` 等含选词/手柄/空输入粘贴案例，这里仅阅读，未运行。

Apex `crates/apex-runtime/src/input.rs:250` 将 OS Touch 的 id/phase/position 送到 Ui。`crates/apex-components/src/pointer.rs:201` 路由事件，但 `:272` 的 Touch 默认处理返回 false，没有选词或手柄状态；已有 generic Pressable 长按（`crates/apex-components/src/primitives.rs:69`）与 GestureRecognizer（`crates/apex-runtime/src/animation_v2.rs:1521`）未接入文本选区。全 components/runtime/app 源码未找到触摸文本手柄、TouchSelection 或 touch_selection 实现。

可复用接口已有：`Ui::input_selection` (`crates/apex-components/src/focus.rs:512`)、`set_input_selection` (`:554`)、text shaping/byte_at 与 IME/密码保护、`edit_text` (`:399`)，以及 `ClipboardEdit::apply` (`crates/apex-runtime/src/clipboard.rs:31`) 的真实剪贴板命令。当前鼠标拖动仅专门处理 CodeEditor；这些能力本身不提供触摸选区菜单。

最小完整路线：把可选文本/输入 owner 与两个端点几何、长按与 handle capture 状态接到现有 Ui/EditState；从真实 Touch 驱动长按选词和 grapheme 安全的拖动，并用现有浮层/主题/命中系统渲染手柄和按条件显示的编辑菜单。菜单命令保留原 owner 焦点，复用 runtime 的剪贴板操作。blur、卸载、滚动/裁剪、鼠标接管、密码/readonly/IME、触摸取消均需明确退出/更新行为；若需现有 components 与 runtime 的桥接，只暴露实现该闭环必要的命令。

必要验证：中英文/组合字符/双向文字选词、两端拖动与禁止交叉、空输入粘贴、readonly 只读选择/复制、密码不泄露、IME 不破坏提交选区、焦点/卸载/取消/滚动后手柄和菜单更新；Windows 触摸设备或可追溯的真实事件路径实测，与现有鼠标/键盘行为回归。macOS/Linux 保持开发支持但此阶段不声称实测。

复检：三项尚未实现，其余完整功能分母和所有性能指标也尚未核验，完整达标连续次数仍为 **0/3**。

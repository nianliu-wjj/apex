# Jalium.UI 26.11.2 完整仓库身份与语义导航候选

用户固定截至 **2026-12-11** 的最新稳定版；本阶段未移动日期基线，也未认定 Jalium 或全部项目已完成。所有文件均在 `target/reference/jalium-inventory-proposed`，没有修改生产代码、Cargo、正式 evidence/scripts 或提交，没有执行上游 .NET/MSBuild/Roslyn/生成器/脚本/原生库或例子。

## 固定官方身份

| 项目 | 实测身份 |
| --- | --- |
| 官方仓库 | `VeryJokerJal/Jalium.UI` |
| 稳定版本 / tag | `26.11.2` / `v26.11.2` |
| 发布 | release `473766990`，`2026-12-08T13:21:37Z`，非 draft、非 prerelease |
| annotated tag object | `2308c98389f629c19542af6b0fb5545fa08e917c` |
| commit / tree | `73d582762a99e6eec320739b0c79d530aeab16ff` / `31da47c544453676b2a4392481ef39c105f2ab81` |
| 全仓 | 5,491 blobs、348 完整关联 tree，无 submodule，解压源码 257,524,369 bytes |
| 完整 codeload ZIP | 66,024,555 bytes，SHA256 `d2561e56bdea71c7a2cfebf4c188df0cedf062409741dd184b941497b4a90ed6` |
| 全 tree bundle | 315,467 bytes，SHA256 `09c4844077165899416c677965167909c3f01872f26b5de1f98947acfd05ebc2` |
| 全文件 SHA256 manifest | `2ae36cfff538d1d6d05313af867c1e43777612bdb5407ff0ec1be1b26b34e1e6` |

原 freeze 元数据、官方 API 请求 body/headers/status 和完整 Git 命令流均保留。repository API 为 200；commit/tag/recursive-tree API 三次为 **403**，不会把它们记为成功。Git 获取的原始 annotated tag/commit、全部 348 tree 对象及递归关联均验证 Git SHA1，每个 ZIP blob 再核 Git SHA1/SHA256/长度/模式。全部 9 个获取命令均为 0，详见 `official-git-logs`。原始 source 与 ZIP 为惰性数据；64MiB 单文件/512MiB 总解压上限及 Windows 路径、重复、加密、符号链接等检查保留。

## 全仓导航范围

实际清点 4,039 C#、552 C/C++/Objective-C 文本源、83 shader 文本、109 `.jalxaml`、56 `.csproj`、93 MSBuild/solution XML、32 CMake、2 npm、0 Cargo、84 Markdown、18 license 源文件；补充完整 license/notice 命名导航共19文件，包含 fluentui Icons/NOTICE 原文，不刷新旧 license 标签。全部平台、生成器、tests、samples、packaging、vendor、字体、预编译 shader、原生二进制及备份原样保留在全仓 manifest 中；211 惰性二进制条目、372 resource 条目只是导航分类，不是功能分母。

`repository-metadata.json` 保存完整 XML 元素/属性/条件/导入/原行、编译源/TypeForwarder/partial、CMake/npm、所有 Markdown 标题/表格以及完整平台/测试/构建导航。Unified `Jalium.UI.Managed` 编译 Core/Media/Input/Interop/Controls 源，facade 转发与平台条件需真实解析；词法清单中的 private/internal/test/vendor/generated 不能自动成为公开 API。**155,466 个词法候选不是全功能分母，不产生通过率。**

成功 whole 输出的 vendor 路径标签只认 `third_party/vendor`，得到 2 项；它没有排除任何 blob。`official-contract-navigation.json` 在不刷新原 whole 输出的前提下，单独补齐真实 `thirdparty/third_party/third-party/vendor` **120 项**，保存原 2 项与补充 120 项，完整 vendor/生成/平台范围不因耗时缩减。

官方 `docs/css-authoring-inventory.json` 原文明确仅 authoring metadata，并非 rendering/CSS conformance；`tools/Jalium.UI.ApiParity/README.md` 原文明确历史 CSV 已退出仓库、当前没有完整项目 API parity gate，self-test 只验证合成输入。二者原文与 namespace map 已归档，不能用此说明排除目标功能，也不能借上游自述宣布 Apex 达标。

## NuGet 与 VCS

官方固定 NuGet 元包 `Jalium.UI/26.11.2` 为 **30,960 bytes**，SHA256 `472162fdff9c1bc9c5a5a0f0b9e6246b767ede1cd20d9dc99053a9b0cc00e7b0`。官方 catalog SHA512 已核，catalog 和 nuspec 都明确声明同一 repository/commit；发布时间 `2026-12-08T11:52:07.977Z` 与 GitHub release 的时间分别记录。

这是依赖元包，6 个 archive 文件，无实现程序集；不能替代完整 Git 仓库，也不证明每个依赖包二进制与 VCS一致、签名可信或运行时功能通过。ProjectUrl 指向另一个 Gallery 仓库，RepositoryUrl 指向本仓库，二者未混淆。原压缩 HTTP body、解码 body、headers、receipts、nuspec、package member identities 均保留。

## 实际差距与历史快照

`source-review.json` 首次固定 **17 份官方源 +17 份 Apex 原始源 =34 文件、44 源定位、8 组选定行为**。当时 Apex HEAD `33120872fd15c1f430ff34d7249bcadaaf778516` 且为 dirty snapshot；SHA256 `6f91b99dfd2dba92d1cdb8a1fd932374ab092305bad490f17a6cc6ca1ab80a1a`。原始 bytes、canonical LF 身份、Git status 前后流和具体片段均保留。默认 review 验 current source；真实语义变化应自然失效，不能重采当前文件修复旧证据。`--snapshot-only` 明确只验历史源。

`gaps.md` 按已有能力和待实现/待验证分别说明：属性 metadata/更细优先级、JALXAML/live structural patch、主 CSS selector/cascade 集成、ruby/vertical 全流水线、DataGrid 交互视图、真实 LSP process/client、live dependency inspector、平台/渲染/帧率。本 8 组仅用于下一步真实实现导航，**不是 Jalium 全功能分母**。旧 REA 为 26.11.1，完整 raw REA 快照及 Jalium 节选保留，仅作为线索。

## 原始失败与复核

首次 whole 审计因旧 C++ scanner 每字符 substring 复制及每候选 splitlines 导致耗时，核对自身 PID/命令行/参数后人为停止；真实 child 返回 `4294967295`，stdout/stderr 都为 0 bytes。**不是成功，不伪造 timeout/父进程已核对**。原脚本/依赖/输入哈希及退出流保留。仅改为同一 raw-string regex positional match 与每次定位缓存行索引；9 份旧/新 C++/QML/JS/Python 等价、换行偏移、DTD/entity 拒绝与模块 self-check 均为 0，完整范围不删减。

NuGet 首轮将压缩 registration body 当 UTF-8，真实 `UnicodeDecodeError/exit1` 原 body/流/脚本保留；修正使用独立脚本和 `nuget-corrected`，有界 gzip 解码，并未覆盖首轮目录。

成功 whole/write 与 default/stdout 逐字节一致；package/write-default、contracts/write-default 也逐字节一致。review capture/default 的命令职责不同，各保留原始输出。check JSON 逐项绑定 script SHA、exit、原 stdout/stderr 大小/SHA。最终 artifact manifest 首次创建后拒绝刷新；默认只读并要求 exact membership，保留 self-check 的额外 raw 流。

离线复跑（先在仓库根执行）：

```powershell
python -B target/reference/jalium-inventory-proposed/audit-jalium.py
python -B target/reference/jalium-inventory-proposed/audit-jalium-package.py
python -B target/reference/jalium-inventory-proposed/audit-jalium-contracts.py
python -B target/reference/jalium-inventory-proposed/audit-jalium-review.py
python -B target/reference/jalium-inventory-proposed/audit-jalium-artifacts.py --include-self-checks
```

本阶段只证明原始来源/字节/定位与只读复跑。Windows 功能、像素、物理显示、性能/严格帧率、macOS/Linux 完整测试仍由根任务按完整验收矩阵继续，`full_parity=not_verified`、`functional_denominator=not_established`、`performance=not_measured`。

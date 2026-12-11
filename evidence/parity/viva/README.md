# Viva 0.6.12 全仓候选审计

状态为固定版本的完整仓库身份核验和源码导航审阅完成，功能分母尚未建立，完整功能覆盖与性能均未验收。公开声明候选、源码文件数、测试文件数都不能作为功能分母或通过率。此目录正式保存固定候选的 raw 身份、快照与日志；新审计脚本位于 `scripts/audit-viva*.py`，生产、Cargo 与完整功能验收状态未改变。

用户冻结范围是截至 2026-12-11 的最新稳定版。身份从 `evidence/parity/framework-versions-2026-12-11.json` 取得，官方仓库为 `vivaui/viva`，版本 `0.6.12` / tag `v0.6.12`，annotated tag `1b46f1c4a16bb915aee32251a193c33c715323a0` 解引用为 commit `92ab4d138411f2c306450e58c820b96bfad12473`。冻结 release ID 为 `469283318`，发布日期 `2026-12-04T15:38:32Z`。`frozen-release.raw.json` 和 `frozen-git-refs.raw.txt` 按原始字节复制，分别为 22,384 B / SHA256 `81ebe3edaacb41a4ab5ca1dcfe51918ae0ad529a98de11b7b190eb8a2251ccac`，3,778 B / SHA256 `bb826ac4550c64d6c6b95fd807a7430dd698d082a5181c0e79ed3329448fc2b9`。不以 GitHub main 或 crate/module 子集代替此完整固定仓库。

完整仓库核验使用官方固定 commit 的 bare Git 对象和 codeload ZIP，没有 checkout、hook、上游代码、Go、Cargo、生成器、宏、脚本或示例执行。REST commit 原始响应 HTTP 200 亦保留，但全仓范围由原始 Git commit/tree 对象重建。277 个 tree 对象逐 Git SHA1 核对并递归重建，不依赖可能截断的 REST recursive tree。

| 身份 | 值 |
| --- | --- |
| Git root tree | `77ccbfbdab5453c9933a01751dd852966193a7c1` |
| tree bundle | 173,424 B / SHA256 `5146cde9921699953bbceac454a90f7a8c2c191e818bad10b5817afa774cfb1f` |
| ZIP | 16,469,619 B / SHA256 `6556f874d5317377de0a7397634c4b8bc544953012f9b88d6533908c3511c18a` |
| 全仓 blobs | 3,320 / 3,320，37,177,923 B，全部逐 Git blob SHA1 与 SHA256 核对 |
| 源码 manifest | SHA256 `b002d51ff324961eaad5be1142c05639a550d727a1ef5a1fa1707fbc73ba82d7` |
| 公开 API 候选 TSV | SHA256 `9f43c70b1216acc07d0deddd9113d62f9275b30fd4b97e97b6979cf791e751da` |
| Go 来源文件 | 2,784，其中 1,346 个 `_test.go`；包含 internal/tests/examples，均不自动认定为公开功能 |
| 构建元数据 | 3 个 go.mod、3 个 go.sum、0 个 go.work、0 个 Cargo.toml、2 个 package.json |

`source-manifest.sha256`、`repository-git-blobs.tsv` 和 `inventory.json` 覆盖所有 3,320 个文件；`features-and-targets.json` 保存全部 Go package 目录候选、导出声明导航、build tags、文件名 OS/arch 候选、CGO/import C、go directives（含 generate/embed）、生成注释、原生/shader/脚本/示例/测试/网站入口，以及真实 go.mod/go.sum/package.json 文本和目标元数据。Viva 是 Go-first 项目，因此 Cargo 清单实际为 0。Go/Objective-C/C/JS 词法结果不等于解析、构建可达性、ABI 或功能行为；匿名嵌入、泛型提升、分组 type 声明、CGO 生成绑定和传递依赖仍需进一步审阅。

ZIP 的每个成员先检查路径穿越、Windows 保留名、大小写碰撞、加密和类型/大小上限，再核对原始 Git blob。符号链接如存在只物化为惰性文本。本仓提交了 `ui.test`（11,093,458 B）和预编译 shader 资产，全部原始字节纳入身份，未执行。ZIP、bare Git 与全仓惰性源码副本留在 target，正式集成时不提交这些大对象。

`docs/ui-docs/REA-ATLAS.md` 第 15 章是旧 `v0.6.9` 分析，不能继承其“102 组件”、文件数、旧基准或缺口作为 0.6.12 的分母/结论。`gaps.md` 与 `apex-map.md` 使用冻结 0.6.12 与当前 Apex 源码实际定位。特别是当前 Apex 已有 `PathGeometryCache`，旧文档“每帧无缓存剖分”不能继续列为缺失；这也不能自动证明实际分配、上传或帧率达标。

`source-review.json` 保存 29 个源码文件、43 个定位及相关 Apex 原始字节快照，捕获 HEAD 为 `4d8c629bdb70c1437ae644d5b4896e6f781dc01f`，dirty=true。源码身份同时记录 raw SHA256 和 canonical LF SHA256，只接受 checkout 造成的 CRLF 差异；语义变化会使旧审阅自然失效，不刷新旧快照或旧日志来恢复“通过”。这些定位只证明源码和差距边界，未执行任何原生窗口、截图、Go/Cargo 测试或性能采样。

复跑（默认只读、不联网）：

```powershell
python -B scripts/audit-viva.py
python -B scripts/audit-viva-review.py
python -B scripts/audit-viva-artifacts.py
```

`--write` 仅首次缺失文件生成或核对已有相同字节，不能更新旧证据；review 的 `--write` 要求原快照不存在。`--extract` 只恢复缺失的惰性全仓副本，已存在成员必须逐字节相同。`prepare-audit.py` / `prepare-review.py` 是一次性目标脚本准备过程，正式集成应使用已形成的 verifier，不重新运行准备器覆盖脚本。`acquire-viva.py` 是固定身份的显式首次网络获取，重复 ZIP/Git 获取被拒绝，下载错误保留原始错误或 partial，不换 HEAD 或模块子集。

开发过程中 Go scanner 最初把 Go raw string 的反斜杠按 JS 转义处理，导致 `cmd/viva/signing_temp_windows.go` 的分隔符断言 exit 1；修正为 Go raw string 字节规则并加入相关自检后全仓审计 exit 0。首次 review 因 REA 标题锚点误写 `##` 而 exit 1，未产生任何 review/snapshot，修正为源码实际 `# 15. viva` 后首次不可变快照成功。`checks/development-incidents.json` 明确保存这些准备期失败及边界，不伪装为原始成功日志。

`checks/verification.json` 与其 `.stdout.raw` / `.stderr.raw` 保留实际默认 whole/review 命令的输出、脚本身份、退出码与 SHA256。`artifact-lock.sha256` 锁定审计小文件和 raw snapshot 的固定成员；artifact verifier 按锁定成员核对，再检查成员变化，自己的最终 verifier 日志/record 明确排除以避免自引用。候选首轮 artifact 检查后不能在候选目录新增集成 helper；后续集成辅助文件放独立 target 目录。

剩余工作包括完整功能契约分母、Go public/internal/generated 的可达性和组件行为映射、gaps.md 所列生产实现、Windows 行为与性能实测；macOS/Linux 保持开发目标，本阶段均未实测。120/144/165/180 Hz 按用户严格连续超时规则分别验收原生提交与物理显示。此候选审计没有改变全项目 0/3 的完整复检结果。


## 正式归档与 Git 字节复核

`original-candidate/` 按字节保留原 50 项锁及 lock 自身和 3 个最终 artifact 日志/record，共 54 文件。原候选目录没有新增 helper，全部集成工具放在 `target/reference/viva-formal-integration`。准备期失败概要和原 dirty snapshot 未更换，不将新的正式脚本哈希写回旧候选日志。正式 whole/review 的新原始 stdout/stderr 与旧候选相同输出比较，记录在 `checks/integrated-verification.json`。

正式 whole 的 source/ZIP cache 固定在 `target/reference/viva-inventory-proposed`，formal OUT 为本 evidence 目录，不联网；review 的 `--write` 只复制缺失的原 14 个 Apex raw 快照与固定 source-review，不重新采样当前源码。源码语义变化仍会自然使旧 review 失效，旧快照/日志必须保留。正式 artifact verifier 检查原锁 50 项、额外 4 项固定身份、原日志、新脚本日志及正式锁自身，与其他两个 verifier 分开，不执行上游/native/Cargo/Go。

局部 `.gitattributes` 对 raw 候选/快照/日志禁用文本转换，正式 Markdown 与锁使用 LF，根 `.gitattributes` 未改。正式 artifact verifier 支持 `--git-index` / `--git-head`，分别读取 Git index/HEAD 中实际存储的 blobs 与该版本正式 manifest 本身；Git 模式只读、不 stage、不 checkout，不把工作区相同字节代替 Git 存储字节。根 agent stage/commit 后可运行这些模式；未 stage 的新文件不能宣称 Git 验证已通过。

```powershell
python -B scripts/audit-viva-artifacts.py --git-index
python -B scripts/audit-viva-artifacts.py --git-head
```

正式 artifact lock 包括本目录所有证据、原候选完整 54 文件和新 3 个 scripts 的固定成员，排除自身及最终 artifact checker 的 3 个自引用日志/record。`--write` 只生成首次缺失锁，任何原锁变化或成员变化都失败。后续产物不得覆写旧 evidence，应另建真正实施/验收阶段。

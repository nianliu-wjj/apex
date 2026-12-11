# Floem 0.2.0 全仓身份与待验收范围

2026-12-11 静态审计；范围为用户冻结的完整稳定版仓库，不以旧 REA 已读文件、词法候选或旧覆盖台账作为功能分母。**源码身份核对通过；全功能、原生性能和连续三次完整复检均未通过，0/3。** 本阶段没有执行上游代码、Cargo、宏、示例、构建脚本或 UI 目标。

| 来源身份 | 固定值 |
| --- | --- |
| 官方仓库 | `lapce/floem` |
| 版本 / 提交 | `0.2.0` / `574638db95a4cf898f6156fa1db375de7a1d49c3` |
| 完整仓库 Git tree | `6a4941e8893d5ebdfdb3f5595cd4b8c48ded0452` |
| ZIP 字节 / SHA-256 | `2,667,454` / `a384130a7fe82e0dcbaf24087dadecdeedc38fede94b79de1e30ccc64185d91c` |
| 文件 / Rust 文件 / 全部文件原始字节 | `243` / `183` / `4,739,326` |
| manifest SHA-256 | `b0c41b0bff140391bcac5568a1f9da5f06509d8898d84c45bd1458656fed7392` |
| 候选 TSV SHA-256 | `e9f804bffddc6c1e88a6c634365dad4166fa53bccc148b8361b58fdc1c5d2364` |

原始官方提交与完整递归 Git tree 返回分别为 `official-commit.json`、`official-full-tree.json`。其文件字节、SHA-256、commit/tree 关系保留在 `repository-tree-identity.json`。tree 未截断、无 submodule；本次 ZIP 每个 blob 的 Git SHA-1（含 `blob <length>\0` 前缀）及字节数均与完整官方 tree 相同。树的身份验证不依赖 GitHub HEAD 的 ETag，也不将当时未知的 Content-Length 推算为实际归档大小。

`repository-tree-identity.json` 是下载前 metadata/HEAD 快照，其中 `archive_downloaded=false` 保持原始事实；随后完成下载的实际身份由 `archive-receipt.json` 和 `inventory.json` 记录。没有回写早期快照。本次无符号链接；安全提取器仍按惯性文本处理上游链接条目，不创建或解引用链接。

完整 ZIP 与惯性检查副本保留在 `target/reference/floem-inventory-proposed/` 及其中的 `repository-source/floem-574638db95a4cf898f6156fa1db375de7a1d49c3/`，不提交归档或完整源码副本。`source-manifest.sha256` 纳入所有源文件、文档、示例、Cargo/锁文件、隐藏文件和许可证；`repository-git-blobs.tsv` 保存完整 Git blob/模式/字节/SHA-256 对照。实际发布 crate 另在 target 的 `crate-*` 清单中，为 **97 文件 / 83 Rust 文件 / 2,894,344 B**；它不是完整 workspace。不能用主 crate 清单替代本次全仓。

根 workspace 版本为 0.2.0，包含根 `floem` 包及 `renderer`、`vello`、`vger`、`tiny_skia`、`reactive`、`editor-core`、`examples/*` 成员。完整 package/feature/目标依赖表保存于 `inventory.json`。默认 `editor`、`default-image-formats`、`vger` 和全部可选 feature 均须纳入后续语义审查；未测试某个 renderer 或平台，不会自动排除该项。

## 候选和实际缺口

`public-api-candidates.tsv` 复用 `scripts/audit-gpui.py` 的 Rust 字符串/注释遮罩及公共、受限、trait 隐式项候选；保留宏定义、三种括号的宏调用、生成入口、cfg/属性和 Cargo feature 来源。scanner 的固定 SHA-256 按 LF 规范化后核对，CRLF 仅改变换行时不造成身份假阴性；其他源码/归档/元数据仍保留原始字节。每行有源路径、完整文件 SHA-256、行号、类别、名字、可见性与片段。这是词法导航工具：尚未展开宏、解析模块可达性/重导出、impl 所属类型、全部编译条件及依赖重新导出。候选数量不是公共 API 数量或功能验收分母。

[gaps.md](gaps.md) 记录已确认的实际行为边界与实施路线；[apex-map.tsv](apex-map.tsv) 是当前选定范围的定位表，未判定任何整组通过。完整组件的属性、事件、状态、样式及可访问行为仍须从冻结源码逐项建立分母和对应差分/原生证据。

旧 `docs/ui-docs/apex/COVERAGE-FLOEM.md` 的 209 通过 / 6 排除、以及 REA 的 `1351ffb` 快照不是本轮完整稳定版的验收证据。尤其不能把有限 Dispatcher/FramePacer 测试或组件金图替代官方全部示例与事件契约。旧后端、Reopen/wasm 排除也不自动延续到用户已确认的完整范围；必要平台测试仍待后续补齐。

## 本机复跑

从 `D:/apex` 根运行 Python 3.11+；不使用 `-O`。正式脚本读取上述固定 target 输入、核对本 evidence 目录清单，默认只读且不联网：

```powershell
python -B scripts/audit-floem.py
```

该命令固定 ZIP 字节数和 SHA-256，核对官方 commit/tree 原始字节、完整 blob 集合与 Git 身份、全部文件清单/候选/metadata。拒绝穿越/绝对路径、Windows 保留名、大小写碰撞、异常条目类型、不匹配的 symlink 模式及不一致的惯性检查副本；保留 scanner 与宏遮罩自检。直接读取已核对的 ZIP 字节进行解析，避免路径在校验与读取间更换。

显式 `--write` 仅重建本 evidence 目录的清单；`--extract` 仅创建缺失的惯性源文件，不覆盖不一致的既存文件。现有完整副本也由默认模式逐文件核对。首次旧脚本复跑日志为 `audit-existing.txt`，收紧固定身份/移除下载选项后的复跑为 `audit-final.txt`，均退出 0；清单原字节未改变。归档缺失时不会自动下载或替换固定身份。

选定源码定位另用以下只读命令复跑：

```powershell
python -B scripts/audit-floem-review.py
```

`source-review.json` / `reviewed-source.sha256` 保存实际定位文件的完整字节/SHA-256、已审阅行段及片段身份、当时 Apex HEAD；目录映射只检查存在，不推算成已阅读或已覆盖。`scripts/audit-floem-review.py` 检查冻结 upstream 和当前 Apex 文件是否仍匹配该快照、选定行段和映射文件身份。后续源码变更会使该检查失败，需要重新进行语义审阅和保存新快照，不能只更新 hash 宣称通过。全仓身份日志与最终定位检查日志的字节/SHA-256 保留在 `verification.json`；`artifact-lock.sha256` 固定本阶段小型清单/脚本/证据，不包含 ZIP 或惯性全仓源码副本。

最终逐行复核纠正了早期 Reopen 推断：0.2.0 只声明 `AppEvent::Reopen`，原生 `Event::Reopen` 分支空处理；真实派发的是 `LoopExiting` 的 `WillTerminate`。该上游边界已记录在 gaps，不将原生 Reopen 的已有实现误计为缺口或已覆盖。

本目录与两份 scripts 已正式集成；当前仅静态身份/定位检查通过，阶段提交由 root 执行。源代码定位是当前阶段的快照；后续 Apex 功能变化需另保存实现身份，不用旧 hash 验证新源码。专属 `.gitattributes` 将文档、定位表和脚本固定为 LF，其余原始元数据、清单与日志保留原字节；Git clean-filter 身份另在 verification 中核对。Windows 是本轮实测范围；macOS/Linux 的开发支持与后续实际测试持续保留。

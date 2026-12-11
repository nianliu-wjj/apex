# NSH 0.9.0 全仓源码清点候选

本目录固定用户确认的截至 2026-12-11 的稳定版本 NSH 0.9.0 / `v0.9.0`，官方仓库 `longbridge/nsh`，提交 `24aaed6cad66d4456cbaae5145694dd9c1aafae0`。这份候选完成了全仓源码身份核对和静态定位，未完成 NSH 全功能语义验收，也没有生成任何通过率。

| 固定输入 | 实际身份 |
| --- | --- |
| Commit Git object | `24aaed6cad66d4456cbaae5145694dd9c1aafae0`，保留 534 B 原始 commit 并重算 Git SHA1 |
| 根 Git tree | `8f8767c8e264361f276dce0026611173b047797c` |
| 全部 tree 对象 | 495 个，200,393 B；bundle SHA256 `46acc2c4a9b27738765d76aacc8fa28dc4e03721498c4558670b6537ed7b13ea` |
| 固定提交 ZIP | 29,146,580 B；SHA256 `5aca0e8e5c04e60955b9321de951fa7bf541b2b5b87b4a24ea156665e2a3b278` |
| 全仓 blob | 3,894 / 3,894 已逐个重算 `SHA1("blob " + length + NUL + bytes)` 并对应官方递归 tree；无 submodule / symlink |
| 解压源码规模 | 81,504,474 B，1,626 Rust，1,177 TS / TSX；43 Cargo.toml、2 package.json |
| 全仓 source manifest | SHA256 `2226d4f5541c981e69d2e6793120059ca6a4cfc6fc5084d030b176f0c918cb48` |

GitHub REST 获取 commit 时返回 403 / rate limit，未保留原始错误正文；`rest-unavailable.json` 如实记录。之后使用官方 Git remote 对固定 commit 做 `--depth=1 --filter=blob:none` fetch，没有 checkout、hook、上游宏或脚本执行。`official-commit.raw`、495 个原始 tree 的 `official-git-trees.batch`、`official-ls-tree.raw` 使核对能离线重建全部路径和 blob 身份。完整官方 codeload ZIP 是另一份独立下载输入，每个文件都与这些 blob 对应。`repository-tree-identity.json` 和 `archive-receipt.json` 保留获取当时的历史状态；当前逐 blob 结论以 `inventory.json` 和原始审计日志为准。

`source-manifest.sha256` 与 `repository-git-blobs.tsv` 覆盖全仓，不只 root workspace。root Cargo 排除 `crates/gpui` 的单独 workspace；它及两个子 crate、所有示例、兼容测试、website、Java、Swift、Web JS、配置和生成源仍包含在全仓清点中。`features-and-targets.json` 保存 43 个 Cargo manifest 的 feature、依赖、显式 target、build 声明、惯例位置候选，2 个 package.json 的完整静态元数据和平台 / 生成入口。没有运行 Cargo 以展开 workspace glob、cfg、build.rs 或隐式目标，因此它们不被冒充为编译器确定的目标集合。

`public-api-candidates.tsv` 是带源 SHA256 和行号的词法导航：Rust 公开 / 受限声明、trait 成员、所有宏调用、cfg / 生成位置；TS / TSX / JS / MJS export 与 CommonJS 赋值；Java / Swift / C / header 的可见性或声明位置；Cargo feature。`.d.ts.txt` 的保留第三方声明也扫描。它没有解析 JSX、正则字面量、模板插值、语言可达性、宏展开、跨模块 reexport 或 cfg。文字、网站、测试、私有字段、宏调用与生成代码不能直接转为全功能分母。完整功能分母仍为 **not_established**，全功能覆盖仍为 **not_verified**。

`source-review.json` 保存 28 个实际 NSH / Apex 文件、32 个源位置和规范 LF 摘录身份；`apex-source-snapshot` 保存对照时的 Apex 文件原始字节。Apex HEAD 当时为 `3644d8cae39f4ff46632fb7eebc0a50f99b4a6b5`，明确记录 dirty snapshot。后续真实语义修改会使旧审阅失效，不重录 hash 假装仍通过；单纯 Git checkout 的 CRLF 差异只在规范 LF 字节完全相等时接受，并在结果列出原始差异。FrameRequester 已存在且根代理开展了短 Windows probe，但它不能单独证明 NSH JS engine、terminal surface、GPUI embedding 或多窗口完整覆盖。此代理未执行任何 NSH / Apex Cargo、测试、目标窗口、上游代码或性能采样。

差距与下一步见 `gaps.md` 和 `apex-map.md`。旧 `docs/ui-docs/apex/COVERAGE-NSH.md` 的 64 项表及旧 REA 文档只作为导航；旧 pass、partial 和 excluded 不自动继承为新固定版本的验收结论，尤其 TSX、TUI、移动 / Web / GPUI embed 都仍属于用户确认的完整范围。

从 `D:/apex` 执行只读核对：

```powershell
python -B target/reference/nsh-inventory-proposed/audit-nsh.py
python -B target/reference/nsh-inventory-proposed/audit-nsh-review.py
python -B target/reference/nsh-inventory-proposed/audit-nsh-artifacts.py
```

第一次生成全仓清单需要显式 `--write`；第一次惰性源码副本需要 `--extract`。默认模式只比较，不写文件、不联网。`audit-nsh-review.py --write` 只允许创建第一次不可变审阅，已有记录会拒绝覆盖。若真实代码变更，另建经重新审阅的新快照，不改旧记录 / 成功日志。正式集成尚未发生，ZIP、bare Git 和全源码副本不应提交到仓库。

`verification.json` 保留显式生成、只读全仓复跑与只读 source review 的三个实际命令 / exit code / 原始 stdout / stderr SHA256；生成与只读复跑 stdout 完全相同。`artifact-lock.sha256` 另外锁定候选脚本、输入 tree 记录、生成清单、文档、审阅快照和原始成功日志，不把 ZIP / bare Git / 全源码副本重复纳入提交集合。原始日志 / raw tree bundle 必须按字节保存；正式文本如需 Git LF 属性，应先明确规则并独立验证存储字节，不能以 checkout 换行差异或重录 hash 掩盖真实语义变更。

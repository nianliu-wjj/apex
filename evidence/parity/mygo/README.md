# MyGo 0.11.1 全仓身份与 Apex 差距正式归档

固定官方仓库 `egoist/mygo`，标签 `v0.11.1`，提交 `a6b1443931c10e6308c5fec726ec9544ee54bba5`，Git 根 tree `2f3d949137c2cbf6a70ebcfb6c898e6c88a80c11`。依据已冻结的 `framework-versions-2026-12-11.json`；不凭框架名称猜仓库。MyGo 是以 Go 为主的完整应用/UI 框架；仓库也含 TypeScript、Swift、Kotlin、C/Objective-C、Rust、Zig、着色器、原生模块、移动端、插件、CLI 和网站。

稳定发布是 2026-12-02 的 0.11.1。冻结时 latest API 标记的 `v1.0.0-beta.11` 即使 `prerelease=false` 仍含 SemVer beta，因此不替代用户要求的最新稳定版。原发布、全部 releases、Git refs、latest API、exact-commit REST 响应和 HTTP headers 均按原字节保留。

完整官方 ZIP 12,232,450 字节，SHA-256 `7f026b09793089e5317f93ea3d9f33b56c874a39726f4c7927bf4831efea6bf6`；全部 379 个 tree 对象与 3,308 个 Git blob 逐项核对，无 submodule。源文件共 37,132,880 字节，包含 2,452 份 Go、7 份 Rust、5 个 Cargo.toml、1 个 go.mod、16 个 package.json。全仓 manifest SHA-256 `b2accfbe0601a56b9e7ffcd17fa459dbc92ff0cd302b665aa29108a4fa6094a2`。这些数量用于身份和导航，不能作为功能分母、通过率或性能证据。

`public-api-candidates.tsv` SHA-256 `614d6e41789bff293babb425593e0e9a168de203a7dd19f932fa79a9a6bf690f`。公开声明候选包括 tests/internal/examples、Go 导出成员、directives、Rust 和 JS/TS/native 声明；没有执行语言解析器、type checking、build tags、生成器或上游代码，不能推断所有公开 API 或全部功能已经覆盖。`features-and-targets.json` 保留完整 Go/Cargo/npm 元数据、平台文件、宏/生成器、原生/shader、测试、例子、vendor 和已提交二进制导航；没有下载依赖或执行这些二进制。

`documentation-contract-index.json` 复用上游现成合同目录，索引全部 253 份 Markdown（docs 127、docs-zh 126）的原标题、链接和 API/合同表格。docs-zh 共 127 个文件，其中一个不是 Markdown；不能把文件数说成 API 页数。README、UI README、组件页、应用/桌面服务、移动、插件、分发、更新和底层原生模块均在全仓身份范围内。页面或词法条数也不是功能分母。

`source-review.json` 固定当时 Apex dirty source snapshot，33 份 source / 45 个定位 / 15 份 Apex 原字节文件；这些数量由实际 project/path 数组派生。HEAD `7564afa5bb1f38f2bbd642b71d519edeb394019d`，review SHA-256 `a63c4a9c74d6e84031ae481fd0315cbb0fd0d74f196c2fa316d8eb265e9693a9`。默认审阅既检查原 raw 快照，也检查当前源码；仅 Git checkout CRLF 与 LF 完全等价时接受换行差异，真实源码变化会报 stale，不刷新旧快照恢复通过。定位验证不等同行为验收。

旧 `docs/ui-docs/REA-ATLAS.md` 第 14 章也写 v0.11.1，但使用 local commit `6c848a1d`、Go 2,469 等计数，不能继承为冻结提交的身份或功能证据。冻结版 `docs/ui/text-input-client.md` 明确支持全文范围查询；旧 REA 的 512-rune 查询描述不覆盖这份新合同。Apex 已有 `SurroundingTextReply`、`ImeReplaceRequest`、AccessKit roles/live/text selection、`LiveRegionQueue`、native child、FrameRequester、软件/着色器模型、签名与 delta 验证，不将它们重报成完全缺失。具体差距见 `apex-map.md` 与 `gaps.json`。

审计默认只读、离线；`--write` 只用于创建缺失的首次输出，`--extract` 仅将已逐 blob 验证的源码复制到 target 供静态审阅。未执行上游、Go、Cargo、native、browser 或性能测试。

```powershell
python -B scripts/audit-mygo.py
python -B scripts/audit-mygo-docs.py
python -B scripts/audit-mygo-review.py
python -B scripts/audit-mygo-artifacts.py
```

保留首次失败：准备 helper 残留 Viva REA 版本说明被 assert 拒绝，随后误运行尚不存在的审计脚本；有明确复现 raw streams。首轮 whole 完成 Git/ZIP 验证和 inert extraction 后，把七个 `.ts` MPEG-TS 视频夹具当 TypeScript 严格 UTF-8 解码失败，原 checker、stdout/stderr、exit 1 与脚本 SHA 均保留。修正只识别 `ui/video/testdata/*.ts` 且全部 188-byte packet sync 为 `0x47` 的媒体，七个文件仍进入所有 Git blob/源码清单；其余源码仍严格解码。后续新 corrected-write 与 read-only 日志均为 exit 0，旧失败未覆写。所有帮助脚本都在首次锁之前准备；锁定后不能向 candidate 根加入临时 helper 改变 exact membership。

目前仅完成身份/合同导航和八组精选差距审阅，全部功能分母尚未建立，九框架及组件生态完整覆盖与 120/144/165/180 Hz 严格验收均未验证。连续完全达标复检仍为 0/3。本阶段归档新正式 evidence/scripts，生产和 Cargo 未改；提交由根代理完成。


## 正式归档与复跑

original-candidate 完整保留原95锁成员、JSON锁自身与6份artifact self日志/record，共102文件，全部原字节未改。原whole初次 `.ts` 媒体误分类失败、两次准备guard/依赖脚本缺失失败及其原/复现说明完整保留；未以新脚本hash覆写旧日志。新的helper只在 target/reference/mygo-formal-integration，原candidate membership不扩展。

完整ZIP/source固定 target/reference/mygo-inventory-proposed；formal OUT为本evidence。新whole/docs/review默认只读stdout必须与原candidate对应read-only流逐字节一致，并保留新scripts SHA与原始stdout/stderr到 checks/integrated-verification.json。review --write只恢复缺失的原15份Apex快照与固定review，不重采当前源码；真实源码变化自然使复核失效。Markdown合同页253（英文127/中文126），没有把文件数写成全部功能分母。

局部.gitattributes禁止原candidate/快照/raw JSON/日志转换，正式Markdown和锁使用LF，根attributes未修改。formal artifact verifier首次--write生成缺失锁，已有锁不能刷新；默认只读按exact membership与实际raw bytes复核。--git-index/--git-head分别读取真实Git stage-0/HEAD blob，包括正式manifest自身，不能读取工作区替代Git。Git检查须待根stage/commit后独立完成。

```powershell
python -B scripts/audit-mygo-artifacts.py --git-index
python -B scripts/audit-mygo-artifacts.py --git-head
```

本正式阶段仍只是固定身份、源码定位和精选差距，九框架/所有组件生态完整功能及严格帧率尚未验证，复检0/3；后续实现另建阶段，不覆写旧raw证据。

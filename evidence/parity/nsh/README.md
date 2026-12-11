# NSH 0.9.0 全仓源码身份与差距归档

NSH 的冻结基线为官方 `longbridge/nsh` 的 0.9.0 / `v0.9.0`，commit `24aaed6cad66d4456cbaae5145694dd9c1aafae0`。这份证据完成完整仓库的源码身份核对与静态导航，功能分母仍为 **not_established**，全功能覆盖和性能仍为 **not_verified**，不增加连续完整复检通过次数。

| 固定输入 | 核验身份 |
| --- | --- |
| 原始 commit | 534 B，Git object SHA1 对应冻结 commit |
| 根 tree | `8f8767c8e264361f276dce0026611173b047797c` |
| 全 tree 对象 | 495 个 / 200,393 B；bundle SHA256 `46acc2c4a9b27738765d76aacc8fa28dc4e03721498c4558670b6537ed7b13ea` |
| 官方固定提交 ZIP | 29,146,580 B；SHA256 `5aca0e8e5c04e60955b9321de951fa7bf541b2b5b87b4a24ea156665e2a3b278` |
| 完整 blob 核对 | 3,894 / 3,894，81,504,474 B；每个 ZIP 文件重算 Git blob SHA1 并对应原始 tree；无 submodule / symlink |
| 源码语言 / 配置 | 1,626 Rust、1,177 TS / TSX、43 Cargo.toml、2 package.json |
| 全仓 manifest | SHA256 `2226d4f5541c981e69d2e6793120059ca6a4cfc6fc5084d030b176f0c918cb48` |
| API 导航候选 | SHA256 `305ad2045091553331f88213eb15b768de225ffb2d6ceb6c81dbe9e6bae67df0`；词法条目不是功能分母 |
| 原始候选 lock | 42 项；SHA256 `bf52f36400c879d5949a64a2af2f03e5d543c60fd3a6114433cf473a166edfc1` |
| 不可变 source review | 28 文件 / 32 位置；SHA256 `978b35d0603054a34ab46785e13373b99e1580eb14fb62b5c1c4671342e087b3` |

`original-candidate` 按原始字节保留全部 42 项候选 artifact、原 lock 和原 artifact 成功输出 / 验证记录。候选脚本、候选文档、固定 / review 的原成功日志没有因正式脚本路径改变而重写。目录根的固定输入、manifest、候选表、features-and-targets、inventory、source review 和 Apex 原始快照与原归档相同；正式说明与三个正式脚本另有新的集成日志和 `artifact-lock.sha256`。归档字段 `archive_file` 指向缓存中的 ZIP 文件名，不表示 ZIP 位于本证据目录。

集成时，根代理独立运行原候选 artifact verifier 的首轮结果为 exit 1（成员变化）：集成代理曾临时把新增 `integrate-formal.py` 放到候选根，旧脚本自动扫描的文件集合因此扩大。原 lock 的 42 项 SHA256 和原日志逐项均未改变。helper 随后移至单独的 `target/reference/nsh-formal-integration`，原候选 artifact verifier 复跑 exit 0。失败与纠正保留在新集成记录中，旧 lock / 原始成功日志未重写；正式 checker 依据原锁指定的 42 项和明确的 4 项额外原记录核验，不把集成 helper 纳入旧候选集合。

固定 ZIP、bare Git 和完整源码副本继续位于 `target/reference/nsh-inventory-proposed`，不提交仓库。获取 commit 的 REST 调用返回 403 / rate limit，错误正文未保留；随后从官方 Git remote 对冻结 commit 做浅层 blob:none fetch，没有 checkout 或上游执行。原始 commit、495 个 tree 的 batch 和完整 ls-tree 留在证据中，离线审计可从冻结 root 重建全部文件 / blob，再核对 ZIP。历史获取记录保持当时状态，当前结论来自 inventory 和实际成功日志。

完整仓库包含 root workspace 排除的 `crates/gpui` 单独 workspace、所有示例、测试、website、Java / Swift / Web JS、资源和生成源。Rust、TS / TSX / JS / MJS、`.d.ts.txt`、Java / Swift / C / header 词法位置和 Cargo features 用于导航；没有宏展开、cfg / reexport 可达性、JSX / 正则 / 模板插值解析、生成绑定 / 可见性解析或 Cargo 隐式目标的编译器解析。测试、私有代码、宏调用、网站和资产数量不能转成全功能覆盖率。

Apex source review 保留原 HEAD `3644d8cae39f4ff46632fb7eebc0a50f99b4a6b5` 的 **dirty snapshot**，没有重新采样后续代码。真实语义变化使旧审阅自然失效；只在规范 LF 字节完全相等时接受 Git checkout 的 CRLF 差异，并列出原始差异。FrameRequester 的存在和根代理短 Windows probe 不能单独证明 NSH JS runtime、terminal surface、GPUI embedding、多窗口或帧率全覆盖。此阶段没有执行 Cargo、上游程序、宏、例子、目标窗口或性能采样。

实际未完成项见 `gaps.md` 与 `apex-map.md`：JS / TSX 运行与能力隔离、混合类型生成 / CLI / HMR、Terminal UI surface、签名 package / 持久 trust、完整平台嵌入 / 交付、cssVars / nsh.json theme 和组件行为。旧 64 项 NSH 文档 / REA 表仅作导航，旧 pass / excluded 不自动继承，TSX / TUI / 移动 / Web / GPUI embed 仍在用户确认范围。

从仓库根执行只读、离线核验：

```powershell
python -B scripts/audit-nsh.py
python -B scripts/audit-nsh-review.py
python -B scripts/audit-nsh-artifacts.py
```

默认模式不写文件、不联网。whole 的 `--write` 只创建缺失的确定性输出，已有不同字节会拒绝；review 的 `--write` 只恢复缺失的原归档字节，禁止重新采样 / 刷新旧审阅；`--extract` 只物化惰性源码缓存，不运行代码。新 `checks/integrated-verification.json` 保存正式命令、脚本身份、exit code 和原始输出；artifact verifier 检查原 lock、原日志、正式证据和新锁。原始不可变输入 / 日志使用局部 `-text`，正式 scripts / 文档采用 LF，供根代理独立核对 Git stored 字节。

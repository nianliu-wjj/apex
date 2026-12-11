# MirUI v0.61.1 固定源码身份与待验收范围

固定用户指定截至2026-12-11的最新官方稳定版 `W-Mai/mirui v0.61.1`，发布 `2026-12-11T11:52:24Z`，采集 `2026-12-11T15:37:15.142017Z`。环境日期变更不移动该基线。官方 repository/latest/完整两页release/tag/commit API与Git tag ref共同确认 commit `7fcb3b33cc083fdd9635b9a300d72854d3b7b624`、root tree `d835b67b9e7f4c04e57d9d65f86e259bdf55f252`。

原始固定target重建全部550个linked tree objects，完整3323blob与ZIP/原始源码逐文件核对Git SHA1、SHA256、mode与长度（39675511源码字节，无submodule）。官方ZIP为11158572字节，SHA256 `0e8bcce7cee40684b857ffda998923054d1bec824b324b2949b950bf22157bf6`。本正式归档保存全blob manifest、完整tree bodies、官方raw链、原始成功/失败日志与原target全artifact锁；完整ZIP/整仓源码保留在`frozen-target.json`指定target，正式仓库不复制它们。

全部原始采集阶段/source audit/独立identity退出0；12项初期与15项完整tree fixture检查退出0。选定语义生成器review-001至004的anchor/path错误与退出1原样保留，review-005修复后退出0；final-identity与final-selftests再次退出0。命令、helper前后哈希、原stdout/stderr与阶段check保留。同行静态审核指出原audit helper是首次写入器，已修正文案；它不作为默认复检入口。

默认正式只读复检：`python -B scripts/audit-mirui.py` 与 `python -B scripts/audit-mirui-review.py`。`--source index`读取暂存区原字节，`--source head`读取HEAD Git存储原字节；两者要求完整artifact集合与固定manifest哈希一致，不会重写日志。默认审计重新选择固定截止时刻的官方stable release，核对原始tag/API/Git/commit/tree graph和完整blob manifest，再校验本归档所有raw bytes及选定原源码。它明确不重新读取完整ZIP/source bytes。

完整源码字节复检使用 `python -B target/reference/mirui-inventory-proposed/verify-artifacts.py` 和 `python -B target/reference/mirui-inventory-proposed/verify-identity.py`，默认无网络、无上游代码/Cargo/native执行。完整target仅供复核，不重新运行采集器覆盖。命名许可证14份原字节随归档保存，根许可证MIT；选定源码均保留原哈希/版权。

六项选定静态契约及独立预期输入在`semantic-review.json`，原文件在`selected-source`。Q24.8、ECS访问/调度、音频、damage baseline、MRVM验证、Schema ABI均未运行Apex行为验收，上游测试也未执行。词法候选/20个manifest/70个feature/1166个doc-test-fixture只作定位线索；它们与旧README40行都不能成为语义覆盖分母或完成率。旧技术描述未经当前源码复核不作为已确认事实。

四项排除仅限裸机MCU、NuttX、ESP32、MIRX格式的专属功能。共享no_std、一般资源与资产、MRVM、Miril/Mircc、live协议与desktop/web功能仍在范围内。当前14组待审入口也不声明完整分母；全部功能语义清单、对应实现、错误路径/交互与平台验证仍未完成，见`GAPS.md`。

本阶段仅源码身份和归档一致性。`feature_coverage=not_verified`，`performance_acceptance=null`，没有Windows原生性能或整体达标结论；连续三次整体验收通过计数没有增加。

`selected-source/docs`追加三份当前官方原始文档作为待核线索，不自动采信其技术事实。`apex-source-identity.json`及`apex-source`保存6份对应Apex入口的raw/LF哈希、实际基准HEAD与两次读取稳定结果；它是当时可能dirty的局部源码快照，不代表全worktree或行为通过，之后生产改动不刷新它。

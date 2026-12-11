# Fluent-Qt 1.13.2 全仓候选身份与差距审阅

本目录仅保存 `calvinhxx/Fluent-Qt` 的固定全仓身份和复核导航，不能证明 Apex 全功能或性能达标。用户当前要求的完整 QML 范围保留，旧台账 13 项排除不继承。

固定版本由 `evidence/parity/framework-versions-2026-12-11.json` 的官方 release/tag 原始输入确认：`v1.13.2`，release 473741295，2026-12-08T13:00:11Z 发布，annotated tag `908e001616696405e215fcc1bc336433c1cfa1f5` → commit `33ab5725a2dfbf78f75971d55b6495f8491afd5c`，Git tree `6450a0977fcf03e44636f7e80bf2611c232ac3e9`。tag、commit 和全部 350 个递归 tree 对象的 Git SHA1 均核验；ZIP 每个 blob 对照完整树，2255/2255，无 submodule。

完整 ZIP 18,297,203 B / SHA256 `ed2f2840f49f413b14ca184b9fc314569f6e1f6d22e68efb371ae7254a4c54db`；全仓解压字节 44,469,928 B；manifest SHA256 `fc297a893e28f323fbb484348e34880df0ac3114b6c4ad704746bea638469db0`。`repository-metadata.json` 保存实际语言、模板、平台、Qt XML/QML、CMake、npm、Python、着色器、示例、测试、vendor 全范围导航。计数由实际文件数组派生，含生成模板：66 CMake、1 npm、0 Cargo、12 QML、19 Qt XML、173 Markdown + 6 Markdown 模板。43,653 条 C++/Python/QML 等词法候选含 private/internal/tests/generated，不是公开 API 或功能分母。

另保存 12 份官方显式清单原字节，共 1,954,231 B：Python API manifest（131 classes/13 enums/27 functions，methods/optional_modules 为独立嵌套域）、104 component/186 public-header API catalog、104 component/130 route AI catalog、104 component accessibility inventory、103 playground entries、wheel/设计器/生成器/策略 schemas。不同清单领域重叠，不能相加充当“全部功能”。参见 `official-declared-contracts.json` 与 `official-contract-sources/`；许可证原字节见 `license-evidence.json`。

`source-review.json` 记录 30 个源文件、41 处语义定位与 16 份 Apex raw 快照，capture HEAD `44ff12b4c43e632ab09d993e9a28355ce00c9b3d`，dirty snapshot。仅 Git checkout 的 CRLF 差异可在 canonical LF 字节完全相同时接受；真实语义变化令旧审阅失效，禁止换成当前源码刷新旧成功日志。`gaps.json` / `apex-map.md` 保存七项选定行为域及旧 REA 边界，不能当作完整分母。

可复跑的默认命令只读、离线、不写缓存或重新采样，不运行上游 CMake/Qt/QML/Python/宏/生成器/构建/例子：

```powershell
python -B target/reference/fluent-qt-inventory-proposed/audit-fluent-qt.py
python -B target/reference/fluent-qt-inventory-proposed/audit-fluent-qt-docs.py
python -B target/reference/fluent-qt-inventory-proposed/audit-fluent-qt-contracts.py
python -B target/reference/fluent-qt-inventory-proposed/audit-fluent-qt-review.py
python -B target/reference/fluent-qt-inventory-proposed/audit-fluent-qt-artifacts.py
```

首次输出只能由显式 `--write` 创建，惰性源码物化还需 `--extract`；原始 log、失败与脚本字节均保留。whole/docs/contracts/review 首次成功和默认 stdout 逐字节相同，见 `checks/readonly-bytecmp.json`。审阅 preparation 首轮因 API manifest 嵌套五个 classes locator 不唯一 exit 1，原脚本与 366 B stderr 保留；使用唯一 api_version locator 后 exit 0。网页工具两次未返回内容，不能据此报告 HTTP 状态；实际身份由保存的官方 release/tag/Git/codeload raw 验证。探索性旧路径/JSON 根形状错误有明确历史记录，没有伪造当时未保存的 raw streams。

`artifact-lock.json` 首次生成后固定 exact membership（ZIP/source/bare Git 和六个 artifact self-log 路径明确排除），默认读取锁定成员，新增 helper 会失败；集成 helper 必须放 `target/reference/fluent-qt-formal-integration/`。最终 lock SHA 与成员数由 artifact stdout 提供，不回写本 README。正式集成建议保留本候选原字节到 `original-candidate`，五个审计脚本分别调整 formal OUT 与固定 target CACHE，源快照不重采样，增加 formal lock 与实际 Git index/HEAD blob 校验；原始字节用局部 `-text` 属性，正式 scripts/docs LF。

本阶段无生产修改、Cargo/native/其他平台测试或性能采样；性能、完整行为分母及跨系统验收未完成，连续完整达标复检仍为 0/3。

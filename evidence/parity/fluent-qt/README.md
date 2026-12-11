# Fluent-Qt 1.13.2 全仓身份与差距正式归档

本目录仅保存 `calvinhxx/Fluent-Qt` 的固定全仓身份和复核导航，不能证明 Apex 全功能或性能达标。用户当前要求的完整 QML 范围保留，旧台账 13 项排除不继承。

固定版本由 `evidence/parity/framework-versions-2026-12-11.json` 的官方 release/tag 原始输入确认：`v1.13.2`，release 473741295，2026-12-08T13:00:11Z 发布，annotated tag `908e001616696405e215fcc1bc336433c1cfa1f5` → commit `33ab5725a2dfbf78f75971d55b6495f8491afd5c`，Git tree `6450a0977fcf03e44636f7e80bf2611c232ac3e9`。tag、commit 和全部 350 个递归 tree 对象的 Git SHA1 均核验；ZIP 每个 blob 对照完整树，2255/2255，无 submodule。

完整 ZIP 18,297,203 B / SHA256 `ed2f2840f49f413b14ca184b9fc314569f6e1f6d22e68efb371ae7254a4c54db`；全仓解压字节 44,469,928 B；manifest SHA256 `fc297a893e28f323fbb484348e34880df0ac3114b6c4ad704746bea638469db0`。`repository-metadata.json` 保存实际语言、模板、平台、Qt XML/QML、CMake、npm、Python、着色器、示例、测试、vendor 全范围导航。计数由实际文件数组派生，含生成模板：66 CMake、1 npm、0 Cargo、12 QML、19 Qt XML、173 Markdown + 6 Markdown 模板。43,653 条 C++/Python/QML 等词法候选含 private/internal/tests/generated，不是公开 API 或功能分母。

另保存 12 份官方显式清单原字节，共 1,954,231 B：Python API manifest（131 classes/13 enums/27 functions，methods/optional_modules 为独立嵌套域）、104 component/186 public-header API catalog、104 component/130 route AI catalog、104 component accessibility inventory、103 playground entries、wheel/设计器/生成器/策略 schemas。不同清单领域重叠，不能相加充当“全部功能”。参见 `official-declared-contracts.json` 与 `official-contract-sources/`；许可证原字节见 `license-evidence.json`。

`source-review.json` 记录 30 个源文件、41 处语义定位与 16 份 Apex raw 快照，capture HEAD `44ff12b4c43e632ab09d993e9a28355ce00c9b3d`，dirty snapshot。仅 Git checkout 的 CRLF 差异可在 canonical LF 字节完全相同时接受；真实语义变化令旧审阅失效，禁止换成当前源码刷新旧成功日志。`gaps.json` / `apex-map.md` 保存七项选定行为域及旧 REA 边界，不能当作完整分母。

可复跑的默认命令只读、离线、不写缓存或重新采样，不运行上游 CMake/Qt/QML/Python/宏/生成器/构建/例子：

```powershell
python -B scripts/audit-fluent-qt.py
python -B scripts/audit-fluent-qt-docs.py
python -B scripts/audit-fluent-qt-contracts.py
python -B scripts/audit-fluent-qt-review.py
python -B scripts/audit-fluent-qt-artifacts.py
```

原candidate的首次输出与惰性物化命令保留在历史脚本，正式whole不提供extract，review不提供write；完整缓存必须已存在。原始log、失败与脚本字节均保留。whole/docs/contracts/review 首次成功和默认 stdout 逐字节相同，见 `original-candidate/checks/readonly-bytecmp.json`。审阅 preparation 首轮因 API manifest 嵌套五个 classes locator 不唯一 exit 1，原脚本与 366 B stderr 保留；使用唯一 api_version locator 后 exit 0。网页工具两次未返回内容，不能据此报告 HTTP 状态；实际身份由保存的官方 release/tag/Git/codeload raw 验证。探索性旧路径/JSON 根形状错误有明确历史记录，没有伪造当时未保存的 raw streams。

`original-candidate/artifact-lock.json` 保留原129项成员身份和原排除边界；当前正式归档使用另一个 `artifact-lock.sha256`，其成员包括5份正式脚本，原锁与所有原日志保持原字节。整合helper仅在 target/reference/fluent-qt-formal-proposed。

本阶段无生产修改、Cargo/native/其他平台测试或性能采样；性能、完整行为分母及跨系统验收未完成，连续完整达标复检仍为 0/3。


## 独立正式归档

original-candidate 保留原129项锁成员、原锁与6份自检日志，共136份原字节。原review-preparation exit1、历史失败脚本、修正成功、探索失败声明、官方获取原请求/响应及旧日志完整保留。helper只在 target/reference/fluent-qt-formal-proposed，不向原candidate添加文件。正式新脚本和检查拥有独立身份，原日志中的脚本SHA没有被刷新。

完整官方 ZIP、2255份 inert source 与 bare Git 留 target/reference/fluent-qt-inventory-proposed。正式证据保留全2255 blob manifest、完整350 tree objects、12份官方声明JSON与精选原源码/许可证，未把模块子集当作整个仓库。whole脚本默认离线只读，重新核验全Git tree、ZIP每blob与完整source；docs/contracts复核原导航和声明。旧16份Apex dirty snapshot位于 original-candidate，不会重新采样；review默认核验当前源码与旧原始身份，真实语义改变自然失效。

新的whole/docs/contracts/review输出须与原四份default stdout逐字节相等。artifact脚本默认只读，--write仅首次创建缺失正式锁，已有锁拒绝刷新；--git-index/--git-head读取实际Git stage-0/HEAD blob，包括manifest自身和5份脚本，exactmembership不能用工作区字节替代。Git检查待根集成/stage/commit后执行。

## F03 后续定位修正与单独候选边界

旧apex-map/gaps原字节保留。后续完整caller审阅发现 apex-components/theme.rs 的 Material::Mica/Acrylic 已保留请求/有效材质并生成 Scene/PaintedMaterial，不能将这些现有能力重报缺失。真正选定缺口位于 apex-platform：PlatformBackdrop 无Mica/Acrylic表达，SurfaceContract无PaintedMaterial/Emulated表达，Solid/None默认platform_applied=true，以及resolve与真实Window/native apply的接入。Windows DWM/Cocoa/Linux compositor、运行时切换和提交边界仍未完成。

target/reference/fluent-qt-painted-surface-proposed 另有3路径最小补丁和8份未执行测试：patch SHA f0d75e703e8397250a08349061a6c66500dd0250332d58573f896969ad169051；21项候选锁SHA 7b818f17eaf15e13f8356ff1320112b9d333956098a9360d7185e111169f1608。其静态identity/git apply --check通过，仅为后续实施候选，未改生产、未Cargo/native、未宣称原生材质或全框架完成；不纳入旧129锁。

十框架/全部组件生态和严格120/144/165/180Hz性能仍未完整达标，词法候选与官方目录都不是完整功能分母，连续达标复检0/3。Mac/Linux仍须开发支持和未来各自实测，QML旧13项排除不继承。

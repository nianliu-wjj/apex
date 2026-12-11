# egui 0.38.0 全仓固定来源候选

仅 target/reference 候选，未改生产、正式 scripts/evidence、Cargo 或 Git 提交。完整功能分母未建立，源码身份成功不代表功能或性能通过。

## 固定身份

- 官方仓库：emilk/egui；标签 `0.38.0`（无 v），release 465087616，2026-12-01T16:52:42Z，非 draft/prerelease。
- 标签 commit：`41b4e10d14ab9f0ca6cf19c0074a9c1f13813f9e`；annotated tag `661c50d83de6d5aa5a6fb87225d4f9a52c5a37a1`；root tree `51c2841664178dddb10abbc0dd9d57fd35ac6a84`。
- 官方完整 ZIP：4,318,895 B，SHA256 `927d4c1c3a0df3f73b6120d4414e5e46c6c52aab912305797cc92697ece5193e`。
- 全仓 936 blobs / 175 tree objects / 10,494,123 B / 460 Rust。所有树对象按 Git SHA1 核验，从 root 重建递归树；全部 ZIP member 逐 blob 与官方 Git 对照，不以 crate 子集替代全仓。
- source-manifest SHA256 `0873a18cba96fdc927feeb08c899c5e008bb448bdc0e5315ce72060a7ba2f260`；公开 API 词法候选 SHA256 `34477e3b850034c61d0adc674cc8df714a295e32cb2a7bc4e39fe41d23510a34`。候选不展开宏、解析 cfg/reexport reachability 或判定功能，数量不是全部功能分母。
- 50 Cargo.toml 均静态解析，workspace/feature/target-dependencies/lib/bin/example/test/bench/build 来源保留于 features-and-targets.json。4 WGSL、2 GLSL、267 PNG、6 TTF，以及 Web/example/test/tool/CI/build/generation 路径全部保留；没有生成或执行上游目标。许可以已核身份的 LICENSE-MIT、LICENSE-APACHE 及各文件声明为准。

## 单独的发布 crate

已冻结 registry egui 0.38.0：531,173 B，SHA256 `e31ec8afef9124ff0d878187fc02023e61af8823e328bbefd4a4c2b112ca438b`，152 regular files / 2,234,649 B。
其 .cargo_vcs_info.json 固定源 commit `21a8dcf42b84f2e8cbdcfd8b2b414488535d0d67`（path_in_vcs=crates/egui），与仓库标签 commit 不同。官方 release commit 的 raw parent 指向该发布源 commit，这只说明父子关系，不能推断仓库与 crate 行为/文件等价。package conformance 与 whole-framework conformance 分开保留。

## 可复核范围

source-review.json：27 原文件 / 41 唯一定位；Apex HEAD `671ed71c2650f8223dcc9b2e5d951965c8e21ad7`，dirty snapshot=true；SHA256 `fb2a94ecd7943b59135889aef786f94202aef24b70f607af3dffc0cf54b9af56`。其中 Apex 原字节保存于 apex-source-snapshot，官方源来自完整固定 ZIP。raw SHA 与 canonical LF SHA 均保存，仅 Git checkout CRLF 差异可兼容，任何语义变化使审阅自然失效，不重采样旧日志。
apex-map.json/gaps.md 给出六组真实合同差距/待验收，以及旧 REA 的 cache、dirty atlas、软件 Callback、query、bounded convergence 纠正；六组不是全功能清单。

在 D:/apex 离线运行（默认只读、不联网、不调用 Cargo）：

```powershell
python -B target/reference/egui-inventory-proposed/audit-egui.py
python -B target/reference/egui-inventory-proposed/audit-egui-library.py
python -B target/reference/egui-inventory-proposed/audit-egui-review.py
python -B target/reference/egui-inventory-proposed/audit-egui-artifacts.py
```

前三项原始默认 stdout/stderr 和 exit0 已保存 checks/verification.json；initial review --write 原始流另存，不能再次运行 record-checks.py。--write 只允许首次创建，不覆盖现有快照/锁。ZIP/bare Git/完整源保留 target cache，不纳入拟提交原始 artifact。artifact lock 只排除自身及其三份最终验证流/记录；新增 helper 必须放新 integration 目录，不能扩展原候选锁成员后重写锁。

## 准备错误原样说明

首次 freeze 准备曾因模板残留 `eguiui/egui` repo assertion exit1，在任何网络/raw freeze 写入之前终止。实际取得来源的 Git fetch 和 codeload URL 都是 emilk/egui+固定 commit。取得后 repository-tree-identity.json 描述字符串仍残留 repo/tag；该原字节未覆写，明确更正另存 repository-tree-identity-corrected.json 并记录原 SHA256 `2494b3d857fb21f32564659da702fcafbce3c4afa09485cc1318e1045bf90cc2`，原 commit/tree/listing/bundle/读命令不变。
prepare-review.py 初次读取 Unicode 源文件用了 Windows 默认 GBK，exit1，尚未创建 review/snapshot；改为显式 UTF-8 后 41 anchors 全部唯一，首次 review 和默认复核成功。两次准备失败的原 subprocess streams 当时未持久化，preparation-incidents.json 只保存真实摘要，不伪造“原始失败日志”。REST 获取本次返回 200，原 response/headers 已保留。

此候选未执行上游或宏/脚本/例子、未编译 Apex、未运行 Windows native 或帧率测试，不宣称全功能/全平台/性能达标。整体验收仍未完成，streak=0/3。

## Artifact 检查器修正和不可变初次失败

初次 `audit-egui-artifacts.py --write` 在生成 67 成员锁后，因冻结 git-tags 原始行尾是 CRLF、检查器错误要求字面 LF 而 exit1。原 raw tags/source review/candidates/日志均未变。全部 67 原始成员、原锁（SHA256 `e94f684996ed78ef9ab3d9d688c75fb5d0ab0d39528ac1b964025624f73d7c7f`）、初次检查器（SHA256 `0b78640de87797f46c24717dc03e2f9ea6286c5e0e010544518a88647740aefb`）和默认只读复现 exit1 的原始流完整保存 preliminary-candidate。最初 --write 流未单独持久化，复现流有明确操作标签。

归档准备第一次复现因 preliminary 目录已新增而命中成员变化；为复现原始 CRLF 问题，仅把该归档临时移出候选后运行只读检查，再移回，原 67 项逐 hash 不变。此过程和失败保留于 preliminary-failure.json，没有重写初次锁。当前检查器以 splitlines 精确比较 tag 行，不改变任何原字节，并额外核对初次归档 67 项和固定原锁。当前根 artifact-lock 是新修订阶段的首次锁，包含 preliminary 全部原字节，不作为覆盖或“修复通过”的初次日志。

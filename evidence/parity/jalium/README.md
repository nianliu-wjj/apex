# Jalium.UI 26.11.2 源码身份与审查归档

截至2026-12-11的基线固定 VeryJokerJal/Jalium.UI v26.11.2，commit 73d582762a99e6eec320739b0c79d530aeab16ff。完整5,491 blobs/348 trees，无submodule，源码257,524,369B；66,024,555B官方ZIP SHA256 d2561e56bdea71c7a2cfebf4c188df0cedf062409741dd184b941497b4a90ed6。

original-candidate 保留原锁220成员、原manifest及9份锁后自检流，共230文件原字节；包含API403、首次扫描人为停止4294967295、NuGet gzip误作UTF8 exit1、历史scanner/script/input、全部原获取/审查日志。完整ZIP、inert source与bare Git仅为独立target缓存；归档保留全文件manifest、完整tree对象、导航、精选源码、许可证及元包，不缩减vendor、生成器、平台、tests、备份或惰性二进制范围。原标签vendor2项与独立thirdparty120项均保留。

155,466词法候选、官方authoring metadata、历史synthetic API工具、8组选定行为均不能充当功能分母或宣称通过。Jalium.UI NuGet 30,960B元包的SHA256/SHA512/nuspec/catalog声明验证只证明该元包身份与固定VCS commit，不证明全部依赖实现和运行时。

旧source-review固定17份官方+17份Apex/44定位，HEAD3312087 dirty。封存后的当前review exit1因cascade.rs/view.rs语义变化，历史--snapshot-only exit0，两次真实流保留post-freeze-review。current-review另捕获明确revision2的新34源码/44定位，与原快照和失败互不替换。默认review仍验原审查并自然失效；--current-snapshot显式验新审查，--snapshot-only仅验旧历史。

默认审计离线只读，不执行上游构建、宏、MSBuild、Roslyn、生成器、脚本或例子；whole复核全部Git tree、ZIP blobs和完整缓存；package/contracts分别复核固定元包、全导航和补充范围。artifact默认核原始/正式exact membership、脚本和原流；--git-index/--git-head读取实际stage0/HEAD blobs及manifest自身，不能用工作区字节模拟。

python -B scripts/audit-jalium.py
python -B scripts/audit-jalium-package.py
python -B scripts/audit-jalium-contracts.py
python -B scripts/audit-jalium-review.py
python -B scripts/audit-jalium-review.py --current-snapshot
python -B scripts/audit-jalium-review.py --snapshot-only
python -B scripts/audit-jalium-artifacts.py

原始gaps.md保留J01-J08既有能力与缺口。属性metadata/coerce/精细优先级、JALXAML/live结构补丁、主CSS高级selector/cascade/live layout、vertical/ruby完整pipeline、DataGrid真实编辑/二维窗口接线、LSP真实process/client、live依赖属性inspect、全部平台/input/native/render/performance仍需实现或验证。Windows本阶段无新的功能/像素/性能实测，macOS/Linux后续逐平台验收；十框架及全部组件生态尚未完整达标，连续完整复检0/3。

# Windows release 体积复核

2026-12-11，只读复核 `79431f1` 的旧 release。EXE 为 **14,041,088 B**，SHA-256 `21b5fbf4cca3f308b83e15c58d007f7d424c5183924ebb382e7e8a29a0b87f0e`；相对 7,830,000 B 门槛仍超出 6,211,088 B，未达标。此产物不含后续二维码、软件提交历史及事件批次唤醒补丁。

[完整报告](static-analysis/README.md)、[身份与原始文件校验](static-analysis/manifest.json)保留 REA 原始返回、LLVM 节区、PE/PDB 交叉解析及历史 Cargo 配置。根代理独立核对十份文件字节/hash、旧 EXE/PDB hash。`.text` 为 8,949,760 B、`.rdata` 为 4,846,080 B；无 overlay、节区间隙或 PE 资源目录。不能以删除图标、填充或独立 PDB 的方式证明跨过门槛。

CodeView/PDB GUID 与 age 相符，但缺少完整函数长度映射及 `.dep-v0`；各 crate 的精确体积仍未知。保留完整 REA Evidence ID，未由公共符号名称或相邻地址差推导 crate 字节。

输入 EXE/PDB 未收入 Git，稳定副本留在 `target/reference/release-size-79431f1/`。原轻量脚本使用该本机绝对路径，重新运行也写入原 `target/reference` 目录；本目录的原始结果保持不变。缺少输入副本时可检查报告及 manifest，不能直接复跑解析。

下一步以新源码构建 release，并单独实测仅改变 `opt-level` 的体积候选；尚无候选产物或性能收益。现有 `catch_unwind` 是实际错误边界，不以 `panic=abort` 改变其行为。三次完整复检仍为 0/3；无完整功能或性能通过结论。

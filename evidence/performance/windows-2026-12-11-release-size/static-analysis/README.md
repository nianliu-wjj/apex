# 旧 Windows release 静态体积证据（2026-12-11，79431f1）

只读检查完成。原始目标为 D:/apex/target/release/apex-workbench.exe；在 root 准备覆盖 release 前复制至 target/reference/release-size-79431f1/apex-workbench.exe。本报告仅描述旧快照，不代表后续 fresh build 或全部功能发行包。

EXE：14,041,088 B，SHA-256 21b5fbf4cca3f308b83e15c58d007f7d424c5183924ebb382e7e8a29a0b87f0e。
PDB：2,256,896 B，SHA-256 fa894d89b6c8e170f5cea14ea2f31ca56f8b2c70b0b0db462d0950747a1ebc0a。
复制后与静态解析后的快照哈希一致。

| PE 文件分区 | 原始字节 | 文件占比 |
| --- | ---: | ---: |
| Headers | 1,024 | 0.0073% |
| .text | 8,949,760 | 63.7398% |
| .rdata | 4,846,080 | 34.5136% |
| .data | 10,752 | 0.0766% |
| .pdata | 209,920 | 1.4950% |
| .reloc | 23,552 | 0.1677% |
| 合计 | 14,041,088 | 100% |

节区按原始文件范围排序，全部范围无重叠、无间隙，文件尾 overlay 为零。上述分区相加与文件长度严格一致，并与 llvm-readobj 的节区范围交叉一致。虚拟字节不能与原始文件字节相加：例如 .data 的 .bss 子范围没有文件偏移。节区 raw size 超过 virtual size 的尾部差值总共只有 1,196 B，且这些对齐字节不能据此断言可安全删除。

REA 的 Rust builtin Evidence：
ev_7607f79ef2abaa9b7f871406abe3a5158cb5c71280a10fed4562ae0164eedd62。
原始完整 CallToolResult 保存在 rust-inspection.raw.json，含完整 inline Evidence。
没有 .dep-v0，不能获得已链接 crate 的可靠版本/边依赖图，也不能断言没有依赖。
read-only 数据中的 /rustc/ 路径出现 31fca3adb283cc9dfd56b49cdee9a96eb9c96ffd；该编译器 commit 仅是工具推断，不能认证构建编译器。

REA 的 PE resources builtin Evidence：
ev_df6469f68eacd9a0ba5c2fee7abb2545485c55fbe8b3bf1d192e4b81326b075e。
原始完整 CallToolResult 保存在 pe-resources.raw.json，含完整 inline Evidence。
资源目录为空，examined_entries=0/resources=0，coverage=complete。因此 PE 图标/资源树没有可削减字节；此结论不覆盖 .rdata 内嵌数据的用途。

LLVM PE debug directory 与 Python MSF7 交叉证据：
EXE CodeView RSDS GUID=4b5ce180-34ca-4f20-b3a6-a40d84b1fad1，age=1，PDB 文件名 apex_workbench.pdb。
PDB stream1 的 GUID、age 与之相同，DBI age 也为 1。该匹配比时间接近更强，但仍是身份元数据而非关系的密码学认证。
PDB 是独立 sidecar，不能从 EXE 的 14,041,088 B 中扣掉它；若发行预算包含 sidecar，两者合计 16,297,984 B，实际完整发行预算是否包含它尚未知。

PDB global symbol record stream 有 1,612 个 S_PUB32 public 名称/起始地址，保存在 pdb-public-symbols.tsv。
该 stream 没有 S_LPROC32/S_GPROC32 显式长度记录；本次没有解码所有 module streams 或推导所有函数边界。
Public 名称、名称字符串命中、相邻 public 地址差均不足以证明 crate 的代码/数据字节归属。
没有可审计的完整函数/数据长度映射，因此按 crate 的体积排行与精确可回收量为 unknown。

PE POGO debug 中 linker group 范围额外显示：
.xdata 786,060 B 已包含在 .rdata 内；.pdata 209,808 B 为未取整的虚拟范围。
这些范围不能重复加入总文件体积。POGO debug 目录的存在也不能证明构建启用了 PGO。
解码后的原始分组范围全部保存在 pe-pdb-partition.json，virtual-only .bss 显式没有文件偏移。

Import directory 有 24 个 DLL 项（含 Win32、DirectWrite、UI Automation、VC runtime 和 CRT API set），名称全部保存在 pe-pdb-partition.json/llvm-readobj.txt。
Import 名称仅描述静态导入，不能测量 Rust crate 体积、动态 LoadLibrary 依赖或运行时完整依赖闭包。

历史 Cargo.toml（git show 79431f1:Cargo.toml）已经设置 fat LTO、codegen-units=1、strip=symbols，保存在 Cargo-79431f1.toml。
源码与历史配置不能认证未记录的环境覆盖或实际全部 rustc/linker 参数。
.text + .rdata 合计占 98.2534%。若门槛是 7,830,000 B，仅 EXE 仍需减少 6,211,088 B，即 44.2351%；上述资源/对齐/sidecar证据无法提供这种减幅。

最小构建候选：在独立候选构建中仅将继承 release 的 opt-level 改为 "s"，保留现有 fat LTO、单 codegen unit、符号策略、unwind 与全部所需功能。
官方 Cargo profiles 文档定义 "s" 为体积优化、"z" 还关闭 loop vectorization；官方明确较小/较快结果不保证，须实测。本次没有构建候选，字节收益、首次启动和严格 native completion cadence 全部 unknown。
建议 root 先用同一源码/功能/工具链/环境做原 release 与 size candidate 的成对产物比较；只在完整功能与 GPU/软件严格 cadence 都保持达标时考虑采用。此候选不是已实现优化，也不保证跨过 7.83 MB。

可复核语义风险：当前源码的组件错误边界（crates/apex-components/src/component.rs）、事件总线（crates/apex-app/src/bus.rs、bus_v2.rs）、工作任务（crates/apex-runtime/src/orchestrator.rs）依赖 catch_unwind。
因此 panic=abort 会改变真实所需行为，本报告不将它列为保留功能的体积候选。

REA session 的只读状态表明未打开 target，Ghidra/IDA/Kuna 未配置，Hopper 在 Windows 不支持；完整返回在 rea-session.raw.json。
按 root 指示没有打开 heavy provider，没有安装或修复配置。native procedure overview/decompilation/完整函数边界未知，以 LLVM PE 静态 overview 和 Python 分区作 fallback。
没有编译、Cargo、目标进程执行、native UI 操作或性能采样，没有修改生产代码或 .gitignore。

复现轻量静态检查：
python target/reference/release-size-2026-12-11-79431f1/inspect-pe-pdb.py
脚本仅读取保存的 EXE/PDB 快照，输出 JSON 与 public symbol TSV；它拒绝越界、重叠原始节区、映射不确定和截断记录。

文档依据：Cargo 官方 profiles（2026-12-11 查阅），来源保存在 sources.json。只使用其 opt-level/配置说明，未将它用于证明本地 artifact 的字节组成。


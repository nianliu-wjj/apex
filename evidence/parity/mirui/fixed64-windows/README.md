MirUI Fixed64 与 Windows 实际验证

基线为截至 2026-12-11 冻结的 MirUI 0.61.1。新增私有 i64 Q48.16 Fixed64，覆盖公开常量、转换、普通与 i128 宽算术、sqrt/rsqrt、比较、Debug 和 profile 溢出契约。保留官方普通乘法的 i64 中间值、普通除法移位丢高位、宽运算低字截断、负数定点缩窄的向下取整与饱和，以及浮点精度损失；没有将既有 UI 坐标链改为定点。

原 47 项候选加 manifest、独立审查 78 项加 manifest/seal 均逐字节保留。root-attempts 保留真实应用、格式与 Clippy 失败、修正和 Windows Cargo 记录。workspace-002 的完整全目标全特性回归实际通过 1,106 项，随后 Clippy 失败；该历史不重标。四处 UI/编辑器源码修正后，在最终固定 695 文件观察守卫下，工作区类型检查、Clippy、doctest、四个受影响包的目标测试与 Dock 示例构建均实际退出 0，没有再次执行完整工作区回归。Core 和 apex-macros 依赖源码、Cargo manifest/lock 在这两轮完全一致；既有实际 core release 12 项主测试、4 项独立字面边界测试和 9 项 Q24.8 测试及完整 debug 回归有效保留。Python 数学证书和静态审查仅作为辅助证据，不冒充 Rust 执行。

最终完整源码身份观察及影响套件检查保存在 verification-001，四份本阶段源码单独保存在 owned-final，core-dependency-identity.json 固定两轮相同的 Core/宏依赖身份。阶段提交前后的实际 Git audit 仅要求这四份源码的 LF 身份，不能把并行未提交的 UI/探针工作区当成这一提交的完整 HEAD 回归。audit.py 支持真实 worktree/index/head 读取；必须提供外部记录的 manifest SHA。Git blob 批读与协议长度校验复用经过独立 fixture 实测的 storage.py，具体证明见 storage-provenance.json。

该阶段未测试原生 UI、macOS/Linux、性能、物理显示或完整 MirUI。Q24.8 高级数学与 Display、MRVM/live/compiler/其他完整功能仍待补齐。十框架与组件生态完整验收仍未通过，连续全面复检 0/3。

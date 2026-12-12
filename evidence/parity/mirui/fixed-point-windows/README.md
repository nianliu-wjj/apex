MirUI Q24.8 核心与 Windows 实际测试

2026-12-12 完成 Fixed 的私有 i32 Q24.8 表示、比例转换、普通算术与 profile 溢出行为、双向整数比较、舍入和 Debug，以及既有 Point/Rect 的精确坐标桥接。基线仍为截至 2026-12-11 冻结的 MirUI 0.61.1；完整上游身份见 ../README.md。本阶段四份最终生产源码保存在 owned-final，逐份 raw/LF 对应 source-map.json。

root 的实际 Cargo core debug 全目标/全特性、release fixed_point、compile-fail doctest、Clippy -D warnings 均退出 0；两个默认 profile 各执行 9 项 fixed 集成测试，互斥函数分别计数，另有 1 项私有表示 doctest。692 文件完整源码及 analyzer 的观察守卫前后相同；这里保存的是 source identity 观察记录，不是整仓源码归档。测试是在 Windows 执行，未启动原生 UI，也未测试 macOS/Linux。

original-candidate 原 35 项加原 manifest、review-002 原 28 项加原 manifest 均按字节完整保存；root-attempts 保留真实应用、rustfmt 修正、首次格式失败、最终 core 通过及同轮 Dock 两项失败。Dock 后续修复属于另一阶段，不能改写此轮失败。原候选 prepare.py 用字符串写出的 first-failure 日志只是历史生成材料，不作为真实执行证据；只有 root-attempts 中实际 subprocess raw 与 commands/checks 对应的结果计入本阶段。审查中关于 Option 类型级 must_use 的推断已在 review-002/REVIEW.md 撤回，实际 Clippy 通过保留原 checked_ratio 属性。

Debug 与 to_f32 保留上游精度损失，例如 MAX 显示 8388608；Point::from_fixed 使用 f64，可精确保存全部 i32/256 值。没有将 Point/Rect 或整条 UI 绘制链改为定点表示。本阶段没有实现 Fixed64、高级数学、Display、MRVM/native trap/livewire 绑定；也未完成完整 MirUI、十框架、组件生态、像素、性能或物理显示验收，连续全面复检仍为 0/3。

audit.py 离线验证精确成员、原始清单、实际命令和四份源 LF 身份，支持 worktree、index、head；Git 模式直接读取真实对象。必须传入外部记录的 --expected-manifest-sha；head 可指定 --revision 复核本阶段历史提交。实际审计的 stdout、退出值与命令另保存在 root integration target，避免将自引用运行结果塞入冻结清单。

首次 root auditor 因缺右括号产生 SyntaxError，真实退出 1。原 114 文件候选没有覆盖；history/first-audit 保留旧 auditor、manifest、seal 与实际 stdout/stderr/command。新 auditor 用旧 auditor 和其余未变成员重建核验原 114 文件身份，不能将首次失败改写成通过。

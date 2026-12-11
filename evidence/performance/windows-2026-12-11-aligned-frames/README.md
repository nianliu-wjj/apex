# Windows 逐帧记录实现与正确性验收

2026-12-11，工作台新增可选 `APEX_BENCHMARK_FRAMES_CSV`，在原生 whole60 样本结束后一次导出逐帧记录。未启用时不分配样本数组；启用时预分配 24,000 项，记录期间只复制数值，不写盘、打印或扩容。原 `budget_met` 的完整字节 SHA 保持 `60ecec9af18e9dad7534d923c8b1cbb898b1d313e93a1dec439169f08c0c6b2d`，连续两个提交间隔超过目标预算仍失败。

CSV 保存同一实际窗口提交的序号、时间差和 render/prepare/present/view-sync 纳秒。首帧没有前一个采样时间，interval 留空；序号跳跃、容量截断、缺末行或不足 60 秒均不能标记完整。已有文件不覆盖，写入失败记录明确错误，不改变原运行时门禁。

最终工作台所有目标/所有特性测试、Clippy、所属格式和 Python 自检均退出 0；实际测试计数在 `summary.json`，稳定前后快照为 674 个历史源码路径。三个新增 Rust 测试覆盖配对时间、容量截断和完整性边界；分析器的十个合成检查包含连续两个超预算失败、窗口帧号跳跃及伪造/不完整记录拒绝。首次测试因五个元数据字段违反项目已有公开字段限制而退出 101，原日志保留；最终字段收窄为 `pub(super)`，不修改原测试。

所属范围为两个 Rust 文件和一个分析脚本，没有新增依赖。`initial-proposal/` 保留未应用、未编译候选的原字节和当时静态结果；`raw/` 保存两轮真实执行输出，不把候选状态覆盖为成功。最终补丁从 `867c9a3` 的应用文件与两个新文件生成，源码 raw/LF 身份分别记录。

```powershell
python -B scripts/analyze-benchmark-frames.py --self-test
python -B evidence/performance/windows-2026-12-11-aligned-frames/verify.py
python -B evidence/performance/windows-2026-12-11-aligned-frames/verify.py --git index
python -B evidence/performance/windows-2026-12-11-aligned-frames/verify.py --git head
```

只读核验检查完整成员、manifest 自身和实际所属源文件；Git 模式读取真实暂存区或 HEAD blob。旧候选的 prepare/review 会写文件，不用于复检。这个阶段没有执行原生采样，没有新增性能通过结论。分析器仅报告同帧及上一帧的耗时关联，缺少 deadline/wake、物理扫描和输入到像素；source/binary/vsync/requested-Hz 必须由采集驱动独立关联。完整九框架与组件验收仍为 0/3，macOS/Linux 本轮未实测。

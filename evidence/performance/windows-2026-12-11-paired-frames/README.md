# Windows 原生六十秒逐帧配对诊断

使用已冻结的默认 release EXE（14,076,928 B，SHA256 `ad5200b360613d194b589c1ddae4bf38eb5442cb7edf74e79998cd3a8126e320`）进行六次原生 Table 采集，覆盖 GPU/Software 与 vsync/no-vsync。该 EXE 对应当时稳定的 674 路径源码及全四项回归检查，后续已继续开发，不能据此声称当前全部源码已经验收。

| 运行 | GPU | Software |
|---|---|---|
| 原始 vsync | 约 35 秒尺寸/DPI 查询失败，无完整记录；旧采集器未保留异常数值和 cleanup 原因 | 完整 60 秒，但 1 次遮挡，拒绝 |
| 诊断重试 vsync | 完整 60 秒，但启动时 1 次外部窗口遮挡，拒绝 | 完整 60 秒、124 次曝光均无遮挡；原性能门禁失败 |
| 诊断重试 no-vsync | 实际 client 变为 3673×2569，采集器中止并清理进程 | 实际 client 变为 1080×740，采集器中止并清理进程 |

唯一满足完整采集与无遮挡条件的 Software 重试记录：60.0048596 秒、6742 次实际提交、6739 次滚动，112.35756645 次提交/秒；间隔 P95 10.8378 ms、render P95 7.2286 ms、prepare P95 5.5977 ms、present P95 2.3335 ms、最长连续超预算 23 帧。完整 CSV 独立重算严格连续判据，与运行时一致；整体预算仍为 false，不计通过。

两份被遮挡拒绝的完整 CSV 另行只读分析，仍不能变为合格原生样本。额外八点原生查询仅用于诊断，开销未校准，不参与旧曝光门禁。用户确认 no-vsync 两次测试期间有人或程序调整窗口，该报告与实际尺寸原始值分别保留；没有用它推断原始 GPU 首次失败原因。原始 37 项 collector 与重试 35 项 collector 保持冻结，所有 stdout/stderr、进程、曝光、CSV、结果和源/EXE前后身份均保留。

实际显示器 165 Hz，用户当前暂时没有 ≥180 Hz 显示器；180 Hz 物理显示仍未通过。原生全场景/各 Hz 五次验收、物理显示、输入到像素、冷启动、编辑器、零分配与完整性能验收继续执行。release 大小也超过 7,830,000 B 预算；完整复检为 0/3。

只读复核：`python -B evidence/performance/windows-2026-12-11-paired-frames/verify.py`；暂存/提交分别使用 `--storage index --source index`、`--storage head --source head`。EXE 留在 target，不提交；重跑 collector 必须新建输出目录，保持窗口和运行负载稳定，保留所有失败。

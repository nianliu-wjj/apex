# Opt-in whole60 逐提交诊断候选（未应用、未编译）

只有两个生产候选路径：既有 `src/app.rs` 与新 `src/app/benchmark_frames.rs`。没有 Cargo 或依赖变更。根任务将决定应用和运行；本目录不能证明任何原生、物理显示或完整目标验收通过。

`DesktopBenchmark` 的 FrameProfiler 样本是私有 VecDeque，没有可读 iterator；为避免扩大 inspector 公有 API，候选使用一个仅 opt-in 的 24,000 项 aligned Vec。没有环境变量时不分配该 Vec。`APEX_BENCHMARK_FRAMES_CSV` 指向一个不存在的 CSV 路径即可启用：

```powershell
$env:APEX_BENCHMARK_FRAMES_CSV = 'D:/apex/target/reference/experiment/gpu-latency1-run1.csv'
# 由主任务使用已冻结/已核对 SHA 的 release EXE 启动相同 Table benchmark。
```

目录须已存在；已有文件不会覆盖。只在已有 2 秒 warmup 后 whole60 采样时复制序号、同一 `FrameStats` 的 render/prepare/present/sync、elapsed 与 interval，Vec 预分配并严格限容，记录过程不写盘、打印或 reserve。原 `budget_met` 函数逐字不变，旧浮点 interval 判据也不变。只有 60 秒结束、原所有门禁和 completed 标记已定后，一次 BufWriter 写盘。导出失败只给明确 error 日志，不修改或替代 runtime 的验收结果；采集方必须把缺失 CSV 当成缺失诊断数据，不能因 EXE 退出 0 就认为有可用数据。

CSV 使用原始纳秒整数，第一提交 interval 留空。`window_sequence` 包含 warmup 的真实窗口帧号，`sequence` 从本次 whole60 的第一个提交开始。complete=true 要求全部样本保留、总数一致、序号连续、窗口帧号递增、首项无 interval、后续 interval 精确等于相邻 elapsed 差、末行 elapsed 等于完整 60 秒结束值。超容量保留初始前缀并显式记录 discarded、coverage=incomplete_prefix；不是最近 4,096 帧。没有 deadline/wake/physical scanout/input-to-pixel/vsync/source/binary 身份就明确写入 missing，绝不补造。

文件只记录 native presentation callback 时间；GPU present 指标合并 acquire 与 present，并非物理扫描完成时间。source/binary/vsync/requested Hz 由采集驱动独立 manifest 与文件 SHA 关联，缺少关联时不能用于归因或正式验收。

三个 Rust 候选测试覆盖第一 interval 空且后续阶段精确配对、超容量不冒充 whole60、缺 interval/行/结束时刻及短窗口拒绝完整范围。尚未执行 Rust 测试。`analyze_frames.py --self-test` 的九个合成数据验证通过，包括一个超预算允许、连续两个立即失败、截断/序号/字段/末行不完整拒绝；没有使用原生数据。

```powershell
python -B target/reference/benchmark-frames-proposed/prepare.py
python -B target/reference/benchmark-frames-proposed/review.py
python -B target/reference/benchmark-frames-proposed/analyze_frames.py --self-test
python -B target/reference/benchmark-frames-proposed/analyze_frames.py path/to/complete.csv --expected-hz 120
```

review 对两个候选执行 owned rustfmt/--check、git apply --check 和 whitespace=error-all，并核对生产基线、未应用新路径、原完整预算函数 SHA、采样函数无 IO/打印/reserve、结束标记先于 export。`checks` 保存命令原始输出与退出码，proposal 固定补丁与源文件 hash。

数据校验脚本拒绝不完整 whole60、缺字段、首项伪造 interval、序号/时间差/末行不一致，然后计算本帧和上一帧阶段与 interval 的 Pearson 及 late/ontime 平均值。常量样本返回 null。只描述关联，明确缺少 requestedHz/identity、GPU frame/max draws、scrolled count、wake/deadline、物理扫描和输入到像素，因此 overall_acceptance 始终 null，不替代既有门禁。

后续最小 A/B 计划在独立 `strict-120-stage-analysis/README.md`：同一冻结源码与 instrumentation，只比较 GPU latency1/2，维持 Fifo/120 Hz/真实显示/客户端尺寸和所有旧门禁，每变体五次 60 秒交错运行。当前没有更改生产队列参数、计时器、Pacer 或任何验收规则。Windows 原生执行、实际 whole60 数据、分阶段关联、macOS/Linux 与全部目标三连复检仍未完成。

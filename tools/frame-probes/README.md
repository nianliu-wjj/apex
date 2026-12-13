# `frame-probes`

帧探针分析脚本，用 Python 标准库读取 Apex 帧采样 CSV，输出相关性、分位数与抖动分布。这些脚本服务于性能复盘，不属于框架运行时。

## 输入数据

由 `APEX_FRAMES=<path>.csv` 环境变量驱动的工作台在退出时写出。列命名与来源见 `src/telemetry.rs`：

| 列 | 含义 |
| --- | --- |
| `sequence` | 帧序号，单调递增 |
| `interval_ns` | 距上一帧呈现的间隔（纳秒） |
| `render_ns` | 本帧渲染耗时（纳秒） |
| 其余列 | 阶段采样，见 `BenchmarkFrameSample` |

CSV 头部可能夹带若干行阶段说明，脚本用 `next(i for i, l in ... if l.startswith("sequence,"))` 跳过它们。

## 脚本

| 脚本 | 作用 |
| --- | --- |
| `analyze_gpu_jitter.py` | 计算 render 与 interval 的皮尔逊相关，并统计 interval ≥ 6 ms 的慢帧在 render 上的分布 |
| `analyze_latency_ns.py` | 延迟链分位数（p50/p95/p99/max），按 n.quantile 逐阶段输出 |
| `analyze_latency_runs.py` | 多轮采样聚合：按 run 分组后取跨轮中位数，识别轮间漂移 |
| `write_probe.py` | 构造/改写一份探针 CSV，用于离线复现分析（不读真实运行数据） |

## 使用

```sh
python tools/frame-probes/analyze_gpu_jitter.py
python tools/frame-probes/analyze_latency_ns.py
python tools/frame-probes/analyze_latency_runs.py
```

脚本内写的是**上一次实测的本机绝对路径**（`C:\Users\nianliu\AppData\Local\Temp\apex-60s-180hz-gpu-novsync.csv`）。换机器或换采样文件时需要改这一行，或者直接把它当模板复制到临时目录再改。

## 已知边界

- 只用标准库（`csv`、`pathlib`、`statistics`），无 numpy/pandas 依赖。
- 相关性只说明「同步变化」，不证明因果；判定帧率问题的原因仍需结合 `src/telemetry.rs` 的阶段采样与 `evidence/performance/` 下的复现记录。
- `write_probe.py` 生成的是合成数据，仅用于验证分析脚本自身的算术，不得作为性能证据。

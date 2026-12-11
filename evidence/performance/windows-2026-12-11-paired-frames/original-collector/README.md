# 逐帧配对采集候选

本目录只增加独立的诊断驱动与只读身份校验工具；生产路径清单为空，不修改旧采集器、Rust、Cargo 或验收门槛。当前准备结果不含原生性能样本。

`collect-paired.py` 通过仓库 `scripts/test_measure_winc_windows.py` 的既有模块加载器复用原始 `measure.cadence_sample`。每个选定 backend 仅执行一轮 Table whole60，沿用原始启动等待、曝光检查、完成日志解析、预算失败退出处理与严格连续掉帧判据，没有重试或挑选有效样本。

每个子进程独占新建 `frames.csv` 路径，保留 stdout/stderr 原始字节。驱动每 0.5 秒在旧曝光采样时核对 HWND 所属 PID、实际 client 1620×1110、DPI144，并保留 HWND/PID/client/DPI 时间记录。只对该进程窗口调用旧 topmost 修复，不移动窗口或夺取焦点。逐帧 CSV 由已有 Rust 导出器在 whole60 完成后一次写出；驱动随后分析，不在测量过程中逐帧打印或写盘。

已有冻结格式直接使用 `build-identity.json`、`build.txt`、`source-before.json`、`source-after.json`。校验真实 release command/exit/source、EXE bytes/SHA256/build raw hash、动态源码数量与四项回归原始输出，要求 release 与回归快照相同；不构建或制造 release 检查条目。每轮前后再次核对全部固定源码与 EXE，保留实际 source-after 和 binary-after。当前输入由 root 在提交 `7564afa` 前后冻结，EXE 14,076,928 B，SHA256 `ad5200b360613d194b589c1ddae4bf38eb5442cb7edf74e79998cd3a8126e320`；其记录为 dirty source 快照，`head_at_start` 不是完整源码身份。脚本不写死 674 的源码数量。

先按需要只读核对已有冻结物：

```powershell
python -B target/reference/paired-cadence-proposed/verify-frozen.py --frozen-dir target/reference/windows-2026-12-11-aligned-release --regression-dir target/reference/benchmark-frames-checks/round-002
```

四个诊断进程可分成以下两次串行调用，输出目录必须不存在：

```powershell
python -B target/reference/paired-cadence-proposed/collect-paired.py --frozen-dir target/reference/windows-2026-12-11-aligned-release --regression-dir target/reference/benchmark-frames-checks/round-002 --output target/reference/paired-120-vsync-001 --backend both --target-hz 120 --vsync
python -B target/reference/paired-cadence-proposed/collect-paired.py --frozen-dir target/reference/windows-2026-12-11-aligned-release --regression-dir target/reference/benchmark-frames-checks/round-002 --output target/reference/paired-120-no-vsync-001 --backend both --target-hz 120 --no-vsync
```

`--backend gpu` 或 `software` 可单独运行。必须显式选择一个 vsync 模式；允许目标 120/144/165/180 Hz。vsync 开启使用生产程序默认值，关闭传递真实 `--no-vsync`；ready 日志和实际有效 Hz 另行核验。未查询 WMI，也未调用 Python `platform` 函数。原采集器模块的 import 仍包含其既有 `platform` import，但驱动不调用该模块的环境查询函数。

判定与文件阅读顺序：

- 顶层 `summary.json` 与每个 backend 的 `final-result.json` 包含最终源码/EXE复检结果，`artifacts.json` 固定全部原始输出、CSV、分析与身份文件。`result.json` 是源码/EXE后验之前的采集结果，应按中间产物阅读。
- `collection_complete` 只代表完成了固定实验的身份、曝光、whole60 CSV 和配对保真核验。CSV 与原生完成日志的 backend、时长、GPU frame count、whole60 连续掉帧计数必须一致，错误配对会使采集失败。拒绝样本也保留已有 raw、process、window observations 和错误结果。
- `workbench_internal_pass` 保留原程序完整预算结果；旧 `cadence_budget_met` 保留原始 FPS/P95/严格连续掉帧子集。CSV 中重算的预算子集独立记录。有效诊断即使原进程以预算失败 exit1 结束，也可让驱动 exit0；exit0 不能解释为性能通过。
- 旧 cadence P95 是近期最多 4096 样本，CSV P95 是完整 whole60；两者不要求数值相同，也不相互替代。首帧不伪造 interval，截断、缺列、窗口序号间断与缺最终帧均拒绝。
- 阶段时间相关性只描述同帧/前帧配对，不证明原因。没有实际 deadline/wake、物理 scanout、输入到像素数据。`physical_display_acceptance` 与 `overall_acceptance` 始终为 null，监视器标称 Hz 不等于物理呈现验收。

`run-static.py <fresh-check-directory>` 仅运行 AST、15 项手工 identity/CSV 与 mock Popen/Win32 自测，以及两个 CLI help 检查。自测禁止任何 DLL 函数调用，不启动 native EXE。覆盖真实旧 cadence parser 的 100 次曝光循环、外部 PID/client/DPI 拒绝且保留 raw、完整预算失败样本仍是有效诊断、丢失/截断/伪造 CSV、两连续超预算不放宽和 CSV/runtime streak 不等必失败。

只读审阅已确认最终来源应看 `final-result.json` / `summary.json`。本轮没有执行 Cargo、原生窗口、浏览器或性能测量；真实四轮诊断由 root 在此候选冻结后串行执行。

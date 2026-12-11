# 配对采集诊断留证补丁

本目录是新的 target-only 候选，原 `paired-cadence-proposed` 的 37 artifacts 与 manifest 保持冻结。生产路径为空，既有 release EXE、Rust、Cargo、性能门槛、曝光阈值和原采集器均未修改。本轮只进行轻量原始结果读取、AST 与 mock 检查，不执行原生重测。

首批 vsync 两进程均被拒绝。GPU 已保存 68 次正常曝光，最后一次是启动后 34.744s、HWND722902、PID10488、1620×1110/DPI144；下一次尺寸/DPI校验失败前，旧驱动没有保存异常数值。其 stdout/stderr 均 0 B，最终 process exit1，没有 whole60 完成日志或 CSV。旧 cleanup 在子进程仍运行时会 kill，但旧结果没有记录 cleanup 前 poll 或是否 kill；因此现有证据无法确定实际异常退出、关闭竞态或 collector 终止的关系，也不能把 exit1解释成预算失败。

Software 的完成日志记录 60.0050725s、7015 次滚动帧、116.923448 FPS、cadence P95 11.049ms、render P95 7.4954ms、present P95 2.8343ms、最大连续超预算 25，完整预算结果 false；124 次曝光中有 1 次遮挡，旧曝光门槛据此拒绝。旧结果没有该坏点实际 HWND/PID/可见性，无法区分真实遮挡与关闭竞态。`frames.csv` 和所有旧原始文件继续保留在 root 的原运行目录，本候选没有把这轮解释为通过。

修正集中于 `collect-paired.py` 的原生采样边界：

- `window-samples.json` 在原生查询/校验前先创建记录，保存实际 client、owner/thread、DPI、IsWindowVisible、IsWindow、proc.poll 与异常。失败查询缺失的值保持缺失，并保存错误；不填造零尺寸或 HWND。`window-observations.json` 继续记录旧采集器完成曝光计数对应的正常验证结果。
- 消失、不可见、零 client/thread/DPI 的窗口沿旧 `OSError` 路径退出采样。如果进程仍运行，旧 wait 超时、whole60 完成、至少 100 次曝光和零遮挡门槛继续生效。仍存在且可见的窗口发生非零实际 resize、DPI144变化或外部 PID 时，继续以旧 `RuntimeError` 拒绝。
- `diagnostic_points` 对原始八个屏幕坐标独立查询真实 WindowFromPoint，记录每点 found HWND、owner/thread、visible、IsWindow、时间戳。查询中断时只保存取得的 partial points、失败坐标与异常，没有伪造 found 值。这些额外 Win32 查询每 0.5 秒执行，开销未经校准，完全不参与旧曝光 gate。
- `legacy_points` 包装原采集器实际调用的 WindowFromPoint，每次重新调用原 API，并原样返回真实 HWND 给原 `any()` 短路比较；记录实际访问点，不能把未访问点说成旧门槛已采过。遮挡仍按原始计数拒绝，不过滤最后的坏点或关闭时的坏点。查询抛错也先记录实际失败坐标与 owned window state，再沿原异常路径处理。
- `process.json` 增加 `cleanup_before_poll`、`collector_killed`，并保留实际 exit。它们描述清理行为，不推断预算结果。原完成字段、CSV配对保真、whole60 streak 一致性、源代码/EXE前后身份和 final-result/summary 判定继续使用原候选逻辑。

接口与冻结输入保持相同，选择一个不存在的新输出目录：

```powershell
python -B target/reference/paired-cadence-retry-proposed/collect-paired.py --frozen-dir target/reference/windows-2026-12-11-aligned-release --regression-dir target/reference/benchmark-frames-checks/round-002 --output target/reference/paired-120-vsync-retry-001 --backend both --target-hz 120 --vsync
```

`--backend gpu|software` 可单独运行；关闭 vsync 必须明确用 `--no-vsync` 和新输出目录。采集 exit0 只表示身份/曝光/配对诊断完整，最终读 `final-result.json` 与 `summary.json`，性能通过仍是原程序预算字段。物理显示与整体验收结果仍为 null。

`checks-001` 保留第一轮 20 项 mock 检查，`checks-002` 最终为 21 项 mock 检查以及 AST、collector-help、frozen-help 全部 exit0。新增检查覆盖原异常数值留存、不可见/零client/vanished旧关闭路径、真实遮挡的八点诊断与旧短路访问点、额外诊断 partial 记录、旧 WindowFromPoint 异常、cleanup实际强杀记录。所有 Win32 DLL 函数和 native Popen 都由 mock 替换，没有执行真实 EXE。`collector.diff` 仅供对照冻结旧候选与新候选，不应应用到原冻结目录。

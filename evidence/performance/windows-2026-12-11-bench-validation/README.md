# Windows：性能门禁观测有效性与高刷判断修复

2026-12-11，Rust 1.96.1，Windows x64，`c9d3632` 加本提交改动。
本组验证门禁的正确性，**不证明原生性能达标；全面复检仍为 0/3**。

CLI 的 `evaluate_budget` 现在拒绝 NaN、无穷值、负耗时、倒置的 p50/p99、
零绘制批次、超出 [0, 1] 的命中率，以及非正或非有限的已测体积。
有效样本原有阈值不变，零耗时仍有效，未测体积 `None` 仍表示未测；
JSON 中非有限观测写为 `null`，不会生成非法的 JSON 数字。
新增测试在旧实现上先复现两个失败，修复后 CLI 两个目标共 5 项通过。

工作台的 60 秒原生基准现在检查提交间隔 p95 ≤1000/实际目标 Hz，
高刷 FPS ≥实际目标的 90%（120/144/165/180 Hz 为 108/129.6/148.5/162），
60 Hz 保留原有 99% 下限以容纳 59.94 Hz 显示器。空采样和非有限 FPS 不通过。
GPU 与软件按呈现回调的实际后端分别检查 GPU 帧数；GPU 另保留 <20 绘制调用限制。
既有同步/渲染耗时和表格 95% 滚动限制继续保留，release 任一后端超预算均返回失败。
测量脚本继续保存超预算样本，不把预期的门禁退出误判为采样缺失。
工作台单元/集成共 29 项通过，新增回归覆盖各刷新率、边界、慢间隔和后端不一致。

```powershell
cargo test --locked -j 2 -p apex-cli --test bench_gate_cases --test cli_pipeline
cargo test --locked -j 2 -p apex-workbench --lib --test workbench
cargo clippy --locked -j 2 -p apex-cli --test bench_gate_cases --test cli_pipeline -- -D warnings
cargo clippy --locked -j 2 -p apex-workbench --lib --tests -- -D warnings
cargo fmt -p apex-cli -p apex-workbench -- --check
python -B -c "import ast; from pathlib import Path; ast.parse(Path('scripts/measure-winc-windows.py').read_text(encoding='utf-8'))"
```

未在本组重测原生帧率、启动、RSS、大文件或输入到像素。
[既有 165 Hz 实测](../windows-2026-12-11-srgb-lut/README.md)仍超过 p95 间隔门槛，
发布体积、完整大文件编辑和其余刷新率尚未达标或缺完整实测。
macOS/Linux 本轮不实测。

## 四档原生测量脚本

随后补齐 `measure-winc-windows.py` 的 `--target-hz 120/144/165/180` 与
`--no-vsync`。默认调用继续测 165 Hz。每份样本分别记录请求目标、实际目标、
显示器刷新率和 vsync；显示器将目标限速时拒绝该样本。每个后端必须有五份有效
60 秒样本，才允许四档中的这个档位通过提交率与 p95 间隔子项。
180 Hz 无垂直同步提交仍需另测物理显示，不计为 180 Hz 扫描输出。
汇总另记实际 EXE 大小/SHA-256、Windows/架构/CPU/Python，以及测量时源码 HEAD
和已跟踪改动；源码 HEAD 本身不证明 EXE 来自该提交，需与构建记录共同复核。

Windows 上独立执行了四档阈值的 4 个精确边界通过、52 个无效/超限拒绝断言，
并用既有原生日志复核显示器解析。未新增性能达标结论。

```powershell
python -B scripts/measure-winc-windows.py cadence target/winc-windows/recheck-120 --client-px 1620 1110 --target-hz 120
python -B scripts/measure-winc-windows.py cadence target/winc-windows/recheck-144 --client-px 1620 1110 --target-hz 144
python -B scripts/measure-winc-windows.py cadence target/winc-windows/recheck-165 --client-px 1620 1110 --target-hz 165
python -B scripts/measure-winc-windows.py cadence target/winc-windows/recheck-180 --client-px 1620 1110 --target-hz 180 --no-vsync
```

目录必须不存在，客户区尺寸必须匹配当前设备的实际校准；上面的尺寸来自既有
Windows 1.5× 环境，换设备须重新记录尺寸。

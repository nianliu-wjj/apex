# Windows release · 完整工作台的零帧与零提交

对完整 `apex-workbench.exe` 显式传 `--idle`，固定软件或 DX12 后端，每后端五个新进程。`src/app.rs::WorkbenchObserver::on_presented` 在 0 FPS HUD 实际呈现后才记录帧与 GPU 提交累计值，避免把 HUD 的最后一帧算作空闲工作。与正常退出的累计值比较；发生多次空闲切换、观测不足 10 秒或任何新增帧/提交时，脚本不能判通过。没有改连续动画演示模式的默认配置。

Windows 11 25H2 26300.7760 x86-64，i7-14700HX，32 GiB RAM，RTX 4060 Laptop GPU / DX12 32.0.16.1656，2560×1600 @ 165 Hz，工作台 1620×1110 @ 144 DPI。Rust 1.96.1 MSVC，fat LTO、单 codegen unit、`strip=symbols`。产物 **13,986,816 B**，仍超出 7,830,000 B；[当前产物 SHA 和构建环境](release-binary.json)。

| 测量（每后端 5 次；近秩 p50 / p95） | 软件 | DX12 |
| --- | ---: | ---: |
| 进程创建前到匹配屏幕采样，ms | 366.55 / 441.51 | 672.35 / 708.37 |
| 首次匹配时读取的进程峰值工作集，B | 34,951,168 / 36,884,480 | 110,718,976 / 112,173,056 |
| HUD 呈现至关闭事件，ms | 11,125 / 11,179 | 11,048 / 11,050 |
| 空闲新增帧 | 0 / 0 | 0 / 0 |
| 空闲新增 GPU 提交 | 0 / 0 | 0 / 0 |

10/10 样本的工作台空闲子项通过：最短观测 **11.047 s**；从第三帧开始，所有样本一直以软件 3 帧/0 提交、DX12 3 帧/3 提交退出。取值见[全部样本与校准](summary.json)、[软件原始 trace](traces/software-1.log)和 [DX12 原始 trace](traces/gpu-1.log)；同目录有其余八次和两次校准。只计 Apex 自身；不是 DWM 或显示器刷新次数。

GDI 在合成屏幕上采样八处颜色，并检查采样点未被遮挡。QPC 计首次匹配及随后 12 秒等待，经 HUD 与 `WM_CLOSE` 日志时间验证实际稳定窗口；计数检查延伸到退出。各后端单独校准，随后 OS 缓存未清。单次读像素 44.73–100.40 ms；启动结果是可见观测上界，不是 macOS 冷启动或物理扫描输出。峰值工作集取自 Win32 `GetProcessMemoryInfo`，只覆盖到首次匹配，不含文件编辑负载。

在实际 Windows 用户桌面、无并行编译和其他基准的情况下复现，输出目录需不存在：

```powershell
cargo test --locked --all-features --test workbench observer_hot_switches_modes_and_settles_to_zero_idle_without_self_loop -- --exact
cargo build --locked -j 1 --release --bin apex-workbench
python -B -X utf8 -u scripts/measure-winc-windows.py startup target/winc-windows/repro-workbench-idle
Get-Item -LiteralPath target/release/apex-workbench.exe | Select-Object Length
Get-FileHash -LiteralPath target/release/apex-workbench.exe -Algorithm SHA256
```

同源码的 [`cargo bloat 0.12.1` 原始输出](workbench-cargo-bloat.txt)：`cargo bloat --locked --release --bin apex-workbench --crates --target-dir target/winc-bloat -j 1`。诊断构建保留符号，不能用其文件大小代替发布产物。`.text` 估算前三为 `std` 18.8%、`naga` 15.5%、`wgpu_core` 8.2%。

回归：Rust 1.96.1 下 `cargo fmt --all --check`、全工作区全目标全特性的 Clippy（`-D warnings`）、工作区测试（798 通过 / 7 忽略）及 doctest（24 通过）均通过。测试 `observer_hot_switches_modes_and_settles_to_zero_idle_without_self_loop` 断言 HUD 呈现前不发空闲记录，呈现后恰有一条带帧数和提交数的记录。本机输出见 `target/crema-parity/workbench-idle-final-{fmt,clippy,workspace,doc}.log`。

Winc 整体仍未通过。此项不验证 100 MB 编辑器峰值 RSS、3.9 GB 到可编辑、各目标刷新率的连续掉帧或输入到像素，也不改变 Crema 台账状态。

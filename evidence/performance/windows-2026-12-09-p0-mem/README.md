# Claude P0-MEM 续接 · Windows release 窗口复测 · 2026-12-09

**原来的默认软件空窗口预算通过；Winc 性能门禁未通过。** 这是 Windows 桌面证据，不替代 macOS 同机实测，不计入 1766 项台账。会话 `deda3ef2-3c03-4e39-867c-ea342535fa31` 第 2290 行确认默认软件，`--gpu` 显式开启 GPU；延续 `50f9153` 的实现，没有改渲染默认值。

## 环境与原始记录

Windows 11 25H2 26300.7760 x86-64，i7-14700HX，32 GiB RAM，RTX 4060 Laptop GPU（32.0.16.1656，DX12）。原生桌面 2560×1600 @ 165 Hz；工作台客户区 1620×1110，144 DPI。Rust 1.96.1 MSVC，`release` / fat LTO / 单 codegen unit / `strip=symbols`；[产物 SHA、源码提交与实际字节](release-binaries.json)。

| 项目 | 软件 | GPU | 结论 |
| --- | ---: | ---: | --- |
| Apex Workbench 启动到匹配的屏幕样本，p50/p95 | 382.60 / 451.00 ms | 462.98 / 628.45 ms | 不是 macOS 冷启动；Windows 观测高于 95 ms |
| 同一采样点的峰值 RSS，p50/p95（B） | 34,861,056 / 36,917,248 | 111,890,432 / 112,058,368 | 无文件打开时的 Win32 工作集峰值；不能按 100 MB 编辑器记通过 |
| `hello --idle-check`，稳定后 10 秒的新增帧 / 新增 GPU 提交 | 0 / 0 | 0 / 0 | 双后端原生样例通过；不推及完整工作台 |
| 完整 strip/LTO `apex-workbench.exe` | 13,987,328 B | 同一文件 | 超过 7,830,000 B，超 6,157,328 B |

- [双后端启动摘要及五次原始样本](startup/summary.json)；`startup/` 包含每次 trace 与从八个屏幕像素点采样的 JSON。使用独立校准后启动新进程，各五次且未清 OS 缓存。测量从创建进程前到第一个匹配参考色且未遮挡的合成屏幕样本；p95 取近秩（五次最大值）；GDI 读样本本身 46.90–83.92 ms，结果是可见时间的上界，不是物理 scanout。
- [修复前的校准失败](startup/failed-before-fix.log)、[窗口层序诊断](startup/window-order-diagnostic.log)：早期 HWND 上的置顶请求可能被首次显示覆盖，实验中已出现工作台呈现却八点全被遮挡。脚本现在检测自己的窗口丢失 `WS_EX_TOPMOST` 时重新置顶，不移动窗口、不抢焦点，仍要求同样八点有效。失败尝试无有效时间，不混入统计。
- [`check-startup-memory.ps1` 输出](startup-memory.log)：不传任何后端参数，空工作台私有工作集峰值 **21.98 MiB**，总工作集 53.43 MiB，私有提交 23.34 MiB；hello 为 5.14 / 26.16 / 5.93 MiB。每个可执行文件在一次进程中，3s 稳定后取五次读取的最大值；该 `<50 MiB 私有工作集` 门禁不是 35 MB 峰值 RSS。
- [`hello` 软件 trace](hello-software-idle.log) / [GPU trace](hello-gpu-idle.log)，[原生命令判定](hello-idle-status.json)。样例先稳定 1 秒再核对 10 秒帧与提交计数；最终累计软件 1 帧 / 0 GPU 提交，GPU 1 帧 / 1 提交。工作台五次/后端的启动样本只记录待机转换及退出计数，当中还有一帧，因此不计完整工作台 0 帧门禁。
- [发布 PE 头](workbench-pe-headers.txt)、[实际段体积](workbench-llvm-size.txt)：`.text` 8,904,040 B、`.rdata` 4,840,860 B，剥离后的 PE 符号表计数为 0。6,352,384 B 的 `hello.exe` 不是完整发布程序。
- [`cargo bloat --crates` 原始摘要](workbench-cargo-bloat.txt)：0.12.1 退出 0。为读取 MSVC 符号，此工具另建 `strip=false`、`debug=true` 的 fat LTO 诊断产物，不影响实际发布文件。诊断 `.text` 8.5 MiB；估算前三项为 `std` 18.8%、`naga` 15.5%、`wgpu_core` 8.2%。诊断 EXE 和 PDB 不参与发布体积判定。
- [`apex-cli bench --json` 原始 JSON](apex-cli-bench-dev.json)是 dev 优化构建的无窗口内部微基准，结果为 `passed=true`，静态软件 p50/p99 0.086 / 0.521 ms。没有把它当作 release 的桌面帧率或输入到像素采样。

## 复现

在同一交互式 Windows 用户桌面，用已锁定的工具链构建。计时期间避免编译、其他基准及遮挡。启动脚本需要一个尚不存在的输出目录。RSS 是 Win32 `GetProcessMemoryInfo` 的工作集计数，不是虚拟内存。

```powershell
cargo build --locked -j 1 --release --bin apex-workbench
cargo build --locked -j 1 --release -p apex-runtime --example hello --features logging
pwsh -NoProfile -File scripts/check-startup-memory.ps1
& target/release/examples/hello.exe --idle-check
& target/release/examples/hello.exe --idle-check --gpu
python -B -X utf8 -u scripts/measure-winc-windows.py startup target/winc-windows/repro-visible
Get-Item target/release/apex-workbench.exe | Select-Object Length
Get-FileHash -Algorithm SHA256 target/release/apex-workbench.exe
cargo install --locked cargo-bloat --version 0.12.1
cargo bloat --locked --release --bin apex-workbench --crates --target-dir D:/apex/target/winc-bloat -j 1
cargo run --locked -p apex-cli -- bench --json
```

**边界：** [今日大文件五次复测](../windows-2026-12-09-large-text/README.md)是只读探针；3.9 GB 首行 p95 770.02 ms，尚非可编辑。未测 100 MB 完整编辑器峰值 RSS、macOS 冷启动、实际输入→像素、各刷新率连续掉帧或全链路缓存预算。[旧的 165 Hz 提交间隔样本](../windows-2026-12-08/cadence/summary.json)已超预算，也不是显示刷新测量。

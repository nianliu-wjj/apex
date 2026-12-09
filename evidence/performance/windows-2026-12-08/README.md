# Winc 参考门禁 · Windows release 实测 · 2026-12-08

**性能门禁未通过。** 这是当前 Windows 的 Apex 基线，不是 macOS 上和 Winc 的同机对照，也不参与 1766 项覆盖率。

[2026-12-09 同样本大文件索引复测](../windows-2026-12-09-large-text/README.md)改善了只读探针内存与时延；下表保留原始基线。

## 环境与计算

[环境与源码 SHA](environment.json)：Windows 11 x86_64 build 26300，Intel i7-14700HX，RTX 4060 Laptop GPU（驱动 32.0.16.1656），32 GiB RAM；本地桌面 2560×1600 @ 165 Hz，144 DPI，Apex 客户区 1620×1110 物理像素。工具链 Rust 1.96.1，`release`、fat LTO、单 codegen unit、`strip=symbols`。所有成组结果按同类五次取最近秩分位数：p50 是第 3 次排序值，p95 是最大值；保留有效慢样本。

## 实测结果

| 项目 | 软件／独立探针 | GPU | 判定 |
| --- | --- | --- | --- |
| 启动到首个匹配的 DWM 屏幕样本，p50/p95 | 345.83 / 14,015.23 ms | 449.09 / 639.67 ms | 都超 95 ms；仅 Windows 新进程、热 OS 缓存；macOS 冷启动未测 |
| 启动工作集 p50/p95，字节 | 34,746,368 / 37,122,048 | 109,690,880 / 109,719,552 | 只是空工作台，不代表打开 100 MB 后的完整程序 |
| 启动峰值工作集 p50/p95，字节 | 34,746,368 / 37,167,104 | 109,690,880 / 109,719,552 | 35,000,000 B 的编辑器峰值门禁未验明 |
| 100,000,000 B、100 万行，只读打开到首行 p50/p95 | 31.62 / 38.02 ms | 不启动窗口 | 峰值工作集 p50/p95：13,398,016 / 13,848,576 B；探针不是编辑器，不能记通过 |
| 3,900,000,000 B、4100 万行，只读打开到首行 p50/p95 | 1,409.18 / 1,449.40 ms | 不启动窗口 | 已超过 154 ms，且未进入编辑；峰值工作集 p50/p95：541,863,936 / 541,925,376 B |
| 完整 strip/LTO 单文件 | `apex-workbench.exe` 13,664,768 B | 同产物 | 超过 7,830,000 B；剥离后的 PE 没有符号表，见产物字节、哈希及段体积记录 |
| 165 Hz 原生滚动 | 提交 23.11/23.32 次/s；每轮间隔 p95 的 p50/p95 为 55.71/65.74 ms | 提交 154.92/156.85 次/s；每轮间隔 p95 的 p50/p95 为 10.96/11.66 ms | 两后端均超过 6.061 ms 帧预算；不是物理刷新测量 |
| 120/144/180 Hz、连续掉帧、输入→像素 p95/p99 | 未实测 | 未实测 | 工作台回调不是实际屏幕刷新，自动滚动不是输入到可见像素 |
| 空闲 0 帧 0 提交 | CLI 无窗口软件样本为 0 | 原生启动和安静区间未隔离，未给出结论 | 原生双后端未通过验收 |
| 大文件内存与行数解耦；缓存预算/LRU | `LargeText` 同步扫全文件并保留每行一项 `Vec<u64>` | 不适用只读探针 | 大文件内存仍随行数增长；全链路缓存预算未审定 |

- [启动五次逐样本](startup/summary.json)：按后端分别校准；计时从发起进程到八个未遮挡客户区屏幕点同时匹配参考色。GDI 采样本身为 46.63–61.50 ms，时间是捕获上界，不是物理 scanout。保留软件首轮 14 s 慢样本。工作集与峰值来自 Win32 `GetProcessMemoryInfo`，不是地址空间或提交量；启动日志是程序 trace，不是外部帧时钟。
- [固定样本、SHA-256 与文件样本](file-open.json)：文件由脚本确定性生成并验证，五次不同进程，OS 文件缓存未清。探针分别验首尾哨兵和行数，计时包括 `LargeText::open` 与第一次读行，不含第二个哨兵 I/O；工作集在索引存活期间读取。未对文件执行编辑或保存。
- [实际发布字节／SHA-256](workbench-size.json)、[LLVM 段体积](workbench-llvm-size.txt)、[PE 头](workbench-pe-headers.txt)：发布文件 `.text` 8,624,104 B、`.rdata` 4,810,404 B。当前没有 `cargo bloat` 摘要；段体积不是按 crate 归因。
- [165 Hz 正式采样](cadence/summary.json)：GPU 和软件分别连续滚动 DataGrid 60 s；筛选同时要求实际 165 Hz、客户区 1620×1110、至少 100 次暴露检查无其他窗口遮挡采样点，并验证后端和非静止帧。p95 帧间隔与 6.061 ms 帧预算比较；FPS 分位数跨五次，间隔分位数为每轮先取 p95，再跨五次取 p50/p95。GPU 仅 1/5 轮通过工作台内部预算，软件为 0/5；软件每轮准备 p95 的中位数为 49.23 ms。前期 [软件试采](cadence-pilot/) 保留三轮有效结果及一轮视口尺寸异常的失败日志，不计入正式五次。
- [`apex-cli bench --json`](apex-cli-bench.json) 的无窗口内部预算通过（静态软件 p50/p99 0.064 / 0.121 ms，10 万行虚拟列表单次滚动 0.118 ms，空闲 0 软件帧）。这不是整机 fps、p95/p99 输入延迟或大文件验收。

## 在当前 Windows 复现

在 Apex 根目录用已锁定的 Rust 构建，确认显示器当前是实际 165 Hz，客户区与记录一致；采样期间不要启动编译、其他基准或遮挡窗口。为每次脚本运行使用新的 `target/winc-windows/` 子目录，预留至少 4 GB 固定样本空间。

```powershell
cargo build --locked -j 2 --release --bin apex-workbench
cargo build --locked -j 2 --release -p apex-cli
cargo build --locked -j 2 --release -p apex-editor --example large_text_probe
target/release/apex.exe bench --json
Get-Item target/release/apex-workbench.exe | Select-Object Name, Length
Get-FileHash -Algorithm SHA256 target/release/apex-workbench.exe
python -X utf8 -u scripts/measure-winc-windows.py startup target/winc-windows/repro-startup
python -X utf8 -u scripts/measure-winc-windows.py files target/winc-windows/repro-files
python -X utf8 -u scripts/measure-winc-windows.py cadence target/winc-windows/repro-cadence --client-px 1620 1110
```

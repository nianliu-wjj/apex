# Windows 软件光栅 worker 扩展与 165 Hz 真实基线

2026-12-13，本机 Windows 11 / Intel Core i7-14700HX（28 逻辑核心）/ 165 Hz 显示器。采集使用
`cargo run --release --bin apex-workbench -- --benchmark-table --software --target-fps 180`，
通过 `APEX_BENCHMARK_FRAMES_CSV` 逐帧落盘，两份原始 CSV 均完整 `coverage=whole60`、`complete=true`、
3,600 秒内无丢弃帧。

## 1. 改动

`crates/apex-software/src/framebuffer.rs` 的默认并行 worker 上限由 `min(4)` 提高到 `min(12)`。
原始上限使 28 核机器仅用 4 个光栅线程；本机 1920×1080 / 900 quads 实测（best of 5）：

| workers | 1 | 2 | 4 | 6 | 8 | 12 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| ms | 1.60 | 1.51 | 0.97 | 0.73 | 0.60 | 0.50 |

各 worker 数输出逐位相同像素，由 `crates/apex-software/tests/worker_scaling.rs` 守护。
同时新增 `Framebuffer::draw_to_with_threads`，使该 A/B 可复现且不影响原生呈现路径。

## 2. 165 Hz 实际结果（有效目标 165 Hz，预算 6.061 ms）

| 指标 | 改动前 `min(4)` | 改动后 `min(12)` |
| --- | ---: | ---: |
| 提交帧率 | 147.94 /s | 147.77 /s |
| 间隔 p50 / p95 | 6.199 / 10.340 ms | 6.489 / 10.019 ms |
| `sync` p95 | 2.184 ms | 2.320 ms |
| `prepare` p50 / p95 | 3.984 / 6.922 ms | 3.276 / 5.592 ms |
| `present` p95 | 3.426 ms | 3.615 ms |
| `render` p95 | 8.390 ms | 8.027 ms |
| `render` 低于 4 ms 占比 | 14.0% | 39.9% |
| 超预算间隔 | 4,915 / 8,877（55.4%） | 5,399 / 8,866（60.9%） |

`prepare` p50 下降 17.8%、p95 下降 19.2%，`render` 低于 4 ms 的帧占比从 14.0% 提升到 39.9%，
说明并行度确实作用在光栅化主成本上。超预算间隔占比反而略升，原因是 `present` 中位数从
0.527 升到 0.675 ms；该段是 `softbuffer` 提交后等待 `WM_PAINT`/DWM 合成的平台延迟，与光栅并行度无关。

## 3. 结论：单帧计算量本身就超出预算

把同一帧的三段可加成本相加：

| | p50 | p95 | max |
| --- | ---: | ---: | ---: |
| `sync + prepare + present` | 5.627 ms | 9.501 ms | 16.159 ms |

预算为 6.061 ms。即使完全不考虑事件循环调度、定时器唤醒与 DWM 合成，仅 UI 线程计算的中位数
已占用 92.8% 预算，p95 超出 56.8%。这证明 165 Hz 软件后端不达标的原因是**每帧 CPU 光栅化与
场景同步的总量**，而不是帧调度、`FramePacer` 或掉帧计数逻辑。

因此本阶段不把提高 worker 数当作达标手段：它缩短了 prepare，但无法让 `sync + prepare + present`
的 p95 落进 6.061 ms。要继续通过 165/180 Hz 门槛，只能降低每帧实际工作量或改用 GPU 后端；
这两条路径都需要新的设计决策与独立实测，本次未做任何未经测量的结论。

## 4. 未通过项与适用范围

- 165 Hz 严格门禁（FPS ≥ 148.5 且间隔 p95 ≤ 6.061 ms 且无连续两帧超预算）**未通过**。
- 180 Hz 物理显示未测（显示器为 165 Hz）。
- GPU 后端在本轮未重测；`min(12)` 只作用于软件光栅。
- 冷启动、RSS、3.9 GB 编辑器、发布体积等其它门槛不受本改动影响。
- 完整十框架与组件生态验收仍为 0/3。

只读复核：`apex-60s-180hz-software.csv`（改动前）与 `apex-60s-180hz-software-v2.csv`（改动后）
为逐帧原始记录，SHA-256 分别为
`f08af1d2103d9a7124d8309400af9cbafee1876aa632adcffac24cfebd8004f3` 与
`e901f5ca0a93f7f46a20a340d8f68e4817c7e71f6d0c5f25b1dd1bb479bcd2d6`。

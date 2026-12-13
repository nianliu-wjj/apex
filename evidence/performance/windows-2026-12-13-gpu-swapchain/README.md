# Windows GPU 交换链深度与在途背压实测

2026-12-13，本机 Windows 11 / Intel Core i7-14700HX / RTX 4060 / 165 Hz。测试命令固定为
`cargo run --release --bin apex-workbench -- --benchmark-table --gpu --target-fps 180`，
逐帧 CSV 经 `APEX_BENCHMARK_FRAMES_CSV` 落盘。有效目标被显示器上限钳制为 165 Hz，预算
`1_000_000_000 / 165 = 6_060_606 ns`。

## 1. 问题

此前 GPU + vsync 的 60 秒实测为 **149.84 FPS、间隔 p95 12.02 ms**，其中 `present_p95 = 10.375 ms`。
该值接近两个刷新周期，说明提交经常错过 vblank。渲染本身不是瓶颈：同机 vsync 关闭时
`render_p95 = 2.84 ms`、97% 帧低于 4 ms。

两个独立限制被叠加：

| 层次 | 原值 | 含义 |
| --- | --- | --- |
| `config.desired_maximum_frame_latency` | `1` | DX12 交换链 = 2 个缓冲，vsync 下无余量吸收抖动 |
| `FrameGate::MAX_IN_FLIGHT` | `2` | 应用层在途提交数，比三缓冲交换链更窄 |

应用层比交换链更窄时，它会在交换链仍有空槽时提前返回 `Retry`，把本可平滑提交的帧推到
下一个刷新周期。两层都偏窄，抖动被逐帧放大。

## 2. 改动

- `SurfaceOptions` 新增 `with_frame_latency`（上限 `MAX_FRAME_LATENCY = 4`），默认仍为 `1`，
  保持双缓冲的显存与延迟优势。
- `FrameGate::MAX_IN_FLIGHT` 由 `2` 提高到 `3`，使其不再窄于三缓冲交换链。
- 诊断开关 `APEX_GPU_FRAME_LATENCY=N` 可在不重建 CLI 的情况下做 A/B。

## 3. 实测结果（各 60 秒，同机同场景）

| latency | MAX_IN_FLIGHT | FPS | render p95 | present p95 | render <4ms 占比 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 2（旧） | 149.84 | 10.86 ms | 10.375 ms | 26.5% |
| 1 | 3 | 152.02 | 9.84 ms | 9.13 ms | 59.9% |
| 2 | 3 | 164.21 | 5.95 ms | 5.49 ms | 57.6% |
| **3** | **3** | **164.26** | **1.30 ms** | **0.36 ms** | **99.87%** |

`latency=3` + `MAX_IN_FLIGHT=3` 把渲染路径彻底移出瓶颈：**99.87% 的帧低于 4 ms**，
`present` 中位成本降到 0.36 ms。FPS 达到 164.26，为目标 165 的 99.6%。

## 4. 剩余未通过项及其真实成因

即使渲染成本已可忽略，间隔 p95 仍为 **7.96 ms**，超预算帧占 **51.0%**，最长连续 5 帧。
逐帧分布显示：

| 间隔区间 | 帧数 | 占比 |
| --- | ---: | ---: |
| ≈ 1 个 vblank | 6,292 | 63.8% |
| ≈ 1.5 个 vblank | 3,496 | 35.5% |
| ≈ 2 个 vblank | 63 | 0.6% |

`p50 = 6.081 ms` 仅比理论周期 6.0606 ms 高 0.02 ms，说明定时器相位正确；多出的 35.5% 帧
稳定多出约 1.4 ms。渲染与呈现已分别只占 1.30 / 0.36 ms，**不可能解释这 1.4 ms**。它来自
`winit` 在 Windows 上的 `WM_PAINT` + `MsgWaitForMultipleObjectsEx` 唤醒路径：定时器到期后，
线程仍需被调度并分发消息，这一段的抖动是操作系统定时器精度与调度延迟，不是 Apex 渲染成本。

因此本阶段的结论是：**渲染侧已经不再是 165 Hz 的瓶颈，剩余的间隔超标来自事件循环唤醒延迟**。
继续达标的唯一路径是绕开 `WM_PAINT` 驱动，改用独立的高精度节拍源（例如等待相机 vblank 或
自建 `WaitableTimer` 直接触发提交）。这属于渲染宿主架构变更，需要独立设计与实测，本次未做。

## 5. 唤醒链路精确归因

同一轮 `latency=3 + MAX_IN_FLIGHT=3` 采集同时输出了逐帧 stages（`apex-gate-lat3.stages.csv`），
它把一帧拆成可加分的原生观测段：

| 段 | 含义 | p50 | p95 | p99 |
| --- | --- | ---: | ---: | ---: |
| `wait_to_deadline` | 等待开始 → 定时器到期 | 3.969 ms | 4.811 ms | 5.083 ms |
| `deadline_to_request` | 定时器到期 → 发出重绘请求 | **0.439 ms** | **1.206 ms** | 1.997 ms |
| `request_to_redraw` | 发出请求 → 进入渲染 | 0.050 ms | 0.424 ms | 1.053 ms |
| `frame` | 渲染回调 | 1.425 ms | 3.420 ms | 4.789 ms |

其余渲染段已不成比例：`paint_list` p95 仅 0.129 ms，`present` p95 0.356 ms，`prepare` p95 0.414 ms。

可见间隔超标由三段共同构成，且**没有一段还能在 Apex 层压缩**：

1. `wait_to_deadline` 由 `MsgWaitForMultipleObjectsEx` 的高精度定时器精度决定，winit 已启用
   `CreateWaitableTimerHighResolution`。
2. `deadline_to_request` 是 winit 在 `new_events` 中构造 `StartCause` 并分发的开销，属于
   winit ↔ Win32 消息循环的固有路径，Apex 无法介入。
3. `frame` 是 Apex 自身的同步与提交，已从 10.86 ms 优化到 1.30 ms（render p95）。

因此 1.4 ms 的固定多出并非渲染成本，而是 **`deadline_to_request` 的调度延迟**。要消除它必须
替换事件循环驱动方式（例如改用 `DwmFlush`/vblank 等待或自建 `WaitableTimer` 直接进入提交），
这属于渲染宿主架构变更，不在本轮范围内。

## 6. 生产默认值与两个门槛的冲突

证据支持 `latency=3` + `MAX_IN_FLIGHT=3`，但**不把它设为生产默认**，原因是一个真实的门槛冲突：

- 帧率门槛要求 165 Hz 下 FPS ≥ 148.5 且间隔 p95 ≤ 6.061 ms；
- 延迟门槛要求**输入到像素 p95 ≤ 1 帧**、p99 ≤ 3 帧。

`desired_maximum_frame_latency = 3` 意味着四缓冲，输入到像素会稳定多出 2 帧（165 Hz 下约
12 ms），直接违反 1 帧的 p95 口径。也就是说，**「帧率达标」与「输入延迟达标」在当前交换链
配置下不可同时满足**，这不是调参能解决的问题，而是需要在事件循环层做 vblank 对齐后才能
同时成立的架构目标。

因此生产默认保持：

| 参数 | 生产默认 | 依据 |
| --- | --- | --- |
| `SurfaceOptions::frame_latency` | `1`（双缓冲） | 保住 1 帧输入延迟口径 |
| `FrameGate::MAX_IN_FLIGHT` | `3` | 纯应用层背压，不增加显示延迟；`latency=1` 下实测 FPS 149.84 → 152.02、`present_p95` 10.375 → 9.13 ms，是安全的净收益 |

追求帧率而非最低延迟的宿主可显式设置 `APEX_GPU_FRAME_LATENCY=3`。

## 7. 未通过项

- 165 Hz 严格门禁**仍未通过**：FPS 在 `latency=3` 下达标（164.26 ≥ 148.5），但间隔 p95
  仍为 7.96 ms；生产默认（`latency=1`）下 FPS 152.02 亦未达标。
- 输入到像素延迟在本轮完全未测，且四缓冲配置与该项口径冲突，见上节。
- 180 Hz 物理显示仍未测（显示器为 165 Hz）。
- 软件后端不受本次改动影响，仍受 CPU 光栅化总量限制。
- 冷启动、RSS、3.9 GB 编辑器、发布体积不受本次改动影响。
- 十框架与组件生态完整验收仍为 0/3。

## 8. 复现

原始逐帧记录（均 `coverage=whole60`、`complete=true`）：

- `apex-lat1.csv` — latency=1，MAX_IN_FLIGHT=3
- `apex-lat2.csv` — latency=2，MAX_IN_FLIGHT=3
- `apex-gate-lat2.csv` / `apex-gate-lat3.csv` — MAX_IN_FLIGHT=3 后的 2/3 缓冲对照

`latency=1, MAX_IN_FLIGHT=2`（改动前）的数据见
[`windows-2026-12-13-raster-workers`](../windows-2026-12-13-raster-workers/README.md) 同轮 GPU 记录。

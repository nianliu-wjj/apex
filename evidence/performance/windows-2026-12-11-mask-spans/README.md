# Windows 165 Hz：连续字形蒙版采样 A/B

**不保留候选优化；帧间隔门槛未通过。** 2026-12-11 在同一台 Windows 11 x64 `26300.7760`、i7-14700HX 主机测试，桌面 2560×1600 @ 165 Hz，客户区 1620×1110 物理像素，1.5× 缩放，vsync 开启。每轮连续滚动十万行表 ≥60 秒，均为软件渲染（GPU 帧数为零）。

A 为 `195ccebc6eeb86cb67cbd9cb07240b9a27c59958`，B 只修改 [`draw_image` 的 Mask8 采样](trial.patch)：在窄图像中，当 scalar 最近邻映射得到一段连续源 texel 时，逐行按连续切片混合。两份 release 产物都在同一工作目录构建，[构建命令、哈希和大小](binaries.json)可核查。

| 顺序 | 进程内提交/s | 提交间隔 p95 | 准备 p95 | 呈现调用 p95 |
| --- | ---: | ---: | ---: | ---: |
| A1 [指标](baseline/software-1.json) · [日志](baseline/software-1-trace.txt) | 164.554 | 6.959 ms | 3.560 ms | 0.959 ms |
| B1 [指标](candidate/software-1.json) · [日志](candidate/software-1-trace.txt) | 164.705 | 6.905 ms | 3.353 ms | 1.914 ms |
| B2 [指标](candidate/software-2.json) · [日志](candidate/software-2-trace.txt) | 162.805 | 7.360 ms | 4.366 ms | 2.146 ms |
| A2 [拒收指标](baseline/software-2.json) · [日志](baseline/software-2-trace.txt) | 拒收 | 拒收 | 拒收 | 拒收 |
| A3 [指标](baseline/software-3.json) · [日志](baseline/software-3-trace.txt) | 164.637 | 7.206 ms | 3.671 ms | 2.194 ms |

A2 的 125 次窗口暴露检查有 1 次遮挡，按原规则拒收；A3 是补测。其余轮次均有 124 或 125 次检查且无采样到的遮挡。四个有效样本都达到 148.5 提交/s，但都超过 6.061 ms。B1 和 B2 一快一慢，不能证明候选稳定改善了提交间隔，也不能仅用各分项 p95 推断同一慢帧的原因。仅保留独立像素回归：相同 alpha 的 Mask8 与白色 RGBA 图标在裁剪、图集偏移、缩放及大宽度下必须输出相同像素。两份产物都超过 7,830,000 B；本对照不替代正式五轮、GPU 或物理扫描验收。

复跑：在基线源码上构建并保存 A，再 `git apply <本目录的 trial.patch>` 构建 B。遵循[既有原生测试](../windows-2026-12-08/README.md#在当前-windows-复现)的客户区设置和每显示器 v2 DPI 感知，按表中顺序切换 `scripts/measure-winc-windows.py` 的 `RELEASE` 到对应产物目录、调用 `cadence_sample` 的 `software` 路径；不降低检查或门槛。回归用 `cargo test --locked -p apex-software --test images`。

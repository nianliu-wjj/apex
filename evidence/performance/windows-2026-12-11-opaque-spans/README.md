# Windows 165 Hz 软件滚动：不透明矩形按行填充

2026-12-11，同一 Windows x64 build 26300 控制台、i7-14700HX / RTX 4060 Laptop、桌面 2560×1600 @ 165 Hz。工作台客户区 **1620×1110 物理像素**、缩放 1.5、vsync 开启、软件后端。Rust 1.96.1，锁定依赖、release / fat LTO / strip。对 `85db38b`、`939e233` 和本提交源码各测一次：启动十万行虚拟表预热，连续自动滚动 60 s；各 125 次窗口暴露检查无采样点遮挡。

| 版本 | 进程内提交/s | 提交间隔 p95 | 准备 p95 | 呈现调用 p95 | 完整发布大小 |
| --- | ---: | ---: | ---: | ---: | ---: |
| [`85db38b`](parent.json) · [原始日志](parent-trace.txt) | 30.91 | 38.3020 ms | 32.0630 ms | 0.8012 ms | 14,035,968 B |
| [`939e233` 不透明直角矩形](straight-spans.json) · [原始日志](straight-spans-trace.txt) | 43.58 | 27.0196 ms | 20.2294 ms | 0.7823 ms | 14,038,016 B |
| [包含不透明圆角矩形内区](rounded-spans.json) · [原始日志](rounded-spans-trace.txt) | 72.18 | 23.6929 ms | 15.8006 ms | 1.1951 ms | 14,038,528 B |

三个有效单轮样本中，加入直角填充后较父版本提交率约 +41.0%、间隔 p95 约 −29.5%；再加入圆角内区填充后，较直角填充样本分别约 +65.6%、−12.3%。**未达到 148.5 FPS、p95 ≤6.061 ms 或发布大小 ≤7,830,000 B。** 不是原台账的五次统计；未重测 GPU，也没有测量逐帧扫描输出或输入到像素。保留[被拒的 DPI 试采](rejected-dpi.json)：嵌入采样脚本时未初始化采集进程的 DPI 感知，采集器见到 1080×740 逻辑坐标，不纳入对照。

按 [Winc 采样命令](../windows-2026-12-08/README.md#在当前-windows-复现) 在各源码版本分别构建 `cargo build --locked -j 2 --release --bin apex-workbench`，记录产物 SHA-256，使用不同输出目录；本次在脚本初始化相同的每显示器 DPI 感知后调用其 `cadence_sample`，各取一轮 `software`。正式验收仍用原脚本的双后端各五轮；不能用只有一次的对照替代。

像素回归：`cargo test --locked -p apex-software` 20 项通过。新增用例用独立的逐像素并行光栅路径，对比六档缩放 × 四档圆角下裁剪和局部重绘。以 `cargo build --locked -p apex-runtime --example galaxy` 和 `target/debug/examples/galaxy.exe --sample <样例> --capture <新目录>` 复测六例五态；[30 张软件 PPM 摘要](galaxy-native-sha256.txt)在三个版本完全一致。此处只验证优化前后不变，不主张与任一上游 Galaxy 样例等价。

## 跳过非角区距离计算

候选为 `c7dd58a` 加上本次光栅修改；同主机、同尺寸、同滚动命令。圆角盒距离仅在两个坐标都越界时需要欧氏距离；软件填充、描边和阴影在直边区域直接取两轴最大距离。独立公式测试覆盖 225 组正负、零、无穷大及 NaN 输入；`cargo test --locked -p apex-software` 21 项通过，六例五态的 30 张 PPM 与[原摘要](galaxy-native-sha256.txt)逐字节一致。

| 本次测量顺序 | 进程内提交/s | 提交间隔 p95 | 准备 p95 | 呈现调用 p95 |
| --- | ---: | ---: | ---: | ---: |
| [跳过非角区，第 1 轮](box-distance.json) · [日志](box-distance-trace.txt) | 79.86 | 16.0667 ms | 9.7551 ms | 1.1864 ms |
| [圆角填充，复测](rounded-spans-rerun.json) · [日志](rounded-spans-rerun-trace.txt) | 76.91 | 16.8535 ms | 11.3735 ms | 0.7814 ms |
| [跳过非角区，第 2 轮](box-distance-rerun.json) · [日志](box-distance-rerun-trace.txt) | 77.22 | 17.5688 ms | 11.0704 ms | 1.0420 ms |

每轮 60 s、124–125 次暴露检查、均无已采样遮挡。前后源码准备 p95 分别为 11.3735–15.8006 ms 和 9.7551–11.0704 ms；相邻两轮的提交间隔 p95 反而上升，不能宣称稳定改善帧间隔。最新候选仍为 14,038,528 B，两轮均**不达标**；没有替代正式五轮或扫描输出验收。

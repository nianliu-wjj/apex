# Windows 165 Hz：复用 sRGB 解码表

**两轮达到提交率下限，帧间隔门禁仍未通过。** 2026-12-11 使用[截止时间复测](../windows-2026-12-11-frame-deadlines/README.md)同一台 Windows 11 x64 `26300.7760` 主机，i7-14700HX，2560×1600 @ 165 Hz，客户区 1620×1110 物理像素、1.5× 缩放，vsync 开启。实测产物为 `7a80b67a32cfb564da836968747ff2c82bbda7c1` 加本提交的 sRGB 查表改动（Rust 1.96.1，release fat LTO、单 codegen unit、strip）。[产物 SHA-256 和体积](binary.json)；14,049,280 B 仍超过 7,830,000 B 门槛。

| 软件轮次 | 进程内提交/s | 提交间隔 p95 | 准备 p95 | 呈现调用 p95 |
| --- | ---: | ---: | ---: | ---: |
| [前次 1](../windows-2026-12-11-frame-deadlines/software-1.json) | 163.50 | 7.128 ms | 4.033 ms | 2.111 ms |
| [前次 2](../windows-2026-12-11-frame-deadlines/software-2.json) | 148.60 | 9.702 ms | 6.839 ms | 2.108 ms |
| [本次 1](software-1.json) · [日志](software-1-trace.txt) | 164.42 | 7.013 ms | 3.982 ms | 1.264 ms |
| [本次 2](software-2.json) · [日志](software-2-trace.txt) | 159.93 | 8.642 ms | 6.298 ms | 1.820 ms |

每轮连续滚动十万行表 ≥60 秒、零 GPU 帧；125 次窗口暴露检查中均无采样到的遮挡。148.5 提交/s 达标，两轮均超过 p95 6.061 ms 上限。前次与本次不是同一时段的交叉对照，中间也有功能提交，不能把差值全部归因于查表；两轮不能替代正式五轮。此处是进程提交间隔，不是物理刷新。

颜色回归：256 个通道值 × 256 个透明度与原 sRGB 公式的线性值/预乘结果逐位相同（debug 和 release）；Vulkan RTX 4060 Laptop GPU 的四边形、图像和整形字形回读测试通过。六个 Galaxy 候选的 30 张 Windows 离屏软件 PPM 和 6 份坐标记录，与 [内在尺寸复测](../../parity/galaxy/typography/README.md) 的 Apex 产物逐字节相同；不是对浏览器或其他平台验收。未复测原生 GPU 帧间隔、冷启动、RSS、空闲和输入到像素。

复跑 `cargo test --locked -p apex-core --release --test color_boundaries`；GPU 回读用 `cargo test --locked -p apex-render --lib quads_images_and_shaped_glyphs_match_software -- --ignored --nocapture`。原生测试用[既有构建和测量命令](../windows-2026-12-08/README.md#在当前-windows-复现)；此次按每显示器 v2 DPI 感知调用同一个 `cadence_sample` 的 `software` 路径两次。正式脚本默认两后端各取五次。

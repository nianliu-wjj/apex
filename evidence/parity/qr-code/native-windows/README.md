# QRCode Windows 原生全像素核验

2026-12-11，最终 `run-004/manifest.json` 的 4 个公开编码案例 × GPU / software 共 8 次核验全部通过：144 DPI、完整客户区逐 RGB 像素零差异、连续两张截图完全一致、窗口所属 PID / 可见性 / 遮挡检查通过，关闭后原生 `FrameStats` 确认所请求后端且进程正常退出。每次保存实际与独立期望 PNG、字节 SHA256、客户区原点与尺寸、DPI、HWND、PID、可访问图像角色 / 标签、帧计数与 stdout / stderr。这里只验收可见功能像素，不作性能、帧率或扫码解码器结论。

`crates/apex-runtime/examples/qr_code.rs` 直接调用公开 `QrCodeModel::encode_text` 和 `qr_code_view_with_options`；没有从参考夹具构造 Model，也没有用 Model 数据生成期望。参考沿用上级已冻结的 `input.tsv` / `pixels.tsv`：Nayuki qrcodegen 1.8.0 与 Naive UI 2.45.3 独立编码器所得完整矩阵 / RGBA，来源身份见 `../source-lock.json`。采集器核对四例均为公开文本编码器的版本 1–40、自动 mask、允许纠错提升参数；旧 105 矩阵与 4 RGBA 夹具保持原字节。

| 案例 | 公开最低纠错 | 模块像素 / quiet modules | 参考源尺寸 | GPU / software |
| --- | --- | --- | --- | --- |
| url-M：`https://apex.dev` | Medium | 4 / 4 | 132 × 132 | 0 / 0 不同像素 |
| unicode-H：`Apex 中文 👩‍💻` | High | 3 / 4 | 111 × 111 | 0 / 0 不同像素 |
| empty-L：空文本 | Low | 1 / 8 | 37 × 37 | 0 / 0 不同像素 |
| alphanumeric-Q：`APEX QR 2026` | Quartile | 2 / 4 | 58 × 58 | 0 / 0 不同像素 |

前三例黑白，最后一例 dark RGB(20,40,70) / light RGB(240,250,255)。编码器可提升纠错级别，故上述是公开输入的最低级别。图像固定 16 DIP inset，客户区白色背景。独立期望按实测 DPI 与物理像素中心作整数有理数最近邻映射；严格遵守 `apex-components/src/paint.rs` 的两个不同契约：图像 `content` 保留逻辑边界，查询 / border `bounds` 的边界按 `round(edge * scale) / scale` 取整。查询几何只核对外框，不用于生成期望。几何浮点误差允许 1e-4 DIP，截图像素不设容差、遮罩或 epsilon。采集器自检含单像素伪造、144 DPI 整数 texel 边界及未取整半像素图像边缘。

真实修复包含软件 opaque 与透明离屏共用的私有 `image_texel`，先计算源 / 目标尺寸比率，避免归一化再乘回时把整数 texel 压低。公开 `Framebuffer::draw` / `draw_transparent` 的独立棋盘参考回归覆盖 Rgba8Srgb / Mask8、源矩形裁剪、裁剪开关与 1.25 / 1.5 / 1.75 / 2.0 DPI；两个旧路径各先复现 276 个差异，修复后通过。GPU 图像 / Mask8 共用路径改在物理像素中心空间计算单一源尺寸比率：最小模块案例旧算法 / 逻辑空间 ratio-first 都有 202 个真实差异，物理空间算法后为零。源矩形、裁剪、tint、alpha 的逻辑保持原有行为，并复跑相关测试。

失败与探查轮次全部保留，不回写成通过：

- `capture-run-001.txt`：CSV 默认字段上限导致读取冻结 RGBA 失败，尚未启动窗口；随后设置合理的有限字段上限。
- `run-001`：旧图像算法；2 例通过。部分窗口尚未 visible 就被过早判失败，另有遮挡拒绝；GPU empty-L 有 202 个真实采样差异，software unicode-H 有 131 个差异。收尾 `platform.platform()` 被本机 WMI 阻塞，只终止本次 Python PID；8 个窗口结果和截图已完成且所属进程已退出，恢复 manifest 明示这一事实。
- `diagnostic-f32-run-001.json`：CPU f32 诊断完整解释软件 131 差异，GPU 不吻合，不能用该 CPU 预测证明 GPU 根因。
- `run-002`：软件 ratio-first、GPU 逻辑空间 ratio-first，以及错误地把 Image content 也取整的期望尝试；该轮仍失败。`corrected-replay.json` 及其独立期望 PNG 仅作诊断：按正确未取整内容契约重放，7 例零差异，GPU empty-L 仍 202；原结果不重分类。
- `run-003`：正确期望与物理空间 GPU 算法，8 例通过。它是加入透明离屏共用采样函数之前的源码 / 二进制快照。
- `run-004`：最终共用采样源码重建，8 例全部通过；后续验收应使用此轮，不把新源码归到旧轮产物。

相关验证原始日志位于本目录：`software-transparent-after.txt` 共 12 项通过；`gpu-image-readback.txt` 显式执行需原生适配器的 GPU / software 图像、字形与裁剪读回测试，Vulkan / NVIDIA GeForce RTX 4060 Laptop GPU，1 项通过；`affected-final-clippy.txt` 为 apex-render / apex-software 全目标全特性 Clippy；`native-example-clippy.txt` 为示例全特性 Clippy；`final-fmt.txt` 为空输出并以退出 0 完成。旧失败测试日志保留。构建使用 `CARGO_INCREMENTAL=0`、`--locked -j1`，保持此前已验证的 Windows 编译器规避配置。

复跑命令（PowerShell，输出目录必须不存在）：

```powershell
$env:CARGO_INCREMENTAL = '0'
cargo build --locked -j1 -p apex-runtime --example qr_code
python scripts/check-qr-code-windows.py target/debug/examples/qr_code.exe evidence/parity/qr-code/native-windows/run-new
```

采集器仅对自己启动且核对 PID 的窗口置顶 / 请求 WM_CLOSE；若超时，只终止该 `Popen` 所指的进程并标记失败。平台标识使用 `sys.getwindowsversion()`，不依赖 WMI。脚本使用已有 Pillow 与 Windows API，没有新增依赖。

`source-lock.json` 记录最终公开 QR 入口、共享渲染 / 布局源码、示例 / 脚本、冻结参考及二进制身份；`evidence-lock.json` 核验本目录文件完整字节。原上级 QR 源码锁和已提交组件目录不修改。上级阶段快照中“Windows 原生窗口截图”一项由本子阶段补齐这四例；外部扫码解码器仍未验收。完整 Naive QRCode 的 SVG、图标、alpha、精确 size / padding 等剩余契约继续见上级 README，不能据本阶段宣布全部组件或整体功能 / 性能达标。

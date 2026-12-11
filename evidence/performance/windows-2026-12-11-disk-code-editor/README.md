# Windows release · 100 MB / 3.9 GB 磁盘分页编辑

[`LargeCodeEditor`](../../../crates/apex-components/src/widgets/large_code_editor.rs) 首次只读取至多 64 KiB，不扫描全文件、不建全局行索引。原生窗口在当前页内支持光标、编辑、撤销、滚动；首个完整行页有 Rust 词法着色。翻页把当前修改写入内存分片表而非源文件；库 API `write_to` 可流式导出到独立输出，示例不写文件。读取不把 UTF-8 字符或 CRLF 从中切开；对当前页的混合 LF/CRLF 或裸 CR 返回错误，不静默改写。

## 原生复测

2026-12-11，Windows 11 25H2 26300.7760 x86-64，i7-14700HX、32 GiB RAM、RTX 4060 Laptop GPU / DX12 32.0.16.1656，桌面 2560×1600 @ 165 Hz；客户区 795×417、144 DPI。示例 `code_editor.exe` 由 Rust 1.96.1 MSVC release 构建，SHA-256 `2a90c7e7bd31e78f5ae6cb4d6ffd8cc9f6a1285d32778d32f7f453302d5c99ee`。样本为固定 Rust 文本，尺寸和行数匹配既有输入，但内容不同于内核探针；完整哈希见[20 个样本及统计](disk-code-editor.json)。

流程：每个尺寸及后端启动五个新进程，先写入或逐字节验证样本；不清文件缓存、不与构建并行。对自有窗口验证 PID、区域和连续两帧匹配的截图像素，捕获首屏 Rust 语法色；投递 Home 和两次 Delete 后验证首行左侧光标及第二行着色刷新；滚轮使首屏进入后续行；点击下一页后验证有新页普通字形、旧页语法色消失。程序正常退出即确认请求的后端实际提交帧。阶段时钟从创建进程前开始，到第二次匹配的桌面合成截图为止（25 ms 间隔轮询）；不是物理扫描输出，也不是输入到像素延迟。

| 输入 / 后端 | 启动到首屏可见 p50 / p95（ms） | 启动到编辑与光标确认 p50 / p95（ms） | 首屏时 RSS / 峰值 p95（B） | 翻页时 RSS / 峰值 p95（B） |
| --- | ---: | ---: | ---: | ---: |
| 100,000,000 B / 100 万行 · 软件 | 520.50 / 577.86 | 646.69 / 790.22 | 24,940,544 / 25,014,272 | 27,848,704 / 28,073,984 |
| 100,000,000 B / 100 万行 · DX12 | 523.46 / 576.33 | 721.10 / 775.23 | 99,614,720 / 99,614,720 | 105,095,168 / 105,095,168 |
| 3,900,000,000 B / 4100 万行 · 软件 | 470.70 / 533.27 | 618.31 / 714.59 | 24,973,312 / 25,010,176 | 27,836,416 / 28,082,176 |
| 3,900,000,000 B / 4100 万行 · DX12 | 529.11 / 564.65 | 727.78 / 765.31 | 99,446,784 / 99,446,784 | 105,103,360 / 105,177,088 |

3.9 GB 第一轮截图：软件 [初始](software-opened.png) → [编辑](software-edited.png) → [滚动](software-scrolled.png) → [翻页](software-next-page.png)；DX12 [初始](dx12-opened.png) → [编辑](dx12-edited.png) → [滚动](dx12-scrolled.png) → [翻页](dx12-next-page.png)。五次近秩 p95 是最大值；RSS 取 Windows 进程工作集及该阶段之前记录的工作集峰值，不含显存。预跑时，必须在滚轮消息前更新指针位置（真实桌面可在合成点击后发出 `WM_MOUSELEAVE`）；一次预跑没有正常退出，脚本未把该批计为通过。表格使用修正后从头运行、无替换的完整批次。

```powershell
cargo test --locked -j 2 -p apex-editor -p apex-components --all-features --lib --tests
cargo build --locked --release -j 2 -p apex-runtime --example code_editor
# 已登录 Windows 桌面；Python 3.14.6、Pillow 12.3.0；输出目录须不存在。
python -B scripts/measure-large-code-editor-windows.py target/large-code-editor-windows/recheck
```

**未通过 Winc 应用级门槛。** 软件在有限分页场景的 100 MB 工作集低于 35,000,000 B；DX12 超过。3.9 GB 可见首屏观测上界没有证明 ≤154 ms，且尚无连续全文件滚动、随机行定位、跨页撤销、跨页着色、外部修改冲突或原子保存。全文件编辑 RSS、冷缓存启动及 macOS/Ubuntu 原生结果不能从本批推导。

# Windows · 3.9 GB 字节跳转与首屏修改留存

[`LargeCodeEditor::seek_page_at` / `seek_last_page`](../../../../crates/apex-components/src/widgets/large_code_editor.rs) 在当前页修改写入内存分片表后，向目标字节前至多回读 32 KiB 找行首，再加载至多 64 KiB。遇到超长行，从 UTF-8 标量边界（不切开 CRLF）加载片段；没有扫描全文或建立全局行索引。`code_editor --file` 提供 Next / First / Last。单元测试涵盖首尾各编辑、来回跳、流式导出且源文件不变，也覆盖长行、多字节、CRLF、空文档、越界及 IME 阻止切页。

2026-12-11，Windows 11 25H2 `26300.7760` x64，i7-14700HX、RTX 4060 Laptop GPU。Rust 1.96.1 MSVC release，客户区 795×417（144 DPI）。样本 3,900,000,000 B、41,000,000 行，末尾 1,024 行有独立可见标记。样本、EXE、截图摘要和 10 个独立进程的原始读数见 [`observations.json`](observations.json)。

| 后端 | 完成 / 启动 | 首屏可见观测上界 p95 (ms) | 跳至尾部 / 回到首屏时峰值工作集 p95 (B) | 图像示例 |
| --- | ---: | ---: | ---: | --- |
| 软件 | 5 / 5 | 619.08 | 26,165,248 / 26,304,512 | [尾部](software-last-page.png) → [返回](software-returned.png) |
| DX12 | 5 / 5 | 788.36 | 103,284,736 / 103,440,384 | [尾部](dx12-last-page.png) → [返回](dx12-returned.png) |

每次验证首屏、删除 `/*` 后的光标及着色变化、滚动、翻页、尾部标记，以及回到首屏后第二行仍是关键字/数字色而非注释色。尾页示例显示起始偏移 `3899967166`，视口前五行尾部宽列有可辨认字形。脚本只往经 PID 验证的自有 HWND 投递测试消息；翻页按钮用指针按下聚焦、在按钮外松开，再用 Enter 激活。阶段时间是进程启动到第二次匹配桌面截图、以 25 ms 间隔轮询的观测值（未清 OS 文件缓存）；包含输入、观察和截图开销，不是跳转延迟或物理扫描输出。每个 p95 为五次样本的最大值。

预跑不是通过结果：01 在 DX12 第 3 次未呈现下一页；02、03 未取得编辑后匹配截图；04 在软件第 5 次未呈现末页；05、06 有软件进程未取得无遮挡首屏。上表仅采用更换导航输入顺序后从头运行的完整 07 批次；脚本遇到未完成样本会写失败记录并返回非零，不用成功子集计算该后端的百分位。

```powershell
cargo test --locked -j 2 -p apex-components --all-features --lib --tests
cargo build --locked --release -j 2 -p apex-runtime --example code_editor
# 已登录 Windows 桌面，停止其他采集及构建；输出目录须不存在。
python -B scripts/measure-large-code-editor-windows.py target/large-code-editor-windows/recheck-jumps --jumps
```

**不计 Winc 应用级性能通过。** 此批只验分页跳转及首屏修改留存，不证明 154 ms、连续全文件滚动、全局随机行定位、跨页着色/撤销、耐久保存或 macOS/Ubuntu 原生行为。编辑过的页仍可能在内存分片表留存，工作集数字不能外推到大量分散编辑。

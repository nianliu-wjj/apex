# Windows release · 大文件首次内核编辑 · 2026-12-11

[`LargeTextEdit`](../../../crates/apex-editor/src/large_text_edit.rs) 持有只读文件句柄和分片范围。打开时不扫描文件。读到的字节数由视窗缓冲区限制；编辑只修改分片和插入文本，不加载、搬运或覆写源文件。流式导出保留未修改字节，包括 BOM、CRLF、无效 UTF-8；遇到源文件短读或目标写入失败会返回错误。`write_to` 只接受独立输出流，不是原子保存或外部变更冲突检测。

使用[逐步索引测量](../windows-2026-12-11-progressive-text/README.md)相同的 Windows 25H2 x64 主机、构建模式和固定样本。脚本先逐字节验证文件和 SHA-256（不清除 OS 文件缓存），每样本运行五个新的 release 进程。每次从打开句柄前计时，读取 4,096 字节并确认首窗至少有 32 条完整行，随后在第一行插入 8 字节 UTF-8 并读回复核；另验文件尾哨兵未变，不计入首编辑耗时。`GetProcessMemoryInfo` 在完成尾哨兵检查后采样。p95 是五次中的最大值。

| 固定输入 | 首窗数据 p50 / p95 (ms) | 首次编辑并读回 p50 / p95 (ms) | RSS / 峰值 RSS p95 (B) |
| --- | ---: | ---: | ---: |
| 100,000,000 B / 1,000,000 行 | 0.0931 / 0.1010 | 0.0998 / 0.1086 | 3,936,256 / 3,936,256 |
| 3,900,000,000 B / 41,000,000 行 | 0.0902 / 0.0950 | 0.0965 / 0.1022 | 3,936,256 / 3,936,256 |

[十次原始观测](edit.json)。`large_text_probe.exe` SHA-256 `ce64da7323dad53da482954ff7d91c871967da1d1b1d072717f8216d72a88829`。构建基于 `a35d2efcde4d40ae4986fc997ed98ae089657aa3` 和本提交的产品/探针改动；编辑内核、探针、采样脚本的 Git blob 分别为 `8940cf8b1ead6520eb7c05812c6d9e76a929525e`、`92415840c93ebfa897bfb9b2ac35fee3431b9dbb`、`78f424cc99a2f933e0c54962c7743aba17f13658`。

```powershell
cargo test --locked -p apex-editor --all-targets --all-features
cargo build --locked --release -p apex-editor --example large_text_probe
python -B -X utf8 scripts/measure-winc-windows.py files target/winc-windows/large-edit-recheck --edit
```

29 项编辑器测试通过。新增测试覆盖 257 步与平面字符串差分、UTF-8 边界、跨分片读取和精确导出、短读/短写失败。**这是内核探针，未验收 `CodeEditor` 窗口**：不含进程启动、光标/滚动、首屏语法、编辑后的行索引或保存。未验收 ≤154 ms 到可编辑或 100 MB 完整编辑器 RSS ≤35 MB；后续接入编辑视图、索引及原子保存后再按原门槛测量。当前分片查找随分片数线性增长，未测长时间编辑轨迹。

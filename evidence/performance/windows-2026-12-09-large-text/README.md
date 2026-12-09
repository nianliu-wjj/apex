# Windows release · 大文件只读索引复测 · 2026-12-09

**只读探针的内存和耗时均改善，不代表 Winc 性能门禁通过。** 本次不改变 1766 项覆盖台账。

续接 Claude `deda3ef2-3c03-4e39-867c-ea342535fa31`：会话 `P0-MEM` 已确认默认软件渲染、用 `--gpu` 显式启用 GPU。工作台 `AppConfig` 默认 `Backend::Auto`，运行时 `Presenter::new` 仅在显式 `Backend::Gpu` 时创建 GPU 表面；此策略已由 `50f9153` 落地。本次沿用该策略；旧的空窗口私有工作集预算不替代 100 MB 完整编辑器的 35 MB RSS 门禁。

## 实现与测试

- [`LargeText::open`](../../../crates/apex-editor/src/large_and_views.rs#L110) 每批读最多 1 MiB，每 64 KiB 记录一个累计 LF 数，使用锁文件已存在的 `memchr 2.8.3` 批量计数。3,900,000,000 B 样本有 59,510 个检查点，不再存 41,000,000 个行偏移。每行长度不改变索引大小；读取单个超长行时仍需该行自身的内存。
- `large_text_index_is_bounded_by_bytes_and_reads_across_blocks` 断言相同字节数的稠密/稀疏文件有相同检查点数，并验证扫描批边界、跨块 CRLF、超长行、无尾换行、无效 UTF-8、空行、空文件及截断。`cargo test --locked -p apex-editor --all-targets --all-features`：24 项通过、0 失败。

## 同一 Windows、同一输入的 release 数据

Windows 11 25H2 26300.7760 x86-64、Intel i7-14700HX、Rust 1.96.1；fat LTO、1 个 codegen unit、剥离符号。探针不启动窗口、GPU 或软件光栅。每个样本启动新进程五次，样本的字节数、行数和 SHA-256 与旧基线相同。OS 文件缓存未清。统计按最近秩，p95 为五次最大值。计时从进入 `LargeText::open` 到读出首行，不含后续尾哨兵校验；RSS 与峰值使用 Windows `GetProcessMemoryInfo` 真实驻留工作集计数。

| 固定输入 | 旧首行 p50/p95 (ms) | 本次首行 p50/p95 (ms) | 旧峰值 RSS p50/p95 (B) | 本次峰值 RSS p50/p95 (B) |
| --- | ---: | ---: | ---: | ---: |
| 100,000,000 B / 1,000,000 行 | 31.62 / 38.02 | 17.04 / 20.68 | 13,398,016 / 13,848,576 | 4,952,064 / 4,964,352 |
| 3,900,000,000 B / 41,000,000 行 | 1,409.18 / 1,449.40 | 733.43 / 770.02 | 541,863,936 / 541,925,376 | 5,967,872 / 5,980,160 |

[本次五次原始样本](file-open.json) · [原基线](../windows-2026-12-08/file-open.json)。本次 `large_text_probe.exe` SHA-256 `f8cf9452fc8f8333a7a4cee8cd50ba75c46e77154e1bd21fffbd9659ea1a85fd`；索引代码 Git blob `cf77f861e37fe935be3783442dd3c365147b9bb7`。

```powershell
cargo test --locked -p apex-editor --all-targets --all-features
cargo build --locked --release -p apex-editor --example large_text_probe
python -B -X utf8 scripts/measure-winc-windows.py files target/winc-windows/block-index-recheck
```

**剩余边界：** `LargeText` 仍同步扫全文件且只读。3.9 GB 的只读首行 p95 已超过 154 ms；100 MB 完整编辑器编辑/保存时的峰值 RSS 未测。macOS 冷启动、实际输入到像素、所有刷新率和缓存预算仍需独立验收。原生 GPU 5/5 后端/像素测试以及窗口的局部更新检查不证明整机帧率达标。

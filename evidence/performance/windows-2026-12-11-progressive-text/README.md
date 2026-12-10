# Windows release · 大文件首屏数据读取与逐步索引 · 2026-12-11

**只读子路径验证，不代表打开到可编辑达标。** 新的 [`ProgressiveLargeText`](../../../crates/apex-editor/src/large_and_views.rs) 先打开文件句柄，可直接读靠前的一页；之后按调用方给定的固定块数推进索引，到 EOF 才公布精确总行数。旧 `LargeText::open` 保持同步索引契约并复用同一套逻辑。短读不提交失败的索引批，测试覆盖首次未索引读取、分步扫描、跨块行、CRLF、空行、无尾换行、无效 UTF-8、空文件和截断。

同 [12 月 9 日](../windows-2026-12-09-large-text/README.md) 的固定样本（SHA-256 相同），Windows 25H2 26300.7760 x64、Intel i7-14700HX、Rust 1.96.1 `x86_64-pc-windows-msvc`，fat LTO、1 codegen unit、strip symbols。两模式分别五次新进程，同一 release 二进制；先逐步、后同步，OS 文件缓存未清。计时从文件打开函数前开始，不含进程启动。首屏数据为 32 条原始文本行、尚未建任何索引；全量索引另行计时，不含随后行数与尾哨兵校验。RSS 来自 `GetProcessMemoryInfo`，单位为字节。p95 为五次观测的最大值。

| 固定输入 | 同步索引后首行 p50 / p95 (ms) | 不建索引先读 32 行 p50 / p95 (ms) | 随后全量索引 p50 / p95 (ms) | 首屏 / 全量后 RSS p95 (B) | 全量阶段峰值 RSS p95 (B) |
| --- | ---: | ---: | ---: | ---: | ---: |
| 100,000,000 B · 1,000,000 行 | 17.1942 / 25.3384 | 0.1168 / 0.1425 | 17.6292 / 17.9886 | 4,448,256 / 4,481,024 | 5,533,696 |
| 3,900,000,000 B · 41,000,000 行 | 695.9158 / 710.9117 | 0.1410 / 0.1933 | 803.3339 / 945.6344 | 3,997,696 / 5,054,464 | 6,107,136 |

[逐步模式原始数据](progressive.json) · [同步模式原始数据](eager.json)。两种模式的首行/首屏工作不同，不报全量索引加速倍数。`large_text_probe.exe` SHA-256 `b3977b2f9283d207bd732428f4055b6ee9f05d0dd323167e0ce687ba2581d53e`。构建基于 `5a14fd199869c021531dd2fc980169410f3aa0b2` 及本提交的变更；索引、公开导出、探针、采样脚本 Git blob 分别为 `cc5de782840c87869021b662a8856eeb31cfb808`、`acd40cdad93cf446054af4dac7073f7f2f36fb5a`、`ad106bf21f194dd0c576e0ae589e982bb6fe52f8`、`3ed10dccbeb14ad8f595647750ca2c3a10d64c0f`。

```powershell
cargo test --locked -p apex-editor --all-targets --all-features
cargo build --locked --release -p apex-editor --example large_text_probe
python -B -X utf8 scripts/measure-winc-windows.py files target/winc-windows/progressive-recheck --progressive
python -B -X utf8 scripts/measure-winc-windows.py files target/winc-windows/eager-recheck
```

编辑 crate 26 项测试通过。**未验收：** 探针没有窗口、渲染器、光标、编辑/保存或首屏语法；`CodeEditor` 尚未接磁盘后端。尚无 3.9 GB 到可编辑 ≤154 ms 或 100 MB 完整编辑器打开后 RSS ≤35 MB 的结果。跳到未索引的远端仍可能同步扫前缀；单条超长行仍按整行分配。接入编辑器时需将索引推进移出 UI 路径，并给视窗切片设字节预算。

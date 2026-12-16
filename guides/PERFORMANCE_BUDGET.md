# Apex 性能、内存与体积预算（PERFORMANCE_BUDGET）

> 更新日期：2026-12-16 · 对应路线图 §8.15

| 指标 | Release 预算目标 | 测量命令 |
|---|---|---|
| 空闲帧数 / GPU 提交 | `0` 帧 / `0` 提交 | `cargo run --release -p apex-runtime --example hello -- --idle-check` |
| 无头静态 1080p p50 / p99 | p50 ≤ `1.0 ms`，p99 ≤ `4.0 ms` | `cargo run -p apex-cli -- bench --stress 256 --json` |
| 10 万行虚拟表滚动准备 | ≤ `1.0 ms`（120Hz 呈现 p95 ≤ `8.33 ms`） | `cargo run -p apex-cli -- bench --json` |
| 文本整形 / 字形图集命中率 | 整形 ≥ `90%`，字形 ≥ `98%` | `cargo run -p apex-cli -- bench --json` |
| 启动私有工作集内存（Windows） | ≤ `50 MiB` | `pwsh -NoProfile -File scripts/check-startup-memory.ps1` |
| Release `hello` 二进制体积 | 通过 `apex bench --hello-bin` 记录并受门禁守卫 | `cargo build --release -p apex-runtime --example hello && cargo run -p apex-cli -- bench --json --hello-bin target/release/examples/hello[.exe]` |
| 长稳 60 分钟 soak | 内存增长 ≤ `5%`，无连续掉帧恶化 | 夜间实机 soak 采样 |

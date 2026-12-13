# Windows 冷启动与空闲提交实测（2026-12-14）

门槛来自 `docs/APEX.md` §4.11：**冷启动到首帧可见 ≤95 ms**、**空闲 0 帧 0 提交**。

## 结论

| 指标 | 门槛 | 实测 | 判定 |
| --- | ---: | --- | --- |
| 空闲提交 | 0 | 五轮全部 `gpu_submissions=0`、`idle_check=true` | **通过** |
| 冷启动到首帧 | ≤95 ms | 96 / 97 / 98 / 100 / 116 ms（中位 98） | **未通过**（中位超 3 ms，最差超 21 ms） |

产物：`target/release/examples/hello.exe`，821,248 B。

## 冷启动超标的归因：不是 Apex

在 hello 里加了分段探针（`ready_at` → `AppEvent::Presented`），五轮实测：

| 段 | 含义 | 实测 |
| --- | --- | ---: |
| `startup_ms` | 进程内计时起点 → 首帧呈现 | 93–120 ms |
| `since_ready_ms` | 窗口就绪（presenter 已建成）→ 首帧呈现 | **1–7 ms** |

**首帧本身只花 1–7 ms**；其余 90+ ms 全部发生在窗口创建完成之前。

用纯 winit 0.30.13 的最小程序（无 Apex、无渲染、只有空窗口）作对照，五轮：

| 段 | 实测 |
| --- | ---: |
| `EventLoop::with_user_event().build()` | 43–56 ms |
| `create_window(default_attributes)` | 31–52 ms |
| **合计（空窗口）** | **79–107 ms** |

纯 winit 空窗口就已经达到甚至超过 95 ms 门槛。Apex 的 93–120 ms 与之同量级，
说明这一项在当前架构下**由 winit 的 Windows 平台初始化主导**，Apex 侧只剩 1–7 ms。

原始数据：[`hello-idle-5runs.txt`](hello-idle-5runs.txt)、
[`pure-winit-baseline-5runs.txt`](pure-winit-baseline-5runs.txt)。
复现脚本：[`pure-winit-probe.rs`](pure-winit-probe.rs) 与
[`pure-winit-probe-Cargo.toml`](pure-winit-probe-Cargo.toml)（独立的小 crate，
不进入工作区）。

## 这说明什么、不说明什么

说明：

- 在「95 ms 冷启动」这一项上，继续优化 Apex 的布局/绘制/字体加载不会带来可测量的改善——
  那部分总耗时只有 1–7 ms。
- 空闲纪律（0 帧 0 提交）已经达标，且是 Apex 自己实现的（`FramePacer` + `RedrawGate`）。

不说明：

- 不代表所有平台都如此。macOS/Linux 的 winit 初始化开销未测。
- 不代表 95 ms 无法达到。可行方向是把窗口创建移出关键路径（预创建 + 复用事件循环）、
  或改用平台原生窗口 API 直接创建（绕开 winit 的 `EventLoop` 启动），但两者都是
  宿主架构级改动，需要独立设计与实测。
- 三次完整复检仍为 0/3；本项单独判定为未通过。

## 复跑

```sh
cargo build --release -p apex-runtime --example hello
target/release/examples/hello.exe --idle-check   # 输出 startup_ms 与 gpu_submissions
```

`--idle-check` 会先等 1 秒让窗口完成映射，再测量 10 秒；期间若帧计数或 GPU 提交增长则失败。

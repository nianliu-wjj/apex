# Windows release 体积：`gpu` feature 门控（2026-12-13）

把 `wgpu` 从无条件依赖改为可选 `gpu` feature 后的体积实测。目标门槛仍是 `docs/APEX.md` §12.1 的 **7,830,000 B**。

## 结论

| 构建 | 字节 | 相对门槛 | `.text` | `.rdata` | `.pdata` |
| --- | ---: | ---: | ---: | ---: | ---: |
| 改动前（`79431f1` 快照，仅 EXE） | 14,041,088 | 超出 6,211,088 | 8,949,760 | 4,846,080 | 209,920 |
| 改动前（本轮 gpu 默认开启，2026-12-13） | 10,127,872 | 超出 2,297,872 | 5,355,008 | 4,528,128 | 208,384 |
| **改动后（默认无 `gpu` feature）** | **7,365,632** | **低于门槛 464,368** | **3,321,344** | **3,901,952** | **116,736** |

产物身份：`target/release/apex-workbench.exe`，SHA-256 `6d1f6df056a83633686ca3bce0e48dc08bb78e8ef3d0148a0add2d87806280f6`，PE32+ x86-64，subsystem=3（Windows CUI）。完整节区表见 [`pe-sections-release-nogpu.json`](pe-sections-release-nogpu.json)，复现脚本 [`pe_sections.py`](pe_sections.py)：

```sh
python evidence/performance/windows-2026-12-13-feature-gated-binary/pe_sections.py target/release/apex-workbench.exe
```

## 做了什么

1. **`crates/apex-render`**：`wgpu` 改为 `optional = true`，新增 `gpu` feature；12 个 wgpu 相关模块（`compositor`、`surface`、`residency`、`recovery`、`shadertoy`、`batch_v5` 等）全部 `#[cfg(feature = "gpu")]` 门控。与后端无关的类型（`Camera3D`、粒子模型）保持无条件导出。7 个 wgpu 集成测试用 `required-features = ["gpu"]` 声明。
2. **`crates/apex-runtime`**：`gpu = ["apex-render/gpu"]`，默认关闭。`Presenter` 的 GPU 变体、`Draw` 的 GPU 载荷、`FrameStats::last_gpu_frame` 与 `record()` 都随 feature 分叉。
3. **未编译 GPU 时的显式契约**：调用方显式请求 `Backend::Gpu` 必须得到 `RenderError::GpuUnavailable`，**不得静默降级为软件**。这条有独立测试覆盖（`crates/apex-runtime/tests/presenter.rs`）。
4. **工作台**：根 `Cargo.toml` 新增 `gpu = ["apex-runtime/gpu"]` feature。默认 `cargo build --release --bin apex-workbench` 产出上表 7.37 MB 产物；`cargo build --release --bin apex-workbench --features gpu` 恢复完整 GPU 能力。

## 验证（无功能回退）

全部 2026-12-13 本机实测，`-j 4`（默认并行度下 rustc 偶发 `STATUS_ACCESS_VIOLATION`，与本改动无关）：

| 检查 | 命令 | 结果 |
| --- | --- | --- |
| 格式 | `cargo fmt --all --check` | 通过 |
| Clippy（无 gpu） | `cargo clippy --workspace --all-targets -- -D warnings` | 通过 |
| Clippy（有 gpu） | `cargo clippy --workspace --all-targets --features apex-render/gpu -- -D warnings` | 通过 |
| 测试（无 gpu） | `cargo test --workspace --all-targets` | 359 个测试二进制，**1195 通过 / 0 失败 / 4 忽略** |
| 测试（有 gpu） | `cargo test --workspace --all-targets --features apex-render/gpu,apex-runtime/gpu,apex-workbench/gpu` | 366 个测试二进制，**1215 通过 / 0 失败 / 9 忽略** |
| 文档测试 | `cargo test --workspace --doc` | 27 个二进制，26 通过 / 0 失败 |

两种配置的通过数差异（1195 vs 1215，20 个）正好来自 7 个 `required-features = ["gpu"]` 的 `apex-render` 集成测试与 `gpu` 门控的帧统计用例。

原始 cargo 输出保存在同目录：[`cargo-test-no-gpu.txt`](cargo-test-no-gpu.txt)、[`cargo-test-gpu.txt`](cargo-test-gpu.txt)、[`cargo-test-doc.txt`](cargo-test-doc.txt)。

## 未覆盖

- 本产物是**无 GPU 后端**的 7.37 MB 版本。带 `gpu` feature 的 release 体积为 **10,128,384 B**，**仍超出 7.83 MB 门槛 2,298,384 B**。
- 已试过并**否决**两个 wgpu 栈剪裁候选（2026-12-13 本机实测，同一源码与工具链）：

  | 候选 | 产物 | 相对基线 |
  | --- | ---: | ---: |
  | 基线（`opt-level = "z"` 全局） | 10,128,384 | — |
  | wgpu / wgpu-core / wgpu-hal / wgpu-types / naga 单独 `opt-level = 3` | 10,920,448 | **+792,064（更大）** |
  | 同上单独 `opt-level = "s"` | 10,401,792 | **+273,408（更大）** |

  结论：这类大规模生成代码在 `"z"` 下已是最小；提高优化等级反而因内联与展开增大 `.text`。两次实验均已回退，`Cargo.toml` 不含残留 profile 覆盖。

- 剩余可行方向（未执行）：naga 只保留 `wgsl-in`（`wgsl` feature 已是最小，`glsl`/`spirv` 未启用）；评估把 wgpu 移到运行时可加载的动态库；或接受「GPU 构建超出体积门槛」并单列豁免。
- 未做跨平台（macOS Metal / Linux Vulkan）体积测量。
- 帧率与启动时间门禁的结论不在本目录，见同批次其他证据。

## 附：本机 `target/` 清理

本轮把 `target/` 从 **765.43 GB / 689,625 文件** 降到 **58.94 GB / 185,259 文件**，释放约 **706 GB**（`D:` 剩余空间 14.70 GB → 687.45 GB）：

| 步骤 | 删除内容 | 释放 |
| --- | --- | ---: |
| 1 | `target/debug/incremental`（237 GB）、`target/debug/examples`（32 GB） | 269 GB |
| 2 | `target/` 下全部 `*.pdb`（3,600 个，508.38 GB） | 508 GB |

PDB 只是调试符号，删除后 `cargo build --release --bin apex-workbench` 在 0.28 s 内完成（增量命中），`cargo test -p apex-core --lib` 仍通过；需要调试符号时 `cargo build` 会自动重新生成。

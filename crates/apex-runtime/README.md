# Apex Runtime

Apex 是原生 Rust UI 框架。源码、示例和测试均在 `crates/`。开发工具链由根目录 `rust-toolchain.toml` 锁定。

## 快速验证：M0 窗口和第一帧

```sh
cargo run --locked -p apex-runtime --example hello
cargo run --locked -p apex-runtime --example hello -- --gpu --idle-check
cargo run --locked -p apex-runtime --example hello -- --software --idle-check
cargo run --locked -p apex-runtime --example hello -- --headless
```

默认打开原生窗口，优先使用 GPU，初始化或绘制发生不可恢复错误时改用软件呈现。`--gpu` 和 `--software` 将后端对照实验固定在指定路径。鼠标左键或空格键切换背景，Esc 或关闭按钮退出。调整窗口大小或移动到不同缩放比例的屏幕可检查尺寸与 DPI 处理。`--idle-check` 运行期间请不要操作窗口；它在第一帧之后等待 10 秒，若帧计数或 GPU 提交次数增长则退出失败。无头示例不要求窗口服务器或 GPU。

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --all-targets --locked
cargo test --workspace --doc --locked
cargo doc --workspace --no-deps --locked
```

## 验收台账

阶段依据 `docs/APEX-DESIGN-BLUEPRINT.pdf` 的 M0–M7，以及 `APEX-REQUIREMENTS-ANALYSIS.pdf` 和 `APEX-SYSTEM-DESIGN.pdf` 的详细设计与统一验收。实现、测试与平台实测分别记录；没有证据的项目不算通过。

| 阶段 | 已验证 | 待完成或待验收 |
| --- | --- | --- |
| M0 窗口与第一帧 | Windows 150% DPI：DX12 和软件窗口均完成首帧，10 秒无额外帧或 GPU 提交；无头像素与空闲测试通过 | Linux、macOS 原生桌面冒烟；原生 DPI 切换与故障注入 |
| M1 场景、绘制与布局 | — | 保留场景、批处理、图像、文本、布局、像素和性能门禁 |
| M2 响应式与组件模型 | — | 响应式、宏、样式和基础组件 |
| M3 输入与无障碍 | — | 命中、焦点、编辑、IME、剪贴板和无障碍 |
| M4 组件库 | — | 组件库与示例、复杂控件与性能验收 |
| M5 工程化 | — | 检查器、性能监控、CI、打包和更新 |
| M6 应用框架 | — | 路由、状态、多窗口、国际化、持久化与真实应用 |
| M7 发布与生态 | — | 生态、移植可行性、第二个真实应用与统一验收 |

Windows 样本：NVIDIA RTX 4060 Laptop GPU、DX12、debug 构建，640×400 逻辑像素对应 960×600 物理像素。GPU 首帧约 530 ms，共 1 帧 / 1 次 GPU 提交；软件首帧约 94 ms，共 1 帧 / 0 次 GPU 提交。单次本机测量不是发布版性能基准。

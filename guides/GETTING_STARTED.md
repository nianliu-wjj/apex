# Apex 快速上手指南（GETTING_STARTED）

## 1. 环境准备

- 安装 Rust `1.96.1`（仓库根目录 `rust-toolchain.toml` 自动锁定，Edition `2024`）。
- 桌面端依赖：
  - **Windows**：MSVC 工具链（Visual Studio Build Tools）。
  - **macOS**：Xcode Command Line Tools（Metal / AppKit）。
  - **Linux**：`libxkbcommon-dev libwayland-dev libx11-dev libatk1.0-dev mesa-vulkan-drivers`。

## 2. 创建第一个 Apex 应用

```sh
cargo run -p apex-cli -- init my_app --dir /tmp
cd /tmp/my_app
cargo check --offline
cargo run
```

`apex init` 自动定位当前 Apex 工作区（或通过 `--apex-path <repo>` / `APEX_HOME` 显式指定），生成带本地 path 依赖与锁定 `Cargo.lock` 的可离线构建工程。

## 3. 运行工作台与无头示例

```sh
# 桌面工作台（默认确定性软件后端；传入 --gpu 启用 wgpu 硬件加速）
cargo run -p apex-workbench -- --headless
cargo run -p apex-runtime --example hello -- --headless
cargo run -p apex-app --example markdown_studio -- --headless
cargo run -p apex-app --example ops_console -- --headless
```

## 4. 打包、签名、黄金图与基准门禁

```sh
# 打包三平台桌面分发目录（macOS 补齐完整 Info.plist，支持 --ad-hoc-sign / --sign-identity）
cargo run -p apex-cli -- package --target windows --name MyApp --version 0.1.0 --bin ./target/release/my_app.exe --out ./dist

# 真实组件五主题软件黄金图门禁
cargo run -p apex-cli -- golden --check

# 无头性能预算 + 256 节点压测门禁
cargo run -p apex-cli -- bench --stress 256 --json
```

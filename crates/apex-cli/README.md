# apex-cli

Apex 桌面应用工程化命令行工具（bin + lib 混合形态，`main.rs` ≤ 50 行薄装配）：提供项目脚手架、热重启快照开发环、三平台打包、SHA-256 签名验签、增量补丁更新器与性能预算回归门禁。

## 模块职责

- **`apex init <name>`（`init_project`）**：生成包含 `Cargo.toml`、`src/main.rs`、`README.md` 的标准可运行 Apex 工程。
- **`apex package --target macos|windows|linux`（`package_app`）**：
  - macOS：生成 `.app/Contents/{Info.plist, MacOS/<bin>, Resources/}`。
  - Windows：生成发行目录 + NSIS `installer.nsi` + PerMonitorV2 DPI `app.manifest`。
  - Linux：生成 `.AppDir/{<app>.desktop, usr/bin/<bin>, DEBIAN/control}`。
- **`apex sign`（`sign_manifest` / `verify_manifest`）**：纯 Rust 零 `unsafe` SHA-256 与常量时间 HMAC-SHA256 清单签验。
- **增量更新器（`compute_delta` / `apply_verified_update`）**：前/后缀去重二进制补丁 + 反降级 SemVer 校验 + SHA-256 校验与失败原子回滚。
- **开发热重启（`DevWatcher` / `SnapshotSession`）**：文件变更轮询 + `AppSnapshot` 持久化与恢复。
- **工程与开发子命令（`check` / `run` / `dev` / `notarize` / `docs`）**：提供格式/clippy/测试一体化体检、应用运行、进程级热重启、macOS 公证命令封装及 `components.md` / `docs/site/index.html` 文档站点生成。
- **性能回归门禁（`evaluate_budget` / `apex bench [--json]`）**：运行真实无头场景基准并自动校验 `../../docs/APEX.md` §12.1 全部硬性性能预算（空闲 0 提交、1080p p50/p99、10 万行滚动、draw call、文本/字形缓存命中率、包体大小）。

## 快速使用

```sh
cargo run -p apex-cli -- --help
cargo run -p apex-cli -- bench
```

## 测试验证

```sh
cargo test -p apex-cli --all-targets --all-features
cargo clippy -p apex-cli --all-targets --all-features -- -D warnings
```

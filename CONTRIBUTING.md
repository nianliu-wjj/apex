# 贡献指南（CONTRIBUTING）

## 开发环境

- Rust 工具链由根目录 `rust-toolchain.toml` 锁定（Rust `1.96.1`，Edition `2024`）。
- 默认 `dev` profile 已优化编译速度（`opt-level = 0` + `apex-software` 热循环 `opt-level = 3`）；需要接近发布性能调试时可使用 `cargo build --profile dev-fast`。

## 提交流程与必过门禁

所有 PR 合并前必须通过：

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-targets
cargo test -p apex-macros --test workspace_no_pub_fields
cargo test -p apex-cli --test doc_truth
```

## 编码规范

- 禁止裸 `pub` 结构体字段（由 `workspace_no_pub_fields` 硬零门禁守卫），统一采用私有字段 + getter/setter/Builder（或 `apex-macros` 派生宏）。
- 所有公共项必须提供清晰文档注释（`missing_docs = "deny"`）。
- 禁止在组件源码中硬编码 `Color::rgb(...)`（由 `v5_perf_and_token_lint` 守卫），一律使用 `ColorToken`。
- 禁止未经登记新增 `shortcut:` 注释，任何权衡降级须附测试与追踪编号。

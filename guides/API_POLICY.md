# Apex API 兼容性、弃用与发布工程策略（API_POLICY）

> 更新日期：2026-12-17 · 对应审计项 U5 / 路线图 §10 #11

## 1. SemVer 与版本阶段承诺

- **0.x 阶段（当前 `0.1.0`）**：
  - 允许在次版本（`0.y.0`）引入必要的结构性演进或破坏性 API 调整；
  - 任何破坏性变更必须在 `CHANGELOG.md` 与 `guides/MIGRATION.md` 中同步记录迁移步骤与替代符号。
- **1.0.0 及之后**：
  - 严格遵循 Semantic Versioning 2.0.0；
  - 所有公开 crate（`crates/*`）的 breaking change 仅允许出现在主版本升级（`MAJOR`）中。

## 2. 弃用策略（Deprecation Policy）

- 废弃任何公开类型、trait、方法或配置键前，必须先标记 `#[deprecated(since = "x.y.z", note = "请改用 ...")]`；
- 弃用符号至少保留 **1 个完整 minor 版本** 后才可移除，且必须提供等价迁移示例；
- 禁止无文档或无告警地静默改变核心渲染/事件语义。

## 3. MSRV（最低支持 Rust 版本）

- 当前工作区 MSRV 锁定为 **`rust-version = "1.96"`**（`edition = "2024"`）；
- 提升 MSRV 属于破坏性兼容变更（0.x 下记入 `CHANGELOG.md` + `MIGRATION.md`，1.0+ 仅允许在主版本或显式 MSRV 公告窗口提升）。

## 4. 自动化发布门禁

每次发布前必须通过以下自动化门禁（已配置于 `.github/workflows/ci.yml`）：

1. **API 兼容性检查**：`cargo semver-checks check-release --workspace --baseline-rev origin/main`（CI `api-compat` 任务）；
2. **供应链安全审计**：`cargo audit` 与 `cargo deny check`（CI `security` 任务）；
3. **软件物料清单（SBOM）**：`cargo cyclonedx --format json --all`，产物 `**/*.cdx.json` 随 CI artifact 归档；
4. **文档零告警**：`RUSTDOCFLAGS=-D warnings cargo doc --workspace --no-deps --all-features` 与 `cargo test --workspace --doc --all-features`；
5. **架构与零 `pub` 字段门禁**：`workspace_no_pub_fields`、`doc_truth`、`api_surface_wired`、`maturity_gates`、`checklist-verify` 全绿。

## 5. 发布检查清单

- [ ] `CHANGELOG.md` 与 `guides/MIGRATION.md` 已更新；
- [ ] 三平台 CI（`ubuntu-latest` / `macos-latest` / `windows-latest`）及 `security` / `api-compat` / `fuzz` 任务通过；
- [ ] `guides/MATURITY_CHECKLIST.yaml` 所有 `passed` 条目均附真实 `verified_on` 与 `verified_at`；
- [ ] 对应平台的 CycloneDX SBOM 与性能 `bench-<os>.json` 已归档。

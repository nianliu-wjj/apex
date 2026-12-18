# Apex 发布流程与分支保护规范（RELEASE_PROCESS）

> 更新日期：2026-12-18 · 对应 `SUPPLEMENT_AND_OPTIMIZATION.md` §3.8 / 路线图 #84 / #85

## 1. 硬门禁规则（红灯禁止合入）

任何向 `main` 的合入必须通过 `.github/workflows/gates.yml` 与 `.github/workflows/ci.yml` 的全部硬门禁：
1. `cargo fmt --all --check`
2. `cargo clippy --workspace --all-targets -- -D warnings` 与 `--all-features`
3. `RUSTDOCFLAGS=-D warnings cargo doc --workspace --no-deps --all-features`
4. `workspace_no_pub_fields`（硬零）、`doc_truth`、`component_matrix_coverage`、`maturity_gates`
5. 三清单 100% `--verify-tests` 与 `apex checklist-verify`（禁止模糊 `platform: "all"` 与无元数据 `passed`）
6. 三平台 `verify-{windows.ps1,macos.sh,linux.sh}` 与 `apex golden --check`

## 2. 版本冻结与 RC 节奏

- **Feature Freeze**：切出 `release/x.y` 分支后仅接受 bugfix 与安全修复；
- **RC 验收**：在 Windows / macOS / Linux 三台物理机跑满 `verify-*`、60 分钟 `soak`、生成 CycloneDX SBOM 与 `cargo semver-checks`；
- **正式发布**：同步更新 `CHANGELOG.md`、`guides/MIGRATION.md` 与 `guides/MATURITY_CHECKLIST.yaml`（附精确 `verified_on` / `verified_at`），再打 `vx.y.z` 标签发布。

#!/usr/bin/env bash
# Linux 全量成熟度与三平台同步验收脚本（支持 X11/Wayland/Xvfb + Vulkan/Mesa 直接运行）
set -euo pipefail
export CARGO_INCREMENTAL=0

echo "[1/7] Checking formatting & clippy (default + all-features)..."
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --workspace --all-targets --all-features -- -D warnings

echo "[2/7] Running architectural, doc-truth, matrix, i18n, ecosystem & maturity gates..."
cargo test -p apex-macros --test workspace_no_pub_fields
cargo test -p apex-cli --test doc_truth --test scaffold_build --test p0_init_apex_path --test component_matrix_coverage
cargo test -p apex-runtime --test css_runtime_applied --test api_surface_wired
cargo test -p apex-test --test maturity_gates
cargo test -p apex-platform --test cross_platform_parity
cargo test -p apex-platform --lib scale_factor
cargo test -p apex-terminal --lib pty_session
cargo test -p apex-app --all-features --test kernels_e2e --test component_locale_parity --test ecosystem_parity

echo "[3/7] Running full workspace test suite..."
cargo test --workspace --all-targets --all-features

echo "[4/7] Running Linux Vulkan offscreen GPU parity gate..."
WGPU_BACKEND=vulkan cargo test -p apex-render --features gpu -- --ignored --test-threads=1

echo "[5/7] Running manifest, checklist, golden & AppDir packaging smoke..."
cargo run -p apex-cli -- component-check --min 1.0 --aliases --verify-tests
cargo run -p apex-cli -- feature-check --min 1.0 --verify-tests
cargo run -p apex-cli -- behavior-check --min 1.0 --verify-tests
cargo run -p apex-cli -- checklist-verify --file guides/MATURITY_CHECKLIST.yaml
cargo run -p apex-cli -- golden --check
TMP_PKG="$(mktemp -d)"
cargo run -p apex-cli -- package --target linux --name ApexSmoke --version 0.1.0 --bin ./target/debug/apex --out "$TMP_PKG"
test -f "$TMP_PKG/ApexSmoke.AppDir/ApexSmoke.desktop"
test -f "$TMP_PKG/ApexSmoke.AppDir/DEBIAN/control"
rm -rf "$TMP_PKG"

echo "[6/7] Running 3 standalone apps & headless examples..."
cargo run -p apex-app-markdown-studio --bin markdown-studio -- --headless
cargo run -p apex-app-ops-console --bin ops-console -- --headless
cargo run -p apex-app-data-workbench --bin data-workbench -- --headless
cargo run -p apex-workbench -- --headless
cargo run -p apex-app --example markdown_studio -- --headless
cargo run -p apex-app --example ops_console -- --headless
cargo run -p apex-app --example notes -- --headless
cargo run -p apex-app --example settings_panel -- --headless
cargo run -p apex-app --example markdown_viewer -- --headless

echo "[7/7] Running release binary size & stress benchmark gate..."
cargo build --release -p apex-runtime --example hello
cargo run -p apex-cli -- bench --stress 256 --json --hello-bin target/release/examples/hello

echo "ALL LINUX VERIFICATION GATES PASSED!"

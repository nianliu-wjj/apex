#!/usr/bin/env bash
# macOS 全量成熟度与三平台同步验收脚本（可在 Apple Silicon / Intel macOS 直接运行）
set -euo pipefail
export CARGO_INCREMENTAL=0
TARGET_DIR="${CARGO_TARGET_DIR:-target}"

echo "[1/7] Checking formatting, clippy (default + all-features) & rustdoc..."
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --workspace --all-targets --all-features -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features

echo "[2/7] Running architectural, doc-truth, matrix, i18n, ecosystem, waves 1-10 & maturity gates..."
cargo test -p apex-macros --test workspace_no_pub_fields
cargo test -p apex-cli --test doc_truth --test scaffold_build --test p0_init_apex_path --test component_matrix_coverage
cargo test -p apex-runtime --test css_runtime_applied --test api_surface_wired
cargo test -p apex-test --test maturity_gates
cargo test -p apex-platform --test cross_platform_parity
cargo test -p apex-platform --lib scale_factor
cargo test -p apex-workbench --test cli_entry
cargo test -p apex-macos --all-targets
cargo run -p apex-macos --example screens_probe
cargo test -p apex-terminal --lib pty_session
cargo test -p apex-app --all-features \
  --test kernels_e2e --test component_locale_parity --test ecosystem_parity \
  --test wave1_wiring --test wave2_engines --test wave3_style_i18n \
  --test wave4_p0_components --test wave5_catalog_v2 --test wave6_views_inputs \
  --test wave7_views_xaml --test wave8_security_kernels --test wave10_supplement

echo "[3/7] Running full workspace test suite & doc tests..."
if [[ "${APEX_BOOTSTRAP_GOLDENS:-0}" == "1" ]]; then
  APEX_COMPONENT_GOLDEN=update cargo test -p apex-test --test component_goldens
  APEX_WORKBENCH_GOLDEN=update cargo test -p apex-workbench --test workbench_visual
elif [[ ! -d "tests/goldens/workbench-macos" ]]; then
  echo "Hint: missing tests/goldens/workbench-macos; run APEX_BOOTSTRAP_GOLDENS=1 ./scripts/verify-macos.sh on first macOS host setup." >&2
fi
cargo test --workspace --all-targets --all-features
cargo test --workspace --doc --all-features

echo "[4/7] Running macOS Metal GPU & native idle-check..."
cargo test -p apex-render --features gpu -- --ignored --test-threads=1
if [[ "${APEX_SKIP_GUI_IDLE:-0}" != "1" ]]; then
  cargo run -p apex-runtime --example hello -- --software --idle-check
fi

echo "[5/7] Running manifest, checklist, golden, packaging & plutil/codesign smoke..."
cargo run -p apex-cli -- component-check --min 1.0 --aliases --verify-tests
cargo run -p apex-cli -- feature-check --min 1.0 --verify-tests
cargo run -p apex-cli -- behavior-check --min 1.0 --verify-tests
cargo run -p apex-cli -- checklist-verify --file guides/MATURITY_CHECKLIST.yaml
cargo run -p apex-cli -- golden --check
TMP_PKG="$(mktemp -d)"
cargo run -p apex-cli -- package --target macos --name ApexSmoke --version 0.1.0 --bin "$TARGET_DIR/debug/apex" --out "$TMP_PKG" --ad-hoc-sign
test -x "$TMP_PKG/ApexSmoke.app/Contents/MacOS/ApexSmoke"
grep -q "NSSupportsAutomaticGraphicsSwitching" "$TMP_PKG/ApexSmoke.app/Contents/Info.plist"
grep -q "NSAppleEventsUsageDescription" "$TMP_PKG/ApexSmoke.app/Contents/Info.plist"
plutil -lint "$TMP_PKG/ApexSmoke.app/Contents/Info.plist"
codesign --verify --deep --strict --verbose=2 "$TMP_PKG/ApexSmoke.app"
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
cargo run -p apex-cli -- bench --stress 256 --json --hello-bin "$TARGET_DIR/release/examples/hello"

echo "ALL MACOS VERIFICATION GATES PASSED!"

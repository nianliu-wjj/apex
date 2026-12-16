# Windows 全量成熟度与三平台同步验收脚本
$ErrorActionPreference = 'Stop'
$env:CARGO_INCREMENTAL = '0'

Write-Host '[1/7] Checking formatting & clippy (default + all-features)...'
cargo fmt --all --check
cargo clippy --workspace --all-targets -j 1 -- -D warnings
cargo clippy --workspace --all-targets --all-features -j 1 -- -D warnings

Write-Host '[2/7] Running architectural, doc-truth, wiring & maturity gates...'
cargo test -j 1 -p apex-macros --test workspace_no_pub_fields
cargo test -j 1 -p apex-cli --test doc_truth --test scaffold_build
cargo test -j 1 -p apex-runtime --test css_runtime_applied --test api_surface_wired
cargo test -j 1 -p apex-test --test maturity_gates --test component_goldens
cargo test -j 1 -p apex-platform --test cross_platform_parity
cargo test -j 1 -p apex-workbench --test workbench_visual --test cli_entry
cargo test -j 1 -p apex-terminal --lib pty_session
cargo test -j 1 -p apex-app --all-features --test kernels_e2e

Write-Host '[3/7] Running full workspace test suite...'
cargo test --workspace --all-targets -j 1

Write-Host '[4/7] Running Windows native hidden window & GPU tests...'
cargo test -j 1 -p apex-platform --lib hidden_native_window -- --ignored

Write-Host '[5/7] Running manifest, checklist & golden CLI gates...'
cargo run -j 1 -p apex-cli -- component-check --min 1.0 --aliases --verify-tests
cargo run -j 1 -p apex-cli -- feature-check --min 1.0 --verify-tests
cargo run -j 1 -p apex-cli -- behavior-check --min 1.0 --verify-tests
cargo run -j 1 -p apex-cli -- checklist-verify --file guides/MATURITY_CHECKLIST.yaml
cargo run -j 1 -p apex-cli -- golden --check

Write-Host '[6/7] Running headless app examples...'
cargo run -j 1 -p apex-workbench -- --headless
cargo run -j 1 -p apex-app --example markdown_studio -- --headless
cargo run -j 1 -p apex-app --example ops_console -- --headless
cargo run -j 1 -p apex-app --example notes -- --headless
cargo run -j 1 -p apex-app --example settings_panel -- --headless
cargo run -j 1 -p apex-app --example markdown_viewer -- --headless

Write-Host '[7/7] Running release binary size & stress benchmark gate...'
cargo build --release -j 1 -p apex-runtime --example hello
cargo run -j 1 -p apex-cli -- bench --stress 256 --json --hello-bin target/release/examples/hello.exe

Write-Host 'ALL WINDOWS VERIFICATION GATES PASSED!'

# Windows 全量成熟度与三平台同步验收脚本
$ErrorActionPreference = 'Stop'
$env:CARGO_INCREMENTAL = '0'

Write-Host '[1/7] Checking formatting, clippy (default + all-features) & rustdoc...'
cargo fmt --all --check
cargo clippy --workspace --all-targets -j 1 -- -D warnings
cargo clippy --workspace --all-targets --all-features -j 1 -- -D warnings
$env:RUSTDOCFLAGS = '-D warnings'
cargo doc --workspace --no-deps --all-features -j 1
Remove-Item Env:RUSTDOCFLAGS -ErrorAction SilentlyContinue

Write-Host '[2/7] Running architectural, doc-truth, matrix, i18n, ecosystem, waves 1-10 & maturity gates...'
cargo test -j 1 -p apex-macros --test workspace_no_pub_fields
cargo test -j 1 -p apex-cli --test doc_truth --test scaffold_build --test p0_init_apex_path --test component_matrix_coverage
cargo test -j 1 -p apex-runtime --test css_runtime_applied --test api_surface_wired
cargo test -j 1 -p apex-test --test maturity_gates --test component_goldens
cargo test -j 1 -p apex-platform --test cross_platform_parity
cargo test -j 1 -p apex-platform --lib scale_factor
cargo test -j 1 -p apex-workbench --test workbench_visual --test cli_entry
cargo test -j 1 -p apex-terminal --lib pty_session
cargo test -j 1 -p apex-app --all-features `
  --test kernels_e2e --test component_locale_parity --test ecosystem_parity `
  --test wave1_wiring --test wave2_engines --test wave3_style_i18n `
  --test wave4_p0_components --test wave5_catalog_v2 --test wave6_views_inputs `
  --test wave7_views_xaml --test wave8_security_kernels --test wave10_supplement

Write-Host '[3/7] Running full workspace test suite (default + all-features) & doc tests...'
cargo test --workspace --all-targets -j 1
cargo test --workspace --all-targets --all-features -j 1
cargo test --workspace --doc --all-features -j 1

Write-Host '[4/7] Running Windows native hidden window & DX12 GPU parity tests...'
cargo test -j 1 -p apex-platform --lib hidden_native_window -- --ignored
cargo test -j 1 -p apex-render --features gpu -- --ignored --test-threads=1

Write-Host '[5/7] Running manifest, checklist, golden & Windows packaging smoke...'
cargo run -j 1 -p apex-cli -- component-check --min 1.0 --aliases --verify-tests
cargo run -j 1 -p apex-cli -- feature-check --min 1.0 --verify-tests
cargo run -j 1 -p apex-cli -- behavior-check --min 1.0 --verify-tests
cargo run -j 1 -p apex-cli -- checklist-verify --file guides/MATURITY_CHECKLIST.yaml
cargo run -j 1 -p apex-cli -- golden --check
$TargetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
$TmpPkg = Join-Path ([System.IO.Path]::GetTempPath()) ("apex-win-pkg-" + [System.Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $TmpPkg | Out-Null
try {
    cargo run -j 1 -p apex-cli -- package --target windows --name ApexSmoke --version 0.1.0 --bin "$TargetDir\debug\apex.exe" --out $TmpPkg
    if (-not (Test-Path "$TmpPkg\ApexSmoke-windows\installer.nsi")) { throw 'missing installer.nsi' }
    if (-not (Test-Path "$TmpPkg\ApexSmoke-windows\app.manifest")) { throw 'missing app.manifest' }
} finally {
    Remove-Item -Recurse -Force -ErrorAction SilentlyContinue $TmpPkg
}

Write-Host '[6/7] Running 3 standalone apps & headless examples...'
cargo run -j 1 -p apex-app-markdown-studio --bin markdown-studio -- --headless
cargo run -j 1 -p apex-app-ops-console --bin ops-console -- --headless
cargo run -j 1 -p apex-app-data-workbench --bin data-workbench -- --headless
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

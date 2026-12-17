# U4 三个独立真实应用无头验收脚本（Windows PowerShell）
param(
    [string]$DateTag = "2026-12-17"
)

$ErrorActionPreference = "Stop"
$env:CARGO_INCREMENTAL = "0"

foreach ($app in @("markdown-studio", "ops-console", "data-workbench")) {
    $outDir = "evidence/apps/$app"
    New-Item -ItemType Directory -Force -Path $outDir | Out-Null
    $outFile = "$outDir/headless-windows-$DateTag.json"
    $json = cargo run -j 1 -p "apex-app-$app" --bin $app -- --headless
    if ($LASTEXITCODE -ne 0) {
        throw "App headless acceptance failed for $app"
    }
    $json | Set-Content -Path $outFile -Encoding UTF8
    Write-Output "app=$app smoke=ok evidence=$outFile"
}

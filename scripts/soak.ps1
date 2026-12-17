# Windows 长稳门禁脚本（U3 / §10 性能）：启动真实窗口运行指定时长，定期采样 WorkingSet（KiB）并校验增长阈值。
param(
    [string]$Bin = "target/release/examples/hello.exe",
    [int]$Seconds = $(if ($env:APEX_SOAK_SECONDS) { [int]$env:APEX_SOAK_SECONDS } else { 3600 }),
    [int]$SampleInterval = $(if ($env:APEX_SOAK_SAMPLE_INTERVAL) { [int]$env:APEX_SOAK_SAMPLE_INTERVAL } else { 30 }),
    [int]$WarmupSeconds = $(if ($env:APEX_SOAK_WARMUP_SECONDS) { [int]$env:APEX_SOAK_WARMUP_SECONDS } else { 2 }),
    [int]$MaxGrowthPct = $(if ($env:APEX_SOAK_MAX_GROWTH_PCT) { [int]$env:APEX_SOAK_MAX_GROWTH_PCT } else { 20 }),
    [string]$LogPath = $(if ($env:APEX_SOAK_LOG) { $env:APEX_SOAK_LOG } else { "target/soak-windows.log" })
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path $Bin)) {
    throw "Soak binary not found: $Bin"
}

$logDir = Split-Path -Parent $LogPath
if ($logDir -and -not (Test-Path $logDir)) {
    New-Item -ItemType Directory -Force -Path $logDir | Out-Null
}

$stdoutLog = "$LogPath.out"
$stderrLog = "$LogPath.err"
$proc = Start-Process -FilePath $Bin -ArgumentList @("--software", "--soak-seconds=$Seconds") -PassThru -RedirectStandardOutput $stdoutLog -RedirectStandardError $stderrLog

$firstRss = 0L
$lastRss = 0L
$peakRss = 0L
$samples = 0

try {
    # 等待窗口映射与首帧呈现完成再采集稳态内存基线，避免把 PE 刚加载瞬间的 2MB 误作稳态基线。
    if ($WarmupSeconds -gt 0 -and -not $proc.HasExited) {
        Start-Sleep -Seconds ([Math]::Min($WarmupSeconds, [Math]::Max(1, $Seconds - 1)))
    }
    while (-not $proc.HasExited) {
        try {
            $p = Get-Process -Id $proc.Id -ErrorAction Stop
            $rssKib = [int64]($p.WorkingSet64 / 1024)
            if ($rssKib -gt 0) {
                $samples++
                if ($firstRss -eq 0) { $firstRss = $rssKib }
                $lastRss = $rssKib
                if ($rssKib -gt $peakRss) { $peakRss = $rssKib }
            }
        } catch {
            # 进程可能在采样瞬间正常退出
            break
        }
        Start-Sleep -Seconds ([Math]::Max(1, $SampleInterval))
    }
    $proc.WaitForExit()
    $exitCode = $proc.ExitCode
} finally {
    $combined = @()
    if (Test-Path $stdoutLog) { $combined += Get-Content $stdoutLog }
    if (Test-Path $stderrLog) { $combined += Get-Content $stderrLog }
    $summary = "soak_seconds=$Seconds samples=$samples first_rss_kib=$firstRss last_rss_kib=$lastRss peak_rss_kib=$peakRss exit_code=$exitCode"
    $combined += $summary
    Set-Content -Path $LogPath -Value $combined -Encoding UTF8
    Remove-Item -Force -ErrorAction SilentlyContinue $stdoutLog, $stderrLog
}

Write-Output $summary

if ($exitCode -ne 0) {
    throw "Soak binary exited with code $exitCode"
}

if ($firstRss -gt 0) {
    $limit = [int64]($firstRss * (100 + $MaxGrowthPct) / 100)
    if ($peakRss -gt $limit) {
        throw "Soak WorkingSet grew beyond ${MaxGrowthPct}%: $firstRss KiB -> $peakRss KiB (limit $limit KiB)"
    }
}

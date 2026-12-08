# Run on an interactive Windows desktop after building the release binaries (see TESTING.md).
$ErrorActionPreference = 'Stop'
$release = Join-Path $PSScriptRoot '../target/release'

$results = foreach ($binary in 'apex-workbench.exe', 'examples/hello.exe') {
    $start = [Diagnostics.ProcessStartInfo]::new((Resolve-Path (Join-Path $release $binary)).Path)
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardError = $true
    $null = $start.Environment.Remove('APEX_LOG')
    $process = [Diagnostics.Process]::Start($start)
    try {
        $stderr = $process.StandardError.ReadToEndAsync()
        $deadline = [Diagnostics.Stopwatch]::StartNew()
        while (!$process.HasExited -and !$process.MainWindowHandle -and $deadline.Elapsed.TotalSeconds -lt 15) {
            Start-Sleep -Milliseconds 100
            $process.Refresh()
        }
        if (!$process.MainWindowHandle) { throw "$binary did not open a native window" }

        Start-Sleep -Seconds 3
        $samples = for ($i = 0; $i -lt 5; $i++) {
            $sample = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process `
                -Filter "IDProcess = $($process.Id)" -Property WorkingSet, WorkingSetPrivate, PrivateBytes
            if (!$sample.WorkingSet -or !$sample.WorkingSetPrivate -or !$sample.PrivateBytes) {
                throw "$binary memory counters are unavailable"
            }
            $sample
            if ($i -lt 4) { Start-Sleep -Seconds 1 }
        }
        if (!$process.CloseMainWindow() -or !$process.WaitForExit(5000)) { throw "$binary failed to close" }
        $log = $stderr.GetAwaiter().GetResult()
        if ($process.ExitCode -ne 0 -or $log -notmatch '\bframes=[1-9][0-9]* gpu_submissions=0\b') {
            throw "$binary did not present software frames and exit cleanly:`n$log"
        }

        [pscustomobject]@{
            Binary = $binary
            'Working set (MiB)' = ($samples.WorkingSet | Measure-Object -Maximum).Maximum / 1MB
            'Private working set (MiB)' = ($samples.WorkingSetPrivate | Measure-Object -Maximum).Maximum / 1MB
            'Private commit (MiB)' = ($samples.PrivateBytes | Measure-Object -Maximum).Maximum / 1MB
        }
    } finally {
        if (!$process.HasExited) { $process.Kill(); $process.WaitForExit() }
        $process.Dispose()
    }
}

$results | Format-Table -AutoSize
if ($results | Where-Object { $_.'Private working set (MiB)' -ge 50 }) {
    throw 'Default desktop rendering exceeded the startup budget (<50 MiB private working set)'
}

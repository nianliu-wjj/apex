param([Parameter(Mandatory = $true)][string]$TestBinary)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;

public sealed class ClipboardSnapshot {
    public uint Sequence;
    public Dictionary<uint, byte[]> Formats;
}

public static class ApexClipboardBackup {
    [DllImport("user32.dll", SetLastError=true)] static extern bool OpenClipboard(IntPtr owner);
    [DllImport("user32.dll", SetLastError=true)] static extern bool CloseClipboard();
    [DllImport("user32.dll", SetLastError=true)] static extern uint EnumClipboardFormats(uint format);
    [DllImport("user32.dll", SetLastError=true)] static extern IntPtr GetClipboardData(uint format);
    [DllImport("user32.dll", SetLastError=true)] static extern IntPtr SetClipboardData(uint format, IntPtr data);
    [DllImport("user32.dll", SetLastError=true)] static extern bool EmptyClipboard();
    [DllImport("user32.dll")] public static extern uint GetClipboardSequenceNumber();
    [DllImport("kernel32.dll", SetLastError=true)] static extern UIntPtr GlobalSize(IntPtr memory);
    [DllImport("kernel32.dll", SetLastError=true)] static extern IntPtr GlobalLock(IntPtr memory);
    [DllImport("kernel32.dll", SetLastError=true)] static extern bool GlobalUnlock(IntPtr memory);
    [DllImport("kernel32.dll", SetLastError=true)] static extern IntPtr GlobalAlloc(uint flags, UIntPtr size);
    [DllImport("kernel32.dll", SetLastError=true)] static extern IntPtr GlobalFree(IntPtr memory);

    static void Open(IntPtr owner) {
        for (int attempt = 0; attempt < 10; attempt++) {
            if (OpenClipboard(owner)) return;
            System.Threading.Thread.Sleep(10);
        }
        throw new InvalidOperationException("Clipboard occupied; no test was authorized to overwrite it.");
    }

    static byte[] Read(uint format) {
        if (format == 2 || format == 3 || format == 9 || format == 14 ||
            format == 128 || format == 130 || format == 131 || format == 142)
            throw new InvalidOperationException("Cannot preserve a clipboard format backed by a native object.");
        IntPtr memory = GetClipboardData(format);
        ulong size = GlobalSize(memory).ToUInt64();
        if (memory == IntPtr.Zero || size == 0 || size > 16 * 1024 * 1024)
            throw new InvalidOperationException("Cannot preserve an unavailable or oversized clipboard format.");
        IntPtr pointer = GlobalLock(memory);
        if (pointer == IntPtr.Zero) throw new InvalidOperationException("Cannot lock clipboard data for backup.");
        try {
            byte[] bytes = new byte[(int)size];
            Marshal.Copy(pointer, bytes, 0, bytes.Length);
            return bytes;
        } finally { GlobalUnlock(memory); }
    }

    static Dictionary<uint, byte[]> ReadOpen() {
        var formats = new Dictionary<uint, byte[]>();
        long total = 0;
        uint format = 0;
        while (true) {
            format = EnumClipboardFormats(format);
            if (format == 0) {
                if (Marshal.GetLastWin32Error() != 0) throw new InvalidOperationException("Cannot enumerate all clipboard formats.");
                break;
            }
            if (formats.Count >= 128) throw new InvalidOperationException("Too many clipboard formats to preserve.");
            byte[] bytes = Read(format);
            total += bytes.Length;
            if (total > 64 * 1024 * 1024) throw new InvalidOperationException("Clipboard backup exceeds its memory bound.");
            formats.Add(format, bytes);
        }
        return formats;
    }

    public static ClipboardSnapshot Capture(IntPtr owner) {
        Open(owner);
        try {
            var formats = ReadOpen();
            return new ClipboardSnapshot { Sequence = GetClipboardSequenceNumber(), Formats = formats };
        } finally { CloseClipboard(); }
    }

    static bool Equal(byte[] left, byte[] right) {
        if (left.Length != right.Length) return false;
        for (int index = 0; index < left.Length; index++) if (left[index] != right[index]) return false;
        return true;
    }

    static bool Fixture(byte[] bytes) {
        if (bytes.Length < 140 || BitConverter.ToInt32(bytes, 0) != 124 ||
            BitConverter.ToInt32(bytes, 4) != 2 || BitConverter.ToInt32(bytes, 8) != 2 ||
            BitConverter.ToInt16(bytes, 14) != 32) return false;
        byte[] bottomUpBgra = {255,0,0,0,51,34,17,200,0,0,255,255,0,255,0,128};
        for (int index = 0; index < bottomUpBgra.Length; index++)
            if (bytes[124 + index] != bottomUpBgra[index]) return false;
        return true;
    }

    public static uint FixtureSequence(IntPtr owner) {
        Open(owner);
        try {
            IntPtr data = GetClipboardData(17); // CF_DIBV5 emitted by the fixed native test fixture.
            return data != IntPtr.Zero && Fixture(Read(17)) ? GetClipboardSequenceNumber() : 0;
        } finally { CloseClipboard(); }
    }

    public static void Restore(IntPtr owner, ClipboardSnapshot saved, uint expectedSequence) {
        Open(owner);
        var allocations = new Dictionary<uint, IntPtr>();
        try {
            if (GetClipboardSequenceNumber() != expectedSequence)
                throw new InvalidOperationException("Clipboard changed after the test; refusing to overwrite newer data.");
            foreach (var entry in saved.Formats) {
                IntPtr memory = GlobalAlloc(0x42, (UIntPtr)entry.Value.Length);
                if (memory == IntPtr.Zero) throw new InvalidOperationException("Cannot allocate clipboard restoration data.");
                allocations.Add(entry.Key, memory);
                IntPtr pointer = GlobalLock(memory);
                if (pointer == IntPtr.Zero) throw new InvalidOperationException("Cannot lock clipboard restoration data.");
                try { Marshal.Copy(entry.Value, 0, pointer, entry.Value.Length); }
                finally { GlobalUnlock(memory); }
            }
            if (!EmptyClipboard()) throw new InvalidOperationException("Cannot clear the test clipboard fixture.");
            foreach (var entry in saved.Formats) {
                if (SetClipboardData(entry.Key, allocations[entry.Key]) == IntPtr.Zero)
                    throw new InvalidOperationException("Cannot restore a saved clipboard format.");
                allocations[entry.Key] = IntPtr.Zero; // Windows owns successfully transferred memory.
            }
            var restored = ReadOpen();
            if (restored.Count != saved.Formats.Count) throw new InvalidOperationException("Restored clipboard format count differs.");
            foreach (var entry in saved.Formats)
                if (!restored.ContainsKey(entry.Key) || !Equal(entry.Value, restored[entry.Key]))
                    throw new InvalidOperationException("Restored clipboard bytes differ.");
        } finally {
            foreach (IntPtr memory in allocations.Values) if (memory != IntPtr.Zero) GlobalFree(memory);
            CloseClipboard();
        }
    }

    public static void SelfCheck() {
        byte[] fixture = new byte[140];
        Array.Copy(BitConverter.GetBytes(124), 0, fixture, 0, 4);
        Array.Copy(BitConverter.GetBytes(2), 0, fixture, 4, 4);
        Array.Copy(BitConverter.GetBytes(2), 0, fixture, 8, 4);
        Array.Copy(BitConverter.GetBytes((short)32), 0, fixture, 14, 2);
        Array.Copy(new byte[] {255,0,0,0,51,34,17,200,0,0,255,255,0,255,0,128}, 0, fixture, 124, 16);
        if (!Fixture(fixture) || Fixture(new byte[139])) throw new Exception("Fixture validation self-check failed.");
        fixture[124] = 0;
        if (Fixture(fixture)) throw new Exception("Fixture validation accepted changed pixels.");
    }
}
'@
[ApexClipboardBackup]::SelfCheck()
$onePassed = 'test result: ok\. 1 passed; 0 failed;'
if ('test result: ok. 1 passed; 0 failed;' -notmatch $onePassed -or
    'test result: ok. 0 passed; 0 failed;' -match $onePassed) { throw 'Native result self-check failed.' }
$workspace = [IO.Path]::GetFullPath((Split-Path -Parent $PSScriptRoot))
$target = [IO.Path]::GetFullPath((Join-Path $workspace 'target')) + [IO.Path]::DirectorySeparatorChar
$binary = [IO.Path]::GetFullPath($TestBinary)
if (!$binary.StartsWith($target, [StringComparison]::OrdinalIgnoreCase) -or
    [IO.Path]::GetExtension($binary) -ne '.exe' -or !(Test-Path -LiteralPath $binary -PathType Leaf)) {
    throw 'The test binary must be an existing executable within this workspace target directory.'
}
$output = [IO.Path]::GetFullPath((Join-Path $target 'reference/latest-2026-12-11/gpui-source/clipboard-native-windows'))
if (!$output.StartsWith($target, [StringComparison]::OrdinalIgnoreCase)) { throw 'Unsafe evidence output path.' }
[IO.Directory]::CreateDirectory($output) | Out-Null
$result = [ordered]@{
    platform = [Environment]::OSVersion.VersionString
    recorded_at_utc = [DateTime]::UtcNow.ToString('o')
    script_sha256 = (Get-FileHash -LiteralPath $PSCommandPath -Algorithm SHA256).Hash.ToLowerInvariant()
    test_binary = $binary
    test_binary_sha256 = (Get-FileHash -LiteralPath $binary -Algorithm SHA256).Hash.ToLowerInvariant()
    test_filter = 'clipboard::tests::windows_native_image_roundtrip_preserves_rgba_and_rejects_bad_pixels'
    native_test_ran = $false
    native_tests_passed = 0
    original_format_count = $null
    original_formats_restored_byte_for_byte = $false
    exit_code = $null
    error = $null
}
$owner = New-Object System.Windows.Forms.Control
$saved = $null
$oldFlag = $env:APEX_CLIPBOARD_NATIVE_TEST
try {
    $saved = [ApexClipboardBackup]::Capture($owner.Handle)
    $result.original_format_count = $saved.Formats.Count
    $env:APEX_CLIPBOARD_NATIVE_TEST = '1'
    $start = New-Object Diagnostics.ProcessStartInfo
    $start.FileName = $binary
    $start.Arguments = '--ignored --exact ' + $result.test_filter + ' --nocapture'
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    if ([ApexClipboardBackup]::GetClipboardSequenceNumber() -ne $saved.Sequence) {
        throw 'Clipboard changed while preparing the test; refusing to start.'
    }
    $process = [Diagnostics.Process]::Start($start)
    $result.native_test_ran = $true
    if (!$process.WaitForExit(30000)) {
        $process.Kill()
        $process.WaitForExit()
        throw 'Native clipboard test exceeded 30 seconds.'
    }
    $stdout = $process.StandardOutput.ReadToEnd()
    [IO.File]::WriteAllText((Join-Path $output 'native-stdout.txt'), $stdout)
    [IO.File]::WriteAllText((Join-Path $output 'native-stderr.txt'), $process.StandardError.ReadToEnd())
    $result.exit_code = $process.ExitCode
    if ($stdout -notmatch $onePassed) { throw 'Native test did not report exactly one passing test.' }
    $result.native_tests_passed = 1
} catch {
    $result.error = $_.Exception.Message
} finally {
    $env:APEX_CLIPBOARD_NATIVE_TEST = $oldFlag
    if ($null -ne $saved) {
        try {
            $sequence = [ApexClipboardBackup]::GetClipboardSequenceNumber()
            if ($sequence -eq $saved.Sequence) {
                $result.original_formats_restored_byte_for_byte = $true
            } else {
                $fixtureSequence = [ApexClipboardBackup]::FixtureSequence($owner.Handle)
                if ($fixtureSequence -eq 0) { throw 'Clipboard no longer contains the test fixture; newer content was left in place.' }
                [ApexClipboardBackup]::Restore($owner.Handle, $saved, $fixtureSequence)
                $result.original_formats_restored_byte_for_byte = $true
            }
        } catch {
            $result.error = ($result.error + ' ' + $_.Exception.Message).Trim()
        }
    }
    $owner.Dispose()
    $json = $result | ConvertTo-Json
    [IO.File]::WriteAllText((Join-Path $output 'result.json'), $json + [Environment]::NewLine)
    $json
}
if (!$result.native_test_ran -or $result.native_tests_passed -ne 1 -or $result.exit_code -ne 0 -or
    !$result.original_formats_restored_byte_for_byte -or $null -ne $result.error) { exit 1 }

# KEYS mouse helper (Sunplus 1BCF:08A0). Reads one JSON command per line, answers one JSON line.
# The protocol was worked out from the mouse maker's own setup program.
$ErrorActionPreference = 'Stop'

if (-not ('Hid' -as [type])) {
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using Microsoft.Win32.SafeHandles;
public static class Hid {
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern SafeFileHandle CreateFile(string name, uint access, uint share, IntPtr sec, uint disp, uint flags, IntPtr template);
    [DllImport("hid.dll")] [return: MarshalAs(UnmanagedType.U1)]
    static extern bool HidD_GetPreparsedData(SafeFileHandle h, out IntPtr data);
    [DllImport("hid.dll")] [return: MarshalAs(UnmanagedType.U1)]
    static extern bool HidD_FreePreparsedData(IntPtr data);
    [DllImport("hid.dll")] static extern int HidP_GetCaps(IntPtr data, ushort[] caps);
    [DllImport("hid.dll", SetLastError = true)] [return: MarshalAs(UnmanagedType.U1)]
    public static extern bool HidD_SetFeature(SafeFileHandle h, byte[] buf, int len);
    [DllImport("hid.dll", SetLastError = true)] [return: MarshalAs(UnmanagedType.U1)]
    public static extern bool HidD_GetFeature(SafeFileHandle h, byte[] buf, int len);

    public static SafeFileHandle Open(string path) {
        return CreateFile(path, 0, 3, IntPtr.Zero, 3, 0, IntPtr.Zero);
    }
    public static int FeatureLength(SafeFileHandle h) {
        IntPtr data;
        if (h.IsInvalid || !HidD_GetPreparsedData(h, out data)) return -1;
        ushort[] caps = new ushort[32];
        int status = HidP_GetCaps(data, caps);
        HidD_FreePreparsedData(data);
        return status == 0x00110000 ? caps[4] : -1;
    }
}
'@
}

$script:dev = $null
$dir = Join-Path ([Environment]::GetFolderPath('Desktop')) 'kb432l-backup'

# The settings channel is the one with 8-byte feature reports (opening it sends nothing)
function Connect-Mouse {
    foreach ($d in Get-PnpDevice -PresentOnly | Where-Object InstanceId -like 'HID\VID_1BCF&PID_08A0*') {
        $path = '\\?\' + $d.InstanceId.Replace('\', '#') + '#{4d1e55b2-f16f-11cf-88cb-001111000030}'
        $h = [Hid]::Open($path)
        if ([Hid]::FeatureLength($h) -eq 8) { $script:dev = $h; return }
    }
    throw 'Mouse not found (1BCF:08A0).'
}
# Report 4: command, four arguments (or six data bytes). The mouse answers 0xCC in the last byte.
function Exchange([byte[]]$frame) {
    if (-not [Hid]::HidD_SetFeature($script:dev, $frame, 8)) { throw 'The mouse did not answer.' }
    foreach ($try in 1..6) {
        Start-Sleep -Milliseconds 5
        $r = New-Object byte[] 8
        $r[0] = 4
        if ([Hid]::HidD_GetFeature($script:dev, $r, 8) -and $r[7] -ne 0) {
            if ($r[7] -eq 0xCC) { return , $r }
            break
        }
    }
    throw 'The mouse refused a command.'
}
function Command([int]$cmd, [int]$addr = 0, [int]$len = 0) {
    Exchange ([byte[]](4, $cmd, ($addr -band 255), ($addr -shr 8), ($len -band 255), ($len -shr 8), 0, 0))
}
function Invoke-Session([scriptblock]$work) {
    $null = Command 1
    $info = Command 3
    if (-not ($info[2] -band 4) -or $info[3] -notin 0x35, 0xFD, 0x75) { throw 'This mouse has a chip KEYS does not know. Nothing was changed.' }
    try { & $work } finally { $null = Command 8; $null = Command 2 }
}
# These two run inside a session
function Read-Bytes([int]$addr, [int]$len) {
    $out = New-Object byte[] $len
    $null = Command 4 $addr $len
    for ($i = 0; $i -lt $len; $i += 6) {
        $r = Command 5
        [Array]::Copy($r, 1, $out, $i, [Math]::Min(6, $len - $i))
    }
    , $out
}
function Write-Bytes([int]$addr, [byte[]]$bytes) {
    $null = Command 6 $addr $bytes.Length
    for ($i = 0; $i -lt $bytes.Length; $i += 6) {
        $f = [byte[]](4, 7, 0, 0, 0, 0, 0, 0)
        [Array]::Copy($bytes, $i, $f, 2, [Math]::Min(6, $bytes.Length - $i))
        $null = Exchange $f
    }
}

function Get-Sum([byte[]]$b, [int]$from, [int]$count) {
    $s = 0
    for ($i = $from; $i -lt $from + $count; $i++) { $s += $b[$i] }
    ($s -band 255) -bxor 0x5A
}
# Refuse to write unless the data looks exactly like the maker's layout
function Assert-Layout([byte[]]$b) {
    $ok = $b[2] -ge 2 -and $b[2] -le 7 -and $b[0x30] -le 6 -and (Get-Sum $b 0 0x2F) -eq $b[0x2F] -and (Get-Sum $b 0x40 0x36) -eq $b[0x76]
    foreach ($i in 6..12) { if ($b[$i] -gt 11) { $ok = $false } }
    if (-not $ok) { throw 'The mouse data is not in the expected format. Nothing was changed.' }
}

function Get-State([byte[]]$b) {
    $colors = @(foreach ($i in 0..6) { $o = 0x1A + 3 * $i; '#{0:X2}{1:X2}{2:X2}' -f $b[$o], $b[$o + 1], $b[$o + 2] })
    $profiles = @(foreach ($base in 0x40, 0x5B) {
        , @(foreach ($i in 0..8) { $o = $base + 3 * $i; , @([int]$b[$o], [int]$b[$o + 1], [int]$b[$o + 2]) })
    })
    $led = $b[0x32]
    @{ steps = [int]$b[2]; current = [int]$b[0x30]; dpi = @($b[6..12] | ForEach-Object { [int]$_ }); colors = $colors
       effect = [int]($led -band 7); light = [bool]($led -band 8); speed = [Math]::Max(0, 7 - ($led -shr 5)); buttons = $profiles }
}

# Change only what the request names. Button entry 'm' = a mouse button, 'o' = as in the backup.
function Edit-Image([byte[]]$b, $req, [byte[]]$original) {
    $n = [byte[]]$b.Clone()
    $n[2] = [Math]::Max(2, [Math]::Min(7, [int]$req.steps))
    foreach ($i in 0..6) {
        $n[6 + $i] = [Math]::Max(0, [Math]::Min(11, [int]$req.dpi[$i]))
        if ($req.colors[$i] -notmatch '^#[0-9A-Fa-f]{6}$') { throw 'Bad colour.' }
        foreach ($k in 0..2) { $n[0x1A + 3 * $i + $k] = [Convert]::ToByte($req.colors[$i].Substring(1 + 2 * $k, 2), 16) }
    }
    $cur = [Math]::Max(0, [Math]::Min($n[2] - 1, [int]$req.current))
    $n[0x30] = $cur; $n[0x31] = 255 - $cur
    $effect = [Math]::Max(1, [Math]::Min(7, [int]$req.effect))
    $speed = [Math]::Max(0, [Math]::Min(6, [int]$req.speed))
    $led = ($n[0x32] -band 0x10) -bor $effect -bor $(if ($req.light) { 8 } else { 0 }) -bor ((7 - $speed) -shl 5)
    $n[0x32] = $led; $n[0x33] = 255 - $led
    $left = @(0, 0)
    foreach ($p in 0..1) {
        foreach ($i in 0..8) {
            $o = 0x40 + 27 * $p + 3 * $i
            $want = "$($req.buttons[$p][$i])"
            if ($want -eq 'o') { [Array]::Copy($original, $o, $n, $o, 3) }
            elseif ($want -match '^m(1|2|4|8|16)$') { $n[$o] = 1; $n[$o + 1] = [int]$Matches[1]; $n[$o + 2] = 0 }
            if ($n[$o] -eq 1 -and $n[$o + 1] -eq 1) { $left[$p]++ }
        }
        if (-not $left[$p]) { throw 'Keep at least one button set to left click.' }
    }
    $n[0x2F] = Get-Sum $n 0 0x2F
    $n[0x76] = Get-Sum $n 0x40 0x36
    , $n
}

function Get-Backup {
    $f = Get-ChildItem $dir -Filter 'mouse-*.bin' -ErrorAction SilentlyContinue | Sort-Object Name | Select-Object -First 1
    if ($f) {
        $b = [IO.File]::ReadAllBytes($f.FullName)
        if ($b.Length -ne 2048) { throw 'The mouse backup is damaged.' }
        return , $b
    }
    $b = Read-Bytes 0 2048
    Assert-Layout $b
    New-Item -ItemType Directory -Force $dir | Out-Null
    [IO.File]::WriteAllBytes((Join-Path $dir ("mouse-{0}.bin" -f (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))), $b)
    , $b
}

# Write only the blocks that differ, then read the whole memory back and compare
function Save-Image([byte[]]$old, [byte[]]$new) {
    foreach ($block in @(@(0, 0x30), @(0x30, 6), @(0x40, 0x37), @(0x80, 0x7B))) {
        $at, $len = $block
        $part = [byte[]]$new[$at..($at + $len - 1)]
        if (($part -join ',') -ne ($old[$at..($at + $len - 1)] -join ',')) { Write-Bytes $at $part }
    }
    Start-Sleep -Milliseconds 100
    $check = Read-Bytes 0 2048
    if (($check -join ',') -ne ($new -join ',')) {
        Write-Bytes 0 $old
        throw 'The mouse did not take the change, so the previous settings were written back.'
    }
}

function Invoke-Request($req) {
    if (-not $script:dev) { Connect-Mouse }
    Invoke-Session {
        switch ($req.op) {
            'apply' {
                $original = Get-Backup
                $old = Read-Bytes 0 2048
                Assert-Layout $old
                $new = Edit-Image $old $req $original
                Save-Image $old $new
                Get-State $new
            }
            'restore' {
                $original = Get-Backup
                $old = Read-Bytes 0 2048
                Save-Image $old $original
                Get-State $original
            }
            default {
                $null = Get-Backup
                $b = Read-Bytes 0 0x78
                Assert-Layout $b
                Get-State $b
            }
        }
    }
}

while ($null -ne ($line = [Console]::In.ReadLine())) {
    $id = 0
    try {
        $req = $line | ConvertFrom-Json
        $id = $req.id
        $reply = @{ id = $id; ok = $true; state = (Invoke-Request $req) }
    } catch {
        $script:dev = $null
        $reply = @{ id = $id; ok = $false; error = "$($_.Exception.Message)" }
    }
    [Console]::Out.WriteLine((ConvertTo-Json $reply -Compress -Depth 6))
}

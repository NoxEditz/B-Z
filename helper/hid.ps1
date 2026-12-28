# KEYS keyboard helper. Reads one JSON command per line, answers one JSON line.
#
# Protocol from github.com/medonmez/rampage-mac-rgb-controller
# MIT License
#
# Copyright (c) 2026 medonmez
#
# Permission is hereby granted, free of charge, to any person obtaining a copy
# of this software and associated documentation files (the "Software"), to deal
# in the Software without restriction, including without limitation the rights
# to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
# copies of the Software, and to permit persons to whom the Software is
# furnished to do so, subject to the following conditions:
#
# The above copyright notice and this permission notice shall be included in all
# copies or substantial portions of the Software.
#
# THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
# IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
# FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
# AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
# LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
# OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
# SOFTWARE.
#

$ErrorActionPreference = 'Stop'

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

$script:cmd = $null
$script:data = $null
$script:colors = $null
$script:backedUp = $false
$dir = Join-Path ([Environment]::GetFolderPath('Desktop')) 'kb432l-backup'

# Find the two lighting channels by their report size (opening them sends nothing)
function Connect-Keyboard {
    $found = @(foreach ($dev in Get-PnpDevice -PresentOnly | Where-Object InstanceId -like 'HID\VID_258A&PID_0016*') {
        $path = '\\?\' + $dev.InstanceId.Replace('\', '#') + '#{4d1e55b2-f16f-11cf-88cb-001111000030}'
        $h = [Hid]::Open($path)
        [pscustomobject]@{ Handle = $h; Length = [Hid]::FeatureLength($h) }
    })
    $c = @($found | Where-Object Length -eq 6)
    $d = @($found | Where-Object Length -eq 1032)
    if ($c.Count -ne 1 -or $d.Count -ne 1) { throw 'Keyboard not found (258A:0016).' }
    $script:cmd = $c[0]
    $script:data = $d[0]
}
function Send([byte[]]$buf, $channel) {
    if (-not [Hid]::HidD_SetFeature($channel.Handle, $buf, $buf.Length)) { throw 'The keyboard did not answer.' }
    Start-Sleep -Milliseconds 20
}
function Read-Page([byte[]]$request) {
    Send $request $script:cmd
    $buf = New-Object byte[] 1032
    $buf[0] = 6
    if (-not [Hid]::HidD_GetFeature($script:data.Handle, $buf, $buf.Length)) { throw 'The keyboard did not answer.' }
    , $buf
}
function Read-Config {
    $c = Read-Page ([byte[]](0x05, 0x83, 0x00, 0x00, 0x00, 0x00))
    if ($c[14] -ne 0x5A -or $c[15] -ne 0xA5) { throw 'Unexpected data from the keyboard.' }
    , $c
}
function Read-Colors {
    $p = Read-Page ([byte[]](0x05, 0x88, 0xA8, 0x00, 0x40, 0x00))
    if ($p[0] -ne 6 -or -not ($p[71..91] | Where-Object { $_ -ne 0 })) { throw 'Unexpected colour data from the keyboard.' }
    , $p
}
function Save-Backup($config, $colors, [string]$prefix) {
    New-Item -ItemType Directory -Force $dir | Out-Null
    $stamp = Get-Date -Format 'yyyyMMdd-HHmmss-fff'
    [IO.File]::WriteAllBytes((Join-Path $dir "${prefix}config-$stamp.bin"), $config)
    [IO.File]::WriteAllBytes((Join-Path $dir "${prefix}colors-$stamp.bin"), $colors)
}
function Get-State($config) {
    $modes = @(foreach ($m in 0..14) {
        $c = $config[32 + 2 * $m]
        $slot = $c -band 7
        $color = $null
        if ($slot -lt 7) {
            $o = 8 + 21 * $m + 3 * $slot
            $color = '#{0:X2}{1:X2}{2:X2}' -f $script:colors[$o + 2], $script:colors[$o + 1], $script:colors[$o]
        }
        @{ speed = [Math]::Min(4, $config[33 + 2 * $m] -shr 4); brightness = [Math]::Min(4, $config[33 + 2 * $m] -band 15)
           left = [bool]($c -band 0x80); random = ($slot -eq 7); color = $color }
    })
    @{ mode = [int]$config[21]; custom = [bool]($config[20] -ne 0 -or $config[21] -gt 14); profile = ($config[22] -band 15) + 1; modes = $modes }
}
function Write-Lighting([byte[]]$config, $colors) {
    [Array]::Copy([byte[]](0x06, 0x03, 0x00, 0x00, 0x00, 0x00), $config, 6)
    Send ([byte[]](0x05, 0x01, 0xAA, 0xBB, 0x2F, 0x3E)) $script:cmd
    if ($colors) {
        [Array]::Copy([byte[]](0x06, 0x08, 0xA8, 0x00, 0x40, 0x00), $colors, 6)
        Send $colors $script:data
    }
    Send $config $script:data
    $check = Read-Config
    $m = [int]$config[21]
    $positions = @(20, 21)
    if ($m -ge 1 -and $m -le 14) { $positions += (32 + 2 * $m), (33 + 2 * $m) }
    if ($positions | Where-Object { $check[$_] -ne $config[$_] }) { throw 'The keyboard did not take the change.' }
    if ($colors) {
        $c = Read-Colors
        if (8..322 | Where-Object { $c[$_] -ne $colors[$_] }) { throw 'The keyboard did not take the colour.' }
        $script:colors = $c
    }
    , $check
}
function Set-Lighting($req) {
    $mode = [int]$req.mode
    if ($mode -lt 0 -or $mode -gt 14) { throw 'Unknown effect.' }
    $config = Read-Config
    $colors = Read-Colors
    $script:colors = $colors
    if (-not $script:backedUp) { Save-Backup $config $colors 'before-'; $script:backedUp = $true }
    $config[20] = 0
    $config[21] = $mode
    $newColors = $null
    if ($mode -ne 0) {
        $c = 32 + 2 * $mode
        $speed = [Math]::Max(0, [Math]::Min(4, [int]$req.speed))
        $bright = [Math]::Max(0, [Math]::Min(4, [int]$req.brightness))
        $config[$c + 1] = ($speed -shl 4) -bor $bright
        if ($mode -eq 9 -or $mode -eq 10) { $config[$c] = ($config[$c] -band 0x7F) -bor $(if ($req.left) { 0x80 } else { 0 }) }
        if ($mode -in 2, 3, 5, 7, 8, 12, 13, 14) {
            if ($req.color -eq 'random' -and $mode -ne 3) {
                $config[$c] = $config[$c] -bor 7
            } elseif ($req.color -match '^#[0-9A-Fa-f]{6}$') {
                $o = 8 + 21 * $mode
                foreach ($k in 0..2) { $colors[$o + $k] = [Convert]::ToByte($req.color.Substring(5 - 2 * $k, 2), 16) }
                $config[$c] = $config[$c] -band 0xF8
                $newColors = $colors
            }
        }
    }
    Write-Lighting $config $newColors
}
function Restore-Original {
    $a = Get-ChildItem $dir -Filter 'config-*.bin' | Sort-Object Name | Select-Object -First 1
    $b = Get-ChildItem $dir -Filter 'colors-*.bin' | Sort-Object Name | Select-Object -First 1
    if (-not $a -or -not $b) { throw 'No backup found.' }
    $config = [IO.File]::ReadAllBytes($a.FullName)
    $colors = [IO.File]::ReadAllBytes($b.FullName)
    if ($config.Length -ne 1032 -or $colors.Length -ne 1032 -or $config[14] -ne 0x5A) { throw 'The backup is damaged.' }
    Write-Lighting $config $colors
}

while ($null -ne ($line = [Console]::In.ReadLine())) {
    $id = 0
    try {
        $req = $line | ConvertFrom-Json
        $id = $req.id
        if (-not $script:cmd) {
            Connect-Keyboard
            $config = Read-Config
            $script:colors = Read-Colors
            # Keep a copy of the current settings if there is none yet
            if (-not (Test-Path (Join-Path $dir 'config-*.bin'))) { Save-Backup $config $script:colors '' }
        }
        $config = switch ($req.op) {
            'apply'   { , (Set-Lighting $req) }
            'restore' { , (Restore-Original) }
            default   {
                $c = Read-Config
                if ($req.full) { $script:colors = Read-Colors }
                , $c
            }
        }
        $reply = @{ id = $id; ok = $true; state = Get-State $config }
    } catch {
        $script:cmd = $null
        $reply = @{ id = $id; ok = $false; error = "$($_.Exception.Message)" }
    }
    [Console]::Out.WriteLine((ConvertTo-Json $reply -Compress -Depth 5))
}

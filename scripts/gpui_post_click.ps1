param(
    [Parameter(Mandatory = $true)][int]$ClientX,
    [Parameter(Mandatory = $true)][int]$ClientY
)

Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class OrbitPost {
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);
}
"@

$proc = Get-Process orbit-gpui -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $proc) { Write-Error "orbit-gpui not running"; exit 1 }
$hwnd = $proc.MainWindowHandle
$lparam = [IntPtr](($ClientX -band 0xFFFF) -bor (($ClientY -band 0xFFFF) -shl 16))
[OrbitPost]::PostMessage($hwnd, 0x0201, [IntPtr]1, $lparam) | Out-Null
Start-Sleep -Milliseconds 80
[OrbitPost]::PostMessage($hwnd, 0x0202, [IntPtr]0, $lparam) | Out-Null
Start-Sleep -Milliseconds 250
Write-Output "posted click client=$ClientX,$ClientY hwnd=$hwnd"

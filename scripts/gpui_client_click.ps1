param(
    [Parameter(Mandatory = $true)][int]$ClientX,
    [Parameter(Mandatory = $true)][int]$ClientY,
    [switch]$Probe
)

Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class OrbitClient {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
    [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref POINT p);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint f, int dx, int dy, uint d, UIntPtr e);
}
"@

[OrbitClient]::SetProcessDpiAwarenessContext([IntPtr](-4)) | Out-Null
$proc = Get-Process orbit-gpui -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $proc) { Write-Error "orbit-gpui not running"; exit 1 }
$hwnd = $proc.MainWindowHandle
[OrbitClient]::ShowWindow($hwnd, 9) | Out-Null   # SW_RESTORE
Start-Sleep -Milliseconds 300
[OrbitClient]::SetForegroundWindow($hwnd) | Out-Null
Start-Sleep -Milliseconds 300

$rect = New-Object OrbitClient+RECT
[OrbitClient]::GetClientRect($hwnd, [ref]$rect) | Out-Null
$pt = New-Object OrbitClient+POINT
$pt.X = $ClientX
$pt.Y = $ClientY
[OrbitClient]::ClientToScreen($hwnd, [ref]$pt) | Out-Null
Write-Output "client=$($rect.R)x$($rect.B) screen=$($pt.X),$($pt.Y)"
if ($Probe) { exit 0 }

[OrbitClient]::SetCursorPos($pt.X, $pt.Y) | Out-Null
Start-Sleep -Milliseconds 120
[OrbitClient]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
Start-Sleep -Milliseconds 60
[OrbitClient]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
Start-Sleep -Milliseconds 250

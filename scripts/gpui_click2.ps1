param(
    [int]$ScreenX,
    [int]$ScreenY,
    [switch]$RaiseOnly
)

Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class OrbitTop {
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr hWnd, IntPtr hWndInsertAfter, int X, int Y, int cx, int cy, uint flags);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int X, int Y);
    [DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT p);
    [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
    [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(POINT p);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
}
"@

[OrbitTop]::SetProcessDpiAwarenessContext([IntPtr](-4)) | Out-Null
$proc = Get-Process orbit-gpui -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $proc) { Write-Error "orbit-gpui not running"; exit 1 }
$hwnd = $proc.MainWindowHandle

$HWND_TOPMOST = [IntPtr](-1)
$SWP_NOMOVE = 0x0002
$SWP_NOSIZE = 0x0001
$SWP_SHOWWINDOW = 0x0040
[OrbitTop]::SetWindowPos($hwnd, $HWND_TOPMOST, 0, 0, 0, 0, $SWP_NOMOVE -bor $SWP_NOSIZE -bor $SWP_SHOWWINDOW) | Out-Null
[OrbitTop]::SetForegroundWindow($hwnd) | Out-Null
Start-Sleep -Milliseconds 400

if ($RaiseOnly) {
    $pt = New-Object OrbitTop+POINT
    $pt.X = $ScreenX; $pt.Y = $ScreenY
    $under = [OrbitTop]::WindowFromPoint($pt)
    Write-Output "raised hwnd=$hwnd under=$under fg=$([OrbitTop]::GetForegroundWindow())"
    exit 0
}

[OrbitTop]::SetCursorPos($ScreenX, $ScreenY) | Out-Null
Start-Sleep -Milliseconds 150
$p = New-Object OrbitTop+POINT
[OrbitTop]::GetCursorPos([ref]$p) | Out-Null
[OrbitTop]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
Start-Sleep -Milliseconds 60
[OrbitTop]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
Start-Sleep -Milliseconds 250
Write-Output "clicked screen=$ScreenX,$ScreenY cursor=$($p.X),$($p.Y) fg=$([OrbitTop]::GetForegroundWindow() -eq $hwnd)"

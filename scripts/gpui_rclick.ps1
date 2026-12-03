param(
    [int]$X = 0,
    [int]$Y = 0,
    [switch]$NoActivate
)

Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class OrbitRPost {
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, IntPtr processId);
    [DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();
    [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint idAttach, uint idAttachTo, bool fAttach);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
    [DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr hWnd);
}
"@

$proc = Get-Process orbit-gpui -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $proc) { Write-Error "orbit-gpui not running"; exit 1 }
$hwnd = $proc.MainWindowHandle

if (-not $NoActivate) {
    [OrbitRPost]::ShowWindow($hwnd, 9) | Out-Null
    $fg = [OrbitRPost]::GetForegroundWindow()
    $fgThread = [OrbitRPost]::GetWindowThreadProcessId($fg, [IntPtr]::Zero)
    $myThread = [OrbitRPost]::GetCurrentThreadId()
    [OrbitRPost]::AttachThreadInput($myThread, $fgThread, $true) | Out-Null
    [OrbitRPost]::SetForegroundWindow($hwnd) | Out-Null
    [OrbitRPost]::BringWindowToTop($hwnd) | Out-Null
    [OrbitRPost]::AttachThreadInput($myThread, $fgThread, $false) | Out-Null
}

$lparam = [IntPtr](($Y -shl 16) -bor ($X -band 0xFFFF))
[OrbitRPost]::PostMessage($hwnd, 0x0200, [IntPtr]::Zero, $lparam) | Out-Null   # WM_MOUSEMOVE
[OrbitRPost]::PostMessage($hwnd, 0x0204, [IntPtr]2, $lparam) | Out-Null       # WM_RBUTTONDOWN (MK_RBUTTON)
[OrbitRPost]::PostMessage($hwnd, 0x0205, [IntPtr]::Zero, $lparam) | Out-Null  # WM_RBUTTONUP
Write-Output "posted right-click $X,$Y (fg=$([OrbitRPost]::GetForegroundWindow() -eq $hwnd))"

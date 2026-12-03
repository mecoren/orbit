param(
    [int]$X = 0,
    [int]$Y = 0,
    [switch]$NoActivate
)

Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class OrbitPost {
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
    [OrbitPost]::ShowWindow($hwnd, 9) | Out-Null   # SW_RESTORE
    $fg = [OrbitPost]::GetForegroundWindow()
    $fgThread = [OrbitPost]::GetWindowThreadProcessId($fg, [IntPtr]::Zero)
    $myThread = [OrbitPost]::GetCurrentThreadId()
    [OrbitPost]::AttachThreadInput($myThread, $fgThread, $true) | Out-Null
    [OrbitPost]::SetForegroundWindow($hwnd) | Out-Null
    [OrbitPost]::BringWindowToTop($hwnd) | Out-Null
    [OrbitPost]::AttachThreadInput($myThread, $fgThread, $false) | Out-Null
    Start-Sleep -Milliseconds 250
}

function Post-Mouse([uint32]$msg, [int]$wx, [int]$wy, [int]$wp) {
    $packed = (($wy -band 0xFFFF) -shl 16) -bor ($wx -band 0xFFFF)
    [OrbitPost]::PostMessage($hwnd, $msg, [IntPtr]$wp, [IntPtr]$packed) | Out-Null
}

# 直接投递鼠标事件（不点标题栏，避免进入拖拽状态）

Post-Mouse 0x0200 $X $Y 0
Start-Sleep -Milliseconds 80
Post-Mouse 0x0201 $X $Y 1
Start-Sleep -Milliseconds 50
Post-Mouse 0x0202 $X $Y 0
Start-Sleep -Milliseconds 200
Write-Output "posted click $X,$Y (fg=$([OrbitPost]::GetForegroundWindow() -eq $hwnd))"

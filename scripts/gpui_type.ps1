param(
    [Parameter(Mandatory = $true)][int]$TargetPid,
    [Parameter(Mandatory = $true)][string]$Text
)

Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class OrbitType {
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint pid);
    [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint idAttach, uint idAttachTo, bool fAttach);
    [DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();
}
"@

$hwnd = (Get-Process -Id $TargetPid).MainWindowHandle
[OrbitType]::ShowWindow($hwnd, 9) | Out-Null
$targetThread = [OrbitType]::GetWindowThreadProcessId($hwnd, [ref]$null)
$currentThread = [OrbitType]::GetCurrentThreadId()
[OrbitType]::AttachThreadInput($currentThread, $targetThread, $true) | Out-Null
[OrbitType]::SetForegroundWindow($hwnd) | Out-Null
Start-Sleep -Milliseconds 150

foreach ($ch in $Text.ToCharArray()) {
    $code = [int][char]$ch
    [OrbitType]::PostMessage($hwnd, 0x0102, [IntPtr]$code, [IntPtr]1) | Out-Null
    Start-Sleep -Milliseconds 60
}
Start-Sleep -Milliseconds 400

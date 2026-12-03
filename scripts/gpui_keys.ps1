param(
    [Parameter(Mandatory = $true)][int]$TargetPid,
    [string]$Key = "k",
    [switch]$Ctrl
)

Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class OrbitKeys {
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint pid);
    [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint idAttach, uint idAttachTo, bool fAttach);
    [DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();
}
"@

$proc = Get-Process -Id $TargetPid
$hwnd = $proc.MainWindowHandle
[OrbitKeys]::ShowWindow($hwnd, 9) | Out-Null
$targetThread = [OrbitKeys]::GetWindowThreadProcessId($hwnd, [ref]$null)
$currentThread = [OrbitKeys]::GetCurrentThreadId()
[OrbitKeys]::AttachThreadInput($currentThread, $targetThread, $true) | Out-Null
[OrbitKeys]::SetForegroundWindow($hwnd) | Out-Null
Start-Sleep -Milliseconds 120

$lower = $Key.ToLower()
$vk = 0
$scan = 0x1E
switch ($lower) {
    "enter"  { $vk = 0x0D; $scan = 0x1C }
    "escape" { $vk = 0x1B; $scan = 0x01 }
    "up"     { $vk = 0x26; $scan = 0x48 }
    "down"   { $vk = 0x28; $scan = 0x50 }
    default  { $vk = [int][char]$Key.ToUpper(); if ($lower -eq "k") { $scan = 0x25 } }
}
$lParamDown = [IntPtr]((1 -bor (($scan) -shl 16)))
$lParamUp = [IntPtr]((1 -bor (($scan) -shl 16) -bor (1 -shl 30) -bor (1 -shl 31)))

if ($Ctrl) {
    [OrbitKeys]::PostMessage($hwnd, 0x0100, [IntPtr]0x11, [IntPtr](0x001D0001)) | Out-Null
    Start-Sleep -Milliseconds 40
}
[OrbitKeys]::PostMessage($hwnd, 0x0100, [IntPtr]$vk, $lParamDown) | Out-Null
Start-Sleep -Milliseconds 40
[OrbitKeys]::PostMessage($hwnd, 0x0101, [IntPtr]$vk, $lParamUp) | Out-Null
if ($Ctrl) {
    Start-Sleep -Milliseconds 40
    [OrbitKeys]::PostMessage($hwnd, 0x0101, [IntPtr]0x11, [IntPtr](0x001D0001 -bor (1 -shl 30) -bor (1 -shl 31))) | Out-Null
}
Start-Sleep -Milliseconds 150

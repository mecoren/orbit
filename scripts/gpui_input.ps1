param(
    [Parameter(Mandatory = $true)][string]$Action,
    [int]$X = 0,
    [int]$Y = 0,
    [string]$Text = ""
)

Add-Type -AssemblyName System.Windows.Forms
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class OrbitInput {
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int X, int Y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint dwFlags, uint dx, uint dy, uint dwData, IntPtr dwExtraInfo);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
}
"@

$proc = Get-Process orbit-gpui -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $proc) { Write-Error "orbit-gpui not running"; exit 1 }
$hwnd = $proc.MainWindowHandle
[OrbitInput]::SetForegroundWindow($hwnd) | Out-Null
Start-Sleep -Milliseconds 250

switch ($Action) {
    "click" {
        [OrbitInput]::SetCursorPos($X, $Y) | Out-Null
        Start-Sleep -Milliseconds 120
        [OrbitInput]::mouse_event(0x0002, 0, 0, 0, [IntPtr]::Zero)
        Start-Sleep -Milliseconds 40
        [OrbitInput]::mouse_event(0x0004, 0, 0, 0, [IntPtr]::Zero)
        Write-Output "clicked $X,$Y"
    }
    "type" {
        [System.Windows.Forms.SendKeys]::SendWait($Text)
        Write-Output "typed '$Text'"
    }
    "key" {
        [System.Windows.Forms.SendKeys]::SendWait($Text)
        Write-Output "sent key '$Text'"
    }
}

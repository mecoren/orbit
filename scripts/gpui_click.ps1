param(
    [int]$ScreenX = 0,
    [int]$ScreenY = 0
)

Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class OrbitMouse {
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int X, int Y);
    [DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT p);
    [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X; public int Y; }
}
"@

$proc = Get-Process orbit-gpui -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $proc) { Write-Error "orbit-gpui not running"; exit 1 }

$shell = New-Object -ComObject WScript.Shell
$activated = $shell.AppActivate($proc.Id)
Start-Sleep -Milliseconds 400

[OrbitMouse]::SetCursorPos($ScreenX, $ScreenY) | Out-Null
Start-Sleep -Milliseconds 150
$p = New-Object OrbitMouse+POINT
[OrbitMouse]::GetCursorPos([ref]$p) | Out-Null

[OrbitMouse]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
Start-Sleep -Milliseconds 60
[OrbitMouse]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
Start-Sleep -Milliseconds 200
Write-Output "activated=$activated cursor=$($p.X),$($p.Y) target=$ScreenX,$ScreenY"

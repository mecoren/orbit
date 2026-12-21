param(
  [Parameter(Mandatory = $true)][string]$GoFile,
  [int]$WaitMs = 15000,
  [int]$SettleSec = 8,
  [int]$WindowSec = 5
)
$ErrorActionPreference = "Stop"
# Keep this file ASCII-only: Windows PowerShell 5.1 parses BOM-less UTF-8 as ANSI,
# and non-ASCII comment bytes can swallow the following command line (the settle
# sleep was silently skipped before 2026-12-20).
# Wait for Node to write the started Orbit.exe PID (Start-Process blocks on GUI apps).
$deadline = [DateTime]::UtcNow.AddMilliseconds($WaitMs + 8000)
while (-not (Test-Path $GoFile)) {
  if ([DateTime]::UtcNow -gt $deadline) { Write-Output '{"error":"no-go-file"}'; exit 1 }
  Start-Sleep -Milliseconds 10
}
$procId = [int](Get-Content $GoFile -Raw)
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class OrbitProbeWin {
  [DllImport("user32.dll")] public static extern bool ShowWindowAsync(IntPtr hWnd, int cmd);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
}
"@
$sw = [System.Diagnostics.Stopwatch]::StartNew()
$boot = $null
$hwnd = [IntPtr]::Zero
while ($sw.ElapsedMilliseconds -lt $WaitMs) {
  $p = Get-Process -Id $procId -ErrorAction SilentlyContinue
  if ($null -eq $p) { break }
  if ($p.MainWindowHandle -ne 0) {
    $boot = $sw.ElapsedMilliseconds
    $hwnd = $p.MainWindowHandle
    break
  }
  Start-Sleep -Milliseconds 25
}
# Bring the window to the foreground so requestAnimationFrame is serviced for
# the interactive/scroll probes.
if ($hwnd -ne [IntPtr]::Zero) {
  [OrbitProbeWin]::ShowWindowAsync($hwnd, 9) | Out-Null
  [OrbitProbeWin]::SetForegroundWindow($hwnd) | Out-Null
}
# Let the first snapshot / render / startup timers settle for $SettleSec, then sample
# CPU and steady WorkingSet over $WindowSec (defaults 8s/5s; override settle via
# ORBIT_NSH_SETTLE_SEC for large fixtures).
Start-Sleep -Seconds $SettleSec
$p = Get-Process -Id $procId -ErrorAction SilentlyContinue
if ($null -eq $p) { Write-Output '{"error":"process-exited"}'; exit 1 }
$ws1 = [math]::Round($p.WorkingSet64 / 1MB, 1)
$cpu1 = $p.CPU
Start-Sleep -Seconds $WindowSec
$p = Get-Process -Id $procId -ErrorAction SilentlyContinue
if ($null -eq $p) { Write-Output '{"error":"process-exited-mid"}'; exit 1 }
$ws2 = [math]::Round($p.WorkingSet64 / 1MB, 1)
$cpu2 = $p.CPU
$out = [ordered]@{
  bootMs = $boot
  windowAtMs = $sw.ElapsedMilliseconds
  idleRssMB = $ws1
  steadyRssMB = $ws2
  idleCpu5s = [math]::Round($cpu2 - $cpu1, 3)
  settleSec = $SettleSec
  windowSec = $WindowSec
}
$out | ConvertTo-Json -Compress

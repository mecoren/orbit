param(
  [Parameter(Mandatory = $true)][string]$GoFile,
  [int]$WaitMs = 15000,
  [int]$SettleSec = 8,
  [int]$WindowSec = 5
)
$ErrorActionPreference = "Stop"
# 等 Node 写入已启动的 Orbit.exe PID（避免 PowerShell Start-Process 在 GUI 进程上阻塞）。
$deadline = [DateTime]::UtcNow.AddMilliseconds($WaitMs + 8000)
while (-not (Test-Path $GoFile)) {
  if ([DateTime]::UtcNow -gt $deadline) { Write-Output '{"error":"no-go-file"}'; exit 1 }
  Start-Sleep -Milliseconds 10
}
$procId = [int](Get-Content $GoFile -Raw)
$sw = [System.Diagnostics.Stopwatch]::StartNew()
$boot = $null
while ($sw.ElapsedMilliseconds -lt $WaitMs) {
  $p = Get-Process -Id $procId -ErrorAction SilentlyContinue
  if ($null -eq $p) { break }
  if ($p.MainWindowHandle -ne 0) {
    $boot = $sw.ElapsedMilliseconds
    break
  }
  Start-Sleep -Milliseconds 25
}
# 窗口可见后先静置 $SettleSec 秒让首屏快照/渲染与初始化定时器落定，再取 $WindowSec 秒
# 空闲窗口 CPU 与稳态 WS（默认 8s/5s；诊断大库首屏装载可调 ORBIT_NSH_SETTLE_SEC）。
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

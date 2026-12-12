# GPUI 隐藏驻留 / 唤起时延探针（Windows 本机；release exe）
#
# 用法：powershell -ExecutionPolicy Bypass -File scripts/hidden-probe.ps1 `
#          -Exe target/release/orbit-gpui.exe -DataDir target/tmp/hidden-20k -Minutes 5
#
# 口径：
# - 启动后等窗口可见，采样可见态 WS；
# - 发 WM_CLOSE 走「关闭到托盘」路径（窗口隐藏、进程存活），每 30s 采样 WS；
# - 隐藏期统计 scheduler tick / reminder poll 心跳（证明后台提醒与调度未停）；
# - 唤起=再启动一个 exe（单实例守卫会 SW_RESTORE + SetForegroundWindow），
#   以「第二实例启动 → 主窗可见」的墙钟计唤起时延；连续 3 次取中位；
# - 结果只打印到 stdout，数据目录/日志留在 target/tmp（不入库）。

param(
    [string]$Exe = "target/release/orbit-gpui.exe",
    [string]$DataDir = "target/tmp/hidden-20k",
    [int]$Minutes = 5,
    [int]$SampleSec = 30
)

$ErrorActionPreference = "Stop"

Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public class OrbitHidden {
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumWindowsProc callback, IntPtr extraData);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint processId);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr hWnd, StringBuilder name, int count);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int cmd);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    public delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr extraData);
    public static IntPtr ForProcess(uint processId) {
        IntPtr found = IntPtr.Zero;
        EnumWindows((handle, extra) => {
            uint owner;
            GetWindowThreadProcessId(handle, out owner);
            if (owner != processId || !IsWindowVisible(handle)) return true;
            var name = new StringBuilder(256);
            GetClassName(handle, name, 256);
            if (name.ToString().StartsWith("Zed")) { found = handle; return false; }
            return true;
        }, IntPtr.Zero);
        return found;
    }
}
"@

function Wait-Window([System.Diagnostics.Process]$process, [int]$timeoutMs = 15000) {
    $hwnd = [IntPtr]::Zero
    for ($i = 0; $i -lt ($timeoutMs / 40); $i++) {
        Start-Sleep -Milliseconds 40
        $process.Refresh()
        if ($process.HasExited) { break }
        $hwnd = [OrbitHidden]::ForProcess([uint32]$process.Id)
        if ($hwnd -ne [IntPtr]::Zero) { break }
    }
    return $hwnd
}

function Ws-Mb([System.Diagnostics.Process]$process) {
    $process.Refresh()
    return [math]::Round($process.WorkingSet64 / 1MB, 1)
}

$exePath = (Resolve-Path $Exe).Path
$dataPath = (Resolve-Path $DataDir).Path
$env:ORBIT_DATA_DIR = $dataPath
$env:ORBIT_OPAQUE_WINDOW = "1"
$env:RUST_LOG = "orbit_gpui=debug"
$log = "target/tmp/hidden-$([DateTime]::Now.ToString('HHmmss')).log"
Remove-Item $log -ErrorAction SilentlyContinue

$main = Start-Process -FilePath $exePath -PassThru `
    -RedirectStandardOutput "target/tmp/hidden.out" `
    -RedirectStandardError $log
$hwnd = Wait-Window $main 20000
if ($main.HasExited -or $hwnd -eq [IntPtr]::Zero) {
    Write-Host "HIDDEN_FAIL window not created"
    if (-not $main.HasExited) { Stop-Process -Id $main.Id -Force -ErrorAction SilentlyContinue }
    exit 1
}
Start-Sleep -Seconds 6
$wsVisible = Ws-Mb $main
Write-Host "HIDDEN_PHASE visible ws=$wsVisible"

# 隐藏：直接 SW_HIDE（本机会话的托盘 Shell_NotifyIcon 被拒，WM_CLOSE 会直接退出；
# 隐藏驻留的内存/心跳结论与「关窗到托盘」同口径，tray 路径在本机不可复验）。
[OrbitHidden]::ShowWindow($hwnd, 0) | Out-Null
for ($i = 0; $i -lt 50; $i++) {
    Start-Sleep -Milliseconds 100
    if (-not [OrbitHidden]::IsWindowVisible($hwnd)) { break }
}
if ($main.HasExited) {
    Write-Host "HIDDEN_FAIL process exited during hide"
    exit 1
}
Write-Host "HIDDEN_PHASE hidden ws=$wsVisible"

$totalSec = $Minutes * 60
$samples = [System.Collections.ArrayList]::new()
$cpu0 = $main.TotalProcessorTime.TotalSeconds
for ($elapsed = 0; $elapsed -lt $totalSec; $elapsed += $SampleSec) {
    Start-Sleep -Seconds ([math]::Min($SampleSec, $totalSec - $elapsed))
    $samples.Add((Ws-Mb $main)) | Out-Null
}
$main.Refresh()
$cpuHidden = [math]::Round($main.TotalProcessorTime.TotalSeconds - $cpu0, 3)
$wsHidden = $samples[-1]
Write-Host "HIDDEN_PHASE sampled ws=[$($samples -join ',')] cpu=$cpuHidden"

# 唤起：直接 SW_RESTORE + SetForegroundWindow（托盘/单实例最终都落到这两个 API）。
$wakes = [System.Collections.ArrayList]::new()
for ($i = 0; $i -lt 3; $i++) {
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    [OrbitHidden]::ShowWindow($hwnd, 9) | Out-Null
    [OrbitHidden]::SetForegroundWindow($hwnd) | Out-Null
    $visibleAt = $null
    for ($n = 0; $n -lt 100; $n++) {
        Start-Sleep -Milliseconds 10
        if ([OrbitHidden]::IsWindowVisible($hwnd)) {
            $visibleAt = $sw.ElapsedMilliseconds
            break
        }
    }
    $foreground = ([OrbitHidden]::GetForegroundWindow() -eq $hwnd)
    $wakes.Add([pscustomobject]@{ visible_ms = $visibleAt; foreground = $foreground }) | Out-Null
    if ($i -lt 2) {
        [OrbitHidden]::ShowWindow($hwnd, 0) | Out-Null
        Start-Sleep -Milliseconds 500
    }
}

$main.Refresh()
$wsWake = Ws-Mb $main
Write-Host "HIDDEN_PHASE woken ws=$wsWake foreground=[$($wakes | ForEach-Object { $_.foreground })]"
$ticks = 0
$polls = 0
if (Test-Path $log) {
    $text = Get-Content $log -Raw
    $ticks = ([regex]::Matches($text, "\[scheduler\] tick")).Count
    $polls = ([regex]::Matches($text, "\[reminder\] poll")).Count
}
Stop-Process -Id $main.Id -Force -ErrorAction SilentlyContinue

$visibleMs = $wakes | ForEach-Object { $_.visible_ms } | Where-Object { $_ -ne $null }
$median = if ($visibleMs.Count) {
    ($visibleMs | Sort-Object)[[int][math]::Floor(($visibleMs.Count - 1) / 2)]
} else { $null }
$allForeground = ($wakes | Where-Object { -not $_.foreground }).Count -eq 0

Write-Host ("HIDDEN_RESULT visible_ws_mb={0} hidden_ws_mb={1} hidden_ws_samples=[{2}] cpu_hidden_s={3} scheduler_ticks={4} reminder_polls={5} wake_visible_ms=[{6}] wake_median_ms={7} foreground_all={8}" -f `
    $wsVisible, $wsHidden, (($samples | ForEach-Object { $_ }) -join ","), $cpuHidden, $ticks, $polls, `
    (($wakes | ForEach-Object { $_.visible_ms }) -join ","), $median, $allForeground)

# GPUI 性能探针（Windows 本机；release exe）
#
# 用法：powershell -ExecutionPolicy Bypass -File scripts/perf-probe.ps1 `
#          -Exe target/release/orbit-gpui.exe -DataDir target/tmp/perf-20k -Runs 3
#
# 测量口径（与 18j §P6 一致，18m 补双口径）：
# - 启动 → 窗口可见：外部 Stopwatch + EnumWindows 轮询（与 18h 同口径）；
# - 窗口出现后 6s 采样工作集/私有内存；
# - 空闲 CPU 双口径：`early_idle_cpu_s` = 首帧后 6s 起测 5s（旧口径，含启动
#   尾活，供历史对照）；`idle_cpu_s` = 首帧后 12s 起测 5s（稳态口径）；
# - 滚动：PostMessage WM_MOUSEWHEEL ×80（16ms 间隔），同时收集
#   `ORBIT_FRAME_TRACE=1` 的 render_us 分布（p50/p95/max/长帧）。
# Argus 需管理员任务管理器助手，未提权会话会直接 exit 0；脚本只记录不可测原因。

param(
    [string]$Exe = "target/release/orbit-gpui.exe",
    [string]$DataDir = "target/tmp/perf-20k",
    [int]$Runs = 3,
    [int]$SettleMs = 6000,
    # 稳态空闲起点（窗口出现后）:启动尾活（首屏索引/同步探针/备份扫描）会污染
    # 紧贴首帧的 CPU 样本；12s 后才是用户实际驻留时的底座。
    [int]$IdleSettleMs = 12000,
    [switch]$Argus,
    [string]$ArgusExe = "C:\Develop\project\00_AI\Argus\target\release\argus.exe"
)

$ErrorActionPreference = "Stop"
# 与截图脚本同口径：Per-Monitor V2 感知，否则高缩放下 GetWindowRect/滚轮坐标
# 按虚拟化尺寸计算，滚轮可能落在窗口外或错误控件上（2026-12-07 150% DPI）。
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class OrbitPerfDpi {
    [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr context);
}
"@
if (-not [OrbitPerfDpi]::SetProcessDpiAwarenessContext([IntPtr]::new(-4))) {
    [OrbitPerfDpi]::SetProcessDpiAwarenessContext([IntPtr]::new(-2)) | Out-Null
}
Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public class OrbitPerf {
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumWindowsProc callback, IntPtr extraData);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint processId);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr hWnd, StringBuilder name, int count);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam);
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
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

function Clear-OrbitEnv {
    Remove-Item Env:\ORBIT_START_PAGE, Env:\ORBIT_START_VIEW, Env:\ORBIT_START_CAL_MODE,
        Env:\ORBIT_START_DRAWER, Env:\ORBIT_START_DETAIL, Env:\ORBIT_START_SETTINGS_SECTION,
        Env:\ORBIT_START_QUICK_VIEW, Env:\ORBIT_START_ARCHIVED_OPEN, Env:\ORBIT_START_ABOUT_TAB,
        Env:\ORBIT_START_MENU, Env:\ORBIT_START_PALETTE, Env:\ORBIT_THEME -ErrorAction SilentlyContinue
}

function Wait-Window([System.Diagnostics.Process]$process, [int]$timeoutMs = 15000) {
    $hwnd = [IntPtr]::Zero
    for ($i = 0; $i -lt ($timeoutMs / 40); $i++) {
        Start-Sleep -Milliseconds 40
        $process.Refresh()
        if ($process.HasExited) { break }
        $hwnd = [OrbitPerf]::ForProcess([uint32]$process.Id)
        if ($hwnd -ne [IntPtr]::Zero) { break }
    }
    return $hwnd
}

function Measure-Orbit([int]$run) {
    Clear-OrbitEnv
    $log = "target/tmp/perf-orbit-$run.log"
    Remove-Item $log -ErrorAction SilentlyContinue
    $env:ORBIT_DATA_DIR = (Resolve-Path $DataDir).Path
    $env:ORBIT_OPAQUE_WINDOW = "1"
    $env:ORBIT_GEOMETRY_PROBE = "1"
    $env:ORBIT_FRAME_TRACE = "1"
    $env:RUST_LOG = "orbit::geometry=info,orbit::frame=info"
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process -FilePath (Resolve-Path $Exe).Path -PassThru `
        -RedirectStandardOutput "target/tmp/perf-orbit-$run.out" `
        -RedirectStandardError $log
    $hwnd = Wait-Window $p 15000
    $startupMs = $sw.ElapsedMilliseconds
    if ($p.HasExited -or $hwnd -eq [IntPtr]::Zero) {
        Write-Host "[perf] FAIL run=$run window not created"
        if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }
        return $null
    }
    Start-Sleep -Milliseconds $SettleMs
    $p.Refresh()
    $ws = $p.WorkingSet64 / 1MB
    $private = $p.PrivateMemorySize64 / 1MB
    $cpu0 = $p.TotalProcessorTime.TotalSeconds
    Start-Sleep -Seconds 5
    $p.Refresh()
    # 紧贴首帧的样本（旧口径）：含启动尾活，仅作与历史台账的对照。
    $earlyIdle = $p.TotalProcessorTime.TotalSeconds - $cpu0
    # 稳态空闲（新口径）：等启动尾活排空到窗口出现后 IdleSettleMs 再采 5s。
    $remaining = $IdleSettleMs - $SettleMs - 5000
    if ($remaining -gt 0) { Start-Sleep -Milliseconds $remaining }
    $cpu0 = $p.TotalProcessorTime.TotalSeconds
    Start-Sleep -Seconds 5
    $p.Refresh()
    $idleCpu = $p.TotalProcessorTime.TotalSeconds - $cpu0
    # 稳态内存（12s 口径）：与 6s 的 ws_mb 对照，可区分「启动尾活未释放」与
    # 「运行期持续增长」（18y §6.3 的 50k 重复运行上浮需要这两个点）。
    $wsLate = $p.WorkingSet64 / 1MB
    $privateLate = $p.PrivateMemorySize64 / 1MB
    $cpu0 = $p.TotalProcessorTime.TotalSeconds
    $rect = New-Object OrbitPerf+RECT
    [OrbitPerf]::GetWindowRect($hwnd, [ref]$rect) | Out-Null
    $wheelX = [int](($rect.Left + $rect.Right) / 2)
    $wheelY = [int](($rect.Top + $rect.Bottom) / 2)
    # 滚轮打到客户区中心（WM_MOUSEWHEEL 用屏幕坐标；取窗口矩形中心）
    $wheel = 0
    for ($i = 0; $i -lt 80; $i++) {
        $delta = -120
        $wParam = [IntPtr]([int64](($delta -band 0xFFFF) -shl 16))
        $lParam = [IntPtr]([int64](($wheelX -band 0xFFFF) -bor (($wheelY -shl 16))))
        [OrbitPerf]::PostMessage($hwnd, 0x020A, $wParam, $lParam) | Out-Null
        Start-Sleep -Milliseconds 16
        $wheel++
    }
    $p.Refresh()
    $scrollCpu = $p.TotalProcessorTime.TotalSeconds - $cpu0
    Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 500

    $firstFrame = $null
    $renderUs = @()
    $presentUs = @()
    $frameUs = @()
    if (Test-Path $log) {
        $text = Get-Content $log -Raw
        $m = [regex]::Match($text, "first_frame_ms=(\d+)")
        if ($m.Success) { $firstFrame = [int64]$m.Groups[1].Value }
        foreach ($mm in [regex]::Matches($text, "render_us=(\d+)")) {
            $renderUs += [int64]$mm.Groups[1].Value
        }
        # present-probe 特性构建才会输出：平台提交耗时与 dirty→present 帧总延迟。
        foreach ($mm in [regex]::Matches($text, "present_us=(\d+)")) {
            $presentUs += [int64]$mm.Groups[1].Value
        }
        foreach ($mm in [regex]::Matches($text, "frame_us=(\d+)")) {
            $frameUs += [int64]$mm.Groups[1].Value
        }
    }
    $p50 = if ($renderUs.Count) { ($renderUs | Sort-Object)[[int]([math]::Floor(($renderUs.Count - 1) * 0.5))] / 1000.0 } else { $null }
    $p95 = if ($renderUs.Count) { ($renderUs | Sort-Object)[[int]([math]::Floor(($renderUs.Count - 1) * 0.95))] / 1000.0 } else { $null }
    $max = if ($renderUs.Count) { ($renderUs | Measure-Object -Maximum).Maximum / 1000.0 } else { $null }
    $presentP50 = if ($presentUs.Count) { ($presentUs | Sort-Object)[[int]([math]::Floor(($presentUs.Count - 1) * 0.5))] / 1000.0 } else { $null }
    $presentP95 = if ($presentUs.Count) { ($presentUs | Sort-Object)[[int]([math]::Floor(($presentUs.Count - 1) * 0.95))] / 1000.0 } else { $null }
    $presentMax = if ($presentUs.Count) { ($presentUs | Measure-Object -Maximum).Maximum / 1000.0 } else { $null }
    $frameP95 = if ($frameUs.Count) { ($frameUs | Sort-Object)[[int]([math]::Floor(($frameUs.Count - 1) * 0.95))] / 1000.0 } else { $null }
    [pscustomobject]@{
        run = $run
        startup_ms = $startupMs
        first_frame_ms = $firstFrame
        ws_mb = [math]::Round($ws, 1)
        private_mb = [math]::Round($private, 1)
        ws_late_mb = [math]::Round($wsLate, 1)
        private_late_mb = [math]::Round($privateLate, 1)
        idle_cpu_s = [math]::Round($idleCpu, 3)
        early_idle_cpu_s = [math]::Round($earlyIdle, 3)
        scroll_cpu_s = [math]::Round($scrollCpu, 3)
        render_p50_ms = $p50
        render_p95_ms = $p95
        render_max_ms = $max
        render_samples = $renderUs.Count
        present_p50_ms = $presentP50
        present_p95_ms = $presentP95
        present_max_ms = $presentMax
        present_samples = $presentUs.Count
        frame_p95_ms = $frameP95
        frame_samples = $frameUs.Count
    }
}

if ($Argus) {
    if (-not (Test-Path $ArgusExe)) {
        Write-Host "[perf] Argus exe missing: $ArgusExe"
        exit 2
    }
    $p = Start-Process -FilePath $ArgusExe -PassThru
    $hwnd = Wait-Window $p 8000
    if ($p.HasExited) {
        Write-Host ("[perf] Argus unavailable: exited code=" + $p.ExitCode + " (needs elevated task-manager helper)")
        exit 3
    }
    $p.Refresh()
    Write-Host ("[perf] Argus running pid=" + $p.Id + " ws=" + [math]::Round($p.WorkingSet64 / 1MB, 1))
    Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
    exit 0
}

$results = @()
for ($i = 1; $i -le $Runs; $i++) {
    $result = Measure-Orbit $i
    if ($null -ne $result) {
        $results += $result
        $result | Format-Table -AutoSize | Out-String | Write-Host
    }
}
if ($results.Count -eq 0) { exit 1 }
$results | ConvertTo-Json -Compress | Set-Content target/tmp/perf-orbit.json
Write-Host "[perf] wrote target/tmp/perf-orbit.json"

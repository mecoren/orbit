# 双壳同口径 A/B 探针（Windows 本机；release exe）
#
# 用法：
#   powershell -ExecutionPolicy Bypass -File scripts/ab-probe.ps1 `
#     -Exe apps/desktop-gpui/target/release/orbit-gpui.exe -DataDir target/tmp/ab-20k -ClassPrefix Zed
#   powershell -ExecutionPolicy Bypass -File scripts/ab-probe.ps1 `
#     -Exe apps/desktop-tauri/src-tauri/target/release/orbit.exe -DataDir target/tmp/ab-20k -ClassPrefix "Tauri Window" -UseDataDirOverride -Runs 3
#
# 口径：
# - 启动 → 主窗可见的墙钟（外部 Stopwatch + 40ms 轮询，与 perf-probe 同口径）；
# - 窗口出现后 6s 采样**进程树** WS/private（含 Tauri 的 WebView2 子进程）；
# - 再等 6s 采稳态 WS，并测 5s 空闲 CPU；
# - -UseDataDirOverride 仅 Tauri 用：临时写 `%APPDATA%\cn.wait.orbit\data_dir_override.json`
#   指向 DataDir，结束后删除（已有覆盖文件时拒绝执行，绝不覆盖用户配置）。

param(
    [Parameter(Mandatory = $true)][string]$Exe,
    [Parameter(Mandatory = $true)][string]$DataDir,
    [string]$ClassPrefix = "Zed",
    [int]$Runs = 3,
    [int]$SettleMs = 6000,
    [switch]$UseDataDirOverride
)

$ErrorActionPreference = "Stop"

Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public class OrbitAb {
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumWindowsProc callback, IntPtr extraData);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint processId);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr hWnd, StringBuilder name, int count);
    public delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr extraData);
    public static IntPtr ForProcess(uint processId, string prefix) {
        IntPtr found = IntPtr.Zero;
        EnumWindows((handle, extra) => {
            uint owner;
            GetWindowThreadProcessId(handle, out owner);
            if (owner != processId || !IsWindowVisible(handle)) return true;
            var name = new StringBuilder(256);
            GetClassName(handle, name, 256);
            if (name.ToString().StartsWith(prefix)) { found = handle; return false; }
            return true;
        }, IntPtr.Zero);
        return found;
    }
}
"@

function Wait-Window([System.Diagnostics.Process]$process, [string]$prefix, [int]$timeoutMs = 20000) {
    $hwnd = [IntPtr]::Zero
    for ($i = 0; $i -lt ($timeoutMs / 40); $i++) {
        Start-Sleep -Milliseconds 40
        $process.Refresh()
        if ($process.HasExited) { break }
        $hwnd = [OrbitAb]::ForProcess([uint32]$process.Id, $prefix)
        if ($hwnd -ne [IntPtr]::Zero) { break }
    }
    return $hwnd
}

function Process-Tree([int]$rootId) {
    $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId, WorkingSetSize
    $ids = @($rootId)
    $changed = $true
    while ($changed) {
        $changed = $false
        foreach ($proc in $all) {
            if ($ids -contains [int]$proc.ParentProcessId -and -not ($ids -contains [int]$proc.ProcessId)) {
                $ids += [int]$proc.ProcessId
                $changed = $true
            }
        }
    }
    $ws = 0
    $private = 0
    foreach ($id in $ids) {
        try {
            $p = Get-Process -Id $id -ErrorAction Stop
            $ws += $p.WorkingSet64
            $private += $p.PrivateMemorySize64
        } catch { }
    }
    return [pscustomobject]@{
        ids = $ids
        ws_mb = [math]::Round($ws / 1MB, 1)
        private_mb = [math]::Round($private / 1MB, 1)
        cpu_s = [math]::Round((($ids | ForEach-Object {
            try { (Get-Process -Id $_ -ErrorAction Stop).TotalProcessorTime.TotalSeconds } catch { 0 }
        }) | Measure-Object -Sum).Sum, 2)
    }
}

$exePath = (Resolve-Path $Exe).Path
$dataPath = (Resolve-Path $DataDir).Path
$overridePath = Join-Path $env:APPDATA "cn.wait.orbit\data_dir_override.json"
if ($UseDataDirOverride) {
    if (Test-Path $overridePath) {
        Write-Host "AB_FAIL existing data_dir_override.json; refusing to overwrite"
        exit 2
    }
    New-Item -ItemType Directory -Force -Path (Split-Path $overridePath) | Out-Null
    $json = @{ data_dir = $dataPath } | ConvertTo-Json -Compress
    # PS 5.1 的 Set-Content -Encoding UTF8 会带 BOM，serde_json 解析会失败。
    [System.IO.File]::WriteAllText($overridePath, $json, (New-Object System.Text.UTF8Encoding($false)))
}

try {
    for ($run = 0; $run -lt $Runs; $run++) {
        $env:ORBIT_DATA_DIR = $dataPath
        $env:ORBIT_OPAQUE_WINDOW = "1"
        $sw = [System.Diagnostics.Stopwatch]::StartNew()
        $p = Start-Process -FilePath $exePath -PassThru `
            -RedirectStandardOutput "target/tmp/ab-$run.out" `
            -RedirectStandardError "target/tmp/ab-$run.log"
        $hwnd = Wait-Window $p $ClassPrefix 20000
        $startup = $sw.ElapsedMilliseconds
        if ($p.HasExited -or $hwnd -eq [IntPtr]::Zero) {
            Write-Host "AB_FAIL run=$run window not created"
            if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }
            continue
        }
        Start-Sleep -Milliseconds $SettleMs
        $early = Process-Tree $p.Id
        Start-Sleep -Milliseconds 6000
        $late = Process-Tree $p.Id
        $cpu0 = (Process-Tree $p.Id).cpu_s
        Start-Sleep -Seconds 5
        $cpu1 = (Process-Tree $p.Id).cpu_s
        # WebView2 子进程必须整树结束，否则下一轮会等旧 EBWebView 锁并抬高首帧。
        & taskkill /PID $p.Id /T /F 2>$null | Out-Null
        Start-Sleep -Seconds 3
        Write-Host ("AB_RUN exe={0} run={1} startup_ms={2} ws_early_mb={3} ws_late_mb={4} private_late_mb={5} idle_cpu_s={6} procs={7}" -f `
            (Split-Path $exePath -Leaf), $run, $startup, $early.ws_mb, $late.ws_mb, $late.private_mb, `
            [math]::Round($cpu1 - $cpu0, 2), $late.ids.Count)
    }
} finally {
    if ($UseDataDirOverride -and (Test-Path $overridePath)) {
        Remove-Item $overridePath -Force
    }
}

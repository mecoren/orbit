# NSH three-shell parity screenshot capture (Windows, packaged app + UIA + PrintWindow).
#
# Usage (from apps/desktop-nsh):
#   powershell -ExecutionPolicy Bypass -File scripts/capture-screens.ps1 `
#     -Exe .nsh/out/Orbit/Orbit.exe -FixtureDir target/tmp/parity-fixture `
#     -OutDir ../../docs/screenshots/parity/nsh
#
# Each scene gets a fresh temp data dir copied from FixtureDir (orbit.db* only) and a fresh
# process. Clicks are accessible names from perf-metrics/three-shell-scenes.json (`nsh.clicks`).
# Screenshots go to the gitignored docs/screenshots directory; manifest sits next to them.

param(
    [string]$Exe = ".nsh/out/Orbit/Orbit.exe",
    [string]$FixtureDir = "target/tmp/parity-fixture",
    [string]$OutDir = "../../docs/screenshots/parity/nsh",
    [string]$Scenes = "../../perf-metrics/three-shell-scenes.json",
    [int]$WaitMs = 15000,
    [string]$Only = ""
)

$ErrorActionPreference = "Stop"
if (-not (Test-Path $Exe)) { throw "missing NSH package executable: $Exe" }
if (-not (Test-Path (Join-Path $FixtureDir "orbit.db"))) { throw "missing fixture orbit.db in $FixtureDir" }
$exePath = (Resolve-Path $Exe).Path
$fixturePath = (Resolve-Path $FixtureDir).Path
$appDir = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$tempRoot = Join-Path $appDir "target\tmp"
New-Item -ItemType Directory -Force -Path $tempRoot | Out-Null
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$outPath = (Resolve-Path $OutDir).Path

Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class NshShotDpi {
    [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr context);
}
public class NshShotWin {
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hWnd, IntPtr hdc, uint flags);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr hWnd, IntPtr insertAfter, int x, int y, int cx, int cy, uint flags);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
}
"@
[void][NshShotDpi]::SetProcessDpiAwarenessContext([IntPtr]::new(-4))

function Click-UiaName([IntPtr]$hwnd, [string]$name) {
    $root = [System.Windows.Automation.AutomationElement]::FromHandle($hwnd)
    $cond = New-Object System.Windows.Automation.AndCondition(
        (New-Object System.Windows.Automation.PropertyCondition(
            [System.Windows.Automation.AutomationElement]::NameProperty, $name)),
        (New-Object System.Windows.Automation.PropertyCondition(
            [System.Windows.Automation.AutomationElement]::ControlTypeProperty,
            [System.Windows.Automation.ControlType]::Button)))
    $el = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $cond)
    if (-not $el) { throw "UIA button not found: $name" }
    $invoke = $null
    if ($el.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$invoke)) {
        $invoke.Invoke()
        return
    }
    $rect = $el.Current.BoundingRectangle
    $x = [int]($rect.Left + $rect.Width / 2)
    $y = [int]($rect.Top + $rect.Height / 2)
    [void][NshShotWin]::SetForegroundWindow($hwnd)
    Start-Sleep -Milliseconds 120
    [void][NshShotWin]::SetCursorPos($x, $y)
    [NshShotWin]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero)
    [NshShotWin]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
}

function Save-WindowPng([IntPtr]$hwnd, [string]$file) {
    $rect = New-Object NshShotWin+RECT
    if (-not [NshShotWin]::GetWindowRect($hwnd, [ref]$rect)) { throw "GetWindowRect failed" }
    $w = [Math]::Max(1, $rect.Right - $rect.Left)
    $h = [Math]::Max(1, $rect.Bottom - $rect.Top)
    $bmp = New-Object System.Drawing.Bitmap($w, $h)
    # NSH 的 Mica/DirectComposition 窗口上 PrintWindow(PW_RENDERFULLCONTENT) 会长时间阻塞；
    # 采集走前台置顶 + 屏幕拷贝（仅本机可见桌面验收用）。
    [void][NshShotWin]::SetWindowPos($hwnd, [IntPtr]::new(-1), 0, 0, 0, 0, 0x0003)
    [void][NshShotWin]::SetForegroundWindow($hwnd)
    Start-Sleep -Milliseconds 450
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($rect.Left, $rect.Top, 0, 0, (New-Object System.Drawing.Size($w, $h)))
    $g.Dispose()
    [void][NshShotWin]::SetWindowPos($hwnd, [IntPtr]::new(-2), 0, 0, 0, 0, 0x0003)
    $bmp.Save($file, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    return @{ width = $w; height = $h }
}

$sceneSpec = Get-Content -Raw -Encoding UTF8 $Scenes | ConvertFrom-Json
$manifest = [ordered]@{
    shell = "nsh"
    generatedAt = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
    scenarios = [ordered]@{}
}
$failed = 0
foreach ($scene in $sceneSpec.scenes) {
    if ($Only -ne "" -and -not $scene.id.StartsWith($Only)) { continue }
    if (-not $scene.nsh.capture) { continue }
    $dataDir = Join-Path $tempRoot ("nsh-capture-" + $scene.id + "-" + $PID)
    if (Test-Path $dataDir) { Remove-Item -Recurse -Force $dataDir }
    New-Item -ItemType Directory -Force -Path $dataDir | Out-Null
    Get-ChildItem -Path $fixturePath -Filter "orbit.db*" | Copy-Item -Destination $dataDir -Force
    $env:ORBIT_DATA_DIR = $dataDir
    $env:ORBIT_OPAQUE_WINDOW = "1"
    $proc = Start-Process -FilePath $exePath -PassThru `
        -RedirectStandardOutput (Join-Path $outPath ($scene.id + ".out.log")) `
        -RedirectStandardError (Join-Path $outPath ($scene.id + ".err.log"))
    try {
        $deadline = [DateTime]::UtcNow.AddMilliseconds($WaitMs)
        $hwnd = [IntPtr]::Zero
        while ([DateTime]::UtcNow -lt $deadline) {
            Start-Sleep -Milliseconds 100
            $proc.Refresh()
            if ($proc.HasExited) { throw "process exited before window appeared" }
            if ($proc.MainWindowHandle -ne [IntPtr]::Zero) { $hwnd = $proc.MainWindowHandle; break }
        }
        if ($hwnd -eq [IntPtr]::Zero) { throw "main window not found" }
        Start-Sleep -Milliseconds 1800
        foreach ($name in @($scene.nsh.clicks)) {
            Click-UiaName $hwnd $name
            Start-Sleep -Milliseconds 700
        }
        $outFile = Join-Path $outPath ($scene.id + ".png")
        $size = Save-WindowPng $hwnd $outFile
        $sha = (Get-FileHash -Algorithm SHA256 $outFile).Hash.ToLowerInvariant()
        $manifest.scenarios[$scene.id] = [ordered]@{
            file = ($scene.id + ".png")
            width = $size.width
            height = $size.height
            sha256 = $sha
            clicks = @($scene.nsh.clicks)
        }
        Write-Host "CAPTURE_OK $($scene.id) $($size.width)x$($size.height)"
    } catch {
        Write-Host "CAPTURE_FAIL $($scene.id): $($_.Exception.Message)"
        $failed += 1
    } finally {
        if (-not $proc.HasExited) { Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue }
        Start-Sleep -Milliseconds 400
    }
}
$manifest | ConvertTo-Json -Depth 6 | Set-Content -Encoding UTF8 (Join-Path $outPath "capture-manifest.json")
Write-Host ("CAPTURE_DONE " + ($manifest.scenarios.Count) + " scenarios, failed=" + $failed)
if ($failed -gt 0) { exit 1 }

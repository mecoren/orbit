# GPUI 最小视觉回归基线（Windows；PrintWindow + 64 位 dHash）
#
# 用法：
#   powershell -ExecutionPolicy Bypass -File scripts/visual-baseline.ps1 -Record   # 重建基线
#   powershell -ExecutionPolicy Bypass -File scripts/visual-baseline.ps1          # 校验基线
#
# 口径：6 个固定场景（亮暗 × 1280×832/900×600 × 列表/看板/详情），
# 按宿主真实 DPI 渲染（生产不可伪造 scale）；断言 PNG 尺寸与 64 位 dHash
# 汉明距离（maxDistance）内。基线是结构回归哨兵，不替代像素级目检。

param(
    [string]$Exe = "target/release/orbit-gpui.exe",
    [string]$DataDir = "target/tmp/gpui20k",
    [string]$BaselineFile = "scripts/visual-baseline.json",
    [string]$OutDir = "target/tmp/visual-baseline",
    [switch]$Record
)

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class OrbitVisualDpi {
    [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr context);
}
"@
if (-not [OrbitVisualDpi]::SetProcessDpiAwarenessContext([IntPtr]::new(-4))) {
    [OrbitVisualDpi]::SetProcessDpiAwarenessContext([IntPtr]::new(-2)) | Out-Null
}
Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public class OrbitVisual {
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hWnd, IntPtr hdc, uint flags);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumWindowsProc callback, IntPtr extraData);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint processId);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr hWnd, StringBuilder name, int count);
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

$exePath = (Resolve-Path $Exe).Path
$dataPath = (Resolve-Path $DataDir).Path
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$outPath = (Resolve-Path $OutDir).Path
$baselinePath = if ([System.IO.Path]::IsPathRooted($BaselineFile)) { $BaselineFile } else {
    Join-Path (Get-Location) $BaselineFile
}

$scenarios = @(
    @{ Name = "list-light-1280"; Window = "1280x832"; Env = @{ ORBIT_THEME = "light"; ORBIT_START_PAGE = "todo"; ORBIT_START_VIEW = "list" } },
    @{ Name = "list-dark-1280"; Window = "1280x832"; Env = @{ ORBIT_THEME = "dark"; ORBIT_START_PAGE = "todo"; ORBIT_START_VIEW = "list" } },
    @{ Name = "list-light-900"; Window = "900x600"; Env = @{ ORBIT_THEME = "light"; ORBIT_START_PAGE = "todo"; ORBIT_START_VIEW = "list" } },
    @{ Name = "list-dark-900"; Window = "900x600"; Env = @{ ORBIT_THEME = "dark"; ORBIT_START_PAGE = "todo"; ORBIT_START_VIEW = "list" } },
    @{ Name = "kanban-light-1280"; Window = "1280x832"; Env = @{ ORBIT_THEME = "light"; ORBIT_START_PAGE = "todo"; ORBIT_START_VIEW = "kanban" } },
    @{ Name = "detail-dark-1280"; Window = "1280x832"; Env = @{ ORBIT_THEME = "dark"; ORBIT_START_PAGE = "todo"; ORBIT_START_VIEW = "list"; ORBIT_START_DETAIL = "1" } }
)

function Get-DHash([string]$Path) {
    $bmp = New-Object System.Drawing.Bitmap $Path
    $small = New-Object System.Drawing.Bitmap 9, 8
    $g = [System.Drawing.Graphics]::FromImage($small)
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.DrawImage($bmp, 0, 0, 9, 8)
    $g.Dispose()
    $bits = New-Object System.Text.StringBuilder
    for ($y = 0; $y -lt 8; $y++) {
        for ($x = 0; $x -lt 8; $x++) {
            $a = $small.GetPixel($x, $y)
            $b = $small.GetPixel($x + 1, $y)
            $la = 0.299 * $a.R + 0.587 * $a.G + 0.114 * $a.B
            $lb = 0.299 * $b.R + 0.587 * $b.G + 0.114 * $b.B
            [void]$bits.Append($(if ($lb -gt $la) { "1" } else { "0" }))
        }
    }
    $str = $bits.ToString()
    $hex = New-Object System.Text.StringBuilder
    for ($i = 0; $i -lt 64; $i += 4) {
        $n = 0
        for ($j = 0; $j -lt 4; $j++) {
            if ($str[$i + $j] -eq "1") { $n += (1 -shl (3 - $j)) }
        }
        [void]$hex.Append($n.ToString("x"))
    }
    $small.Dispose()
    $bmp.Dispose()
    return $hex.ToString()
}

function Get-Hamming([string]$A, [string]$B) {
    if ($A.Length -ne $B.Length) { return 64 }
    $dist = 0
    for ($i = 0; $i -lt $A.Length; $i++) {
        $x = [Convert]::ToInt32($A[$i], 16) -bxor [Convert]::ToInt32($B[$i], 16)
        while ($x -ne 0) {
            $dist += $x -band 1
            $x = $x -shr 1
        }
    }
    return $dist
}

function Invoke-Scenario($Scenario) {
    Get-Process orbit-gpui -ErrorAction SilentlyContinue | Stop-Process -Force
    Start-Sleep -Milliseconds 500
    foreach ($entry in (Get-ChildItem Env: | Where-Object { $_.Name -like "ORBIT_*" })) {
        Remove-Item "Env:\$($entry.Name)" -ErrorAction SilentlyContinue
    }
    $env:ORBIT_DATA_DIR = $dataPath
    $env:ORBIT_OPAQUE_WINDOW = "1"
    $env:ORBIT_START_WINDOW = $Scenario.Window
    $env:RUST_LOG = "error"
    foreach ($key in $Scenario.Env.Keys) { Set-Item -Path "Env:\$key" -Value $Scenario.Env[$key] }
    $p = Start-Process -FilePath $exePath -PassThru `
        -RedirectStandardOutput (Join-Path $outPath "$($Scenario.Name).out") `
        -RedirectStandardError (Join-Path $outPath "$($Scenario.Name).err")
    $hwnd = [IntPtr]::Zero
    for ($i = 0; $i -lt 500; $i++) {
        Start-Sleep -Milliseconds 40
        $p.Refresh()
        if ($p.HasExited) { break }
        $hwnd = [OrbitVisual]::ForProcess([uint32]$p.Id)
        if ($hwnd -ne [IntPtr]::Zero) { break }
    }
    if ($p.HasExited -or $hwnd -eq [IntPtr]::Zero) {
        if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }
        throw "window not created for $($Scenario.Name)"
    }
    Start-Sleep -Milliseconds 1800
    $p.Refresh()
    $rect = New-Object OrbitVisual+RECT
    [OrbitVisual]::GetWindowRect($hwnd, [ref]$rect) | Out-Null
    $w = $rect.Right - $rect.Left
    $h = $rect.Bottom - $rect.Top
    $bmp = New-Object System.Drawing.Bitmap $w, $h
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $hdc = $g.GetHdc()
    $printed = [OrbitVisual]::PrintWindow($hwnd, $hdc, 2)
    $g.ReleaseHdc($hdc)
    $g.Dispose()
    $file = Join-Path $outPath "$($Scenario.Name).png"
    $bmp.Save($file, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
    if (-not $printed) { throw "PrintWindow failed for $($Scenario.Name)" }
    $bytes = (Get-Item $file).Length
    return [pscustomobject]@{
        width = $w
        height = $h
        bytes = $bytes
        dhash = (Get-DHash $file)
        window = $Scenario.Window
    }
}

$results = [ordered]@{}
foreach ($scenario in $scenarios) {
    try {
        $results[$scenario.Name] = Invoke-Scenario $scenario
        Write-Host "captured $($scenario.Name) $($results[$scenario.Name].width)x$($results[$scenario.Name].height) bytes=$($results[$scenario.Name].bytes) dhash=$($results[$scenario.Name].dhash)"
    } catch {
        Write-Host "VISUAL_BASELINE_FAIL $($scenario.Name): $($_.Exception.Message)"
        exit 1
    }
}

if ($Record) {
    $payload = [ordered]@{
        version = 1
        maxDistance = 6
        generatedAt = (Get-Date).ToString("yyyy-MM-dd")
        exe = (Split-Path -Leaf $exePath)
        scenarios = $results
    }
    $json = $payload | ConvertTo-Json -Depth 6
    [System.IO.File]::WriteAllText($baselinePath, $json, (New-Object System.Text.UTF8Encoding($false)))
    Write-Host "VISUAL_BASELINE_RECORDED scenarios=$($scenarios.Count) file=$baselinePath"
    exit 0
}

if (-not (Test-Path $baselinePath)) {
    Write-Host "VISUAL_BASELINE_FAIL missing baseline: $baselinePath（先跑 -Record）"
    exit 1
}
$baseline = Get-Content $baselinePath -Raw | ConvertFrom-Json
$maxDistance = [int]$baseline.maxDistance
$failed = 0
foreach ($scenario in $scenarios) {
    $expected = $baseline.scenarios.$($scenario.Name)
    $actual = $results[$scenario.Name]
    if (-not $expected) {
        Write-Host "FAIL $($scenario.Name): baseline 缺该场景"
        $failed++
        continue
    }
    $dist = Get-Hamming $expected.dhash $actual.dhash
    $dimOk = ($expected.width -eq $actual.width -and $expected.height -eq $actual.height)
    if ($dimOk -and $dist -le $maxDistance) {
        Write-Host "ok   $($scenario.Name) $($actual.width)x$($actual.height) dHash=$dist"
    } else {
        Write-Host "FAIL $($scenario.Name): size=$($actual.width)x$($actual.height) expect=$($expected.width)x$($expected.height) dHash=$dist max=$maxDistance"
        $failed++
    }
}
if ($failed -gt 0) {
    Write-Host "VISUAL_BASELINE_FAIL scenarios=$($scenarios.Count) failed=$failed"
    exit 1
}
Write-Host "VISUAL_BASELINE_OK scenarios=$($scenarios.Count) maxDistance=$maxDistance"
exit 0

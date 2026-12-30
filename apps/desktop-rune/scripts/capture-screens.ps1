# Rune 三壳对照截图采集（Windows 本机；无头 --snap/--script）。
#
# 用法（在 apps/desktop-rune 下）：
#   powershell -ExecutionPolicy Bypass -File scripts/capture-screens.ps1 `
#     -Exe target/debug/orbit-rune.exe -DataDir target/tmp/rune-parity-data `
#     -OutDir ../../docs/screenshots/parity/rune
#
# 前提：Exe 以 `cargo build --features tooling` 构建；DataDir 为测试夹具目录
# （例如 seed_demo 生成），严禁指向正式数据目录。每个场景独立进程，截图写入已忽略的
# docs/screenshots/，同目录生成 capture-manifest.json 供三壳对照脚本读取。

param(
    [string]$Exe = "target/debug/orbit-rune.exe",
    [string]$DataDir = "target/tmp/rune-parity-data",
    [string]$OutDir = "../../docs/screenshots/parity/rune",
    [string]$Scenes = "../../perf-metrics/three-shell-scenes.json",
    [string]$Size = "1280x832",
    [string]$Settle = "1.2",
    [string]$Only = ""
)

$ErrorActionPreference = "Stop"
if (-not (Test-Path $Exe)) { throw "missing Rune executable: $Exe (cargo build --features tooling)" }
if (-not (Test-Path $DataDir)) { throw "missing fixture data dir: $DataDir (use cargo run --example seed_demo)" }
$exePath = (Resolve-Path $Exe).Path
$dataPath = (Resolve-Path $DataDir).Path
$tempRoot = Join-Path (Resolve-Path (Join-Path $PSScriptRoot "..\target\tmp")).Path "captures"
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$outPath = (Resolve-Path $OutDir).Path
Add-Type -AssemblyName System.Drawing

# 场景来自三壳共享清单；Rune 只取 rune.taps（键名与 apps/desktop-rune 的 .key(...) 同源）。
$rawScenes = Get-Content -LiteralPath $Scenes -Raw -Encoding UTF8
$sceneSpec = $rawScenes | ConvertFrom-Json
$scenarios = @()
foreach ($scene in $sceneSpec.scenes) {
    if ($Only -ne "" -and -not $scene.id.StartsWith($Only)) { continue }
    $scenarios += @{ Name = $scene.id; Taps = @($scene.rune.taps); Theme = $scene.theme }
}
Write-Host ("SCENES_LOADED " + $scenarios.Count + " from " + $Scenes)

$manifest = [ordered]@{
    shell = "rune"
    size = $Size
    generatedAt = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
    scenarios = [ordered]@{}
}
$failed = 0
foreach ($scenario in $scenarios) {
    if ($Only -ne "" -and -not $scenario.Name.StartsWith($Only)) { continue }
    $scriptPath = Join-Path $outPath ($scenario.Name + ".script.json")
    $events = @()
    $t = 0.25
    foreach ($key in $scenario.Taps) {
        $events += [ordered]@{ t = $t; type = "tap"; key = $key }
        $t += 0.3
    }
    $json = if ($events.Count -eq 0) { "[]" } else { ConvertTo-Json -InputObject @($events) -Depth 4 }
    [IO.File]::WriteAllText($scriptPath, $json, (New-Object System.Text.UTF8Encoding($false)))
    $outFile = Join-Path $outPath ($scenario.Name + ".png")
    if (Test-Path $outFile) { Remove-Item -Force $outFile }
    # 每个场景独立数据目录，避免主题/视图等设置串场；只复制夹具 DB 并写固定主题。
    New-Item -ItemType Directory -Force -Path $tempRoot | Out-Null
    $runDir = Join-Path $tempRoot ("rune-capture-" + $scenario.Name + "-" + $PID)
    if (Test-Path $runDir) { Remove-Item -Recurse -Force $runDir }
    New-Item -ItemType Directory -Force -Path $runDir | Out-Null
    Get-ChildItem -LiteralPath $dataPath -Filter "orbit.db*" | Copy-Item -Destination $runDir -Force
    $baseSettings = Join-Path $dataPath "rune_settings.json"
    $settingsJson = if (Test-Path $baseSettings) { Get-Content -LiteralPath $baseSettings -Raw -Encoding UTF8 } else { '{"theme_mode":"light"}' }
    $settingsJson = [regex]::Replace($settingsJson, '"theme_mode"\s*:\s*"[^"]+"', '"theme_mode": "' + $scenario.Theme + '"')
    $settingsJson = [regex]::Replace($settingsJson, '"theme_preset"\s*:\s*"[^"]+"', '"theme_preset": "default"')
    if ($settingsJson -notmatch '"theme_mode"') { $settingsJson = $settingsJson.TrimEnd('}') + ',"theme_mode":"' + $scenario.Theme + '"}' }
    [IO.File]::WriteAllText((Join-Path $runDir "rune_settings.json"), $settingsJson, (New-Object System.Text.UTF8Encoding($false)))
    $env:ORBIT_DATA_DIR = $runDir
    $env:ORBIT_OPAQUE_WINDOW = "1"
    $env:RUST_LOG = "error"
    $logFile = Join-Path $outPath ($scenario.Name + ".log")
    $errFile = Join-Path $outPath ($scenario.Name + ".err.log")
    $treeFile = Join-Path $outPath ($scenario.Name + ".tree.json")
    $args = "--snap `"$outFile`" --tree `"$treeFile`" --size $Size --settle $Settle --script `"$scriptPath`""
    $p = Start-Process -FilePath $exePath -ArgumentList $args -PassThru -Wait -RedirectStandardOutput $logFile -RedirectStandardError $errFile
    $exit = $p.ExitCode
    if ($exit -ne 0 -or -not (Test-Path $outFile)) {
        Write-Host "CAPTURE_FAIL $($scenario.Name) exit=$exit"
        $failed += 1
        continue
    }
    $img = [System.Drawing.Image]::FromFile($outFile)
    $width = $img.Width
    $height = $img.Height
    $img.Dispose()
    $sha = (Get-FileHash -Algorithm SHA256 $outFile).Hash.ToLowerInvariant()
    $manifest.scenarios[$scenario.Name] = [ordered]@{
        file = ($scenario.Name + ".png")
        tree = ($scenario.Name + ".tree.json")
        width = $width
        height = $height
        sha256 = $sha
        theme = $scenario.Theme
        taps = $scenario.Taps
    }
    Write-Host "CAPTURE_OK $($scenario.Name) ${width}x${height}"
}
$manifestPath = Join-Path $outPath "capture-manifest.json"
$manifest | ConvertTo-Json -Depth 6 | Set-Content -Encoding UTF8 $manifestPath
Write-Host ("CAPTURE_DONE " + ($manifest.scenarios.Count) + " scenarios, failed=" + $failed)
if ($failed -gt 0) { exit 1 }


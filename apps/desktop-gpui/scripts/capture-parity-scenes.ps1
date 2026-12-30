# GPUI reference capture for the shared three-shell parity scenes.
#
# Usage (from apps/desktop-gpui):
#   powershell -ExecutionPolicy Bypass -File scripts/capture-parity-scenes.ps1 `
#     -Exe target/debug/orbit-gpui.exe -DataDir target/tmp/parity-fixture `
#     -OutDir ../../docs/screenshots/parity/gpui
#
# Delegates to capture-screens.ps1 (PrintWindow) for each mapped scenario, then renames
# the output to the shared scene id in perf-metrics/three-shell-scenes.json.

param(
    [string]$Exe = "target/debug/orbit-gpui.exe",
    [string]$DataDir = "target/tmp/parity-fixture",
    [string]$OutDir = "../../docs/screenshots/parity/gpui",
    [int]$SettleMs = 2000,
    [string]$Only = ""
)

$ErrorActionPreference = "Stop"
if (-not (Test-Path $Exe)) { throw "missing GPUI executable: $Exe" }
if (-not (Test-Path (Join-Path $DataDir "orbit.db"))) { throw "missing fixture orbit.db in $DataDir" }
$exePath = (Resolve-Path $Exe).Path
$dataPath = (Resolve-Path $DataDir).Path
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$outPath = (Resolve-Path $OutDir).Path
$capture = Join-Path $PSScriptRoot "capture-screens.ps1"
Add-Type -AssemblyName System.Drawing

# target scene id in three-shell-scenes.json -> scenario name prefix in capture-screens.ps1
$map = @(
    @{ Target = "01-todo-list-light"; Source = "01-todo-list-light" },
    @{ Target = "02-todo-list-dark"; Source = "02-todo-list-dark" },
    @{ Target = "03-todo-board"; Source = "03-todo-kanban" },
    @{ Target = "04-todo-calendar"; Source = "06-calendar-month" },
    @{ Target = "05-settings-appearance"; Source = "16-settings-appearance" },
    @{ Target = "06-about"; Source = "15-about" },
    @{ Target = "07-stats"; Source = "11-stats" },
    @{ Target = "08-trash"; Source = "12-trash" }
)

$manifest = [ordered]@{
    shell = "gpui"
    generatedAt = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
    scenarios = [ordered]@{}
}
$manifestPath = Join-Path $outPath "capture-manifest.json"
if ($Only -ne "" -and (Test-Path $manifestPath)) {
    $existing = Get-Content -LiteralPath $manifestPath -Raw -Encoding UTF8 | ConvertFrom-Json
    foreach ($prop in $existing.scenarios.PSObject.Properties) {
        $manifest.scenarios[$prop.Name] = $prop.Value
    }
}
$failed = 0
foreach ($entry in $map) {
    if ($Only -ne "" -and -not $entry.Target.StartsWith($Only)) { continue }
    $srcPng = Join-Path $outPath ($entry.Source + ".png")
    if (Test-Path $srcPng) { Remove-Item -Force $srcPng }
    & $capture -Exe $exePath -DataDir $dataPath -OutDir $outPath -SettleMs $SettleMs -Only $entry.Source | Out-Host
    if (-not (Test-Path $srcPng)) {
        Write-Host "CAPTURE_FAIL $($entry.Target) from $($entry.Source)"
        $failed += 1
        continue
    }
    $dstPng = Join-Path $outPath ($entry.Target + ".png")
    if ([IO.Path]::GetFullPath($srcPng) -ne [IO.Path]::GetFullPath($dstPng)) {
        if (Test-Path $dstPng) { Remove-Item -Force $dstPng }
        Move-Item -Force -LiteralPath $srcPng -Destination $dstPng
    }
    $img = [System.Drawing.Image]::FromFile($dstPng)
    $w = $img.Width
    $h = $img.Height
    $img.Dispose()
    $sha = (Get-FileHash -Algorithm SHA256 $dstPng).Hash.ToLowerInvariant()
    $manifest.scenarios[$entry.Target] = [ordered]@{
        file = ($entry.Target + ".png")
        width = $w
        height = $h
        sha256 = $sha
        sourceScenario = $entry.Source
    }
    Write-Host "CAPTURE_OK $($entry.Target) $($w)x$($h)"
}
$manifest | ConvertTo-Json -Depth 6 | Set-Content -Encoding UTF8 $manifestPath
Write-Host ("CAPTURE_DONE " + ($manifest.scenarios.Count) + " scenarios, failed=" + $failed)
if ($failed -gt 0) { exit 1 }

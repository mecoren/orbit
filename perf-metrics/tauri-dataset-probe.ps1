# Tauri 50k/100k 数据集真机入口（Windows 本机；release exe）
#
# 背景：memory3 的 A 段固定默认数据目录、只覆盖 20k；Tauri 的 50k/100k
# 读数复用 GPUI/ Rune 同源 seed 库，但必须经 `data_dir_override.json`
# 指向夹具库，且启动前后要清理覆盖文件。ab-probe.ps1 已具备该语义
# （-UseDataDirOverride），这里只做「前置检查 + 固定 Tauri 口径」的薄封装，
# 避免每次手写一长串参数。
#
# 用法：
#   # 1) 用 GPUI seed 生成同源库（三壳共用同一 schema）
#   apps/desktop-gpui/target/release/examples/seed.exe target/tmp/tauri-50k 50000
#   apps/desktop-gpui/target/release/examples/seed.exe target/tmp/tauri-100k 100000
#   # 2) 跑 Tauri 真机探针（窗口可见/稳态 WS/private/进程树/空闲 CPU）
#   powershell -ExecutionPolicy Bypass -File perf-metrics/tauri-dataset-probe.ps1 `
#     -DataDir target/tmp/tauri-50k -Runs 3
#
# 口径：与 docs/18ab §7 的 Tauri/GPUI A/B 一致；不替代 cold-start.mjs
# （后者测默认库的“首屏 marker”，两者不可互读）。

param(
    [Parameter(Mandatory = $true)][string]$DataDir,
    [string]$Exe = "apps/desktop-tauri/src-tauri/target/release/orbit.exe",
    [int]$Runs = 3
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$exePath = if ([System.IO.Path]::IsPathRooted($Exe)) { $Exe } else { Join-Path $root $Exe }
$dataPath = if ([System.IO.Path]::IsPathRooted($DataDir)) { $DataDir } else { Join-Path $root $DataDir }

if (-not (Test-Path $exePath)) {
    throw "缺少 Tauri release exe: $exePath (先 cd apps/desktop-tauri/src-tauri && cargo build --release)"
}
if (-not (Test-Path (Join-Path $dataPath "orbit.db"))) {
    throw "DataDir 下没有 orbit.db: $dataPath (先用 GPUI seed.exe 生成 50k/100k 同源库)"
}

$probe = Join-Path $root "apps/desktop-gpui/scripts/ab-probe.ps1"
if (-not (Test-Path $probe)) { throw "缺少 ab-probe.ps1: $probe" }

Write-Host "TAURI_DATASET_PROBE exe=$exePath data=$dataPath runs=$Runs"
& $probe -Exe $exePath -DataDir $dataPath -ClassPrefix "Tauri Window" -UseDataDirOverride -Runs $Runs

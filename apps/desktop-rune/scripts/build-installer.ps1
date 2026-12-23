# Rune Windows 安装包构建（NSIS）
#
# 用法：
#   powershell -ExecutionPolicy Bypass -File scripts/build-installer.ps1
#   powershell -ExecutionPolicy Bypass -File scripts/build-installer.ps1 -Replace
#
# - 默认产出侧装包 Orbit-Rune_<ver>_x64-setup.exe（安装到
#   %LOCALAPPDATA%\Orbit Rune，与 Tauri/GPUI 版并存）；
# - -Replace 产出替换包 Orbit_<ver>_x64-setup.exe（覆盖
#   %LOCALAPPDATA%\Orbit\orbit.exe，沿用同一份用户数据）。
# - 版本号默认取 apps/desktop-tauri/package.json（版本单一来源），不用手填。

param(
    [string]$Version = "",
    [string]$Exe = "target/release/orbit-rune.exe",
    [string]$OutDir = "target/release",
    [switch]$Replace
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot

if (-not $Version) {
    $Pkg = Get-Content (Join-Path $Root "../../apps/desktop-tauri/package.json") -Raw | ConvertFrom-Json
    $Version = $Pkg.version
}
# -Exe 支持绝对路径、仓库根相对路径（CI）或 apps/desktop-rune 相对路径（本地）。
$ExeFull = if ([System.IO.Path]::IsPathRooted($Exe)) {
    $Exe
} elseif (Test-Path $Exe) {
    (Get-Item $Exe).FullName
} else {
    Join-Path $Root $Exe
}
if (-not (Test-Path $ExeFull)) {
    throw "缺少 Rune release 产物：$ExeFull（先跑 cargo build --release --features tooling）"
}

$ExePath = (Resolve-Path $ExeFull).Path
# -OutDir 同理：绝对路径 / 当前目录相对（CI） / apps/desktop-rune 相对（本地默认）。
$OutDirFull = if ([System.IO.Path]::IsPathRooted($OutDir)) {
    $OutDir
} elseif (Test-Path (Split-Path -Parent $OutDir)) {
    Join-Path (Get-Location) $OutDir
} else {
    Join-Path $Root $OutDir
}
$OutDirPath = [System.IO.Path]::GetFullPath($OutDirFull)
New-Item -ItemType Directory -Force -Path $OutDirPath | Out-Null
$OutName = if ($Replace) {
    "Orbit_${Version}_x64-setup.exe"
} else {
    "Orbit-Rune_${Version}_x64-setup.exe"
}
$OutPath = Join-Path $OutDirPath $OutName

$Candidates = @(
    "$env:LOCALAPPDATA\tauri\NSIS\makensis.exe",
    "$env:LOCALAPPDATA\tauri\nsis-3\makensis.exe",
    "${env:ProgramFiles(x86)}\NSIS\makensis.exe",
    "$env:ProgramFiles\NSIS\makensis.exe"
)
# 与 GPUI 安装器同口径：复用 electron-builder 缓存里的 NSIS（未单独装 NSIS 时）。
if (Test-Path "$env:LOCALAPPDATA\electron-builder\Cache") {
    $Candidates += Get-ChildItem "$env:LOCALAPPDATA\electron-builder\Cache" -Directory -Filter "nsis-*" -ErrorAction SilentlyContinue |
        ForEach-Object {
            Get-ChildItem $_.FullName -Recurse -Filter "makensis.exe" -ErrorAction SilentlyContinue |
                Select-Object -First 1 -ExpandProperty FullName
        } |
        Where-Object { $_ }
}
$Makensis = $Candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $Makensis) {
    $Cmd = Get-Command makensis -ErrorAction SilentlyContinue
    if ($Cmd) { $Makensis = $Cmd.Source }
}
if (-not $Makensis) {
    throw "未找到 makensis：安装 NSIS 或先跑一次 Tauri 构建让工具链下载 NSIS"
}

$Defines = @(
    "/DVERSION=$Version",
    "/DSOURCE_EXE=$ExePath",
    "/DOUT_FILE=$OutPath"
)
if ($Replace) { $Defines += "/DREPLACE" }

Write-Host "makensis: $Makensis"
Write-Host "version : $Version"
Write-Host "source  : $ExePath"
Write-Host "output  : $OutPath"
& $Makensis @Defines (Join-Path $Root "installer/orbit-rune.nsi")
if ($LASTEXITCODE -ne 0) {
    throw "makensis 失败（exit $LASTEXITCODE）"
}
if (-not (Test-Path $OutPath)) {
    throw "安装包未生成：$OutPath"
}
Write-Host "INSTALLER_OK: $OutPath ($((Get-Item $OutPath).Length) bytes)"

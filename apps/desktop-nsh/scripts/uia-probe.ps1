# NSH 壳可访问性探针（Windows UIA，读屏同源）
#
# 用法：powershell -ExecutionPolicy Bypass -File scripts/uia-probe.ps1
# （探针自起打包版 Orbit.exe + 临时数据目录，跑完自动结束进程并清理。
#   也可传 -ProcessId <pid> 对已启动进程只读检查。）
# 退出码：0 = 枚举到按钮/文本且名称含关键文案；1 = 找不到窗口或无 UIA 树。
param(
    [int]$ProcessId = 0,
    [string]$Exe = "",
    [int]$WaitMs = 15000
)

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes

$started = $null
$dataDir = $null
if ($ProcessId -eq 0) {
    if (-not $Exe) { $Exe = Join-Path $PSScriptRoot "..\.nsh\out\Orbit\Orbit.exe" }
    if (-not (Test-Path $Exe)) {
        Write-Host "UIA_FAIL missing package: $Exe"
        exit 2
    }
    $dataDir = Join-Path ([IO.Path]::GetTempPath()) ("orbit-nsh-uia-" + [Guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Force -Path $dataDir | Out-Null
    $env:ORBIT_DATA_DIR = $dataDir
    $started = Start-Process -FilePath (Resolve-Path $Exe).Path -PassThru
    $ProcessId = $started.Id
}

try {
    $proc = Get-Process -Id $ProcessId -ErrorAction SilentlyContinue
    if (-not $proc) { Write-Host "UIA_FAIL process missing"; exit 1 }
    $deadline = [DateTime]::UtcNow.AddMilliseconds($WaitMs)
    while ($proc.MainWindowHandle -eq [IntPtr]::Zero -and [DateTime]::UtcNow -lt $deadline) {
        Start-Sleep -Milliseconds 50
        $proc.Refresh()
    }
    if ($proc.MainWindowHandle -eq [IntPtr]::Zero) { Write-Host "UIA_FAIL window not found"; exit 1 }
    Start-Sleep -Seconds 2
    $root = [System.Windows.Automation.AutomationElement]::FromHandle($proc.MainWindowHandle)
    Write-Host ("UIA_ROOT name='" + $root.Current.Name + "' class='" + $root.Current.ClassName + "' type=" + $root.Current.ControlType.ProgrammaticName)

    function Count-Type($controlType) {
        $cond = New-Object System.Windows.Automation.PropertyCondition(
            [System.Windows.Automation.AutomationElement]::ControlTypeProperty, $controlType)
        $found = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $cond)
        return $found
    }
    $buttons = Count-Type ([System.Windows.Automation.ControlType]::Button)
    $checks = Count-Type ([System.Windows.Automation.ControlType]::CheckBox)
    $edits = Count-Type ([System.Windows.Automation.ControlType]::Edit)
    $texts = Count-Type ([System.Windows.Automation.ControlType]::Text)
    Write-Host ("UIA_COUNTS buttons=$($buttons.Count) checkboxes=$($checks.Count) edits=$($edits.Count) texts=$($texts.Count)")
    $names = @()
    foreach ($el in $buttons) { if ($el.Current.Name) { $names += $el.Current.Name } }
    foreach ($el in $checks) { if ($el.Current.Name) { $names += $el.Current.Name } }
    foreach ($el in $edits) { if ($el.Current.Name) { $names += $el.Current.Name } }
    Write-Host ("UIA_NAMES " + (($names | Select-Object -First 20) -join " | "))
    if ($buttons.Count -eq 0 -and $checks.Count -eq 0 -and $edits.Count -eq 0) {
        Write-Host "UIA_FAIL no interactive elements exposed"
        exit 1
    }
    if ($names -match "完成|快速添加|设置|新建任务") {
        Write-Host "UIA_OK"
        exit 0
    }
    Write-Host "UIA_FAIL expected labels missing"
    exit 1
} finally {
    if ($started) {
        Stop-Process -Id $started.Id -Force -ErrorAction SilentlyContinue
        Start-Sleep -Milliseconds 500
    }
    if ($dataDir -and (Test-Path $dataDir)) {
        Remove-Item -Recurse -Force $dataDir -ErrorAction SilentlyContinue
    }
}

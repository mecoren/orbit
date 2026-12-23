# Rune 壳可访问性 / IME 探针（Windows UIA，读屏同源）
#
# 用法：先在交互桌面启动 Rune，再执行：
#   powershell -ExecutionPolicy Bypass -File scripts/uia-probe.ps1 -ProcessId <pid>
#
# 口径：
# - UIA：按 AutomationId `check-*` 找任务复选框，读 Name/ToggleState/Focusable，
#   调 TogglePattern.Toggle() 后轮询状态（行可能因完成移出当前视图）。
# - IME：聚焦搜索输入框（AutomationId `input`），尝试 Shift / Ctrl+Space 切中文
#   输入法，键入 "nihao " + 空格，读 ValuePattern；中文输入法未启用时如实打印
#   `IME_ENGLISH_ONLY`，不把环境缺失读成通过。
# 退出码：0 = UIA 复选框链路通过；1 = 找不到窗口/复选框/动作未生效。

param(
    [Parameter(Mandatory = $true)][int]$ProcessId,
    [switch]$SkipToggle
)

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type -AssemblyName System.Windows.Forms

$proc = Get-Process -Id $ProcessId -ErrorAction SilentlyContinue
if (-not $proc -or $proc.MainWindowHandle -eq [IntPtr]::Zero) {
    Write-Host "UIA_FAIL window not found for pid $ProcessId"
    exit 1
}
$hwnd = $proc.MainWindowHandle

function Read-Root {
    [System.Windows.Automation.AutomationElement]::FromHandle($hwnd)
}

$root = Read-Root
$checkboxCondition = New-Object System.Windows.Automation.PropertyCondition(
    [System.Windows.Automation.AutomationElement]::ControlTypeProperty,
    [System.Windows.Automation.ControlType]::CheckBox
)
$checkboxes = $root.FindAll(
    [System.Windows.Automation.TreeScope]::Descendants,
    $checkboxCondition
)
if ($checkboxes.Count -eq 0) {
    Write-Host "UIA_FAIL no checkbox exposed"
    exit 1
}

$first = $checkboxes.Item(0)
$id = $first.Current.AutomationId
$name = $first.Current.Name
$focusable = $first.Current.IsKeyboardFocusable
Write-Host "CHECKBOXES=$($checkboxes.Count) FIRST_ID=$id NAME=$name FOCUSABLE=$focusable"

if (-not $SkipToggle) {
    $toggle = $first.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern)
    $before = $toggle.Current.ToggleState
    $toggle.Toggle()
    $deadline = [DateTime]::UtcNow.AddSeconds(10)
    $after = "missing"
    while ([DateTime]::UtcNow -lt $deadline) {
        Start-Sleep -Milliseconds 250
        $now = (Read-Root).FindFirst(
            [System.Windows.Automation.TreeScope]::Descendants,
            (New-Object System.Windows.Automation.PropertyCondition(
                [System.Windows.Automation.AutomationElement]::AutomationIdProperty,
                $id
            ))
        )
        if (-not $now) { $after = "removed"; break }
        try {
            $state = $now.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Current.ToggleState
            if ($state -ne $before) { $after = $state.ToString(); break }
        } catch { }
    }
    Write-Host "TOGGLE before=$before after=$after"
    if ($after -eq "missing") {
        Write-Host "UIA_FAIL toggle state did not change"
        exit 1
    }
}

# IME 组合输入：只在找到搜索框时尝试；结果如实打印，环境不具备中文输入法不判失败。
$editCondition = New-Object System.Windows.Automation.PropertyCondition(
    [System.Windows.Automation.AutomationElement]::AutomationIdProperty,
    "input"
)
# 勾选后行重建会淘汰旧 UIA 元素；IME 前重新取一次根与输入框。
$edit = (Read-Root).FindFirst([System.Windows.Automation.TreeScope]::Descendants, $editCondition)
if (-not $edit) {
    Write-Host "IME_SKIP no search input"
    Write-Host "UIA_OK"
    exit 0
}

try {
    # SendKeys 只送到前台窗口：先把主窗激活到前台，再让输入框取焦。
    try { (New-Object -ComObject WScript.Shell).AppActivate($ProcessId) | Out-Null } catch { }
    Start-Sleep -Milliseconds 200
    $edit.SetFocus()
    Start-Sleep -Milliseconds 300
    # 常见中文输入法切换：Shift 或 Ctrl+Space；失败不阻断。
    [System.Windows.Forms.SendKeys]::SendWait("+")
    Start-Sleep -Milliseconds 200
    [System.Windows.Forms.SendKeys]::SendWait("^ ")
    Start-Sleep -Milliseconds 300
    [System.Windows.Forms.SendKeys]::SendWait("nihao ")
    Start-Sleep -Milliseconds 800
    # 输入后页头搜索框随查询词重建（memo 缓存失效），旧元素句柄已脱离树、
    # 所有 Pattern 都报「不支持的模式」——读值前按 AutomationId 重新取当前节点。
    $fresh = (Read-Root).FindFirst(
        [System.Windows.Automation.TreeScope]::Descendants,
        $editCondition
    )
    if (-not $fresh) { $fresh = $edit }
    try {
        $value = $fresh.GetCurrentPattern(
            [System.Windows.Automation.ValuePattern]::Pattern
        ).Current.Value
    } catch {
        # Rune 的输入框同时暴露 TextPattern；部分 UIA 客户端对 ValuePattern
        # 取不到时回落到文本范围读取（2026-12-14 探针实测）。
        $value = $fresh.GetCurrentPattern(
            [System.Windows.Automation.TextPattern]::Pattern
        ).DocumentRange.GetText(-1)
    }
    Write-Host "IME_VALUE=$value"
    if ($value -match "你好") {
        Write-Host "IME_OK"
    } else {
        Write-Host "IME_ENGLISH_ONLY（本机中文输入法未启用或 UIA 取值不含候选提交）"
    }
} catch {
    Write-Host "IME_SKIP $($_.Exception.Message)"
}

Write-Host "UIA_OK"

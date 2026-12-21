# GPUI 可访问性探针（Windows UIA / 读屏同源）
#
# 用法：powershell -ExecutionPolicy Bypass -File scripts/uia-probe.ps1 `
#          -Exe target/release/orbit-gpui.exe -DataDir target/tmp/uia-1k
#
# NVDA 在 Windows 上经 UIA 读取控件。本探针用 UIAutomationClient 直接读
# AccessKit 暴露的复选框：ControlType.CheckBox / Name / TogglePattern 状态，
# 再调用 TogglePattern.Toggle() 走读屏动作路径，确认状态翻转。
# VoiceOver/Orca 属 macOS/Linux 宿主，本机不可执行（见验收文档边界）。

param(
    [string]$Exe = "target/release/orbit-gpui.exe",
    [string]$DataDir = "target/tmp/uia-1k"
)

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type -AssemblyName System.Windows.Forms

Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public class OrbitUia {
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumWindowsProc callback, IntPtr extraData);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint processId);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr hWnd, StringBuilder name, int count);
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

function Wait-Window([System.Diagnostics.Process]$process, [int]$timeoutMs = 20000) {
    $hwnd = [IntPtr]::Zero
    for ($i = 0; $i -lt ($timeoutMs / 40); $i++) {
        Start-Sleep -Milliseconds 40
        $process.Refresh()
        if ($process.HasExited) { break }
        $hwnd = [OrbitUia]::ForProcess([uint32]$process.Id)
        if ($hwnd -ne [IntPtr]::Zero) { break }
    }
    return $hwnd
}

$exePath = (Resolve-Path $Exe).Path
$dataPath = (Resolve-Path $DataDir).Path
$env:ORBIT_DATA_DIR = $dataPath
$env:ORBIT_OPAQUE_WINDOW = "1"
$p = Start-Process -FilePath $exePath -PassThru `
    -RedirectStandardOutput "target/tmp/uia.out" `
    -RedirectStandardError "target/tmp/uia.log"
$hwnd = Wait-Window $p
if ($p.HasExited -or $hwnd -eq [IntPtr]::Zero) {
    Write-Host "UIA_FAIL window not created"
    if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }
    exit 1
}
Start-Sleep -Seconds 2

$root = [System.Windows.Automation.AutomationElement]::FromHandle($hwnd)
$condition = New-Object System.Windows.Automation.PropertyCondition(
    [System.Windows.Automation.AutomationElement]::ControlTypeProperty,
    [System.Windows.Automation.ControlType]::CheckBox
)
function Read-Checkboxes {
    # 每次重取根，避免 UIA 缓存把「勾选后行重建」读成旧状态。
    $root = [System.Windows.Automation.AutomationElement]::FromHandle($hwnd)
    $found = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $condition)
    $rows = @()
    foreach ($el in $found) {
        $name = $el.Current.Name
        $state = "none"
        $focusable = $false
        $hasFocus = $false
        $automationId = ""
        try {
            $toggle = $el.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern)
            $state = $toggle.Current.ToggleState.ToString()
        } catch {
            $state = "no-toggle-pattern"
        }
        try {
            $focusable = $el.Current.IsKeyboardFocusable
            $hasFocus = $el.Current.HasKeyboardFocus
            $automationId = $el.Current.AutomationId
        } catch { }
        $rows += [pscustomobject]@{
            name = $name
            state = $state
            focusable = $focusable
            hasFocus = $hasFocus
            automationId = $automationId
            element = $el
        }
    }
    return $rows
}

# 辅助控件快照：按钮/编辑框名称与可聚焦状态（G52：按钮无障碍名回归）。
function Read-Controls([System.Windows.Automation.ControlType]$Type) {
    $root = [System.Windows.Automation.AutomationElement]::FromHandle($hwnd)
    $cond = New-Object System.Windows.Automation.PropertyCondition(
        [System.Windows.Automation.AutomationElement]::ControlTypeProperty,
        $Type
    )
    $found = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $cond)
    $items = @()
    foreach ($el in $found) {
        $name = ""
        $id = ""
        $enabled = $false
        $focusable = $false
        try {
            $name = $el.Current.Name
            $id = $el.Current.AutomationId
            $enabled = $el.Current.IsEnabled
            $focusable = $el.Current.IsKeyboardFocusable
        } catch { }
        $items += [pscustomobject]@{
            name = $name
            id = $id
            enabled = $enabled
            focusable = $focusable
        }
    }
    return $items
}

# 勾选后动作是异步写库 + reload + 行重建；固定 700/2000ms 都会撞上重建窗口。
# 轮询到状态变化，返回 ok / missing（行被重排移出可见窗） / timeout。
function Wait-CheckboxState([string]$Name, [string]$Expected, [int]$TimeoutMs = 10000) {
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    while ($sw.ElapsedMilliseconds -lt $TimeoutMs) {
        $now = @(Read-Checkboxes)
        $hit = $now | Where-Object { $_.name -eq $Name } | Select-Object -First 1
        if (-not $hit) {
            return [pscustomobject]@{ result = "missing"; ms = $sw.ElapsedMilliseconds }
        }
        if ($hit.state -eq $Expected) {
            return [pscustomobject]@{ result = "ok"; ms = $sw.ElapsedMilliseconds }
        }
        Start-Sleep -Milliseconds 250
    }
    return [pscustomobject]@{ result = "timeout"; ms = $TimeoutMs }
}

# 数据库复核：UIA 树是呈现层，动作是否真正落到 core 以库为准。
# 用 AutomationId 里的数值任务 id（task-checkbox-<id>）查库，避开
# PowerShell → 32 位 sqlite3 的中文参数编码问题。
# sqlite3 不在 PATH 时返回 $null，不把环境缺失读成失败。
function Query-TaskDoneById([int]$Id) {
    $sqlite = Get-Command sqlite3 -ErrorAction SilentlyContinue
    if (-not $sqlite) { return $null }
    $src = Join-Path $dataPath "orbit.db"
    if (-not (Test-Path $src)) { return $null }
    $tmp = Join-Path $env:TEMP ("orbit-uia-" + [guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Force -Path $tmp | Out-Null
    Copy-Item "$src*" $tmp -ErrorAction SilentlyContinue
    $db = Join-Path $tmp "orbit.db"
    $old = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    try {
        $out = & $sqlite.Source $db "select done from todo_tasks where id=$Id limit 1;" 2>$null
        if ($LASTEXITCODE -ne 0 -or -not $out) { return $null }
        return ($out.Trim() -eq "1")
    } catch {
        return $null
    } finally {
        $ErrorActionPreference = $old
        Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
    }
}

$rows = @()
for ($i = 0; $i -lt 50 -and $rows.Count -eq 0; $i++) {
    Start-Sleep -Milliseconds 200
    $rows = @(Read-Checkboxes)
}

if ($rows.Count -eq 0) {
    Write-Host "UIA_FAIL no checkbox found"
    Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
    exit 1
}

$off = $rows | Where-Object { $_.state -eq "Off" } | Select-Object -First 1
$toggled = $false
$invoked = $false
$enabled = $false
$targetName = ""
$targetId = 0
$targetFocusable = $false
$toggleResult = "none"
$toggleMs = 0
$invokeResult = "none"
$invokeMs = 0
$dbAction = $null
$actionOk = $false
if ($off) {
    $targetName = $off.name
    if ($off.automationId -match '^task-checkbox-(\d+)$') {
        $targetId = [int]$matches[1]
    }
    $enabled = $off.element.Current.IsEnabled
    $targetFocusable = $off.focusable
    $beforeDone = if ($targetId -gt 0) { Query-TaskDoneById $targetId } else { $null }
    $toggle = $off.element.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern)
    $toggle.Toggle()
    # 勾选走异步写库 + reload；轮询到 On 或行移出可见窗，最多 10s。
    $wait = Wait-CheckboxState $targetName "On" 10000
    $toggleResult = $wait.result
    $toggleMs = $wait.ms
    $toggled = $toggleResult -eq "ok"
    $afterDone = if ($targetId -gt 0) { Query-TaskDoneById $targetId } else { $null }
    if ($beforeDone -ne $null -and $afterDone -ne $null) {
        $dbAction = ($beforeDone -eq $false -and $afterDone -eq $true)
    }
    if (-not $toggled -and -not $dbAction) {
        # 对照路径：TogglePattern 未翻转时试 InvokePattern，区分「App 没接到动作」
        # 与「accesskit_windows 的 Toggle→Click 适配问题」。
        try {
            $invoke = $off.element.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
            $invoke.Invoke()
            $wait = Wait-CheckboxState $targetName "On" 10000
            $invokeResult = $wait.result
            $invokeMs = $wait.ms
            $invoked = $invokeResult -eq "ok"
            $afterInvokeDone = if ($targetId -gt 0) { Query-TaskDoneById $targetId } else { $null }
            if ($afterInvokeDone -ne $null) {
                $dbAction = ($afterInvokeDone -eq $true)
            }
        } catch {
            $invokeResult = "unsupported"
        }
    }
}

# 纯键盘路径：UIA 聚焦另一个未勾选行 → 前台窗口 → 空格键触发。
# 行勾选框本身不是可聚焦元素（列表焦点在行/列表层），SetFocus 失败时
# 保留 keyboard_space=false 并继续出可访问性结果，不把探针变成假红。
$keyboard = $false
$keyboardNote = ""
$keyboardFocusable = $false
$keyboardTarget = $rows | Where-Object { $_.state -eq "Off" -and $_.element -ne $off.element } | Select-Object -First 1
if ($keyboardTarget) {
    $keyboardFocusable = $keyboardTarget.focusable
    try {
        $keyboardName = $keyboardTarget.name
        [OrbitUia]::SetForegroundWindow($hwnd) | Out-Null
        $keyboardTarget.element.SetFocus()
        Start-Sleep -Milliseconds 300
        [System.Windows.Forms.SendKeys]::SendWait(" ")
        $wait = Wait-CheckboxState $keyboardName "On" 10000
        $keyboard = $wait.result -eq "ok"
        if (-not $keyboard) { $keyboardNote = "state-" + $wait.result }
    } catch {
        $keyboardNote = "focus-not-focusable"
    }
}

# 额外无障碍断言：核心交互按钮（新建）在 UIA 树中按名称可见且可用。
$buttons = @(Read-Controls ([System.Windows.Automation.ControlType]::Button))
$edits = @(Read-Controls ([System.Windows.Automation.ControlType]::Edit))
$newButton = $buttons | Where-Object { $_.name -match "新建" -and $_.enabled } | Select-Object -First 1
$buttonNames = ($buttons | Where-Object { $_.name } | Select-Object -First 8 | ForEach-Object { $_.name }) -join " | "
$editNames = ($edits | Where-Object { $_.name } | Select-Object -First 3 | ForEach-Object { $_.name }) -join " | "
if (-not $newButton) {
    Write-Host ("UIA_EXTRA_FAIL buttons={0} edits={1} new_button=missing samples=[{2}]" -f $buttons.Count, $edits.Count, $buttonNames)
    Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
    exit 1
}
Write-Host ("UIA_EXTRA_OK buttons={0} edits={1} new_button=True button_samples=[{2}] edit_samples=[{3}]" -f $buttons.Count, $edits.Count, $buttonNames, $editNames)

Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
# 退出进程后再读库：运行期 WAL 可能让 32 位 sqlite3 读到空结果；
# 目标行在动作前是 Off，最终 done=1 即证明动作已落到 core。
if ($targetId -gt 0) {
    $finalDone = Query-TaskDoneById $targetId
    if ($finalDone -ne $null) {
        $dbAction = ($finalDone -eq $true)
    }
}
# UIA 呈现态与库动作分开报：目标完成后行被重排/虚拟化移出可见窗时，
# toggle_state=missing 但 db_action=True 才是真实通过。
$actionOk = $toggled -or ($dbAction -eq $true)

Write-Host ("UIA_RESULT checkboxes={0} off={1} on={2} enabled={3} focusable={4} target={5} action_ok={6} toggle_action={7} toggle_state={8} toggle_ms={9} invoke_action={10} invoke_state={11} invoke_ms={12} db_action={13} keyboard_space={14} keyboard_focusable={15} keyboard_note={16} sample=[{17}]" -f `
    $rows.Count, ($rows | Where-Object { $_.state -eq "Off" }).Count, `
    ($rows | Where-Object { $_.state -eq "On" }).Count, $enabled, $targetFocusable, $targetName, $actionOk, $toggled, $toggleResult, $toggleMs, `
    $invoked, $invokeResult, $invokeMs, $dbAction, $keyboard, $keyboardFocusable, $keyboardNote, `
    (($rows | Select-Object -First 5 | ForEach-Object { "$($_.name):$($_.state)" }) -join " | "))

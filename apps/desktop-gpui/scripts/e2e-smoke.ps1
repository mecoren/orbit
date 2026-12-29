# GPUI 到屏端到端冒烟（Windows UIA 真派发；release/debug exe）
#
# 用法：powershell -ExecutionPolicy Bypass -File scripts/e2e-smoke.ps1 `
#          -Exe target/release/orbit-gpui.exe -DataDir target/tmp/e2e-smoke-data
#
# 覆盖 docs/40 F7 / G-P2-1 的主路径到屏链路：
#   快速添加两条任务 → 勾选完成（隐藏已完成）→ 搜索过滤/清空 → 命令面板
#   → 设置页（字体家族下拉）→ 新建任务抽屉（Esc 不落库）→ 全部步骤有 UIA 断言。
# 只写临时数据目录；退出码 0 = 全链路通过；1 = 失败。

param(
    [string]$Exe = "target/release/orbit-gpui.exe",
    [string]$DataDir = "target/tmp/e2e-smoke-data"
)

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type -AssemblyName System.Windows.Forms

Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public class OrbitE2e {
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

$script:root = Resolve-Path $Exe
$dataPath = if ([System.IO.Path]::IsPathRooted($DataDir)) { $DataDir } else {
    Join-Path (Resolve-Path "target/tmp").Path $DataDir
}
if (Test-Path $dataPath) { Remove-Item $dataPath -Recurse -Force }
New-Item -ItemType Directory -Force -Path $dataPath | Out-Null
$env:ORBIT_DATA_DIR = $dataPath
$env:ORBIT_OPAQUE_WINDOW = "1"
$env:ORBIT_START_PAGE = "todo"
$env:ORBIT_START_VIEW = "list"
$env:RUST_LOG = "error"

$script:steps = 0
$script:fail = 0
function Check([string]$label, [bool]$ok, [string]$detail = "") {
    if ($ok) {
        Write-Host "ok   $label"
    } else {
        Write-Host "FAIL $label $detail"
        $script:fail++
    }
    $script:steps++
    [Console]::Out.Flush()
}

$p = Start-Process -FilePath $script:root -PassThru `
    -RedirectStandardOutput "target/tmp/e2e-smoke.out" `
    -RedirectStandardError "target/tmp/e2e-smoke.err"
$hwnd = [IntPtr]::Zero
for ($i = 0; $i -lt 500; $i++) {
    Start-Sleep -Milliseconds 40
    $p.Refresh()
    if ($p.HasExited) { break }
    $hwnd = [OrbitE2e]::ForProcess([uint32]$p.Id)
    if ($hwnd -ne [IntPtr]::Zero) { break }
}
if ($p.HasExited -or $hwnd -eq [IntPtr]::Zero) {
    Write-Host "E2E_SMOKE_FAIL window not created (exit=$($p.ExitCode))"
    if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }
    exit 1
}
[OrbitE2e]::SetForegroundWindow($hwnd) | Out-Null
Start-Sleep -Milliseconds 1200

function Root() {
    return [System.Windows.Automation.AutomationElement]::FromHandle($hwnd)
}

function Find-ById([string]$Id, [int]$TimeoutMs = 8000) {
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    while ($sw.ElapsedMilliseconds -lt $TimeoutMs) {
        $root = Root
        $cond = New-Object System.Windows.Automation.PropertyCondition(
            [System.Windows.Automation.AutomationElement]::AutomationIdProperty, $Id)
        $el = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $cond)
        if ($el) { return $el }
        Start-Sleep -Milliseconds 150
    }
    return $null
}

function Read-Checkboxes() {
    $root = Root
    $cond = New-Object System.Windows.Automation.PropertyCondition(
        [System.Windows.Automation.AutomationElement]::ControlTypeProperty,
        [System.Windows.Automation.ControlType]::CheckBox)
    $found = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $cond)
    $rows = @()
    foreach ($el in $found) {
        $name = ""
        $state = "none"
        $id = ""
        try {
            $name = $el.Current.Name
            $id = $el.Current.AutomationId
            $toggle = $el.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern)
            $state = $toggle.Current.ToggleState.ToString()
        } catch { }
        $rows += [pscustomobject]@{ name = $name; state = $state; id = $id; element = $el }
    }
    return $rows
}

function Wait-Checkbox([string]$NameContains, [bool]$Present, [int]$TimeoutMs = 10000, [string]$State = "") {
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    while ($sw.ElapsedMilliseconds -lt $TimeoutMs) {
        $rows = @(Read-Checkboxes)
        $hit = $rows | Where-Object { $_.name -like "*$NameContains*" } | Select-Object -First 1
        if ($Present) {
            if ($hit -and ($State -eq "" -or $hit.state -eq $State)) { return $hit }
        } else {
            if (-not $hit) { return $true }
        }
        Start-Sleep -Milliseconds 200
    }
    return $null
}

function Focus-Edit($edit) {
    [OrbitE2e]::SetForegroundWindow($hwnd) | Out-Null
    $edit.SetFocus()
    Start-Sleep -Milliseconds 120
}

function Set-EditValue([string]$Id, [string]$Value) {
    $edit = Find-ById $Id 5000
    if (-not $edit) { return $false }
    Focus-Edit $edit
    try {
        $vp = $edit.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)
        $vp.SetValue($Value)
    } catch {
        return $false
    }
    Start-Sleep -Milliseconds 250
    $now = Find-ById $Id 3000
    try {
        return ($now.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).Current.Value -eq $Value)
    } catch {
        return $false
    }
}

function Wait-EditValue([string]$Id, [string]$Value, [int]$TimeoutMs = 6000) {
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    while ($sw.ElapsedMilliseconds -lt $TimeoutMs) {
        $edit = Find-ById $Id 800
        if ($edit) {
            try {
                $current = $edit.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).Current.Value
                if ($current -eq $Value) { return $true }
            } catch { }
        }
        Start-Sleep -Milliseconds 200
    }
    return $false
}

$tag = "E2E-" + $p.Id
$taskA = "$tag-A"
$taskB = "$tag-B"
$drawerTask = "$tag-DRAWER"

try {
    # 1. 首屏就绪：快速添加输入框在 UIA 树中可见。
    $qa = Find-ById "quick-add-input" 20000
    Check "快速添加输入框可见" ($qa -ne $null)

    # 2. 快速添加两条任务（UIA ValuePattern 写输入框 + 回车提交）。
    if ($qa) {
        $wroteA = Set-EditValue "quick-add-input" $taskA
        Check "快速添加输入框写入任务 A" $wroteA
        Focus-Edit (Find-ById "quick-add-input" 2000)
        [System.Windows.Forms.SendKeys]::SendWait("{ENTER}")
        $hitA = Wait-Checkbox $taskA $true 10000
        Check "快速添加任务 A 落到列表" ($hitA -ne $null)
        # 提交成功后会异步 reset 输入框；必须等它清空再写 B，否则 B 被 reset 抹掉。
        [void](Wait-EditValue "quick-add-input" "" 8000)

        $wroteB = Set-EditValue "quick-add-input" $taskB
        Check "快速添加输入框写入任务 B" $wroteB
        Focus-Edit (Find-ById "quick-add-input" 2000)
        [System.Windows.Forms.SendKeys]::SendWait("{ENTER}")
        $hitB = Wait-Checkbox $taskB $true 10000
        Check "快速添加任务 B 落到列表" ($hitB -ne $null)
        Start-Sleep -Milliseconds 500
    }

    # 3. 勾选 A 完成：默认隐藏已完成 → 行从可见列表消失（或状态转 On）。
    $rowA = (Read-Checkboxes | Where-Object { $_.name -like "*$taskA*" } | Select-Object -First 1)
    if ($rowA) {
        try {
            $toggle = $rowA.element.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern)
            $toggle.Toggle()
        } catch {
            $invoke = $rowA.element.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
            $invoke.Invoke()
        }
        $gone = Wait-Checkbox $taskA $false 10000
        if (-not $gone) {
            $still = Read-Checkboxes | Where-Object { $_.name -like "*$taskA*" } | Select-Object -First 1
            $gone = ($still -and $still.state -eq "On")
        }
        Check "勾选完成 A（隐藏已完成/状态转 On）" ([bool]$gone)
    } else {
        Check "勾选完成 A（隐藏已完成/状态转 On）" $false "row A missing"
    }
    $rowB = (Read-Checkboxes | Where-Object { $_.name -like "*$taskB*" } | Select-Object -First 1)
    Check "未完成任务 B 仍在列表" ($rowB -ne $null)

    # 4. 搜索过滤：仅剩 B 命中；清空恢复。
    $search = Find-ById "search-input" 5000
    Check "页头搜索框可见" ($search -ne $null)
    if ($search) {
        $wroteSearch = Set-EditValue "search-input" $taskB
        Check "搜索框写入过滤词" $wroteSearch
        $filtered = $false
        $sw = [System.Diagnostics.Stopwatch]::StartNew()
        while ($sw.ElapsedMilliseconds -lt 10000) {
            $rows = @(Read-Checkboxes)
            if ($rows.Count -eq 1 -and $rows[0].name -like "*$taskB*") {
                $filtered = $true
                break
            }
            Start-Sleep -Milliseconds 200
        }
        Check "搜索过滤命中唯一任务 B" $filtered
        $cleared = Set-EditValue "search-input" ""
        Check "搜索框清空" $cleared
        Start-Sleep -Milliseconds 300
        $restored = Wait-Checkbox $taskB $true 6000
        Check "清空搜索恢复列表" ($restored -ne $null)
    }

    # 5. 命令面板：Ctrl+P 打开、输入框可见、Esc 关闭。
    [OrbitE2e]::SetForegroundWindow($hwnd) | Out-Null
    Start-Sleep -Milliseconds 100
    [System.Windows.Forms.SendKeys]::SendWait("^p")
    $palette = Find-ById "command-palette-input" 8000
    Check "命令面板打开（Ctrl+P）" ($palette -ne $null)
    if ($palette) {
        Start-Sleep -Milliseconds 250
        [System.Windows.Forms.SendKeys]::SendWait("{ESC}")
        Start-Sleep -Milliseconds 300
        $closed = Find-ById "command-palette-input" 2500
        Check "命令面板 Esc 关闭" ($closed -eq $null)
    }

    # 6. 设置页：Ctrl+, 打开，字体家族下拉框（本轮 U4）可见。
    [OrbitE2e]::SetForegroundWindow($hwnd) | Out-Null
    Start-Sleep -Milliseconds 100
    [System.Windows.Forms.SendKeys]::SendWait("^,")
    $font = Find-ById "settings-font-family-select" 6000
    Check "设置页打开且字体家族下拉可见（Ctrl+,）" ($font -ne $null)

    # 7. 新建任务抽屉：Ctrl+N 打开、标题输入可见、Esc 取消不落库。
    [OrbitE2e]::SetForegroundWindow($hwnd) | Out-Null
    Start-Sleep -Milliseconds 100
    [System.Windows.Forms.SendKeys]::SendWait("^n")
    $createInput = Find-ById "create-title-input" 6000
    Check "新建任务抽屉打开（Ctrl+N）" ($createInput -ne $null)
    if ($createInput) {
        $wroteDrawer = Set-EditValue "create-title-input" $drawerTask
        Check "新建抽屉标题写入" $wroteDrawer
        Focus-Edit (Find-ById "create-title-input" 2000)
        [System.Windows.Forms.SendKeys]::SendWait("{ESC}")
        Start-Sleep -Milliseconds 450
        # 脏草稿：首 Esc 应转内联「放弃这份草稿？」确认（抽屉保持打开，不丢输入）。
        $stillOpen = Find-ById "create-title-input" 2000
        Check "脏草稿 Esc 转内联确认" ($stillOpen -ne $null)
        if ($stillOpen) {
            # 清空标题后再 Esc 两次（先取消确认态，再空草稿直接关闭）。
            [void](Set-EditValue "create-title-input" "")
            Focus-Edit (Find-ById "create-title-input" 2000)
            Start-Sleep -Milliseconds 200
            [System.Windows.Forms.SendKeys]::SendWait("{ESC}")
            Start-Sleep -Milliseconds 250
            [System.Windows.Forms.SendKeys]::SendWait("{ESC}")
            Start-Sleep -Milliseconds 350
        }
        $closedCreate = Find-ById "create-title-input" 2500
        Check "新建抽屉 Esc 关闭" ($closedCreate -eq $null)
        Start-Sleep -Milliseconds 500
        # 回待办页确认草稿未落库：从设置页按 Ctrl+Tab 逐次循环（Page::ALL 顺序
        # Todo→Stats→Trash→Settings→About，两跳回 Todo），每跳后确认目标页出现。
        $backToTodo = $null
        for ($hop = 0; $hop -lt 6 -and -not $backToTodo; $hop++) {
            [OrbitE2e]::SetForegroundWindow($hwnd) | Out-Null
            Start-Sleep -Milliseconds 80
            [System.Windows.Forms.SendKeys]::SendWait("^{TAB}")
            Start-Sleep -Milliseconds 450
            $backToTodo = Find-ById "quick-add-input" 1500
        }
        Check "Ctrl+Tab 循环返回待办页" ($backToTodo -ne $null)
        $orphan = $null
        $sw = [System.Diagnostics.Stopwatch]::StartNew()
        while ($sw.ElapsedMilliseconds -lt 3000 -and -not $orphan) {
            $orphan = Read-Checkboxes | Where-Object { $_.name -like "*$drawerTask*" } | Select-Object -First 1
            Start-Sleep -Milliseconds 200
        }
        Check "取消的新建草稿未落库" ($orphan -eq $null)
    }
}
finally {
    if (-not $p.HasExited) {
        Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
    }
}

if ($script:fail -gt 0) {
    Write-Host "E2E_SMOKE_FAIL steps=$($script:steps) failed=$($script:fail)"
    exit 1
}
Write-Host "E2E_SMOKE_OK steps=$($script:steps) task=$tag"
exit 0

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
    $found = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $condition)
    $rows = @()
    foreach ($el in $found) {
        $name = $el.Current.Name
        $state = "none"
        try {
            $toggle = $el.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern)
            $state = $toggle.Current.ToggleState.ToString()
        } catch {
            $state = "no-toggle-pattern"
        }
        $rows += [pscustomobject]@{ name = $name; state = $state; element = $el }
    }
    return $rows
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
if ($off) {
    $targetName = $off.name
    $toggle = $off.element.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern)
    $toggle.Toggle()
    Start-Sleep -Milliseconds 700
    # 勾选会触发 GPUI 重建行元素，旧 AutomationElement 会失效；重新查询。
    $after = @(Read-Checkboxes)
    $toggled = ($after | Where-Object { $_.name -eq $targetName -and $_.state -eq "On" }).Count -gt 0
}

# 纯键盘路径：UIA 聚焦另一个未勾选行 → 前台窗口 → 空格键触发。
# 行勾选框本身不是可聚焦元素（列表焦点在行/列表层），SetFocus 失败时
# 保留 keyboard_space=false 并继续出可访问性结果，不把探针变成假红。
$keyboard = $false
$keyboardNote = ""
$keyboardTarget = $rows | Where-Object { $_.state -eq "Off" -and $_.element -ne $off.element } | Select-Object -First 1
if ($keyboardTarget) {
    try {
        $keyboardName = $keyboardTarget.name
        [OrbitUia]::SetForegroundWindow($hwnd) | Out-Null
        $keyboardTarget.element.SetFocus()
        Start-Sleep -Milliseconds 300
        [System.Windows.Forms.SendKeys]::SendWait(" ")
        Start-Sleep -Milliseconds 700
        $after = @(Read-Checkboxes)
        $keyboard = ($after | Where-Object { $_.name -eq $keyboardName -and $_.state -eq "On" }).Count -gt 0
    } catch {
        $keyboardNote = "focus-not-focusable"
    }
}

Write-Host ("UIA_RESULT checkboxes={0} off={1} on={2} toggle_action={3} keyboard_space={4} keyboard_note={5} sample=[{6}]" -f `
    $rows.Count, ($rows | Where-Object { $_.state -eq "Off" }).Count, `
    ($rows | Where-Object { $_.state -eq "On" }).Count, $toggled, $keyboard, $keyboardNote, `
    (($rows | Select-Object -First 5 | ForEach-Object { "$($_.name):$($_.state)" }) -join " | "))
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue

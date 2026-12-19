# Tauri/WebView2 可访问性探针（Windows UIA；只读，不改数据）
#
# 用法：
#   powershell -ExecutionPolicy Bypass -File apps/desktop-tauri/scripts/uia-probe.ps1
#   powershell ... -ProcessId 1234
#
# 默认附加到正在运行的 orbit.exe（Tauri 主进程），用 UIAutomation 读取
# WebView2 暴露的 CheckBox 数与 Toggle 状态。GB 级数据不参与：只读控件树。
# 这是“Tauri 壳有 UIA 树”的项目内证据；NVDA 实机朗读仍需交互桌面。
param(
    [int]$ProcessId = 0
)

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public class OrbitTauriUia {
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumWindowsProc callback, IntPtr extraData);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint processId);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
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
            var cls = name.ToString();
            if (cls.StartsWith("Tauri") || cls.Contains("WebView")) { found = handle; return false; }
            return true;
        }, IntPtr.Zero);
        return found;
    }
}
"@

if ($ProcessId -le 0) {
    $p = Get-Process orbit -ErrorAction SilentlyContinue | Select-Object -First 1
    if (-not $p) { Write-Host "UIA_FAIL orbit.exe not running"; exit 1 }
    $ProcessId = $p.Id
}
$proc = Get-Process -Id $ProcessId -ErrorAction Stop
$hwnd = [OrbitTauriUia]::ForProcess([uint32]$ProcessId)
if ($hwnd -eq [IntPtr]::Zero) { $hwnd = $proc.MainWindowHandle }
if ($hwnd -eq [IntPtr]::Zero) { Write-Host "UIA_FAIL no main window"; exit 1 }

$root = [System.Windows.Automation.AutomationElement]::FromHandle($hwnd)
$cond = New-Object System.Windows.Automation.PropertyCondition(
    [System.Windows.Automation.AutomationElement]::ControlTypeProperty,
    [System.Windows.Automation.ControlType]::CheckBox
)
$all = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
$boxes = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $cond)
$on = 0; $off = 0; $names = @()
for ($i = 0; $i -lt $boxes.Count; $i++) {
    $el = $boxes.Item($i)
    $name = $el.Current.Name
    if ($name) { $names += $name }
    try {
        $tp = $el.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern)
        if ($tp.Current.ToggleState -eq [System.Windows.Automation.ToggleState]::On) { $on++ } else { $off++ }
    } catch { }
}
Write-Host ("UIA_RESULT descendants={0} checkboxes={1} on={2} off={3} first={4}" -f $all.Count, $boxes.Count, $on, $off, ($names | Select-Object -First 1))
if ($boxes.Count -eq 0) { exit 1 }
exit 0

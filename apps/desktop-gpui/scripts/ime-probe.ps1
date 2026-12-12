# GPUI Windows 输入法（IME）组合输入探针
#
# 用法：powershell -ExecutionPolicy Bypass -File scripts/ime-probe.ps1 `
#          -Exe target/release/orbit-gpui.exe -DataDir target/tmp/uia-1k
#
# 口径：UIA 找到搜索输入框 → 前台聚焦 → 切中文输入法 → 键入 "nihao" + 空格
# 提交候选 → 读 ValuePattern，期望出现「你好」。中文输入法未启用时会尝试
# Shift / Ctrl+Space 切换组合；结果逐次打印，不做「一定成功」的假设。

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
public class OrbitIme {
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
        $hwnd = [OrbitIme]::ForProcess([uint32]$process.Id)
        if ($hwnd -ne [IntPtr]::Zero) { break }
    }
    return $hwnd
}

$exePath = (Resolve-Path $Exe).Path
$dataPath = (Resolve-Path $DataDir).Path
$env:ORBIT_DATA_DIR = $dataPath
$env:ORBIT_OPAQUE_WINDOW = "1"
$p = Start-Process -FilePath $exePath -PassThru `
    -RedirectStandardOutput "target/tmp/ime.out" `
    -RedirectStandardError "target/tmp/ime.log"
$hwnd = Wait-Window $p
if ($p.HasExited -or $hwnd -eq [IntPtr]::Zero) {
    Write-Host "IME_FAIL window not created"
    if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }
    exit 1
}
Start-Sleep -Seconds 2
[OrbitIme]::SetForegroundWindow($hwnd) | Out-Null

$root = [System.Windows.Automation.AutomationElement]::FromHandle($hwnd)
$editCondition = New-Object System.Windows.Automation.PropertyCondition(
    [System.Windows.Automation.AutomationElement]::ControlTypeProperty,
    [System.Windows.Automation.ControlType]::Edit
)
$edits = @()
for ($i = 0; $i -lt 50 -and $edits.Count -eq 0; $i++) {
    Start-Sleep -Milliseconds 200
    $edits = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $editCondition)
}
$edit = $edits | Where-Object {
    $_.Current.IsEnabled -and -not $_.Current.IsOffscreen
} | Select-Object -First 1
if (-not $edit) {
    Write-Host "IME_FAIL no edit control"
    Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
    exit 1
}

function Read-Value {
    try {
        $vp = $edit.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)
        return $vp.Current.Value
    } catch {
        return ""
    }
}

function Clear-Input {
    $edit.SetFocus()
    Start-Sleep -Milliseconds 150
    [System.Windows.Forms.SendKeys]::SendWait("^a")
    [System.Windows.Forms.SendKeys]::SendWait("{DEL}")
    Start-Sleep -Milliseconds 150
}

function Try-Compose([string]$prefix) {
    Clear-Input
    if ($prefix) { [System.Windows.Forms.SendKeys]::SendWait($prefix) }
    [System.Windows.Forms.SendKeys]::SendWait("nihao")
    Start-Sleep -Milliseconds 400
    [System.Windows.Forms.SendKeys]::SendWait(" ")
    Start-Sleep -Milliseconds 700
    return (Read-Value)
}

$edit.SetFocus()
Start-Sleep -Milliseconds 200
$attempts = @()
# 1) 当前输入法状态直接输入；2) Shift 切中/英后再试；3) Ctrl+Space 切输入法后再试。
$attempts += [pscustomobject]@{ step = "as-is"; value = (Try-Compose "") }
$attempts += [pscustomobject]@{ step = "shift"; value = (Try-Compose "+") }
$attempts += [pscustomobject]@{ step = "ctrl-space"; value = (Try-Compose "^ ") }

$needle = [string]::Concat([char]0x4F60, [char]0x597D)  # 「你好」：避免 PS 5.1 按 ANSI 读脚本导致中文比较失效
$joined = ($attempts | ForEach-Object { [string]$_.value }) -join "`n"
$hit = $joined.IndexOf($needle) -ge 0
$summary = (0..($attempts.Count - 1) | ForEach-Object { "$($attempts[$_].step)=[$($attempts[$_].value)]" }) -join " | "
Write-Host ("IME_RESULT edits={0} composed={1} attempts=[{2}]" -f `
    $edits.Count, $hit, $summary)
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue

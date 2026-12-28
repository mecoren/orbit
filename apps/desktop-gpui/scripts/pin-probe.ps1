# 窗口置顶功能探针（Argus caption 第 4 钮）
#
# 用法：powershell -ExecutionPolicy Bypass -File scripts/pin-probe.ps1
#
# 取证链路：启动默认非置顶 → 鼠标点 32×32 圆角置顶钮（Arke caption 组，距右 126）→ GWL_EXSTYLE 出现 WS_EX_TOPMOST
# → settings.json 落盘 always_on_top=true → 重启恢复 topmost → 再点取消并复核。
# 坐标按 GetClientRect + GetDpiForWindow 计算（脚本先 P/Invoke Per-Monitor V2，
# 否则 150% 缩放下 SetCursorPos 会被系统按 96 DPI 虚拟化，点偏到工具栏）。
# Window keep-on-top probe (mouse at computed caption slot): HWND topmost bit + settings.json.
#
# 用法：powershell -ExecutionPolicy Bypass -File scripts/pin-probe.ps1 `
#          [-Exe target/release/orbit-gpui.exe] [-DataDir target/tmp/pin-probe-data]
param(
    [string]$Exe = "target/debug/orbit-gpui.exe",
    [string]$DataDir = "pin-verify-data"
)
$ErrorActionPreference = "Stop"
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class PinDpi { [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr ctx); }
"@
if (-not [PinDpi]::SetProcessDpiAwarenessContext([IntPtr]::new(-4))) {
    [PinDpi]::SetProcessDpiAwarenessContext([IntPtr]::new(-2)) | Out-Null
}
Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public class PinProbe2 {
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumWindowsProc cb, IntPtr extra);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint pid);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr hWnd, StringBuilder name, int count);
    [DllImport("user32.dll", EntryPoint = "GetWindowLongPtrW")] public static extern IntPtr GetWindowLongPtr(IntPtr hWnd, int index);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr hWnd, out RECT rect);
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr hWnd, ref POINT point);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr hWnd, IntPtr after, int x, int y, int cx, int cy, uint flags);
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
    public delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr extra);
    public static IntPtr ForProcess(uint pid) {
        IntPtr found = IntPtr.Zero;
        EnumWindows((h, e) => {
            uint owner; GetWindowThreadProcessId(h, out owner);
            if (owner != pid || !IsWindowVisible(h)) return true;
            var name = new StringBuilder(256); GetClassName(h, name, 256);
            if (name.ToString().StartsWith("Zed")) { found = h; return false; }
            return true;
        }, IntPtr.Zero);
        return found;
    }
    public static bool Topmost(IntPtr hwnd) {
        return ((long)GetWindowLongPtr(hwnd, -20) & 0x8L) != 0;
    }
    public static string ClickCaptionPin(IntPtr hwnd) {
        var rect = new RECT(); GetClientRect(hwnd, out rect);
        float scale = GetDpiForWindow(hwnd) / 96.0f;
        // 置顶钮中心：右侧留白 8 + close 32 + 2 + max 32 + 2 + min 32 + 2 + pin 半宽 16 = 126。
        int x = rect.Right - (int)(126 * scale);
        int y = (int)(24 * scale);
        // Raise within the non-topmost band and focus, then post the click directly:
        // screen-level mouse_event can land on whatever window happens to be on top
        // in a busy desktop (CI/parallel sessions), which made the probe flaky.
        SetWindowPos(hwnd, IntPtr.Zero, 0, 0, 0, 0, 0x0002 | 0x0001 | 0x0010);
        SetForegroundWindow(hwnd);
        var p = new POINT(); p.X = x; p.Y = y;
        ClientToScreen(hwnd, ref p);
        SetCursorPos(p.X, p.Y);
        IntPtr lparam = (IntPtr)((y << 16) | (x & 0xffff));
        PostMessage(hwnd, 0x0201, (IntPtr)1, lparam);
        PostMessage(hwnd, 0x0202, IntPtr.Zero, lparam);
        return string.Format("click {0},{1} client={2}x{3} dpi={4}", p.X, p.Y, rect.Right, rect.Bottom, GetDpiForWindow(hwnd));
    }
}
"@

$exe = (Resolve-Path $Exe).Path
$data = if ([System.IO.Path]::IsPathRooted($DataDir)) { $DataDir } else { Join-Path (Resolve-Path "target/tmp").Path $DataDir }
Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force -Path $data | Out-Null
$env:ORBIT_DATA_DIR = $data
$env:ORBIT_OPAQUE_WINDOW = "1"
$env:RUST_LOG = "warn"

function Wait-Window([System.Diagnostics.Process]$p) {
    for ($i = 0; $i -lt 500; $i++) {
        Start-Sleep -Milliseconds 40
        $p.Refresh(); if ($p.HasExited) { return [IntPtr]::Zero }
        $h = [PinProbe2]::ForProcess([uint32]$p.Id)
        if ($h -ne [IntPtr]::Zero) { return $h }
    }
    return [IntPtr]::Zero
}
function Launch() {
    $p = Start-Process -FilePath $exe -PassThru `
        -RedirectStandardOutput "target/tmp/pin.out" -RedirectStandardError "target/tmp/pin.err"
    $h = Wait-Window $p
    if ($p.HasExited -or $h -eq [IntPtr]::Zero) { throw "window not created" }
    [PinProbe2]::SetForegroundWindow($h) | Out-Null
    Start-Sleep -Milliseconds 1500
    return @($p, $h)
}
$script:fail = 0
function Check([string]$label, [bool]$ok) {
    if ($ok) { Write-Host "ok   $label" } else { Write-Host "FAIL $label"; $script:fail++ }
    [Console]::Out.Flush()
}
function Read-Setting() {
    $path = Join-Path $data "gpui/settings.json"
    if (-not (Test-Path $path)) { return $null }
    return (Get-Content $path -Raw | ConvertFrom-Json).always_on_top
}

Write-Host "launch 1"; [Console]::Out.Flush()
($p, $h) = Launch
Write-Host "pid=$($p.Id) hwnd=$h topmost0=$([PinProbe2]::Topmost($h))"; [Console]::Out.Flush()
Check "start not topmost" (-not [PinProbe2]::Topmost($h))
Write-Host ([PinProbe2]::ClickCaptionPin($h)); [Console]::Out.Flush()
Start-Sleep -Milliseconds 900
Check "click -> HWND topmost" ([PinProbe2]::Topmost($h))
Check "settings always_on_top=true" ((Read-Setting) -eq $true)
Stop-Process -Id $p.Id -Force
for ($i = 0; $i -lt 50; $i++) {
    if (-not (Get-Process -Id $p.Id -ErrorAction SilentlyContinue)) { break }
    Start-Sleep -Milliseconds 100
}
Start-Sleep -Milliseconds 1200

Write-Host "launch 2 (restore)"; [Console]::Out.Flush()
($p, $h) = Launch
Write-Host "pid=$($p.Id) hwnd=$h topmost0=$([PinProbe2]::Topmost($h))"; [Console]::Out.Flush()
Check "restart restores topmost" ([PinProbe2]::Topmost($h))
Write-Host ([PinProbe2]::ClickCaptionPin($h)); [Console]::Out.Flush()
Start-Sleep -Milliseconds 900
Check "second click -> not topmost" (-not [PinProbe2]::Topmost($h))
Check "settings always_on_top=false" ((Read-Setting) -eq $false)
Stop-Process -Id $p.Id -Force

if ($script:fail -gt 0) { Write-Host "PIN_PROBE_FAIL ($script:fail)"; exit 1 }
Write-Host "PIN_PROBE_OK"

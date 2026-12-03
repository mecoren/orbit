<#
.SYNOPSIS
    抓某个进程窗口的内容（PrintWindow，可抓被遮挡的 WebView2 内容）。

.DESCRIPTION
    本机前台窗口长期被 DSH 界面占据，SetForegroundWindow 又被前台锁拦下，
    全屏截图只能拍到 DSH。这里直接对目标 hwnd 走 PrintWindow(PW_RENDERFULLCONTENT)，
    拿到该窗口自己的位图，用于「应用内候选窗是否可见」的证据链。
    位图创建留在 PowerShell 侧，C# 只做 Win32 调用（避免 System.Drawing.Common 引用问题）。

.EXAMPLE
    pwsh -File tooling/grab_window.ps1 -TargetPid 1234 -Out results/win.png
#>
param(
    [Parameter(Mandatory = $true)][int]$TargetPid,
    [string]$Out = "D:\DevTools\project\flow-steno\prototypes\gpui-candidate\results\window.png",
    [string]$Class = "Tauri Window",
    [switch]$All,
    [switch]$IncludeHidden,
    [long]$Hwnd = 0
)

$ErrorActionPreference = "Stop"

Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

public static class ZGrab {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr value);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr param);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint pid);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassNameW(IntPtr hWnd, StringBuilder text, int count);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hWnd, IntPtr hdc, uint flags);
    public delegate bool EnumProc(IntPtr hWnd, IntPtr param);

    public static List<IntPtr> Windows(uint pid) {
        var list = new List<IntPtr>();
        EnumWindows((hwnd, _) => {
            uint owner;
            GetWindowThreadProcessId(hwnd, out owner);
            if (owner == pid) list.Add(hwnd);
            return true;
        }, IntPtr.Zero);
        return list;
    }

    public static string ClassOf(IntPtr hwnd) {
        var sb = new StringBuilder(256);
        GetClassNameW(hwnd, sb, 256);
        return sb.ToString();
    }

    public static long[] RectOf(IntPtr hwnd, out bool ok) {
        RECT rect;
        ok = GetWindowRect(hwnd, out rect);
        return new long[] { rect.Left, rect.Top, rect.Right, rect.Bottom };
    }
}
'@

[ZGrab]::SetProcessDpiAwarenessContext([IntPtr](-4)) | Out-Null

$found = $false
$targets = if ($Hwnd -ne 0) { @([IntPtr]::new($Hwnd)) } else { [ZGrab]::Windows([uint32]$TargetPid) }
foreach ($hwnd in $targets) {
    $cls = [ZGrab]::ClassOf($hwnd)
    $visible = [ZGrab]::IsWindowVisible($hwnd)
    $ok = $false
    $rect = [ZGrab]::RectOf($hwnd, [ref]$ok)
    $w = [int]($rect[2] - $rect[0])
    $h = [int]($rect[3] - $rect[1])
    Write-Output ("hwnd=0x{0:X} class={1} visible={2} rect=({3},{4}) size={5}x{6}" -f [long]$hwnd, $cls, $visible, $rect[0], $rect[1], $w, $h)
    if (-not $visible -and -not $IncludeHidden) { continue }
    if ($Hwnd -eq 0 -and -not $All -and $cls -ne $Class) { continue }
    if ($w -lt 8 -or $h -lt 8) { continue }

    $bmp = New-Object System.Drawing.Bitmap($w, $h)
    $gfx = [System.Drawing.Graphics]::FromImage($bmp)
    $hdc = $gfx.GetHdc()
    # PW_RENDERFULLCONTENT = 2：抓 DirectComposition 内容（WebView2 必须）。
    $okPw = [ZGrab]::PrintWindow($hwnd, $hdc, 2)
    $gfx.ReleaseHdc($hdc)
    $gfx.Dispose()
    $target = if ($All) { "$Out".Replace(".png", "-$([long]$hwnd).png") } else { $Out }
    $bmp.Save($target, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    Write-Output "saved $target (printwindow=$okPw)"
    $found = $true
}
if (-not $found) { Write-Output "no matching visible window" }

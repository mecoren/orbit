<#
.SYNOPSIS
    抓取某个进程窗口在**屏幕**上的像素（BitBlt），用于 GPUI/DirectComposition 窗口。

.DESCRIPTION
    GPUI 用 DirectComposition 合成，PrintWindow(PW_RENDERFULLCONTENT) 抓到的是空白。
    这里把目标窗口抬到 Z 序顶部（SWP_NOACTIVATE，不抢前台锁），再从屏幕 DC 用
    BitBlt 复制窗口矩形，能拿到真实像素。

.EXAMPLE
    pwsh -File scripts/capture_screen_region.ps1 -TargetPid 1234 -Out shot.png
#>
param(
    [Parameter(Mandatory = $true)][int]$TargetPid,
    [string]$Out = "shot.png",
    [string]$Class = "Zed::Window",
    [switch]$NoRaise
)

$ErrorActionPreference = "Stop"

Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

public static class ZScreen {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr value);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr param);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint pid);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassNameW(IntPtr hWnd, StringBuilder text, int count);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr hWnd, IntPtr after, int x, int y, int cx, int cy, uint flags);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int cmd);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern IntPtr GetDC(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern int ReleaseDC(IntPtr hWnd, IntPtr hdc);
    [DllImport("gdi32.dll")] public static extern bool BitBlt(IntPtr dest, int x, int y, int w, int h, IntPtr src, int sx, int sy, uint rop);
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

    public static void Raise(IntPtr hwnd) {
        // HWND_TOP=0, SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE
        SetWindowPos(hwnd, IntPtr.Zero, 0, 0, 0, 0, 0x0002 | 0x0001 | 0x0010);
    }

    public static void Activate(IntPtr hwnd) {
        // SW_RESTORE + SetForegroundWindow：Mica/DirectComposition 窗口只有
        // 真的在前台合成时才输出内容，BitBlt 才不白。
        ShowWindow(hwnd, 9); // SW_RESTORE
        SetForegroundWindow(hwnd);
    }
}
'@

[ZScreen]::SetProcessDpiAwarenessContext([IntPtr](-4)) | Out-Null

$hwnd = [IntPtr]::Zero
foreach ($candidate in [ZScreen]::Windows([uint32]$TargetPid)) {
    if ([ZScreen]::ClassOf($candidate) -eq $Class -and [ZScreen]::IsWindowVisible($candidate)) {
        $hwnd = $candidate
        break
    }
}
if ($hwnd -eq [IntPtr]::Zero) { Write-Output "no matching visible window"; exit 1 }

$ok = $false
$rect = [ZScreen]::RectOf($hwnd, [ref]$ok)
$left = [int]$rect[0]; $top = [int]$rect[1]
$w = [int]($rect[2] - $rect[0]); $h = [int]($rect[3] - $rect[1])
Write-Output ("hwnd=0x{0:X} rect=({1},{2}) size={3}x{4}" -f [long]$hwnd, $left, $top, $w, $h)

if (-not $NoRaise) {
    [ZScreen]::Activate($hwnd)
    Start-Sleep -Milliseconds 900
}

$bmp = New-Object System.Drawing.Bitmap($w, $h)
$gfx = [System.Drawing.Graphics]::FromImage($bmp)
$destHdc = $gfx.GetHdc()
$screenHdc = [ZScreen]::GetDC([IntPtr]::Zero)
# SRCCOPY = 0x00CC0020
$blt = [ZScreen]::BitBlt($destHdc, 0, 0, $w, $h, $screenHdc, $left, $top, 0x00CC0020)
[ZScreen]::ReleaseDC([IntPtr]::Zero, $screenHdc) | Out-Null
$gfx.ReleaseHdc($destHdc)
$gfx.Dispose()
$bmp.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
$bmp.Dispose()
Write-Output "saved $Out (bitblt=$blt)"

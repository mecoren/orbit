# GPUI 验收截图批采（Windows 本机；锁屏会话也可用 PrintWindow）
#
# 用法：powershell -ExecutionPolicy Bypass -File scripts/capture-screens.ps1 `
#          -DataDir target/tmp/perf-20k -OutDir ../../docs/screenshots/gpui/2026-12-05-final
#
# 每个场景独立起进程（环境变量只读启动钩子），PrintWindow(PW_RENDERFULLCONTENT)
# 抓取客户区。前提：ORBIT_OPAQUE_WINDOW=1（Mica/DirectComposition 下 PrintWindow 才不空白）。

param(
    [string]$Exe = "target/release/orbit-gpui.exe",
    [string]$DataDir = "target/tmp/perf-20k",
    [string]$OutDir = "../../docs/screenshots/gpui/2026-12-05-final",
    [int]$SettleMs = 2000,
    # 只跑指定场景（名称前缀；空 = 全部）。P1/P4 目检单场景用。
    [string]$Only = ""
)

$ErrorActionPreference = "Stop"
# 截图脚本必须 Per-Monitor V2 感知：否则 150% 缩放下 GetWindowRect/PrintWindow
# 只按虚拟化尺寸截取窗口左上角，相当于把物理渲染裁掉 1/3（2026-12-07 踩坑）。
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class OrbitDpi {
    [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr context);
}
"@
if (-not [OrbitDpi]::SetProcessDpiAwarenessContext([IntPtr]::new(-4))) {
    # -4 = DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2；老系统退回系统级感知。
    [OrbitDpi]::SetProcessDpiAwarenessContext([IntPtr]::new(-2)) | Out-Null
}
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public class OrbitShot {
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hWnd, IntPtr hdc, uint flags);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumWindowsProc callback, IntPtr extraData);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint processId);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr hWnd, StringBuilder name, int count);
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
    public delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr extraData);
    /// GPUI 的 DirectComposition 窗口在 Process.MainWindowHandle 上恒为 0；
    /// 按 PID + 窗口类名前缀 "Zed" + 可见性枚举顶层窗口拿到真实句柄。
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

$exePath = (Resolve-Path $Exe).Path
$dataPath = (Resolve-Path $DataDir).Path
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$outPath = (Resolve-Path $OutDir).Path

# 场景：名称 -> 额外环境变量
$scenarios = @(
    @{ Name = "01-todo-list-light"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_VIEW = "list" } },
    @{ Name = "02-todo-list-dark"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_VIEW = "list"; ORBIT_THEME = "dark" } },
    @{ Name = "03-todo-kanban"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_VIEW = "kanban" } },
    @{ Name = "04-todo-table"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_VIEW = "table" } },
    @{ Name = "05-todo-matrix"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_VIEW = "matrix" } },
    @{ Name = "06-calendar-month"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_VIEW = "calendar"; ORBIT_START_CAL_MODE = "month" } },
    @{ Name = "07-calendar-week"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_VIEW = "calendar"; ORBIT_START_CAL_MODE = "week" } },
    @{ Name = "08-calendar-timeline"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_VIEW = "calendar"; ORBIT_START_CAL_MODE = "timeline" } },
    @{ Name = "09-calendar-year"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_VIEW = "calendar"; ORBIT_START_CAL_MODE = "year" } },
    @{ Name = "10-calendar-agenda"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_VIEW = "calendar"; ORBIT_START_CAL_MODE = "agenda" } },
    @{ Name = "11-stats"; Env = @{ ORBIT_START_PAGE = "stats" } },
    @{ Name = "12-trash"; Env = @{ ORBIT_START_PAGE = "trash" } },
    @{ Name = "13-create-drawer"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_DRAWER = "create" } },
    @{ Name = "14-detail"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_DETAIL = "1" } },
    @{ Name = "15-about"; Env = @{ ORBIT_START_PAGE = "about" } },
    @{ Name = "16-settings-appearance"; Env = @{ ORBIT_START_PAGE = "settings"; ORBIT_START_SETTINGS_SECTION = "appearance" } },
    @{ Name = "17-settings-data"; Env = @{ ORBIT_START_PAGE = "settings"; ORBIT_START_SETTINGS_SECTION = "data" } },
    @{ Name = "18-settings-todo"; Env = @{ ORBIT_START_PAGE = "settings"; ORBIT_START_SETTINGS_SECTION = "todo" } },
    @{ Name = "19-settings-calendar"; Env = @{ ORBIT_START_PAGE = "settings"; ORBIT_START_SETTINGS_SECTION = "calendar" } },
    @{ Name = "20-settings-security"; Env = @{ ORBIT_START_PAGE = "settings"; ORBIT_START_SETTINGS_SECTION = "security" } },
    @{ Name = "21-settings-sync"; Env = @{ ORBIT_START_PAGE = "settings"; ORBIT_START_SETTINGS_SECTION = "sync" } },
    @{ Name = "22-settings-backup"; Env = @{ ORBIT_START_PAGE = "settings"; ORBIT_START_SETTINGS_SECTION = "backup" } },
    @{ Name = "23-settings-shortcuts"; Env = @{ ORBIT_START_PAGE = "settings"; ORBIT_START_SETTINGS_SECTION = "shortcuts" } },
    @{ Name = "24-settings-templates"; Env = @{ ORBIT_START_PAGE = "settings"; ORBIT_START_SETTINGS_SECTION = "templates" } },
    @{ Name = "25-settings-conflicts"; Env = @{ ORBIT_START_PAGE = "settings"; ORBIT_START_SETTINGS_SECTION = "conflicts" } },
    @{ Name = "26-settings-notifications"; Env = @{ ORBIT_START_PAGE = "settings"; ORBIT_START_SETTINGS_SECTION = "notifications" } },
    @{ Name = "27-settings-diagnostics"; Env = @{ ORBIT_START_PAGE = "settings"; ORBIT_START_SETTINGS_SECTION = "diagnostics" } },
    @{ Name = "28-settings-about"; Env = @{ ORBIT_START_PAGE = "settings"; ORBIT_START_SETTINGS_SECTION = "about" } },
    @{ Name = "29-logbook"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_VIEW = "list"; ORBIT_START_QUICK_VIEW = "done" } },
    @{ Name = "30-archived-projects"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_ARCHIVED_OPEN = "1" } },
    @{ Name = "31-about-changelog"; Env = @{ ORBIT_START_PAGE = "about"; ORBIT_START_ABOUT_TAB = "changelog" } },
    @{ Name = "32-about-licenses"; Env = @{ ORBIT_START_PAGE = "about"; ORBIT_START_ABOUT_TAB = "licenses" } },
    @{ Name = "33-about-components"; Env = @{ ORBIT_START_PAGE = "about"; ORBIT_START_ABOUT_TAB = "components" } },
    @{ Name = "34-page-menu"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_MENU = "more" } },
    @{ Name = "35-detail-dark"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_DETAIL = "1"; ORBIT_THEME = "dark" } },
    @{ Name = "36-stats-dark"; Env = @{ ORBIT_START_PAGE = "stats"; ORBIT_THEME = "dark" } },
    @{ Name = "37-kanban-dark"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_VIEW = "kanban"; ORBIT_THEME = "dark" } },
    @{ Name = "38-calendar-month-dark"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_VIEW = "calendar"; ORBIT_START_CAL_MODE = "month"; ORBIT_THEME = "dark" } },
    @{ Name = "39-settings-appearance-dark"; Env = @{ ORBIT_START_PAGE = "settings"; ORBIT_START_SETTINGS_SECTION = "appearance"; ORBIT_THEME = "dark" } },
    @{ Name = "40-logbook-dark"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_VIEW = "list"; ORBIT_START_QUICK_VIEW = "done"; ORBIT_THEME = "dark" } },
    @{ Name = "41-page-menu-dark"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_MENU = "more"; ORBIT_THEME = "dark" } },
    @{ Name = "42-about-dark"; Env = @{ ORBIT_START_PAGE = "about"; ORBIT_THEME = "dark" } },
    @{ Name = "43-tooltip"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_TOOLTIP = "1" } },
    @{ Name = "44-toast"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_TOAST = "1" } },
    @{ Name = "45-toast-dark"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_TOAST = "1"; ORBIT_THEME = "dark" } },
    @{ Name = "46-focus"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_FOCUS = "1" } },
    @{ Name = "47-batch-bar"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_BATCH = "1" } },
    @{ Name = "48-confirm"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_CONFIRM = "1" } },
    @{ Name = "49-settings-appearance"; Env = @{ ORBIT_START_PAGE = "settings"; ORBIT_START_SETTINGS_SECTION = "appearance" } },
    @{ Name = "50-settings-sync-ledger"; Env = @{ ORBIT_START_PAGE = "settings"; ORBIT_START_SETTINGS_SECTION = "sync"; ORBIT_START_SYNC_LEDGER = "1" } },
    @{ Name = "51-todo-table-columns"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_VIEW = "table"; ORBIT_START_TABLE_LAYOUT = "1" } },
    @{ Name = "52-settings-diagnostics-mica"; Env = @{ ORBIT_START_PAGE = "settings"; ORBIT_START_SETTINGS_SECTION = "diagnostics" } },
    @{ Name = "53-about-components-detail"; Env = @{ ORBIT_START_PAGE = "about"; ORBIT_START_ABOUT_TAB = "components"; ORBIT_START_COMPONENT_DETAIL = "1" } },
    @{ Name = "54-settings-appearance-dark"; Env = @{ ORBIT_START_PAGE = "settings"; ORBIT_START_SETTINGS_SECTION = "appearance"; ORBIT_THEME = "dark" } },
    @{ Name = "55-table-select-listbox"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_VIEW = "table"; ORBIT_START_SELECT = "1" } },
    @{ Name = "56-task-menu-reminder"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_TASK_MENU = "1" } },
    @{ Name = "57-table-task-menu-border"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_VIEW = "table"; ORBIT_START_TASK_MENU = "1" } },
    @{ Name = "58-table-column-drag"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_VIEW = "table"; ORBIT_START_TABLE_DRAG = "1" } },
    @{ Name = "59-table-cell-tooltip"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_VIEW = "table"; ORBIT_START_TABLE_TIP = "1" } },
    @{ Name = "60-todo-list-bold"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_VIEW = "list"; ORBIT_START_FONT_WEIGHT = "4" } },
    # 18t P3：时间轴滚到 13:00（可视窗裁剪 + 首屏定位同一路径）。
    @{ Name = "61-calendar-timeline-scrolled"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_VIEW = "calendar"; ORBIT_START_CAL_MODE = "timeline"; ORBIT_START_TIMELINE_SCROLL = "13" } },
    # 18t 功能审计：日历档详情面板（Tauri 右栏行直接开详情抽屉）。
    @{ Name = "62-calendar-detail"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_VIEW = "calendar"; ORBIT_START_CAL_MODE = "month"; ORBIT_START_DETAIL = "1" } },
    # 18w P-P2-25：命令面板首次打开时懒创建（启动不建实体）。
    @{ Name = "63-command-palette"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_PALETTE = "1" } },
    @{ Name = "64-project-edit"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_PROJECT_EDIT = "1" } },
    # 第 36 轮：设置项级搜索结果页与深链定位高亮（Argus section_search 同口径）。
    @{ Name = "65-settings-search"; Env = @{ ORBIT_START_PAGE = "settings"; ORBIT_START_SETTINGS_SEARCH = "同步" } },
    @{ Name = "66-settings-located"; Env = @{ ORBIT_START_PAGE = "settings"; ORBIT_START_SETTINGS_LOCATE = "5:服务器" } },
    # 第 39 轮：设置页全窗模态（同步恢复浮层覆盖标题栏/侧栏/状态栏）。
    @{ Name = "67-settings-sync-recovery"; Env = @{ ORBIT_START_PAGE = "settings"; ORBIT_START_SETTINGS_SECTION = "sync"; ORBIT_START_SYNC_RECOVERY = "1" } },
    # Arke 视图选项浮层（布局/列表密度/开关）。
    @{ Name = "68-view-options-light"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_VIEW = "list"; ORBIT_START_VIEW_OPTIONS = "1" } },
    @{ Name = "69-view-options-dark"; Env = @{ ORBIT_START_PAGE = "todo"; ORBIT_START_VIEW = "list"; ORBIT_START_VIEW_OPTIONS = "1"; ORBIT_THEME = "dark" } }
)

$ok = 0
$failed = 0
foreach ($scenario in $scenarios) {
    if ($Only -ne "" -and -not $scenario.Name.StartsWith($Only)) { continue }
    Get-Process orbit-gpui -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 700
    Remove-Item Env:\ORBIT_START_PAGE, Env:\ORBIT_START_VIEW, Env:\ORBIT_START_CAL_MODE, Env:\ORBIT_START_DRAWER, Env:\ORBIT_START_DETAIL, Env:\ORBIT_START_SETTINGS_SECTION, Env:\ORBIT_START_QUICK_VIEW, Env:\ORBIT_START_ARCHIVED_OPEN, Env:\ORBIT_START_ABOUT_TAB, Env:\ORBIT_START_MENU, Env:\ORBIT_START_TOOLTIP, Env:\ORBIT_START_TOAST, Env:\ORBIT_START_FOCUS, Env:\ORBIT_START_BATCH, Env:\ORBIT_START_CONFIRM, Env:\ORBIT_START_THEME_EDITOR, Env:\ORBIT_START_SYNC_LEDGER, Env:\ORBIT_START_TABLE_LAYOUT, Env:\ORBIT_START_COMPONENT_DETAIL, Env:\ORBIT_START_ACCENT_LOCKED, Env:\ORBIT_START_SELECT, Env:\ORBIT_START_TASK_MENU, Env:\ORBIT_START_TABLE_DRAG, Env:\ORBIT_START_TABLE_TIP, Env:\ORBIT_START_FONT_WEIGHT, Env:\ORBIT_START_TIMELINE_SCROLL, Env:\ORBIT_START_PALETTE, Env:\ORBIT_START_SETTINGS_SEARCH, Env:\ORBIT_START_SETTINGS_LOCATE, Env:\ORBIT_START_SYNC_RECOVERY, Env:\ORBIT_START_VIEW_OPTIONS, Env:\ORBIT_THEME -ErrorAction SilentlyContinue
    $env:ORBIT_DATA_DIR = $dataPath
    $env:ORBIT_OPAQUE_WINDOW = "1"
    $env:RUST_LOG = "error"
    foreach ($key in $scenario.Env.Keys) { Set-Item -Path "Env:\$key" -Value $scenario.Env[$key] }

    $p = Start-Process -FilePath $exePath -PassThru `
        -RedirectStandardOutput "target/tmp/capture-$($scenario.Name).out" `
        -RedirectStandardError "target/tmp/capture-$($scenario.Name).err"
    $hwnd = [IntPtr]::Zero
    # 20s 窗口等待：Defender 首次扫描 release exe 时启动可超 8s；超时后必须杀掉
    # 进程，否则它占着单实例锁，后续场景全部「window not created」（2026-12-09 踩坑）。
    for ($i = 0; $i -lt 500; $i++) {
        Start-Sleep -Milliseconds 40
        $p.Refresh()
        if ($p.HasExited) { break }
        $hwnd = [OrbitShot]::ForProcess([uint32]$p.Id)
        if ($hwnd -ne [IntPtr]::Zero) { break }
    }
    if ($p.HasExited -or $hwnd -eq [IntPtr]::Zero) {
        if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
        Write-Host "[capture] FAIL $($scenario.Name): window not created"
        $failed++
        continue
    }
    Start-Sleep -Milliseconds $SettleMs
    $p.Refresh()
    $rect = New-Object OrbitShot+RECT
    $rectOk = [OrbitShot]::GetWindowRect($hwnd, [ref]$rect)
    $w = $rect.Right - $rect.Left
    $h = $rect.Bottom - $rect.Top
    if (-not $rectOk -or $w -le 0 -or $h -le 0 -or $p.HasExited) {
        Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
        Write-Host "[capture] FAIL $($scenario.Name): invalid window rect"
        $failed++
        continue
    }
    $bmp = New-Object System.Drawing.Bitmap $w, $h
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $hdc = $g.GetHdc()
    $printed = [OrbitShot]::PrintWindow($hwnd, $hdc, 2)
    $g.ReleaseHdc($hdc)
    $g.Dispose()
    $file = Join-Path $outPath "$($scenario.Name).png"
    $bmp.Save($file, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    Stop-Process -Id $p.Id -Force
    if ($printed) {
        Write-Host "[capture] ok $($scenario.Name) ${w}x${h}"
        $ok++
    } else {
        Write-Host "[capture] FAIL $($scenario.Name): PrintWindow=false"
        $failed++
    }
}
Get-Process orbit-gpui -ErrorAction SilentlyContinue | Stop-Process -Force
Write-Host "[capture] done ok=$ok failed=$failed out=$outPath"
if ($failed -gt 0) { exit 1 }

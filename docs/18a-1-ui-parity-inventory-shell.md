# 18a-1 应用壳 / 全局浮层 / 系统集成 UI 全量台账（GPUI 1:1 复刻输入）

> 范围：`apps/desktop-tauri/src` 的启动入口与路由（`App.tsx` / `main.tsx` / `router.tsx` / `pages/unlock-page.tsx` / `stores/app-store.ts`）、`components/layout/` 全 7 文件、`components/error-boundary.tsx`、`components/theme-mode-toggle.tsx`、`hooks/` 全 12 文件、`lib/` 中与壳层/事件/主题/窗口相关的 9 个文件、`components/ui/` 中承载全局浮层的 12 个原语、`features/todo/desktop/todo-shell.tsx` 与共享件（`shortcut-help` / `list-keyboard` / `undo-stack` / `context-menu`）、`components/settings/` 的两个壳层触点（`updater-section` / `theme-section` 字号段）、`apps/desktop-tauri/src-tauri/` 的 17 个壳层 Rust 文件与 `tauri.conf.json`。
> 目的：在写任何 GPUI 代码前，把「窗口/标题栏怎么画、壳层怎么装、浮层怎么叠、状态与事件怎么流、系统集成怎么接」逐项钉死，作为 1:1 复刻的验收清单；每一行都必须能在 GPUI 里指到一个落点。
> 方法：`ops_grep`（grep -n）定位、`ops_inspect_local_file` / `sed -n` 读正文；每行事实后附 `路径:行号`。不含代码实现，只含「现在是什么」。行号基于 2026-12-02 工作区（版本 0.1.4，`apps/desktop-tauri/src-tauri/tauri.conf.json:4`）。
> 图例：`⇒` 表示「动作之后发生什么」；「命令名」指 `apps/desktop-tauri/src/lib/tauri.ts` 包装的 Tauri command（GPUI 侧应改为直连 `orbit-core` 同名 API，见 18c）；「路径」默认相对 `apps/desktop-tauri/src/`，Rust 侧相对 `apps/desktop-tauri/src-tauri/src/`。
> 配套：[`18-gpui-full-plan.md`](18-gpui-full-plan.md)（模块结构 §3、差异登记 §6、风险 §7）、[`18a-2`](18a-2-ui-parity-inventory-content.md)（内容页）、[`18a-3`](18a-3-ui-parity-inventory-settings.md)（设置页）、[`18b`](18b-gpui-kit-api-map.md)（Kit API）、[`18c`](18c-backend-service-map.md)（服务层映射）。

---

## 0. 覆盖清单与总量

### 0.1 逐文件清单（orbit 侧 72 个文件）

| 板块 | 文件与行数（`apps/desktop-tauri/src` 起） | 小计 | 读取度 |
|---|---|---|---|
| 应用入口/路由/状态 | `App.tsx` 197、`main.tsx` 98、`router.tsx` 71、`pages/unlock-page.tsx` 62、`stores/app-store.ts` 74 | 502 | 全文 |
| 壳层布局 | `components/layout/app-shell.tsx` 143、`title-bar.tsx` 122、`sync-status-button.tsx` 274、`command-palette.tsx` 162、`global-search-dialog.tsx` 148、`shortcut-help-dialog.tsx` 80、`route-error.tsx` 25；`components/error-boundary.tsx` 54；`components/theme-mode-toggle.tsx` 105 | 1,113 | 全文 |
| lib 基础设施 | `lib/tauri.ts` 2,033、`lib/events.ts` 147、`lib/db-invalidation.ts` 104、`lib/color-theme.ts` 420、`lib/theme.ts` 176、`lib/sync-status.ts` 231、`lib/update-fallback.ts` 27、`lib/platform.ts` 49、`lib/window.ts` 76 | 3,263 | `tauri.ts` 定向（壳层命令与事件段），其余全文 |
| hooks | `hooks/use-breakpoint.ts` 74、`use-exit-sync.ts` 53、`use-global-quick-add.ts` 57、`use-media-query.ts` 42、`use-mica-effect.ts` 56、`use-paste-attachment.ts` 148（+ `.test.ts` 73）、`use-resizable-dialog.tsx` 247、`use-startup-sync.ts` 64、`use-todo-reminder-listener.tsx` 186、`use-undo-stack.tsx` 106、`use-undoable-delete.tsx` 156 | 1,262（含测试） | 全文 |
| 浮层原语 | `components/ui/dialog.tsx` 188、`sheet.tsx` 128、`command.tsx` 162、`dropdown-menu.tsx` 260、`alert-dialog.tsx` 148、`dangerous-confirm-dialog.tsx` 226、`popover.tsx` 44、`select.tsx` 181、`tooltip.tsx` 57、`sonner.tsx` 36、`spinner.tsx` 97、`window-controls.tsx` 140 | 1,667 | 全文 |
| 待办壳层与共享 | `features/todo/desktop/todo-shell.tsx` 528、`features/todo/desktop/context-menu.tsx` 110、`features/todo/shared/shortcut-help.ts` 59、`list-keyboard.ts` 18、`undo-stack.ts` 72 | 787 | 全文 |
| 设置壳层触点 | `components/settings/updater-section.tsx` 156；`components/settings/theme-section.tsx` 493（只取字号/字重持久化段） | 649 | `updater-section` 全文；`theme-section` 定向 |
| Tauri 壳 Rust（`apps/desktop-tauri/src-tauri/src/`） | `lib.rs` 790、`main.rs` 6、`commands/tray.rs` 443、`commands/mica_cmd.rs` 289、`commands/single_instance_guard.rs` 344、`commands/window_recycler.rs` 606、`commands/notification_scheduler.rs` 491、`commands/sync_scheduler.rs` 260、`commands/holiday_scheduler.rs` 87、`commands/trash_scheduler.rs` 60、`commands/digest_scheduler.rs` 112、`commands/backup_scheduler.rs` 206、`commands/startup_cmd.rs` 96、`commands/webview_low_power.rs` 76、`commands/sync_runtime.rs` 304、`commands/aumid_registry.rs` 158、`commands/scheduled_toast.rs` 174 | 4,502 | 11 全文 + 6 定向（`notification_scheduler` / `sync_scheduler` / `backup_scheduler` / `sync_runtime` / `aumid_registry` / `scheduled_toast`） |
| 配置文件 | `apps/desktop-tauri/src-tauri/tauri.conf.json` 73 | 73 | 全文 |

参考仓（不计入 72）：`C:\Develop\project\00_AI\Argus\src-gpui\`（模块清单 + `src-gpui/AGENTS.md`）、`C:\Develop\project\00_AI\omnipass\apps\desktop-gpui\`（`src/` 文件清单 + README）。

### 0.2 覆盖计数

- **72 个 orbit 文件**：全文精读 64 个、定向摘取 8 个（`lib/tauri.ts`、`settings/theme-section.tsx`、`notification_scheduler.rs`、`sync_scheduler.rs`、`backup_scheduler.rs`、`sync_runtime.rs`、`aumid_registry.rs`、`scheduled_toast.rs`）。
- 代码行 13,818（前端壳层 9,243；Rust 4,502；配置 73）。
- 全册共 9 节（§0 范围、§1–§7 功能面、§8 附录）；带「状态」列的表格行即验收清单行（`复刻`＝1:1 可直搬；`适配`＝语义保留、实现换；`重写`＝Tauri/WebView 专属需新做；`待确认`＝源码无法定论）。

### 0.3 不在本册范围（转交）

- `features/todo/desktop/` 其余 24 个视图文件（列表/看板/日历/表格/矩阵/日志/详情抽屉/新建抽屉/回收站/统计/四象限/年视图/周回顾/分诊/计划今天/筛选器弹窗等）⇒ 18a-2。
- `components/settings/` 其余 29 个文件、`pages/about*`、`pages/sync-recovery-page.tsx` ⇒ 18a-3。
- 各业务命令的语义与表结构 ⇒ 18c。本册只登记壳层「调用哪个命令、什么时候调、拿到什么」。
- 壳层与内容页的接口边界（本册只记接口，不展开业务）：`todo-shell.tsx` 的选中态四选一、五个意图通道、详情/新建抽屉挂载点、壳层查询键。

---

## 1. 窗口与自绘标题栏

### 1.1 窗口规格（`apps/desktop-tauri/src-tauri/tauri.conf.json`）

| # | 项 | 现值与证据 | GPUI 落点 | 状态 |
|---|---|---|---|---|
| W-01 | 产品名 / 版本 / 标识 | `productName` Orbit、`version` 0.1.4、`identifier` cn.wait.orbit（`tauri.conf.json:3-5`） | `Cargo.toml` package = `orbit-gpui`；数据目录标识沿用 `cn.wait.orbit` | 复刻 |
| W-02 | 窗口标题 | `title`「循迹」（`tauri.conf.json:17`） | 窗口 title（无边框不可见，仅任务栏/Alt-Tab/截屏工具用） | 复刻 |
| W-03 | 逻辑尺寸 | width 1280 / height 832（`tauri.conf.json:18-19`） | `main.rs` WindowOptions bounds，按 DPI 换算 | 复刻 |
| W-04 | 最小尺寸 | minWidth 900 / minHeight 600（`tauri.conf.json:20-21`） | `min_size` 同值 | 复刻 |
| W-05 | 可缩放 / 全屏 | `resizable:true`、`fullscreen:false`（`tauri.conf.json:22-23`） | GPUI 默认可缩放；不提供全屏入口 | 复刻 |
| W-06 | 无系统边框 | `decorations:false`（`tauri.conf.json:24`） | `decorations(false)` + 自绘 36px 标题栏（plan A4） | 复刻 |
| W-07 | 标题栏叠加样式 | `titleBarStyle:"Overlay"`（`tauri.conf.json:25`，Windows 预留系统 caption 命中区；实际三键自绘） | GPUI 无对应，纯自绘 + `WindowControlArea` | 适配 |
| W-08 | 阴影 / 居中 | `shadow:true`、`center:true`（`tauri.conf.json:26-27`） | 原生窗口阴影；启动时按显示器工作区居中 | 复刻 |
| W-09 | 初始隐藏 | `visible:false`（`tauri.conf.json:28`）——显示时机统一归前端 `main.tsx`（`src-tauri/src/lib.rs:171-186` 注释、`main.tsx:47-54`） | M1：先建窗不显示，等首帧/门控就绪再 `show` | 复刻 |
| W-10 | 透明窗 | `transparent:true`（`tauri.conf.json:29`）——Mica/半透明背景得以透出（`index.css:457-460` `html { background: transparent }`） | `titlebar.appears_transparent` + MicaBackdrop（plan D1） | 复刻 |
| W-11 | 窗口状态持久化 | window-state 插件只存位置/尺寸：`state_flags = all & !VISIBLE`（`lib.rs:175-186`）、注册 `with_state_flags(...)`（`lib.rs:255-257`） | 自建 `settings.json.window`（plan D11） | 重写 |
| W-12 | 更新通道 | GitHub `latest.json` endpoint + 内嵌公钥（`tauri.conf.json:38-41`） | `service::update` + `platform::updater`（plan D10） | 重写 |
| W-13 | 崩溃钩子 | `install_crash_hook()`（`lib.rs:122`，run 内调用 `lib.rs:189`） | `platform` 层 panic hook + 崩溃日志文件 | 适配 |
| W-14 | WebView2 专有参数 | `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--disk-cache-size=52428800`（`lib.rs:214-216`，仅当环境未设时写入） | 无 WebView，不适用 | 不适用 |

### 1.2 标题栏几何（`components/layout/title-bar.tsx`）

| # | 元素 | 现值与证据 | GPUI 落点 | 状态 |
|---|---|---|---|---|
| T-01 | 标题栏高度 | `--title-bar-height: 2.25rem`（`src/index.css:12`）= 36px；容器 `h-[var(--title-bar-height)]`（`title-bar.tsx:78-82`） | `ui/tokens.rs` `TITLE_BAR_H = 36.0`；`views/title_bar.rs` 根容器 | 复刻 |
| T-02 | 底色/描边 | `bg-background/60 dark:bg-background/85` + `border-b`（`title-bar.tsx:78-82`）；亮色半透明让 Mica 透出 | `theme.rs` token：`title_bar_bg(theme_mode)`，1px 下边框 `border` | 复刻 |
| T-03 | 布局分区 | 左（同步钮，`pl-1`）+ 中（绝对居中）+ 右（`ml-auto`，`pr-0 self-stretch`）（`title-bar.tsx:84-121`） | `flex` 三段；右侧子项 `stretch` 让窗控三键吃满 36px 高 | 复刻 |
| T-04 | 居中品牌 | `absolute left-1/2 -translate-x-1/2 gap-2 select-none text-sm font-medium` + `app-icon.png` 20px（`size-5`）+ 文本「循迹」（`title-bar.tsx:90-102`） | 绝对居中；`views/title_bar.rs` 品牌组 | 复刻 |
| T-05 | 拖拽区 | 容器与品牌区均带 `data-tauri-drag-region`；左/右交互区显式 `data-tauri-drag-region={false}`（`title-bar.tsx:78,85-87,90-102,107-118`） | `WindowControlArea::Drag` 只包空白与品牌区，按钮区不包 | 复刻 |
| T-06 | 双击行为 | 标题栏 `onDoubleClick` ⇒ `appWindow.toggleMaximize()`（`title-bar.tsx:80`） | 空白区双击 ⇒ 最大化/还原（与系统 caption 一致）；按钮上双击不触发 | 复刻 |
| T-07 | 左区同步按钮 | `<div class="pl-1" data-tauri-drag-region={false}><SyncStatusButton/></div>`（`title-bar.tsx:85-87`） | `views/title_bar.rs::sync_badge`（§4.9） | 复刻 |
| T-08 | 右区顺序 | 待办 / 回收站 / 设置 / 关于 → ThemeModeToggle → WindowControls（`title-bar.tsx:107-118`） | 同序；导航钮 `Button ghost size-8` | 复刻 |

### 1.3 标题栏图标按钮与窗控三键

| # | 元素 | 现值与证据 | GPUI 落点 | 状态 |
|---|---|---|---|---|
| C-01 | 导航图标按钮 | `Button variant=ghost size=icon`，`size-8`（32×32），`text-muted-foreground hover:text-foreground`，图标 16px，`aria-label`/`Tooltip` 文案：待办 CheckSquare `/todo`、回收站 Trash2 `/todo/trash`、设置 Settings `/settings`、关于 Info `/about`（`title-bar.tsx:15-41,107-118`） | `ui/widgets.rs::icon_button(32)`；图标名走 `ui/icons.rs` lucide 映射 | 复刻 |
| C-02 | 主题切换钮 | ghost `h-8 w-8 rounded-md hover:bg-accent`；图标三态 Sun/Moon/Monitor；Tooltip 显示当前档「浅色/深色/跟随系统」（`components/theme-mode-toggle.tsx:62-103`） | `views/title_bar.rs::theme_toggle` + `state::theme` | 复刻 |
| C-03 | 窗控三键尺寸 | 每键 `width:46px`、`align-self:stretch`（吃满 36px 高）、透明底、`cursor:default`（`index.css:568-586`） | `views/title_bar.rs::window_controls`，46×36 命中区 | 复刻 |
| C-04 | 窗控图标 | 16×16 viewBox、渲染 `size-4`、描边 1.25、圆角 1.625、内容落 10×10 居中盒（`components/ui/window-controls.tsx:31-48`）；最小化/最大化/还原/关闭四枚内联 SVG（`:50-99`） | `ui/icons.rs` 自绘四图标（不依赖 lucide，Win11 caption 同形） | 复刻 |
| C-05 | hover/active 配色 | hover `color-mix(muted-foreground 12%)`、active 20%；focus-visible `outline 2px ring offset -2`（`index.css:588-600`）；关闭键 hover 底色 `--destructive` + 字 `oklch(0.99 0 0)`、active 85% 加黑（`index.css:602-610`） | `ui/widgets.rs` 窗控专用 hover 状态机（GPUI hover 只设一次，避 Argus 坑） | 复刻 |
| C-06 | 行为/无障碍 | 三钮 `aria-label`/`title`：最小化、最大化⇄还原、关闭；`data-testid="window-toggle-maximize"`；分别 `minimizeWindow()` / `toggleMaximizeWindow()` / `closeMainWindow()`（`window-controls.tsx:110-137`；包装见 `lib/window.ts:14-32`） | `platform::window_state`/`main_wndproc` 直调 | 适配 |
| C-07 | 平台条件 | 仅 Windows/Linux 自绘（`hasNativeMica` 与 `useCustomWindowControls`，`lib/platform.ts:14-30`；`window-controls.tsx:101-106` 非自绘平台返回 null） | Windows 自绘；macOS 用系统红绿灯 + 标题栏左内边距 78px | 适配 |

### 1.4 拖拽、平台差异与页面过渡

| # | 项 | 现值与证据 | GPUI 落点 | 状态 |
|---|---|---|---|---|
| B-01 | macOS 标题栏让位 | `.platform-mac .title-bar { padding-left: 78px }`（`index.css:620-622`）——给红绿灯留位 | `views/title_bar.rs` 按 `cfg!(target_os)` 应用 78px | 复刻 |
| B-02 | Linux 半透明材质 | `.platform-linux .title-bar/.main { backdrop-filter: blur(20px) saturate(125%) }`（`index.css:624-627`） | 无 Mica 时用自绘模糊/半透明层 | 适配 |
| B-03 | 平台 class 注入 | `applyPlatformClass()` 给 `<html>` 加 `platform-mac/win/linux`（`lib/platform.ts:32-38`，`main.tsx:35` 调用） | 编译期 `cfg!`，无需运行时 class | 不适用 |
| B-04 | 页面入场动效 | 路由段变化时 `key={pathname.split("/")[1]}` 重挂载 + `.page-transition`：`page-enter var(--duration-base) ease-out`，`opacity 0→1` + `translateY(6px)→0`（`components/layout/app-shell.tsx:113-130`；`index.css:441-455`） | `app.rs` 路由切换 ⇒ `with_animation(200ms)` 同曲线 | 复刻 |
| B-05 | 动效 token | `--duration-instant 100ms / fast 150ms / base 200ms / slow 300ms`（`index.css:47-50`） | `motion.rs` 四档（与 `tokens` 分离，plan D4） | 复刻 |
| B-06 | 窗口最大化状态订阅 | `useMaximized`：初始 `isMaximized()` + `onResized` 后再查；非 Tauri 环境静默 false（`lib/window.ts:40-75`） | `platform::window_state` 事件回调 ⇒ `cx.notify()` | 适配 |

### 1.5 Mica 链（Windows 背景材质）

| # | 环节 | 现值与证据 | GPUI 落点 | 状态 |
|---|---|---|---|---|
| M-01 | 主题联动入口 | `useMicaEffect()`：读 `<html>.dark` 判亮暗，暗色 ⇒ `micaDisable()`、亮色 ⇒ `micaApply()`；首次同步 + `MutationObserver` 监听 `<html>` class（`hooks/use-mica-effect.ts:18-55`） | `theme.rs::apply()` 内按 `ThemeMode` 切 `MicaBackdrop`（不再需要 observer） | 适配 |
| M-02 | 应用/关闭命令 | `apply_mica` / `disable_mica`（`lib/tauri.ts:1954-1955`；Rust `commands/mica_cmd.rs:71-81`） | 直调 `platform::mica` | 适配 |
| M-03 | 为何不用 windowEffects | 无边框窗上 Tauri `windowEffects` 不生效，改 DWM 直调（`commands/mica_cmd.rs:3-9` 头注释） | GPUI `MicaBackdrop` 优先，不生效再 `platform::mica` DWM 兜底（plan D1） | 适配 |
| M-04 | DWM 实现 | `DWMWA_SYSTEMBACKDROP_TYPE=DWMSBT_MAINWINDOW`；`DwmSetWindowAttribute` 打在顶层 HWND（循环 `GetParent` 找顶层）（`commands/mica_cmd.rs:88-132`）；关闭写 `DWMSBT_NONE`（`:79-81`） | `platform/mica.rs` 同 API | 重写 |
| M-05 | Mica 诊断 | 命令 `mica_diagnostics` 返回 `MicaDiagnostics{platform,windowsBuild,micaSupported,transparencyEnabled,topHwnd,hasNoRedirectionBitmap,backdropBefore,backdropAfter,applyResult}`（`commands/mica_cmd.rs:33-64`；`lib/tauri.ts:1952`） | 设置-诊断页保留同名诊断（18a-3） | 复刻 |
| M-06 | 启动即应用 | setup 阶段 `mica_cmd::apply_mica_dwm(_app.handle())`（`lib.rs:412`） | `app.rs` 首帧后应用；重建窗口后再应用（同 `create_main_window`） | 复刻 |

### 1.6 关窗驻留与托盘

| # | 项 | 现值与证据 | GPUI 落点 | 状态 |
|---|---|---|---|---|
| Q-01 | 关窗=隐藏 | 主窗 `CloseRequested`：无托盘 ⇒ `mark_quitting()` 真退出；有托盘 ⇒ `emit("tray-close-hint")` + `mark_user_close()` + `window.hide()` + `set_memory_usage_level(true)` + `schedule_recycle_on_hide()` + `api.prevent_close()`（`lib.rs:294-318`） | `platform::tray` 判定 + `views/shell.rs` 关窗拦截（`WindowControlArea::Close` 不走默认关闭） | 适配 |
| Q-02 | 托盘可用性 | `TRAY_AVAILABLE` 原子量默认 true（`commands/tray.rs:59-62`）；`setup_tray` 后延迟 2s 读托盘 rect 复核，失败置 false 并打日志；`--hidden` 姿态下托盘失败直接 `exit(0)`（`commands/tray.rs:280-300`） | 启动后延迟探测；失败时关窗行为回落「真退出」，防幽灵进程 | 重写 |
| Q-03 | 托盘菜单 | `TRAY_MENU_SPEC` 三项：显示循迹 / 快速新建任务 / 退出（`commands/tray.rs:35-41`）；`TrayIconBuilder::with_id("orbit-tray")` tooltip「循迹」、`show_menu_on_left_click(false)`（`:218-270`） | `platform/tray.rs`（tray-icon + muda），文案/顺序/图标同源 | 重写 |
| Q-04 | 托盘左键 | 左键 `Up` ⇒ `show_main_window`（`commands/tray.rs:255-270`） | 同 | 重写 |
| Q-05 | 快速新建 | 菜单「快速新建任务」⇒ 窗不存在时 `mark_pending_quick_add()` + `show_main_window`；窗在则 `emit("tray-quick-add")`（`commands/tray.rs:228-254`；`TRAY_QUICK_ADD_EVENT` 定义 `:21`） | `AppEvent::QuickAdd` ⇒ 窗口唤起后 2s 补发（对应 `window_recycler.rs:287-470`） | 适配 |
| Q-06 | 退出前同步 | `quit_app`：`mark_quitting()` ⇒ `emit("sync-exit-start")` ⇒ `run_exit_sync(EXIT_SYNC_TIMEOUT_SECS=15s)` ⇒ `emit("sync-exit-done")` ⇒（Windows）`schedule_all_on_quit` ⇒ `win.destroy()` ⇒ `app.exit(0)`（`commands/tray.rs:75-92`；超时常量 `:44`；事件名 `:47,:50`） | `platform` 退出序列 + 前端等价遮罩（§2.7） | 适配 |
| Q-07 | 前端提示 | 监听 `tray-close-hint`，localStorage 只提示一次：`toast.info("循迹已驻留系统托盘：提醒与定时同步继续在后台运行；退出请用托盘菜单。")`（`components/layout/app-shell.tsx:100-109`；键 `orbit.tray.closeHinted` `:27`） | `state::toast` 一次性消息（键写 `settings.json`） | 复刻 |
| Q-08 | 托盘图标 | `default_window_icon` 先 `crop_to_content()` 去 7% 边距，再按 Windows `SM_CXSMICON` 盒式下采样（`commands/tray.rs:195-215`） | `assets.rs` 预生成多尺寸 ico/png，同裁剪口径 | 适配 |
| Q-09 | 关窗后内存 | WebView2 内存档位降 Low（`COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW=1`），唤起时 Normal；直接 `controller.CoreWebView2().cast::<ICoreWebView2_19>()`，非 Windows no-op（`commands/webview_low_power.rs:23-53`；挂点 `lib.rs:316`） | 无 WebView；改为卸载/冻结视图 + `cx.background_executor` 释放 | 不适用 |

### 1.7 窗口回收 / 重建 / `--hidden` 启动

| # | 项 | 现值与证据 | GPUI 落点 | 状态 |
|---|---|---|---|---|
| R-01 | 隐藏后 5 分钟销毁 | `RECYCLE_AFTER_SECS=300`（`commands/window_recycler.rs:68`）；`schedule_recycle_on_hide`：5min 后仍不可见 ⇒ `register_hotkey_fallback()` + `remember_geometry()` + `win.destroy()`（`:470-508`） | `platform::window_state` 定时回收；先记几何/最大化再销毁（plan A4） | 重写 |
| R-02 | 统一唤起入口 | `show_or_create_main_window`：`cancel_recycle_on_show()` + `startup_cmd::mark_activated()` + 主线程 `wake_main_window`（`window_recycler.rs:159-175`；`lib.rs:713` 注册命令 `show_main_window_cmd`） | `app.rs` 单一 `activate_main_window()` | 适配 |
| R-03 | 唤起既有窗 | `activate_window`：`show` + `unminimize` + 可选 `restore_maximized` + Windows `force_foreground`（`SetWindowPos HWND_TOP` + `AttachThreadInput` 绕前台锁）+ `set_focus`（`window_recycler.rs:201-286`，常量 `:71-80`） | `platform` 前台抢占；GPUI 自带 activate，需实测 | 适配 |
| R-04 | 重建窗口 | `rebuild_main_window` ⇒ `create_main_window`：复制 `tauri.conf` 的 `"main"` 配置 `WebviewWindowBuilder::from_config`，`restore_state(window_state_flags())` 只恢复位置/尺寸，重应用 Mica，`PENDING_QUICK_ADD` 则 2s 后补发 `tray-quick-add`（`window_recycler.rs:287-470`） | 重建窗口复用同一 `WindowOptions`；几何/最大化来自 settings | 重写 |
| R-05 | 回收调度状态 | static 状态机：`RESTORE_MAXIMIZED` / `REBUILDING` / `PENDING_QUICK_ADD` / `RECYCLE_SCHEDULED` / `QUITTING` / `USER_CLOSED`（`window_recycler.rs:85-104`） | `state::AppState.window: WindowLifecycle`（§6.1） | 适配 |
| R-06 | 隐藏启动标志 | `HIDDEN_FLAG="--hidden"` 精确匹配（`commands/startup_cmd.rs:21,30-32`）；`resolve_launch_mode()` 落原子量（`:35-39`）；`mark_activated()` 清标志（`:53-55`）——理由：自启+托盘唤起+300s 回收+再唤起曾导致「只有后台 WebView 没有窗口」（`:46-52`） | `LaunchMode` 解析一次，唤起即清 | 适配 |
| R-07 | 自启注入 | autostart 插件 `args(["--hidden"])`（`lib.rs:280-288`）；启动即 `resolve_launch_mode` ⇒ 低功耗 + 排回收（`lib.rs:372-374`） | `platform::autostart` 注册项写 `--hidden` | 重写 |
| R-08 | 前端跳过 show | `startupLaunchedHidden()`（命令：`lib/tauri.ts:1779`；Rust `startup_cmd.rs:58-61`）为 true 则 `main.tsx` 不 `show()`（`main.tsx:47-54`） | M0 门控就绪后再决定 show | 复刻 |
| R-09 | 8 秒兜底 | 若前端链路失败（权限/JS 异常/devUrl 不可达），Rust 侧 `thread::sleep(8s)` 后兜底 `win.show()`（`lib.rs:378-403`） | M1：门控超时兜底 show + 日志 | 适配 |
| R-10 | 退出拦截 | `RunEvent::ExitRequested` 且 `!is_quitting()` ⇒ `api.prevent_exit()`（`lib.rs:733-736`；注释 `:294`） | 托盘常驻语义：销毁最后一窗不等于退出 | 适配 |
| R-11 | 单实例看门狗 | `single_instance_guard::arm()` 必须在单实例插件前（`lib.rs:195`；插件注册 `:235-240`）：首实例卡死时二次实例不僵尸。阈值：启动就绪 30s、PING 1000ms、终止等待 3000ms、心跳 5s、连续丢 4 拍（`commands/single_instance_guard.rs:34-49`）；`start_main_thread_monitor`（`:75-113`）；`on_stalled_startup` 双条件确认后 `terminate_and_relaunch`（`:130-190`）；`mark_ready` + 监控在 setup 尾（`lib.rs:474-475`） | `platform/single_instance.rs`：命名锁 + argv 转交 + 心跳守护（plan D11） | 重写 |
| R-12 | 单实例唤起分发 | 单实例插件回调：`launched_hidden(argv)` 或 `is_quitting()` ⇒ 直接 return；否则 `show_or_create_main_window`（`lib.rs:235-240`） | 转交参数 ⇒ 激活/隐藏逻辑同源 | 复刻 |

### 1.8 复刻提醒（窗口层）

- 无边框 + `transparent` + 自绘三键是 Windows 观感的核心，四项任一缺失都会「看起来不像」；GPUI 必须真自绘 36px 并保持 46px 键宽（plan A4）。
- `titleBarStyle: Overlay` 在 Tauri 侧只影响命中区；GPUI 里不要试图复用系统 caption（会带出原生 hover 与高度）。
- 窗口回收链路有「顺序陷阱」：必须先记几何/最大化、再销毁、再重建、再恢复，且 `mark_activated` 要在唤起入口清；顺序反了就是 `--hidden` 自启那个历史 bug 的复现路径。

---

## 2. 应用壳与路由

### 2.1 启动状态机（`App.tsx`）

| # | 状态/环节 | 现值与证据 | GPUI 落点 | 状态 |
|---|---|---|---|---|
| S-01 | 三态门控 | `type BootState = "checking" \| "unlock" \| "ready"`（`App.tsx:33`） | `state::BootGate { Checking, Unlock, Ready }` | 复刻 |
| S-02 | 启动探测 | mount 后：`masterAuthHas()` true ⇒ `"unlock"`；false ⇒ `dbInitPlaintext()` + `ensureDeviceId()` ⇒ `"ready"`（`App.tsx:127-141`） | `app.rs` 首帧异步探测（tokio），完成前画 spinner | 适配 |
| S-03 | 解锁成功 | `dbInitEncrypted()` + `ensureDeviceId()` ⇒ `"ready"`；失败回 `"checking"` 并写 `bootError`（`App.tsx:144-155`） | 同语义，错误文案入 `state::boot_error` | 复刻 |
| S-04 | 首屏度量 | `boot !== "checking"` 时 `markFirstScreenReady()`（`perfFirstScreenMark`，`App.tsx:159-162`；命令 `lib/tauri.ts:1881`） | `service::diagnostics` 打点（GPUI 真首帧） | 适配 |
| S-05 | 设备标识 | localStorage `orbit_device_id`，无则 `crypto.randomUUID()`；写库失败含 "already set" 放行，其余报「设备标识写入失败」；回读断言（`App.tsx:35-63`） | `settings.json.device_id` + `db_set_device_id`（幂等） | 适配 |
| S-06 | checking 画面 | 居中 `Spinner` 32；失败显示 `bootError` + 「重启应用并重试」`window.location.reload()`（`App.tsx:164-185`） | 门控视图：spinner / 错误 + 重试（重载等价于重启门控） | 复刻 |
| S-07 | unlock 画面 | `<UnlockPage onUnlocked={handleUnlocked}/>`（`App.tsx:187-189`） | `views/unlock.rs`（18a-3 已登记） | 复刻 |
| S-08 | ready 装配 | `ErrorBoundary(fallback=BootCrashFallback)` ⇒ `<ReadyShell/>`（`App.tsx:192-196`） | `app.rs` Root 装配 | 复刻 |
| S-09 | ReadyShell Provider 栈 | `useDbInvalidation()`、`useSyncInvalidation()`、`useTodoReminderListener()`、`useStartupSync()`、`useExitSyncMask()`；`TooltipProvider > UndoStackProvider > RouterProvider`；`<Toaster position="top-right"/>`（`App.tsx:66-90`） | 事件订阅在 `app.rs` 装配；tooltip host / undo provider / toast host 对应 GPUI 原语层 | 适配 |
| S-10 | 壳崩溃回退 | 「应用壳遇到了问题」+「重试」「重载应用」两钮（`App.tsx:96-121`） | `AppMode` 级错误页（plan D7） | 复刻 |
| S-11 | 解锁页细节 | `masterAuthUnlock(password)`；`h-screen` 居中、`form max-w-xs text-center space-y-4`、`app-icon.png size-16`、h1「循迹」、说明「请输入主密码解锁」、`Input type=password autoFocus`、错误 `text-xs text-destructive`、按钮 `w-full disabled=!password\|\|loading`，文案 解锁中…/解锁（`pages/unlock-page.tsx:39-60`） | `views/unlock.rs`（1:1，含 320px 卡片宽） | 复刻 |

### 2.2 `main.tsx` 启动链

| # | 环节 | 现值与证据 | GPUI 落点 | 状态 |
|---|---|---|---|---|
| N-01 | 浏览器 mock IPC | `(DEV \|\| VITE_E2E_MOCK==="1") && !("__TAURI_INTERNALS__" in window)` ⇒ `installBrowserIpc()`（`main.tsx:22-27`） | 测试用 `MockService` 实现（plan：`#[gpui_kit::test]`） | 适配 |
| N-02 | 主题/字体初始化 | `initThemeOnStartup()`、`initFontSettingsOnStartup()`、`applyPlatformClass()`（`main.tsx:30-35`） | `theme.rs::init()`（settings 读盘 → token） | 复刻 |
| N-03 | 窗口显示决策 | 动态 import `@tauri-apps/api/window` ⇒ `startupLaunchedHidden()`；非 hidden 才 `getCurrentWindow().show()`；失败 `console.error("[startup] 主窗显示失败")`（`main.tsx:47-54`） | `app.rs`：门控 Ready 且非 Hidden ⇒ show | 适配 |
| N-04 | 生产右键抑制 | 非 input/textarea/contenteditable 上 `contextmenu` `preventDefault`（`main.tsx:58-65`） | GPUI 无原生网页菜单；右键事件仅供业务菜单 | 不适用 |
| N-05 | QueryClient 默认值 | `staleTime 30s`、`gcTime 10min`、`refetchOnWindowFocus:false`（`main.tsx:67-78`） | `state/queries.rs` 默认值同口径（§4.3） | 复刻 |
| N-06 | StrictMode | `VITE_E2E_NO_STRICT==="1"` 时关闭（`main.tsx:84-97`） | 无对应（GPUI 无双挂载）；测试专用 | 不适用 |

### 2.3 路由表（`router.tsx`）

| # | 路由 | 元素/懒加载 | 证据 | GPUI 落点 | 状态 |
|---|---|---|---|---|---|
| RT-01 | `/` | `<AppShell/>`（壳层常驻，children 渲染到 `main` 内） | `router.tsx:69-71` | `views/shell.rs` 根视图 | 复刻 |
| RT-02 | `/` index | `<Navigate to="/todo" replace/>` | `router.tsx:50-52` | `AppMode::Ready` 默认 route = Todo | 复刻 |
| RT-03 | `/todo` | `TodoShell`（`errorElement` 同壳） | `router.tsx:53-55` | `views/todo/shell.rs` | 复刻 |
| RT-04 | `/todo` index | `TaskPanel`（lazy） | `router.tsx:56` | `views/todo/panel.rs` | 复刻 |
| RT-05 | `/todo/trash` | `TrashPanel`（lazy） | `router.tsx:57` | `views/todo/trash.rs` | 复刻 |
| RT-06 | `/todo/stats` | `StatsPanel`（lazy） | `router.tsx:58` | `views/todo/stats.rs` | 复刻 |
| RT-07 | `/todo/review` | `ReviewPanel`（lazy） | `router.tsx:59` | `views/todo/review_center.rs` | 复刻 |
| RT-08 | `/settings` | `SettingsPage`（lazy，errorElement） | `router.tsx:60-62` | `views/settings/page.rs`（18a-3） | 复刻 |
| RT-09 | `/about` | `AboutPage`（lazy，errorElement） | `router.tsx:63-64` | `views/about.rs` | 复刻 |
| RT-10 | `/sync-recovery` | `SyncRecoveryPage`（lazy，errorElement） | `router.tsx:65-66` | `views/sync_recovery.rs` | 复刻 |
| RT-11 | 懒加载回退 | `LazyFallback`：`grid h-full place-items-center` + `Spinner` 32；`page()` = `Suspense fallback`（`router.tsx:37-47`） | GPUI 无代码分割，首次进入视图的初始化用同款 spinner | 适配 |
| RT-12 | 未知路径 | 无显式 404 路由（浏览器 history 落到 `/` 重定向逻辑之外） | `router.tsx:69-71` | 建议 `route` 兜底到 `/todo`（与 index 一致） | 待确认 |

### 2.4 AppShell 结构（`components/layout/app-shell.tsx`）

| # | 元素 | 现值与证据 | GPUI 落点 | 状态 |
|---|---|---|---|---|
| AS-01 | 壳布局 | `div flex h-screen flex-col overflow-hidden`；`<TitleBar/>`；`main flex-1 overflow-y-auto bg-background/60 dark:bg-background/85`（`app-shell.tsx:113-134`） | `views/shell.rs`：标题栏固定 36px + 主区滚动容器 | 复刻 |
| AS-02 | 页面过渡挂载 | 内层 `div key={location.pathname.split("/")[1] ?? ""} className="page-transition h-full"`（`:125-130`） | 路由段变化 ⇒ 整块重挂载 + 入场动画（§1.4 B-04） | 复刻 |
| AS-03 | 内层 ErrorBoundary | 包 `<Outlet/>`，fallback `OutletCrashFallback`：「页面遇到了问题，已保留标题栏与后台监听」+「重试」「回到今天」（`:113-124`、`:46-77`） | 内容页崩溃隔离在壳层内，标题栏/托盘监听不死（`components/error-boundary.tsx:1-13` 两层设计说明） | 复刻 |
| AS-04 | 浮层挂载 | 壳层平级：`<CommandPalette open=.../>`、`<GlobalSearchDialog/>`、`<ShortcutHelpDialog/>`（`:136-140`） | `ui/overlay.rs` 全局浮层栈（不挂在页面树内） | 复刻 |
| AS-05 | 开关态来源 | 全部从 `useAppStore` 取：`commandOpen/setCommandOpen`、`searchOpen/setSearchOpen`、`shortcutHelpOpen/setShortcutHelpOpen`、`bumpQuickAddIntent`（`:80-86`） | `state/AppState`（§4.1） | 适配 |
| AS-06 | 托盘事件监听 | `listen("tray-quick-add") ⇒ bumpQuickAddIntent()`（`:92-97`）；`listen("tray-close-hint") ⇒ 一次性 toast`（`:100-109`） | `app.rs` 事件总线订阅 | 复刻 |
| AS-07 | 行为 hooks | `useMicaEffect()`、`useGlobalQuickAdd()`（`:87-89`） | `theme.rs` / `platform::hotkey` | 复刻 |
| AS-08 | 开发崩溃探针 | `DevCrashProbe`：DEV 且 `?crash=inner` 抛错，验证内层边界（`:34-43`） | 测试钩子（`#[gpui_kit::test]` 内部标记） | 不适用 |

### 2.5 TodoShell 壳层（`features/todo/desktop/todo-shell.tsx`，内容页共享骨架）

| # | 项 | 现值与证据 | GPUI 落点 | 状态 |
|---|---|---|---|---|
| TS-01 | 职责 | 路由 `/todo` 外壳：侧栏 + 选中态 + 抽屉/表单/撤销 Provider；跨面板持久（详情抽屉、新建表单、撤销 Provider、标签管理器）（`:1-17`） | `views/todo/shell.rs` + `state/todo_state.rs` | 复刻 |
| TS-02 | 选中态四选一 | `quickView:"all"`、`projectId:null`、`ungrouped:false`、`savedFilterId:null`（`:130-134`）互斥清空（`:396-416`）；`selectProject` 清其余并 `quickView="all"`（`:378-384`） | `state.todo: Selection`（single active selector） | 复刻 |
| TS-03 | 意图消费 | `taskFormIntent≠0 ⇒ setFormOpen(true)+consume`（`:148-152`）；`projectSelectIntent≠null ⇒ selectProject+consume`（`:386-390`） | 同（`state.consume(intent)`） | 适配 |
| TS-04 | 跨面板导航 | 停在 trash/stats 子面板时点击侧栏先 `navigate("/todo")`（`selectInPanel`，`:1-17` 头注释） | 路由切换由 `app.rs` 统一；侧栏点击先回 Todo 根 | 复刻 |
| TS-05 | 全量任务通道 | `["todo_tasks","",taskPredicate]`（keyword 恒空），`enabled=needsFullTasks`，`gcTime 10_000`，无 `placeholderData`（`:223-243`）；`needsFullTasks = needsTodoIndexNav(pathname) \|\| panelNeedsFullTasks`（`:220-221`） | `state/queries.rs` 按当前 route 决定是否保活全量列表 | 适配 |
| TS-06 | 侧栏计数 | `["todo_tasks","overview"]` + `["todo_tasks","sidebar-counts",todayZero]` 七路 overview 并发（undone/done/today/planned/week/favorite/myDay）（`:246-286`） | `service::todo::overview` + 缓存键（§4.3） | 适配 |
| TS-07 | 日界滚动 | `todayTick` 60s `setInterval` 重算 `todayZero`（`:175-184`） | `app.rs` 常驻 60s tick（本地日界，勿用 UTC） | 复刻 |
| TS-08 | 布局与子件 | `flex h-full overflow-hidden`：左 `ProjectSidebar`（`:457-481`）、中 `role="region" aria-label="任务面板" flex min-w-0 flex-1` + `<Outlet/>`（`:484-490`）、右 `TaskDetailDrawer`（`:493`）、`TaskCreateDrawer`（`:497-508`）、`SavedFilterDialog`/`LabelManager`（`:511-523`）；`TodoShellContext.Provider > UndoableDeleteProvider`（`:453-454`） | `views/todo/shell.rs` 三栏 + 抽屉/弹窗层 | 复刻 |
| TS-09 | 上下文契约 | `useTodoShell()` 缺 Provider 抛错（`:115-119`） | `state::TodoState` 作为唯一入参，不靠隐式 context | 复刻 |
| TS-10 | 与壳层接口 | 数据查询在壳层、数据刷新靠 `db-change` 失效（§4.4）；搜索「打开任务」= `setSelectedTaskId` + `navigate("/todo")`（`command-palette.tsx:142-158`、`global-search-dialog.tsx:89-144`） | 同；GPUI 用 `state.todo.selected_task` | 复刻 |

### 2.6 过渡 / 懒加载 / 错误边界小结

- 过渡：路由首段 key 变化触发 `.page-transition`（200ms + 6px），作用范围是**整块内容页**，不含标题栏；GPUI 里请对内容容器而非根做动画，否则标题栏会抖（`app-shell.tsx:113-130`、`index.css:441-455`）。
- 懒加载：React 侧为分包，GPUI 无等价物；但「首次进入某视图的初始化 spinner」要保留同观感（`router.tsx:37-47`）。
- 错误边界：两层 class 组件，内层保壳层、外层保进程；GPUI 用 `AppMode` 级和内容页级两级 panic 捕获（`components/error-boundary.tsx:32-50`）。
- 路由错误页：`route-error.tsx` 用 `bg-[var(--m-bg)]`，而 `--m-bg` 在 `index.css` 全仓未定义 ⇒ 实际透明兜底，复刻时须显式给错误页底色（见 §7 R-03）。

### 2.7 退出同步遮罩（`ReadyShell`）

- `useExitSyncMask()` 监听 `sync-exit-start` / `sync-exit-done`，置 `exiting`（`hooks/use-exit-sync.ts:19-43`），最长 16s 兜底复位（`EXIT_MASK_MAX_MS=16_000`，`:17`）。
- 遮罩：`fixed inset-0 z-[100] bg-background/80 backdrop-blur-sm` + 居中 `Spinner` 32 + 文本「正在同步云端数据…」（`App.tsx:82-87`）。
- GPUI 落点：`views/shell.rs` 退出遮罩（z 序最高）；窗口销毁前由 Rust 侧等待退出同步（`tray.rs:75-92`），遮罩只是可见反馈，不能作为同步完成判据。

---

## 3. 全局浮层

### 3.1 浮层总表

| # | 浮层 | 触发/宿主 | 组件与几何 | 数据/行为 | GPUI 落点 | 状态 |
|---|---|---|---|---|---|---|
| O-01 | 命令面板 | `Ctrl+P`（全局）或命令按钮；`AppShell` 挂载（`app-shell.tsx:136`） | `CommandDialog`：`DialogContent p-0 overflow-hidden`、`max-w-lg`（`command.tsx:26-39`） | §3.2 | `views/command_palette.rs` | 复刻 |
| O-02 | 全局搜索 | `Ctrl+K`；`AppShell` 挂载（`:138`） | 同一 `Dialog` 家族（`global-search-dialog.tsx`） | §3.3 | `views/global_search.rs` | 复刻 |
| O-03 | 快捷键帮助 | `?`（Shift+/）；`AppShell` 挂载（`:140`） | `Dialog max-w-md`（`shortcut-help-dialog.tsx:37-47`） | §3.4 | `views/shortcut_help.rs` | 复刻 |
| O-04 | Toast | `sonner` 全仓单例；`App.tsx` 根挂载 `position="top-right"`（`:88-90`） | `Toaster` 走 `--normal-bg : var(--popover)`（`sonner.tsx:11-33`） | §3.5 | `ui/overlay.rs::ToastHost` | 复刻 |
| O-05 | Tooltip | `TooltipProvider delayDuration=0` 包全树（`App.tsx:68-70`；`tooltip.tsx:7`） | `bg-primary text-primary-foreground px-3 py-1.5 text-xs rounded-md` + 箭头（`tooltip.tsx:44-52`） | §3.6 | `ui/widgets.rs::tooltip` | 复刻 |
| O-06 | 通用确认 | `AlertDialog`（`alert-dialog.tsx:47-63`）/ 危险确认（`dangerous-confirm-dialog.tsx`） | 居中 `sm:max-w-lg` / 5s 冷静期 | §3.7 | `ui/overlay.rs::Confirm` | 复刻 |
| O-07 | 右键菜单 | `ContextMenuBase`（`context-menu.tsx:64-81`）+ Radix DropdownMenu | 懒挂载 + 哨兵锚点 | §3.8 | `ui/overlay.rs::ContextMenu` | 适配 |
| O-08 | 侧栏/工具条下拉 | Radix `DropdownMenu`/`Popover`/`Select` | 见 §3.9 | §3.9 | `ui/widgets.rs` 对应件 | 复刻 |
| O-09 | 抽屉 | Radix Dialog 复用的 `Sheet`（`sheet.tsx`） | 右侧、顶起于标题栏下 | 内容页/设置大量使用（18a-2/3） | `ui/overlay.rs::Drawer` | 复刻 |
| O-10 | 提醒卡片 | `toast.custom(<ReminderToast>)`，10s 自动收（`hooks/use-todo-reminder-listener.tsx:113-171`） | 三档推迟 + 查看任务 + 关闭 | §4.6 | `views/shell.rs` 派生 toast | 复刻 |

### 3.2 命令面板逐条（`components/layout/command-palette.tsx`）

| # | 命令 id（cmdk value） | 标题 | 图标 | 动作（源码证据） |
|---|---|---|---|---|
| P-01 | `新建任务 new task` | 新建任务 | Plus | 关闭面板 + `bumpTaskFormIntent()`（`:105-110`） |
| P-02 | `切换主题 theme light dark system` | 切换主题 | SunMoon | `cycleThemeMode()` + 关闭（`:111-117`） |
| P-03 | `切换视图 view kanban calendar list table matrix 看板 日历 列表 表格 矩阵` | 切换视图（下一档） | LayoutGrid | 关闭 + `bumpViewToggleIntent()`（`:118-127`） |
| P-04 | `待办 待办` | 待办 | CheckSquare | `navigate("/todo")` + 关闭（`ROUTES` `:34-40`；渲染 `:128-141`） |
| P-05 | `回收站 待办` | 回收站 | Trash2 | `/todo/trash` |
| P-06 | `统计 待办` | 统计 | BarChart3 | `/todo/stats` |
| P-07 | `设置 系统` | 设置 | Settings | `/settings` |
| P-08 | `关于 系统` | 关于 | Info | `/about` |
| P-09 | 最近任务（每条 title 作 value，`Clock` 图标） | 任务标题（`truncate`） | Clock | `setSelectedTaskId(task.id)` + `go("/todo")`（`:142-158`） |

- 面板输入：`CommandInput placeholder="搜索页面或最近任务..." autoFocus`、`CommandEmpty`「无匹配结果」（`:92-95`）。
- 最近任务数据源：`["todo_tasks"]` + `todoTaskList({page:1,page_size:1000})`，`enabled=open`；过滤 `!is_deleted`、按 `updated_at` 降序取前 5（`:63-75`）。
- 分组名固定「命令 / 待办 / 系统 / 最近任务」（`:96-158`）。
- GPUI 落点：`views/command_palette.rs` + `ui/widgets.rs::command_list`（自绘过滤，plan D18）；值字符串原样保留供键盘搜索匹配。

### 3.3 全局搜索（`components/layout/global-search-dialog.tsx`）

| # | 项 | 证据 | 说明 |
|---|---|---|---|
| GS-01 | 防抖 | `useDebouncedValue(keyword.trim(), 250)`（`:39`） | 250ms；关闭时清词（`:42-44`） |
| GS-02 | 查询 | `["global-search", debounced]` + `globalSearch(debounced,20)`；`enabled=open&&debounced.length>0`；`staleTime 30_000`；`placeholderData: prev`；`gcTime 5_000`（`:46-55`） | 无结果不闪空 |
| GS-03 | 项目结果 | `Folder` 图标、按 `p.hex_color` 着色；`requestProjectSelect(p.id)` + `go("/todo")`（`:89-118`） | ⇒ TodoShell 消费意图切项目 |
| GS-04 | 任务结果 | `CheckSquare`；已完成加「已完成」尾标；`openTask` = `setSelectedTaskId` + `go("/todo")`（`:119-136`） | |
| GS-05 | 评论结果 | `MessageSquare`；正文 + `task_title`；`openTask(c.task_id)`（`:137-144`） | |
| GS-06 | 空态文案 | 「输入关键词开始搜索」/「搜索出错，请重试」/「搜索中…」/「无匹配结果」（`:79-87`） | 四态必须全复刻 |

### 3.4 快捷键帮助（`components/layout/shortcut-help-dialog.tsx` + `features/todo/shared/shortcut-help.ts`）

| # | 项 | 证据 |
|---|---|---|
| SH-01 | 打开条件 | `Shift+/`（即 `?`），且焦点不在 `input, textarea, [contenteditable=true]`；`preventDefault` 后 `setShortcutHelpOpen(true)`（`title-bar.tsx:66-71`；判定 `shortcut-help.ts:27-29`） |
| SH-02 | 面板形态 | `Dialog max-w-md`；标题 `Keyboard` + 「键盘快捷键」；描述「提升操作效率的快捷键一览；按 Esc 关闭。」（`shortcut-help-dialog.tsx:37-47`） |
| SH-03 | 渲染规则 | 按 `SHORTCUT_GROUPS` 分组；`keys` 以 `+` 拆成 `kbd`（`h-6 min-w-6 rounded-md border border-border/60 bg-muted font-mono text-xs`）（`:49-75`） |
| SH-04 | 数据唯一源 | `SHORTCUT_GROUPS` 三组（全局/任务列表/任务详情）（`shortcut-help.ts:31-59`）；帮助面板与设置「快捷键」页同源（`settings/shortcuts-section.tsx`） |

### 3.5 Toast（`components/ui/sonner.tsx`）

| # | 项 | 证据/口径 |
|---|---|---|
| TO-01 | 宿主 | `App.tsx` 根 `<Toaster position="top-right"/>`，不开 `richColors`（`App.tsx:88-90`） |
| TO-02 | 配色变量 | `--normal-bg : var(--popover)`、描述 `text-muted-foreground`、action `bg-primary`、cancel `bg-muted`（`sonner.tsx:11-33`） |
| TO-03 | 撤销型 toast | `toast.success` + action「撤销」，停留 `UNDO_DELAY_MS`，超时 commit 真删；每笔删除独立计时器（`hooks/use-undoable-delete.tsx:81-144`；批量文案「已删除 N 个{entityLabel}」`:105-107`） |
| TO-04 | 同步结果 | 成功 `toast.success(...)`；后台失败 `toast.error("后台自动同步失败：…")`；取消 `toast.info("已取消同步")`（`sync-status-button.tsx:92-200`） |
| TO-05 | 提醒 | 系统通知（notify-rust）与前端卡片并存：`toast.custom(<ReminderToast>)`，`duration=10s`（`use-todo-reminder-listener.tsx:113-171`） |
| TO-06 | 一次性提示 | 托盘关闭提示只弹一次（`orbit.tray.closeHinted`，`app-shell.tsx:100-109`） |
| TO-07 | 定位/时长 | 右上角、宽随内容；GPUI 侧需自绘队列（同 plan D-未列，建议补一条差异：Toast 生命周期自管） |

### 3.6 Tooltip（`components/ui/tooltip.tsx`）

| # | 项 | 证据/口径 |
|---|---|---|
| TT-01 | 全局延迟 | `TooltipProvider delayDuration={0}`（`tooltip.tsx:7`）——悬停即出，不做 300ms 迟滞 |
| TT-02 | 皮肤 | `bg-primary text-primary-foreground`、`px-3 py-1.5 text-xs rounded-md`、箭头 `size-2.5 bg-primary fill-primary`（`:44-52`）；与 AGENTS.md「悬浮提示统一主题色底白字」一致 |
| TT-03 | 用点 | 标题栏四导航钮（`title-bar.tsx:20-40`）、主题切换（`theme-mode-toggle.tsx:82-103`）、同步状态钮（`sync-status-button.tsx:262-271`）等 |
| TT-04 | 内容结构 | 同步钮 tooltip = 状态标签 / 进度文案 / 失败原因 / 上次同步 / 下次自动同步 / 操作提示（`sync-status-button.tsx:262-271`） |

### 3.7 通用确认对话框

| # | 项 | 证据/口径 |
|---|---|---|
| CD-01 | 标准确认 | `AlertDialog`：Overlay `bg-black/50`；Content `fixed top/left 50% -translate-50% grid gap-4 rounded-lg border p-6 shadow-lg sm:max-w-lg`（`alert-dialog.tsx:47-63`）；Header/Footer（Footer 窄屏纵向、`sm:flex-row sm:justify-end`） |
| CD-02 | 危险确认 | `DANGEROUS_HOLD_SECONDS=5`（`dangerous-confirm-dialog.tsx:26`）；倒计时文案「请阅读后果（{n}s）」（`:32-35`）；`holdPaused` ⇒「请稍候…」（`:41-49`）；按住/等待满 5s 才可确认 |
| CD-03 | 刻意不用 Portal | 2026-11 线上事故：Radix AlertDialog 在 WebView2 某版本只出灰罩不出白框；该组件用内联 `fixed` 一次点亮（`dangerous-confirm-dialog.tsx:13-17`）——GPUI 无此坑，但仍保留「一层遮罩 + 一张卡」的层数 |
| CD-04 | 计时器语义 | 开层起算、关层复位、暂停停表保持满格（`:100-121`） |
| CD-05 | 使用约定 | 删除/清空/恢复/覆盖导入/断开同步/关闭加密等一律二次确认（AGENTS.md 口径；对话条数多，此处只登记原语） |

### 3.8 右键菜单原语（`features/todo/desktop/context-menu.tsx`）

| # | 项 | 证据/口径 |
|---|---|---|
| CM-01 | 触发与锚点 | 捕获 `contextmenu` 记录坐标，透明哨兵 pinned 在鼠标处作 Radix `DropdownMenuTrigger` 锚点（`:64-81`） |
| CM-02 | 懒挂载 | 关闭态只渲染 `display:contents` 事件壳，打开才建 Radix Root；实测 25 行窗口 ScriptDuration 2049ms→718ms、p95 33ms→16.7ms（`:1-14`） |
| CM-03 | 键盘唤出 | `Shift+F10` 或 `ContextMenu` 键 ⇒ 以元素 rect+16 为锚（`:72-81`） |
| CM-04 | 焦点归还 | `openAt` 记录 `closest("[tabindex],button,a")` 作为归还目标，关闭后 `requestAnimationFrame` 聚焦（`:41-60`） |
| CM-05 | 菜单容器 | `min-w-[200px]`（内容页默认）、`sideOffset 2`（`:23-38,102`） |
| CM-06 | 复刻注意 | GPUI 用原生右键事件 + 自绘菜单；「懒挂载」的性能收益在 GPUI 用「菜单未打开不建视图」表达，不要预建 25 个菜单树 |

### 3.9 下拉 / 弹层行为差异

| # | 组件 | 遮罩 | 定位 | 尺寸/内边距 | 动画 | 证据 |
|---|---|---|---|---|---|---|
| DL-01 | `Dialog` | `bg-black/50` | 视口居中 | `p-6`、`max-w-lg`、`max-h-[calc(100vh-4rem)]` 可滚 | `duration-base` | `dialog.tsx:43,83-91` |
| DL-02 | `Sheet`（右抽屉） | `bg-black/50` | 右侧，顶部从 `var(--title-bar-height)` 起 | 宽 `3/4`、`sm:max-w-sm`、左边框 | `duration-slow`（300ms） | `sheet.tsx:34,54-64` |
| DL-03 | `Popover` | 无 | Radix 锚定，`sideOffset 4` | `w-72 p-4 rounded-md border` | 无 | `popover.tsx:16-36` |
| DL-04 | `DropdownMenu` | 无（Radix 菜单） | 锚定 | `min-w-[8rem] p-1 rounded-md` | 显式禁用 `transition-all`（内联 transform 定位，过渡会让二级 hover 热区滞后） | `dropdown-menu.tsx:42-49` |
| DL-05 | `Select` | 无 | 锚定 | trigger `h-9`/`h-8`，content `max-h-(--radix-select-content-available-height)`、`min-w-[8rem]` | 无 | `select.tsx:23-47,49-82` |
| DL-06 | `CommandDialog` | `bg-black/50` | 居中 | `p-0`，输入 `h-11`，列表 `max-h-[320px]` | `duration-base` | `command.tsx:26-77` |
| DL-07 | `AlertDialog` | `bg-black/50` | 居中 | `p-6 sm:max-w-lg` | 无 | `alert-dialog.tsx:47-63` |
| DL-08 | 抽屉让位标题栏 | Sheet 的 Overlay/Content 都 `top-[var(--title-bar-height)]` | — | 保证 36px 标题栏三键始终可点 | — | `sheet.tsx:34,54-64` |
| DL-09 | z 序 | 所有浮层 `z-50`；退出遮罩 `z-[100]`；toast 由 sonner 自己层级 | — | 浮层栈需按「模态 > 非模态 > toast > 退出遮罩」重排 | `dialog.tsx:43`、`sheet.tsx:34`、`App.tsx:82` |
| DL-10 | 焦点 | Radix 自管 focus trap；`Dialog` 关闭钮 `sr-only`「关闭」 | — | GPUI 要自建 focus trap 与首焦点规则 | `dialog.tsx:107-112` |

### 3.10 加载原语（`components/ui/spinner.tsx`）

| # | 项 | 证据 |
|---|---|---|
| SP-01 | 几何 | SVG 环 + 绕行点；`STROKE_RATIO 0.08`、`ORBIT_RATIO 0.42`、`DOT_RATIO 0.34`、`TRACK_ALPHA 0.28`、`VIEW 24`（`:8-18`） |
| SP-02 | 尺寸/无障碍 | 默认 `size=16`、`label="加载中"`、`animate-orbit-spin`、`currentColor`（`:59-94`） |
| SP-03 | 使用点 | 门控 checking 32（`App.tsx:164-185`）、路由 fallback 32（`router.tsx:37-43`）、同步钮 22（`sync-status-button.tsx:232-260`）、退出遮罩 32（`App.tsx:82-87`） |

---

## 4. 全局状态与事件

### 4.1 `stores/app-store.ts` 字段逐项（zustand，`stores/app-store.ts:3-74`）

| # | 字段 | 行号 | 语义/机制 | GPUI 落点 | 状态 |
|---|---|---|---|---|---|
| ST-01 | `commandOpen` / `setCommandOpen` / `toggleCommand` | `:4-6,52-54` | 命令面板开关（Ctrl+P） | `state::overlay.command_open` | 复刻 |
| ST-02 | `taskFormIntent` / `bumpTaskFormIntent` / `consumeTaskFormIntent` | `:13-15,55-57` | 「新建任务」意图计数器：壳层→内容页跨层；消费即归零防重放（注释 `:7-12`） | `state::Intent::TaskForm`（counter） | 适配 |
| ST-03 | `viewToggleIntent` / `bumpViewToggleIntent` / `consumeViewToggleIntent` | `:17-19,58-60` | 「切换视图」五档循环意图（注释 `:16`） | `state::Intent::ViewToggle` | 适配 |
| ST-04 | `searchOpen` / `setSearchOpen` | `:21-22,61-62` | 全局搜索抽屉（Ctrl+K）；标题栏直接写 true 不 toggle（`title-bar.tsx:55-59`） | `state::overlay.search_open` | 复刻 |
| ST-05 | `shortcutHelpOpen` / `setShortcutHelpOpen` | `:24-25,63-64` | 快捷键帮助（?） | `state::overlay.shortcut_help_open` | 复刻 |
| ST-06 | `quickAddIntent` / `bump` / `consume` | `:31-33,65-67` | 托盘「快速新建」与 QuickAddBar 跨层（注释 `:26-30`） | `state::Intent::QuickAdd` | 适配 |
| ST-07 | `triageIntent` / `bump` / `consume` | `:39-41,68-70` | 侧栏未分组行「分诊」入口→分诊弹窗（注释 `:34-38`） | `state::Intent::Triage` | 适配 |
| ST-08 | `projectSelectIntent: number \| null` / `requestProjectSelect` / `consume` | `:46-48,71-73` | 全局搜索命中项目→TodoShell 切项目（注释 `:42-45`） | `state::Intent::ProjectSelect(id)` | 复刻 |

消费方：`AppShell`（`:80-86` 取开关与 bump）、`CommandPalette`（P-01/03 写）、`GlobalSearchDialog`（GS-03 写）、`TodoShell`（TS-03 读）、`TitleBar`（`:51-59` 写 Ctrl+P/K）、`useGlobalQuickAdd`（§5.2 写）。`triageIntent` 消费方在内容页（`features/todo/desktop/triage-dialog.tsx`，18a-2），壳层只保证通道语义。

### 4.2 意图总线语义（跨层动作如何传）

- 机制统一：**递增计数器 + 消费即归零**（`taskFormIntent` 注释写明「防止历史意图在页面重挂载时被重放」，`app-store.ts:7-12`）。
- 例外：`projectSelectIntent` 是「一次性 id」不是计数器（`:42-48`），因为携带参数且消费可幂等。
- GPUI 建议保留同一语义（`Intent` 枚举 + epoch），不要改成「直接方法调用」——壳层与视图是不同 actor，意图总线避免壳层持有视图句柄。
- 风险：计数器归零依赖消费方 effect；GPUI 若视图未挂载，意图会滞留到下次挂载——与 React 一致（历史行为，勿「顺手修」）。

### 4.3 React Query queryKey 约定（壳层视角）

| # | queryKey | 场景/证据 | staleTime/gcTime | 失效来源 | GPUI 落点 |
|---|---|---|---|---|---|
| QK-01 | `["todo_tasks", keyword, page, pageSize]` | 主列表；壳层全量通道用 `["todo_tasks","",predicate]`（`todo-shell.tsx:223-243`） | 默认 30s / 10min；全量通道 `gcTime 10s` | `db-change:todo_tasks` | `state/queries.rs` + `service::todo` |
| QK-02 | `["todo_tasks","sidebar-counts", todayZero]` | 侧栏七路计数（`todo-shell.tsx:259-286`） | 默认 | `todo_tasks` / `todo_projects` | 同上 |
| QK-03 | `["todo_tasks","overview"]` | 概览（`todo-shell.tsx:246-252`） | 默认 | `todo_tasks` | 同上 |
| QK-04 | `["todo-project","list"]` | 项目树（`todo-shell.tsx:155-160`；映射 `db-invalidation.ts:22-66`） | 默认 | `todo_projects` | `service::todo::projects` |
| QK-05 | `["saved-filters","list"]` | 筛选器（`todo-shell.tsx:292-297`） | 默认 | `todo_saved_filters` | 同 |
| QK-06 | `["templates","list"]` | 模板（`:300-305`） | 默认 | `todo_templates` | 同 |
| QK-07 | `["todo-label","list"]` | 标签（`:311-316`） | 默认 | `todo_labels` | 同 |
| QK-08 | `["global-search", keyword]` | 全局搜索（`global-search-dialog.tsx:46-55`） | `staleTime 30s`、`gcTime 5s`、`placeholderData prev` | `todo_tasks`/`todo_projects`/`todo_labels`/`todo_comments` | `state/queries.rs::search` |
| QK-09 | `["sync-config"]` | 同步配置（`sync-status-button.tsx:60-63`） | `staleTime 60s` | `sync-finished` / `sync-progress done` | `service::sync` |
| QK-10 | `["sync-crypto-status"]` | 加密态（`sync-status-button.tsx:64-69`） | `staleTime 30s` | 点击时权威复核 + 事件 | 同 |
| QK-11 | `["todo-task-detail", id]` | 详情抽屉（内容页）；提醒监听按此失效（`use-todo-reminder-listener.tsx:80-112`） | 默认 | 多表映射（`db-invalidation.ts:22-66`） | 18a-2 |
| QK-12 | `["stats","aggregate", …]` | 统计（AGENTS.md 口径；映射 `db-invalidation.ts`） | 默认 | `todo_tasks` 等 | 18a-2 |
| QK-13 | `["trash"]`、`["day-plan"]`、`["todo-project","review-due"]` | 由 `todo_tasks` 映射出来的派生键（`db-invalidation.ts:22-66`） | 默认 | `todo_tasks` | 18a-2 |

约定：① 同域复用同域前缀；② 变更后沿命令式 `refetch()`（复刻优先）；③ 未知表 ⇒ 本窗一次全量（§4.4）。

### 4.4 `db-change` 监听链（写入→失效）

| # | 环节 | 证据 | 说明 |
|---|---|---|---|
| DB-01 | 后端产生 | `EVENT_BUS` → `emit("db-change")`，含 `table/op/kind`（`commands/db_cmd.rs:93-129`） | `lite_change` / `lagged_change` 两种来源；前端头注释口径见 `lib/events.ts:1-15` |
| DB-02 | 类型 | `interface DbChangeEvent { table: string; op?: string; kind?: string }`；`kind` 哨兵 `lagged`/`import` 仅诊断（`lib/events.ts:26-33`） | |
| DB-03 | 前端合并 | `pending Set` + 150ms 尾随窗口合并（`lib/events.ts:48-108`） | 高频写入合并成一次失效 |
| DB-04 | 立即全量 | `isImmediateFullInvalidation(table,kind)`：`table==="*"` 或 `kind==="lagged"` ⇒ 清 timer/pending + `invalidateQueries()` 全量（`lib/events.ts:82-95`；判定 `db-invalidation.ts:112-114`） | 落后/导入后必须全量 |
| DB-05 | 表→键映射 | `TABLE_QUERY_KEYS` 13 张表（`todo_tasks`/`todo_activity_log`/`todo_subtasks`/`todo_projects`/`todo_labels`/`todo_task_labels`/`todo_reminders`/`todo_comments`/`todo_task_relations`/`todo_task_attachments`/`todo_templates`/`todo_saved_filters`/`sync_conflicts`）（`db-invalidation.ts:22-66`） | 一张表可映射多键（如 `todo_tasks` 7 键） |
| DB-06 | 未知表 | `invalidateByTable` 返回 null ⇒ 本窗一次全量（`lib/events.ts:57-76`；`db-invalidation.ts:92-101`） | 兼容 mock 桥 `table:"mock"` |
| DB-07 | 编排 | `ReadyShell` 里 `useDbInvalidation()`（`App.tsx:66-73`）；失效计数 DEV 下写 `window.__orbitPerf.invalidateCalls`（`db-invalidation.ts:73-89`） | GPUI 侧建议保留同指标 |
| DB-08 | GPUI 落点 | 订阅 `EVENT_BUS`（`DbEvent`）→ 翻译为 `DataChanged` → 按域刷新；保留 150ms 合并与「未知表全量」（plan A9） | 语义等价，无需照搬 Set |

### 4.5 `sync-finished` / `sync-progress` / `sync-key-mismatch` 链

| # | 事件 | 产生处 | 前端处理 | 证据 |
|---|---|---|---|---|
| SY-01 | `sync-progress` | `commands/sync_runtime.rs:113`（`TauriProgressSender`） | 同步钮进 syncing、显示 `syncProgressText`；phase=done ⇒ 显示成功 + 刷新配置；error ⇒ 错误态，`origin==="background"` 时额外 `toast.error("后台自动同步失败：…")` | `sync-status-button.tsx:92-114`；文案 `lib/sync-status.ts:122-133` |
| SY-02 | `sync-finished` | `commands/cloud_sync_cmd.rs:76,157,241` | `skipped` 忽略；否则 `showSuccess()` + 刷新配置 | `sync-status-button.tsx:117-120`；事件类型 `lib/events.ts:35-46` |
| SY-03 | `sync-key-mismatch` | `commands/sync_scheduler.rs:150,256` | 复位状态 + `navigate("/sync-recovery")` | `sync-status-button.tsx:122-127` |
| SY-04 | 云端合并补失效 | `sync-finished.changed_tables`（不走 `EVENT_BUS`，必须在此兜底） | `useSyncInvalidation`：`skipped` 跳过；`downloaded_attachments>0` 补附件表；无表且 `pulled_modules>0` ⇒ 全量；未知表 ⇒ 全量 | `lib/events.ts:110-146`；类型 `:35-46` |
| SY-05 | `sync-config-changed` | `commands/sync_cmd.rs:228`、`commands/cloud_sync_cmd.rs:283` | （设置页消费；壳层同步钮通过 query 失效间接感知） | 18a-3 |
| SY-06 | 退出同步 | `sync-exit-start` / `sync-exit-done`（`commands/tray.rs:47,50`） | 退出遮罩 16s 兜底（§2.7） | `hooks/use-exit-sync.ts:17-43` |
| SY-07 | 前端错误分类 | `syncErrorAction`：key_mismatch⇒recovery、password/not_unlocked⇒unlock、payload_version⇒upgrade、其余 none（clock_skew 刻意 none） | `lib/sync-status.ts:219-231` |

### 4.6 提醒监听链（`todo_reminder:*`）

| # | 事件 | 后端产生 | payload | 前端处理 | 证据 |
|---|---|---|---|---|---|
| RM-01 | `todo_reminder:due` | 20s 轮询（`POLL_INTERVAL_SECS=20`，`notification_scheduler.rs:50`） | `{id, task_id, title, remind_at, is_constant, constant_interval_ms}` | 页面不可见（`document.visibilityState!=="visible"`）直接 return；同 id 先关旧卡；`toast.custom(<ReminderToast>)` 三档推迟 + 查看任务 + 关闭，10s 自动收 | 后端 `:216-226`；前端 `use-todo-reminder-listener.tsx:113-171` |
| RM-02 | `todo_reminder:open` | 系统通知正文点击 ⇒ 唤起主窗 + 2s 后发 | `{task_id,title}` | `openTaskFromReminder` ⇒ 打开详情 | 后端 `:344-350`；前端 `:174-178` |
| RM-03 | `todo_reminder:completed` | 系统通知「完成」⇒ core 完成任务 | `{reminder_id,task_id,title}` | 关 toast + `toast.success("已完成")` + 失效列表与详情 | 后端 `:388`；前端 `:99-112` |
| RM-04 | `todo_reminder:snoozed` | 推迟 ⇒ 删旧建新 | `{reminder_id,task_id,remind_at,title}` | 关 toast + `toast.success("已推迟到 …")` + 失效详情 | 后端 `:454`；前端 `:80-95` |
| RM-05 | 系统通知动作 | `SNOOZE_ACTIONS` 三档（10/30/60 分钟，`notification_scheduler.rs:57`）、`COMPLETE_ACTION="complete"`（`:60`）；启动首轮跳过超 24h 陈旧提醒 | — | GPUI 用 notify-rust 同动作；AUMID 复用 `commands/aumid_registry.rs` | 重写 |

### 4.7 其它后台事件与调度器

| # | 事件/调度 | 周期/触发 | 后端证据 | 前端消费者 |
|---|---|---|---|---|
| BG-01 | `holiday-progress` | 进度广播（`Lagged` 继续、`Closed` 才退出） | `commands/holiday_scheduler.rs:66-87`；自动更新 tick 60s `:33,:39-60` | 设置-日历页（18a-3） |
| BG-02 | `auto-backup-finished` | 自动备份完成 | `commands/backup_scheduler.rs:16`；tick 60s `:33`，`Off`/未到点/未解锁跳过 | 设置-同步页 |
| BG-03 | `sync-progress` / `sync-finished` | 见 §4.5 | `commands/sync_scheduler.rs:31`（tick 60s）、`:70`（on-change 5s 防抖） | 同步钮 + 设置 |
| BG-04 | 提醒轮询 | 20s；批量 100；去重键 `(reminder.id, remind_at)` 有界 | `commands/notification_scheduler.rs:50,57,60` | §4.6 |
| BG-05 | 回收站 TTL | 60s tick；过期清退 + 日志表 30 天 TTL | `commands/trash_scheduler.rs:28,45-60` | 无（后台静默） |
| BG-06 | 每日摘要 | 60s tick；命中发系统通知「今日待办摘要」+ 写 `notification_log(kind=digest)` | `commands/digest_scheduler.rs:27,44-74,80-112` | 通知历史（18a-3） |
| BG-07 | 空闲维护 | setup 后 spawn | `lib.rs:461`（`spawn_idle_maintenance`） | 无 |

### 4.8 托盘事件汇总

| # | 事件/菜单 | 方向 | 证据 | GPUI 落点 |
|---|---|---|---|---|
| TR-01 | 托盘左键 / 「显示循迹」 | Rust→`show_or_create_main_window` | `commands/tray.rs:24-26,255-270` | `platform::tray` + `app.activate()` |
| TR-02 | 「快速新建任务」 | Rust→`emit("tray-quick-add")`；窗不在时先标 pending | `commands/tray.rs:21,228-254` | `AppEvent::QuickAdd` |
| TR-03 | 「退出」 | Rust→退出序列（退出同步 15s） | `commands/tray.rs:75-92` | `platform` 退出序列 |
| TR-04 | `tray-close-hint` | Rust→前端一次性提示 | `lib.rs:302-318`；`app-shell.tsx:100-109` | `state::toast` |
| TR-05 | `sync-exit-start` / `sync-exit-done` | Rust→前端遮罩 | `commands/tray.rs:47,50` | §2.7 |

### 4.9 同步状态按钮状态机（`components/layout/sync-status-button.tsx`）

| # | 状态 | 判定（`deriveSyncStatus`，`lib/sync-status.ts:58-67`） | 外观 | 点击 ⇒ | 证据 |
|---|---|---|---|---|---|
| SB-01 | `unconfigured` | `!hasConfig` | 灰（`text-muted-foreground`），图标 Cloud | `navigate("/settings")` | `sync-status-button.tsx:137-200,232-260` |
| SB-02 | `locked` | `!(hasPassword && isUnlocked)` | 灰 60% | 先 `syncCryptoStatus()` 权威复核；仍锁 ⇒ `/settings` | 同 |
| SB-03 | `idle` | 否则 `runPhase=idle` | 灰，提示「点击立即同步」 | 未配置/锁 ⇒ 设置；否则 `cloudSyncNow("manual")` | 同 |
| SB-04 | `syncing` | `runPhase=syncing` | `text-primary` + `Spinner 22` | `toast.info("已有同步任务在进行中（可在设置页取消）")` | 同 |
| SB-05 | `success` | `runPhase=success` | `text-success` + 角标 `bg-success` Check + `animate-sync-pop`；`SUCCESS_HOLD_MS=1800` 后回落 | 同 idle | 同；常量 `:50` |
| SB-06 | `error` | `runPhase=error` | `text-destructive` + 小角标 `size-2 bg-destructive ring-2 ring-background` | `syncErrorAction==="recovery"` ⇒ `/sync-recovery`，否则 `toast.error` | 同；动作映射 `lib/sync-status.ts:219-231` |
| SB-07 | `notReady` | query 未取回（undefined） | 灰 60% | 同 idle | `:203-211,232-260` |
| SB-08 | 工具提示 | 状态标签 / 进度 / 失败原因 / 上次同步 / 下次自动同步 / 操作提示 | `formatNextSync` = `last + interval`（`lib/sync-status.ts:99-119`） | — | `sync-status-button.tsx:262-271` |

### 4.10 主题 / 字体 / 色板链

| # | 链节 | 证据 | GPUI 落点 | 状态 |
|---|---|---|---|---|
| TH-01 | 色板 id | `color_palette` 键；`color-theme.ts:32`；`setPalette` 写入 `:377-383` | `theme.rs::Palette`（plan A5 直接搬 oklch） | 复刻 |
| TH-02 | 自定义主题 | `color_theme_custom_themes` / `color_theme_current_custom_id` / 损坏备份键（`color-theme.ts:59-62`）；get/add/rename/update/remove/select（`:116-197`） | `state.rs` 设置持久化；首版仅 accent+明暗基底（plan D16） | 适配 |
| TH-03 | 自定义强调色 | `custom_palette_accent`（`color-theme.ts:33`） | 同 | 适配 |
| TH-04 | 主题模式 | `theme_mode`（`color-theme.ts:37`）；`THEME_MODE_TO_PALETTE` 映射（`:39`）；`setThemeMode` 同时写 mode 与映射色板（`:402-404`）；`theme.ts:43-54` 一次性迁移旧键 `theme` → `color_palette` | `ThemeMode {Light,Dark,System}`；启动迁移一次 | 复刻 |
| TH-05 | 模式切换 UI | `theme-mode-toggle.tsx`：`cycleThemeMode()`（浅→深→系统）；跨窗口 `storage` 事件、同窗口 `THEME_MODE_CHANGE_EVENT` 刷新（`:39-57`） | `state::theme` + 事件总线（GPUI 单进程无需跨窗口 storage） | 适配 |
| TH-06 | `<html>.dark` | Mica 联动与主题都依赖 `.dark` class（`use-mica-effect.ts:18-55`） | 无 class，改 `ThemeMode` 枚举判定 | 不适用 |
| TH-07 | 字号/字重 | `font_size_level` 五档（默认 1；0.875/1.0/1.125/1.25/1.375）、`font_weight_level` 五档（`lib/theme.ts:92-130`）；应用为 `root font-size = 16*scale`（`:110-114`）；设置写入 `theme-section.tsx:210-216` | `theme.rs::font_scale` 作用于所有字号 token（plan D15） | 复刻 |
| TH-08 | 字体族 | `font_family`（`lib/theme.ts:62`）；`--app-font-family` | `theme.rs` 字体栈（plan A6） | 复刻 |
| TH-09 | 亮暗 Mica | 亮 ⇒ `micaApply`；暗 ⇒ `micaDisable`（§1.5） | `theme.apply()` 内切 | 适配 |

### 4.11 localStorage 键全集（GPUI 侧改 `settings.json`，plan D2）

| # | 键 | 写入处（证据） | 语义 | GPUI 落点 |
|---|---|---|---|---|
| LS-01 | `orbit_device_id` | `App.tsx:37,40` | 设备同步标识（UUID） | `settings.json.device_id` |
| LS-02 | `color_palette` | `color-theme.ts:32,381` | 当前色板 id | `settings.theme.palette` |
| LS-03 | `custom_palette_accent` | `color-theme.ts:33,383` | 自定义强调色 | `settings.theme.custom_accent` |
| LS-04 | `theme_mode` | `color-theme.ts:37,403` | light/dark/system | `settings.theme.mode` |
| LS-05 | `color_theme_custom_themes` | `color-theme.ts:59,112` | 自定义主题数组 JSON | `settings.theme.custom_themes` |
| LS-06 | `color_theme_current_custom_id` | `color-theme.ts:60,197` | 当前自定义主题 id | `settings.theme.current_custom_id` |
| LS-07 | （自定义主题损坏备份键） | `color-theme.ts:62,100` | 损坏 JSON 备份 | 同（升级路径） |
| LS-08 | `theme`（legacy） | `theme.ts:43-50` | 旧键，迁移后删除 | 仅迁移读取 |
| LS-09 | `font_family` | `theme.ts:62,86` | 字体族 | `settings.font.family` |
| LS-10 | `font_size_level` | `theme.ts:92,120`；`theme-section.tsx:210` | 字号五档（0-4，默认 1） | `settings.font.size_level` |
| LS-11 | `font_weight_level` | `theme.ts:128,158`；`theme-section.tsx:216` | 字重五档 | `settings.font.weight_level` |
| LS-12 | `orbit.tray.closeHinted` | `app-shell.tsx:27,102-103` | 托盘驻留提示只弹一次 | `settings.ui.tray_close_hinted` |
| LS-13 | `orbit.sidebar.manualCollapsed` | `sidebar-collapsed.ts:23,35` | 侧栏手动折叠（覆盖断点默认） | `settings.sidebar.manual_collapsed` |
| LS-14 | `todo_view_mode` | `constants.ts:114`；`task-panel.tsx:88,206` | 视图模式（列表/看板/日历/表格/矩阵） | `state.todo.view_mode` |
| LS-15 | `todo_sidebar_ungrouped_after` | `constants.ts:116`；`project-sidebar.tsx:241,326` | 「未分组」虚拟项落位（前驱项目 id） | `state.sidebar.ungrouped_after` |
| LS-16 | `todo_hide_done` | `constants.ts:124`；`task-panel.tsx:102,220` | 隐藏已完成（"1"/"0"） | `state.todo.hide_done` |
| LS-17 | `todo_sort_key` / `todo_sort_dir` | `task-panel.tsx:95-97,210-216` | 排序键/方向（方向空则删键） | `state.todo.sort` |
| LS-18 | `todo_section_collapsed` | `task-list-view.tsx:162,203` | 逾期段折叠 | `state.todo.section_collapsed` |
| LS-19 | `todo_planned_collapsed` | `task-list-view.tsx:170,291` | 计划内分段折叠（id 列表） | `state.todo.planned_collapsed` |
| LS-20 | `todo_capacity_budget_minutes` | `today-strip.tsx:29,53-54` | 每日容量预算 | `state.today.capacity_budget` |
| LS-21 | `todo_constant_interval_default` | `constants.ts:122`；`constant-interval.ts:69,83` | 持续提醒默认间隔 | `settings.reminder.constant_interval_ms` |
| LS-22 | `desc_preview_enabled` / `desc_preview_delay` | `constants.ts:118,120`；`desc-preview-pref.ts:24,44` | 描述悬浮预览开关/延迟 | `settings.todo.*` |
| LS-23 | `todo_calendar_date_field` | `constants.ts:126`；`calendar-view.tsx:195-198` | 日历日期口径（start/due） | `state.calendar.date_field` |

### 4.12 进程生命周期（单实例 / 回收 / 隐藏启动 / 更新检查）

| # | 环节 | 行为与阈值（证据） | GPUI 落点 | 状态 |
|---|---|---|---|---|
| LC-01 | 单实例 | 插件首个注册（`lib.rs:235-240`）；`arm()` 在插件前（`:195`）；启动就绪 30s、PING 1s、终止等待 3s、心跳 5s、丢 4 拍即救（`single_instance_guard.rs:34-49`） | `platform/single_instance.rs`：命名互斥 + argv 转交 + 看门狗 | 重写 |
| LC-02 | 隐藏启动 | `--hidden` 精确定义（`startup_cmd.rs:21`）；setup 解析一次（`lib.rs:372`）；8s 兜底显示（`lib.rs:392-403`） | `LaunchMode` 一次解析 | 适配 |
| LC-03 | 关窗 | 有托盘隐藏驻留；无托盘真退出（`lib.rs:294-318`；判定 `tray.rs:62`） | 同 | 适配 |
| LC-04 | 回收 | 300s 销毁 + 重建（`window_recycler.rs:68,470-508,287-470`） | `WindowLifecycle` | 重写 |
| LC-05 | 退出 | 退出同步 15s → 销毁 → `exit(0)`（`tray.rs:75-92`） | `platform` 退出序列 + 前端遮罩 | 适配 |
| LC-06 | 更新检查 | 手动三段式：检查 → 下载并安装 → `relaunch()`；不自动轮询（`components/settings/updater-section.tsx:1-12,48-112`）；失败给 `resolveReleaseFallbackUrl`（`lib/update-fallback.ts:26-28`） | `service/update.rs` + `platform/updater.rs`（plan D10） | 重写 |
| LC-07 | 更新文案 | 「检查更新」/「下载并安装 {version}」；`toast.success("发现新版本 …")`/「已是最新版本」；安装失败「更新失败」；重启失败 `toast.warning("更新已安装，自动重启失败")`（`updater-section.tsx:48-147`） | 同 | 复刻 |
| LC-08 | 启动同步 | 启动 1.5s 后恢复会话并 `cloudSyncForce("background",3000)`；失败静默，`recovery` 才跳 `/sync-recovery`（`hooks/use-startup-sync.ts:27-30,33-63`） | `service/sync` 启动钩子 | 适配 |
| LC-09 | 全局热键 | `Alt+Shift+O` 唤起快速新建；注册失败仅 warn 降级（`hooks/use-global-quick-add.ts:19,30-49`） | `platform/hotkey.rs` | 重写 |

---

## 5. 快捷键总表

### 5.1 帮助面板声明的 12 条（`features/todo/shared/shortcut-help.ts:31-59`，唯一数据源）

| # | 分组 | 键 | 动作 |
|---|---|---|---|
| K-01 | 全局 | `Ctrl+P` | 命令面板（搜索或跳转） |
| K-02 | 全局 | `Ctrl+K` | 全局搜索（任务/项目/评论） |
| K-03 | 全局 | `Ctrl+Z` | 撤销最近的删除/清空等操作 |
| K-04 | 全局 | `?` | 打开快捷键帮助面板 |
| K-05 | 任务列表 | `j` / `↓` | 下移焦点（列表/看板/表格） |
| K-06 | 任务列表 | `k` / `↑` | 上移焦点 |
| K-07 | 任务列表 | `Enter` / `Space` | 打开焦点任务详情 |
| K-08 | 任务列表 | `x` | 选中/取消选中焦点行或卡片（批量操作） |
| K-09 | 任务列表 | `Esc` | （多选中）退出多选 |
| K-10 | 任务列表 | `Shift+点击勾选框` | 以上一次勾选为锚做区间多选 |
| K-11 | 任务详情 | `Ctrl+Enter` | 评论输入框内直接提交 |
| K-12 | 任务详情 | `Esc` | 关闭详情抽屉/弹层 |

### 5.2 实现位置与边界（超出帮助面板的全局键也登记）

| # | 键 | 实现（证据） | 边界/注意 |
|---|---|---|---|
| KB-01 | `Ctrl/Cmd+P` | `title-bar.tsx:51-60`：`preventDefault` + `toggleCommand()`，**不判断焦点是否在输入框** | 在搜索框里按 Ctrl+P 仍会开面板——历史行为，复刻时保持一致（plan A 未登记差异，建议补 D 项） |
| KB-02 | `Ctrl/Cmd+K` | `title-bar.tsx:55-59`：`preventDefault` + `setSearchOpen(true)`（只开不 toggle） | 同上，无输入态豁免 |
| KB-03 | `?` / `Shift+/` | `title-bar.tsx:66-71`：`isHelpShortcut` 命中后若焦点在 `input/textarea/[contenteditable=true]` 则放行 | 与 K-01/K-02 的策略不一致（这是有意的：问号在文本里是正常字符） |
| KB-04 | `Ctrl/Cmd+Z` | `hooks/use-undo-stack.tsx:84-93`；判定 `features/todo/shared/undo-stack.ts:57-66`；输入控件内让位浏览器原生撤销（`use-undo-stack.tsx:43-49`） | 只撤销「本会话入栈」的删除/清空；toast 撤销与 Ctrl+Z 同源（`use-undoable-delete.tsx:130-140`） |
| KB-05 | `j/k/↑/↓/Enter/Space` | `features/todo/shared/list-keyboard.ts:11-17`；消费在各列表/看板/表格（18a-2） | 帮助面板已列，不重复 |
| KB-06 | `x` 多选 | 帮助面板声明（K-08）；实现散在内容页（18a-2） | 帮助面板已列，不重复 |
| KB-07 | `Shift+F10` / 菜单键 | `features/todo/desktop/context-menu.tsx:72-81`——键盘唤出右键菜单 | GPUI 原生支持菜单键，需映射为同一菜单 |
| KB-08 | `Ctrl/Cmd+Enter` | 任务详情描述/评论提交（`task-detail-drawer.tsx:1288-1302`，提示「Ctrl+Enter 保存 · Esc 取消」）；新建抽屉 `task-create-drawer.tsx:704` | 输入法组合期间不触发（原文未加 isComposing 判断——复刻时建议补，登记为 R 项） |
| KB-09 | `Alt+Shift+O` | 全局热键快速新建（`use-global-quick-add.ts:19`） | 系统级热键，需 `platform/hotkey.rs` |
| KB-10 | 标题栏双击 | `title-bar.tsx:80` 最大化/还原 | 非键盘，但属全局交互，登记在 §1.2 T-06 |
| KB-11 | `Enter`（搜索框、各表单） | 局部实现（`sync-recovery-page.tsx:197`、`quick-add-bar.tsx:363`、`label-manager.tsx:126,176`、`project-sidebar.tsx:794,991` 等） | 不属全局键，仅登记「各输入框 Enter 提交」是既有惯例 |
| KB-12 | 导航键与 `?` 冲突 | 帮助面板以 `?` 打开，而列表键盘导航占用 `j/k/x` | GPUI 需保证「焦点在文本输入时全局键让位」的既有豁免集合（仅 `?` 与 Ctrl+Z），其余保持全局 |

---

## 6. GPUI 壳模块划分（mode / module 命名）

> 目标结构以 [`18-gpui-full-plan.md`](18-gpui-full-plan.md) §3（`:63-130`）为唯一真源；本节只补「mode 枚举怎么命名、现有文件落到哪个 module、边界规则」。

### 6.1 建议的 mode 枚举（全部进 `src/state/mod.rs`，禁止散落 bool）

| # | 枚举 | 取值 | 来源 | 说明 |
|---|---|---|---|---|
| MD-01 | `BootGate` | `Checking` / `Unlock` / `Ready` | `App.tsx:33` | 启动门控；驱动根视图三选一 |
| MD-02 | `LaunchMode` | `Interactive` / `HiddenResident` | `startup_cmd.rs:21-55` | `--hidden` 自启；被用户唤起后永久转 `Interactive`（`mark_activated` 语义） |
| MD-03 | `WindowLifecycle` | `Visible` / `HiddenWarm` / `Destroyed` | `window_recycler.rs:85-104,470-508` | 隐藏暖窗 / 300s 销毁；`Destroyed` 时唤起走重建 |
| MD-04 | `OverlayStack` | `None` / `CommandPalette` / `GlobalSearch` / `ShortcutHelp` / `Modal(ModalId)` / `Drawer(DrawerId)` / `ContextMenu(MenuId)` | `app-shell.tsx:136-140`、`app-store.ts:4-48`、`ui/overlay.rs` | 单一栈，Esc 只关栈顶（对齐 Radix 行为） |
| MD-05 | `SyncBadgeState` | `Unconfigured` / `Locked` / `Idle` / `Syncing` / `Success` / `Error` | `lib/sync-status.ts:58-67`、`sync-status-button.tsx:203-211` | 标题栏同步钮；`Success` 有 1800ms 驻留 |
| MD-06 | `ExitPhase` | `Idle` / `Syncing` | `use-exit-sync.ts:19-43` | 退出遮罩；16s 兜底 |
| MD-07 | `TrayAvailability` | `Unknown` / `Available` / `Unavailable` | `tray.rs:59-62,280-300` | 决定关窗=隐藏还是退出 |
| MD-08 | `ToastKind` | `Info` / `Success` / `Warning` / `Error` / `Custom(ToastId)` | `sonner.tsx:11-33`、`use-todo-reminder-listener.tsx` | 队列化，右上角 |
| MD-09 | `Route` | `Todo(QuickView \| Project \| Ungrouped \| SavedFilter)` / `Trash` / `Stats` / `Review` / `Settings` / `About` / `SyncRecovery` | `router.tsx:50-67`、`todo-shell.tsx:130-134` | 单一路由枚举 + Todo 内嵌选择器（替代 URL 嵌套） |

### 6.2 现有文件 → GPUI module 映射（按 plan §3 命名）

| # | 现有文件 | GPUI module / 符号 | 备注 |
|---|---|---|---|
| MM-01 | `App.tsx` 启动门控 | `src/app.rs` `Root` + `state::BootGate` | 三态与门控视图 |
| MM-02 | `App.tsx` ReadyShell providers | `src/app.rs` `Root::new` 装配（service/事件/toast/undo） | 无 Provider 树，改构造注入 |
| MM-03 | `main.tsx` 启动链 | `src/main.rs`（application → init → theme → window → Root） | show 决策放 `app.rs` |
| MM-04 | `router.tsx` | `src/state/mod.rs::Route` + `src/views/shell.rs` 内容区分发 | 无 path 字符串，用枚举 |
| MM-05 | `components/layout/app-shell.tsx` | `src/views/shell.rs`（标题栏 + 主区 + 浮层挂载） | 页面过渡 key 改 route 枚举比较 |
| MM-06 | `components/layout/title-bar.tsx` | `src/views/title_bar.rs` | 含品牌、导航、主题、窗控 |
| MM-07 | `components/ui/window-controls.tsx` + `lib/window.ts` | `src/views/title_bar.rs::window_controls` + `src/platform/window_state.rs` | 三键 46×36，图标自绘 |
| MM-08 | `components/layout/sync-status-button.tsx` + `lib/sync-status.ts` | `src/views/title_bar.rs::sync_badge` + `src/service/sync.rs` | 状态机在 state，文案在 service/format |
| MM-09 | `components/layout/command-palette.tsx` | `src/views/command_palette.rs` | 自绘过滤/分组/最近 5 条 |
| MM-10 | `components/layout/global-search-dialog.tsx` | `src/views/global_search.rs` | 250ms 防抖；三组结果 |
| MM-11 | `components/layout/shortcut-help-dialog.tsx` + `shortcut-help.ts` | `src/views/shortcut_help.rs` + `src/views/shortcut_data.rs` | 数据表与 18a-3 快捷键页共用 |
| MM-12 | `components/layout/route-error.tsx` + `error-boundary.tsx` | `src/views/shell.rs::error_page` + `src/app.rs` 两级 panic 捕获 | 显式底色（不要 `--m-bg`） |
| MM-13 | `components/theme-mode-toggle.tsx` + `lib/color-theme.ts` + `lib/theme.ts` | `src/theme.rs`（Palette/Mode/fonts/apply） | 五色板常量搬 oklch（plan A5） |
| MM-14 | `lib/platform.ts` / `lib/window.ts` | `src/platform/mod.rs` + `window_state.rs` | 编译期 cfg |
| MM-15 | `hooks/use-mica-effect.ts` | `src/platform/mica.rs` + `theme.apply()` | 无需 observer |
| MM-16 | `components/ui/dialog.tsx` / `sheet.tsx` / `alert-dialog.tsx` / `dangerous-confirm-dialog.tsx` | `src/ui/overlay.rs`（Modal / Drawer / Confirm / ConfirmDanger） | 统一遮罩与卡片几何 |
| MM-17 | `components/ui/popover.tsx` / `dropdown-menu.tsx` / `select.tsx` / `tooltip.tsx` / `sonner.tsx` / `spinner.tsx` | `src/ui/widgets.rs`（popover/dropdown/select/tooltip/toast/spinner） | 原语层唯一入口 |
| MM-18 | `features/todo/desktop/context-menu.tsx` | `src/ui/overlay.rs::ContextMenu` | 原生右键 + 自绘菜单 |
| MM-19 | `features/todo/desktop/todo-shell.tsx` | `src/views/todo/shell.rs` + `src/state/todo_state.rs` | 三栏 + 抽屉挂载点 |
| MM-20 | `stores/app-store.ts` | `src/state/mod.rs::AppState`（含 `overlay` / `intents`） | 意图保留 epoch |
| MM-21 | `lib/events.ts` + `lib/db-invalidation.ts` | `src/state/queries.rs` + `src/service/mod.rs` 事件订阅 | `DataChanged` 域失效 |
| MM-22 | `hooks/use-startup-sync.ts` / `use-exit-sync.ts` / `use-todo-reminder-listener.tsx` | `src/service/sync.rs` / `service/notifications.rs` / `state::ExitPhase` | 事件→toast/遮罩 |
| MM-23 | `hooks/use-global-quick-add.ts` | `src/platform/hotkey.rs` + `state::Intent::QuickAdd` | Alt+Shift+O |
| MM-24 | `hooks/use-undo-stack.tsx` / `use-undoable-delete.tsx` | `src/state/undo.rs` | 撤销栈 + 延迟提交 |
| MM-25 | `hooks/use-paste-attachment.ts` / `use-resizable-dialog.tsx` / `use-breakpoint.ts` / `use-media-query.ts` | `src/views/*` 内局部能力（或 `ui` 辅助） | 断点换「窗口宽度 <1024 折叠侧栏」 |
| MM-26 | `components/layout/app-shell.tsx` 托盘监听 | `src/app.rs` `AppEvent` 分发 | 与 `platform::tray` 对接 |
| MM-27 | `lib/tauri.ts`（壳层段） | `src/service/*` 直调 `orbit-core` | 见 18c；GPUI 无 IPC |

### 6.3 模块边界三规则

1. **事件边界**：`platform`/`service` 只发 `AppEvent`（`DataChanged` / `Sync*` / `Reminder*` / `Tray*` / `ExitPhase`），`views` 只消费；禁止视图直接订阅 `EVENT_BUS`（对齐 plan A9）。
2. **查询边界**：视图不持 SQL/缓存键字面量，统一走 `state/queries.rs` 的域接口（语义对齐 §4.3 的 queryKey 前缀）；失效只由 `service` 的事件驱动，视图不 `refetch` 别的域。
3. **持久化边界**：WebView localStorage 的 23 个键（§4.11）一律落 `settings.json`（plan D2）；`settings` 读写只在 `service/settings.rs`，主题/字体初始化只在 `theme.rs`。

### 6.4 与 Argus / omnipass 的对齐点

- 独立 workspace + `gpui-kit="=0.11.0"`（plan A1/A2）；入口 `application().with_assets(...).run`；平台能力入 `src/platform/*`（Argus 的 `src-gpui/src/shell/*` 与 `frontend/*` 分层是同构参考）。
- 自绘标题栏 + `WindowControlArea`：omnipass `README`「48px 自定标题栏 + Mica + 侧栏 + 状态栏」；orbit 是 36px，其余同法。
- 对话框/菜单：Argus「对话框保留遮罩与投影、菜单/下拉/提示用背景+边框且显式关闭默认投影」——与 orbit 的 Radix 皮肤（`bg-popover` + `border` + `shadow-md`，`popover.tsx:16-36`、`dropdown-menu.tsx:42-49`）一致，可直接对齐。
- GPUI 定时器在 UI 线程繁忙时会晚数百 ms（Argus AGENTS 坑）：提醒/退出同步这类延迟敏感逻辑放 `platform` 原生定时器，不放 UI 线程。

---

## 7. 风险与差异候选（R 项 → plan §6 D 项）

| # | 风险/差异 | 影响 | 建议 | 级别 | 对应 D |
|---|---|---|---|---|---|
| R-01 | Tauri 深度耦合：托盘/窗口回收/Mica/单实例全部依赖 `AppHandle` + `Emitter` + `Window` | 这些 Rust 代码不能直接搬进 GPUI | 抽 `EventSink` / `WindowGateway` / `TrayGateway` trait，先搬逻辑再换实现 | 高 | D11 |
| R-02 | `--m-bg` 死 token：`route-error.tsx:13` 使用、`index.css` 未定义 | 复刻后错误页/兜底底色会真透明（叠在 Mica 上不可读） | 显式定义错误页底色（取 `--background`） | 中 | 新 D 项 |
| R-03 | 标题栏 36px + 窗控 46×36 是 Win11 习惯值；macOS 红绿灯需 78px 左内边距 | 跨平台观感偏差 | Windows 自绘；mac 原生 + 内边距；Linux 半透明材质 | 中 | D1 |
| R-04 | Mica 仅 Win32 DWM；macOS/Linux 无等价物 | 非 Windows 背景材质退化 | `MicaBackdrop` 优先，失败回退半透明/纯色（plan D1） | 中 | D1 |
| R-05 | 无边框 + transparent + shadow 的窗口阴影/圆角由 tao 处理 | GPUI 原生窗口阴影/圆角可能不同 | M0 先实测截图对齐 | 中 | 新 D 项 |
| R-06 | 300s 窗口销毁 + 重建依赖 window-state 只恢复 pos/size；最大化单独原子量 | 重建后位置/最大化错乱 | 自建 `settings.window {x,y,w,h,maximized}`，先写后销毁 | 高 | D11 |
| R-07 | 单实例看门狗依赖 Tauri 主线程 `run_on_main_thread` 心跳 | GPUI 无该模型，首实例卡死时二次实例仍会僵尸 | 用命名锁 + 独立心跳线程 + `IsHungAppWindow` 双条件（照 `single_instance_guard.rs` 语义） | 高 | D11 |
| R-08 | 托盘可用性 2s 探测 + `--hidden` 联动 | 探测失败时关窗必须真退出，否则幽灵进程 | 保留探测与兜底；GPUI tray 初始化失败要可见日志 | 高 | D11 |
| R-09 | 退出同步 15s 是 Rust 侧阻塞等待 | GPUI 退出路径若在 UI 线程等待会卡死 | 退出序列放后台线程，UI 只画遮罩 | 中 | 新 D 项 |
| R-10 | React Query 的 `placeholderData` / `staleTime` / `gcTime` 语义 | 切换视图可能闪空/重复请求 | `state/queries.rs` 复刻三件套语义，勿只做「有/无缓存」 | 中 | 新 D 项 |
| R-11 | `db-change` 的 150ms 合并 + 未知表全量 | 漏一条就会列表不刷新/风暴 | 移植该三态（合并/立即全量/未知全量） | 高 | A9 |
| R-12 | 提醒双通道（系统通知 + 应用内 toast） | GPUI 可能只做其一，行为不一致 | 两条都保留；系统通知动作（推迟/完成）需 AUMID（`aumid_registry.rs`） | 中 | D9 |
| R-13 | 全局快捷键无输入态豁免（Ctrl+P/K） | GPUI 全局加速键可能被输入框吞或反向吞 | 明确「括号键全局、`?`/Ctrl+Z 让位输入」的豁免表（§5.2） | 中 | 新 D 项 |
| R-14 | 危险确认的 5s 冷静期依赖内联 fixed 而非 Portal | GPUI 无该 bug，但层数/遮罩必须仍是一层 | 用 `ui/overlay.rs::ConfirmDanger` | 低 | D7 |
| R-15 | 右键菜单「懒挂载」性能收益 | GPUI 若预建菜单树会拖慢首帧 | 菜单未打开不建视图；右键只记锚点 | 低 | D6 |
| R-16 | localStorage → settings.json 23 个键的迁移 | 首启主题/视图错乱 | 一次性迁移（读 WebView LevelDB 不可靠，plan D2 已定：独立配置） | 高 | D2 |
| R-17 | 更新链路（Tauri updater → 自研） | 签名校验/安装/回滚都要重做 | 先只做「检查 + 打开 Release 页」兜底，再补下载安装（plan D10） | 高 | D10 |
| R-18 | `--hidden` 自启 + 8s 兜底 show + 前端 show 三重时序 | 可能闪窗或永不显示 | 单一时序：门控 Ready 后按 `LaunchMode` 决定 show；保留 8s 兜底日志 | 中 | 新 D 项 |

---

## 8. 附录

### 8.1 壳层直接调用的 IPC 命令（GPUI 改为直连 core，见 18c）

| # | 命令名 | 前端封装位置 | 壳层用途 |
|---|---|---|---|
| IPC-01 | `show_main_window_cmd` | `lib/tauri.ts:1771` | 全局热键/托盘唤起（Rust → 窗口） |
| IPC-02 | `startup_launched_hidden` | `lib/tauri.ts:1779` | 启动是否跳过 show（§2.2 N-03） |
| IPC-03 | `mica_apply` / `mica_disable` / `mica_diagnostics` | `lib/tauri.ts:1952-1955` | Mica 联动/诊断（§1.5） |
| IPC-04 | `perf_first_screen_mark` | `lib/tauri.ts:1881` | 首屏度量（`App.tsx:159-162`） |
| IPC-05 | `sync_crypto_status` / `sync_config_get` / `cloud_sync_now` | `lib/tauri.ts:830,897,938` | 同步钮（§4.9） |
| IPC-06 | `global_search` | `lib/tauri.ts:692` | 全局搜索（§3.3） |
| IPC-07 | `todo_task_list` / `todo_project_list` / `todo_task_overview` / `todo_label_list` | `lib/tauri.ts:314-389` 两节（`todo_projects:314`、`todo_tasks:389`） | TodoShell 壳层查询（§2.5） |
| IPC-08 | `db_maintenance` | `lib/tauri.ts:1763` | 空闲维护触发（`lib.rs:461` 侧另有自调度） |

### 8.2 事件名速查（前端 listen 的全部壳层事件）

`db-change`（`lib/events.ts:78`）、`sync-finished`（`:116`）、`sync-progress` / `sync-key-mismatch`（`sync-status-button.tsx:92-127`）、`sync-exit-start` / `sync-exit-done`（`use-exit-sync.ts:35-40`）、`tray-quick-add` / `tray-close-hint`（`app-shell.tsx:93,101`）、`todo_reminder:due` / `open` / `completed` / `snoozed`（`use-todo-reminder-listener.tsx:80-178`）、`holiday-progress`（`features/todo/shared/use-holiday-progress.ts:65`）、`auto-backup-finished`（`components/settings/sync-section.tsx` 等）、`sync-config-changed`（设置页）。

### 8.3 本册遗留待核对

1. `--m-bg` 是否曾由某次重构删除（影响错误页底色定值）。
2. 无托盘环境下关闭窗口的行为是否 UX 上可接受（当前真退出，用户可能误以为驻留）。
3. 侧栏 224px/48px 常量不在本册覆盖文件中（来自 `docs/04`），需 18a-2 落源码证据。
4. 提醒「系统通知 + 应用内 toast」双通道是否有意为之（命中时两条都出现）。
5. 更新链路首版是否降级为「只检查 + 打开 Release 页」（plan D10 未给分期）。

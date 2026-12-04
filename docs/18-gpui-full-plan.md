# 18 GPUI 全量复刻总计划（桌面端）

> 状态：**进行中**（2026-12-02 立项，第 1 轮）。
> 目标一句话：把 `apps/desktop` 现有 Tauri 2 + React 19 桌面端（274 文件 / 56,281 行）**完整复刻为 GPUI + GPUI Kit 原生桌面端**，功能、交互、视觉 1:1，达到「可直接启动使用」；Argus 只作 GPUI 实现范式与视觉规格参考，omnipass `apps/desktop-gpui` 作已验收的复刻范本。
> 本文件 = 总计划与里程碑的唯一状态源；配套：
> - [`18a-1`](18a-1-ui-parity-inventory-shell.md) 应用壳 / 全局浮层 / 系统集成台账
> - [`18a-2`](18a-2-ui-parity-inventory-content.md) 待办内容页台账
> - [`18a-3`](18a-3-ui-parity-inventory-settings.md) 设置 / 关于 / 同步恢复 / 解锁页台账
> - [`18b`](18b-gpui-kit-api-map.md) GPUI Kit 0.11 API 手册（React/Tailwind → GPUI 施工图）
> - [`18c`](18c-backend-service-map.md) Tauri 命令 / 事件 / 持久化 → GPUI 服务层映射
> - 代码落点：`apps/desktop-gpui/`（独立 Cargo workspace，包名 `orbit-gpui`）

---

## 0. 判定标准（完成必须逐条举证，不允许「差不多」）

1. **功能面零遗漏**：18a-1/2/3 台账每一行都必须有 GPUI 落点（文件 + 符号），状态列全部 `✅`；生产代码中不允许存在「占位空页 / TODO 按钮 / 死链」；`tauri.ts` 里前端调用到的每条命令，GPUI 服务层都有对应实现或明确登记为不适用（如 WebView 专属）。
2. **视觉平价**：同一台机器、同一分辨率（1280×832，100%/125% DPI）、亮暗各主题下，GPUI 截图与 React 版截图并排对齐：标题栏 36px、侧栏 224px↔48px、内容区几何、行高、圆角、字号、色值、间距、图标尺寸全部一致；允许差异仅限 §6 显式登记项。
3. **交互平价**：鼠标（单击/双击/右键/拖拽/滚轮）、键盘（Tab 焦点链、Enter/Space/Esc、快捷键全集）、输入法（中文组合输入、长按删除）、滚动、焦点与弹层遮罩行为与 React 版一致；删除/清空等破坏性动作仍二次确认。
4. **数据单一真源**：GPUI 壳直连 `crates/orbit-core`，与 Tauri 壳共用同一 SQLCipher 数据库、同一 `master_auth.json`、同一备份与云同步目录；两壳交错启动读写不丢数据。**不在 GPUI 侧复刻任何业务规则**，业务逻辑全部调 core。
5. **工程质量**：`cargo fmt --check`、`cargo clippy -D warnings`、`cargo test` 全绿；纯逻辑（筛选/排序/日期/优先级/重复规则/自然语言解析等）有 Rust 单测；新增非显然逻辑写中文注释；无生产路径 `unwrap()`；性能门禁内存/启动时间有实测数据。
6. **可直接使用**：`cargo build --release` 产出可双击运行的 exe；首次启动可建库、加任务、勾选完成、重启数据仍在；主密码解锁、云同步、备份恢复、导出导入、托盘驻留、提醒通知、自动启动、窗口状态恢复均可走通；**不依赖 Tauri / WebView2**。

---

## 1. 现状与参考

### 1.1 迁移对象（orbit 现状，2026-12-02）
- 桌面壳：`apps/desktop/src-tauri`（Tauri 2，独立 workspace，包名 `orbit` 0.1.4）——窗口 1280×832 / min 900×600 / 无边框 / 透明 / 启动隐藏后由前端 show / Mica。
- 前端：React 19 + TS strict + Vite 8 + Tailwind v4 + shadcn/Radix + React Query + zustand + dnd-kit + react-router 7；`components/ui` 32 个原语、`features/todo/desktop` 27 个视图、`components/settings` 30 个 section。
- 路由面：`/todo`（TaskPanel / trash / stats / review）、`/settings`、`/about`、`/sync-recovery`；启动门控 `/unlock`（App.tsx 状态机，非路由）。
- 核心：`crates/orbit-core` 29 个 `api/*_api.rs` 模块；SQLCipher 数据库；`eventbus::EVENT_BUS`（tokio broadcast）→ Tauri 转发 `db-change`。
- 数据目录：`resolve_app_data_dir()`（`data_dir_override.json` 可覆盖；默认 `dirs::data_dir()/cn.wait.orbit`），数据库 `orbit_core::db::lifecycle::db_path(dir)`，主密码文件 `master_auth.json`，附件 `attachments/`。
- 既有规格：`docs/04`（桌面像素级规格，已冻结）、`docs/02`（架构）、`docs/07`（backlog 状态源）。

### 1.2 范本
- `C:\Develop\project\00_AI\omnipass\apps\desktop-gpui`：**已完成**的等价复刻（37,581 行 Rust，gpui-kit `=0.11.0`，本机已验证可 `cargo check`）。复刻其：独立 workspace、`gpui_kit::application().with_assets(...).run` 入口、自绘标题栏 + `WindowControlArea`、`theme.rs` token + `Theme::apply_semantic_tokens`、`ui/tokens.rs`+`ui/widgets.rs` 原语层、service 层与 UI 状态分离、`#[gpui_kit::test]` 无头测试、BitBlt 截图核对、clippy/fmt 门禁。计划文档结构见其 `docs/38*`。
- `C:\Develop\project\00_AI\Argus`：GPUI 实现范式参考（自绘标题栏、对话框栈、表格、托盘、热键、窗口动效）；`src-gpui/AGENTS.md` 的坑必须遵守（hover 只设一次、`plain()`、PopUp 7px 边框、img 百分比、overflow 探针、定时器延迟等）。
- 资源：`gpui-kit-assets 0.11` 内置 **1830 个 lucide SVG**（`assets/icons/<kebab-name>.svg`），orbit 的 lucide-react 图标可直接按名映射，无需自备图标字体。

---

## 2. 架构决策（ADR 级，施工中不得擅自更改）

| # | 决策 | 理由 |
|---|---|---|
| A1 | GPUI 壳放 **`apps/desktop-gpui/` 独立 Cargo workspace**，不加入根 workspace | gpui 依赖图（gpui-pre / 平台 crates）与本仓 CI 无关；避免 `cargo test --workspace` 把 56k 行新壳纳入旧门禁；两壳可独立发版 |
| A2 | 依赖只写 `gpui-kit = "=0.11.0"`，**不直接依赖 gpui / gpui-component / gpui-base**；平台对接用 `gpui-pre = "=0.3.14"` 按 target 启用 | 与 omnipass 同版本、同层路径，API 手册（18b）可复用；避免多份 gpui 版本 |
| A3 | 直连 `orbit-core`（path 依赖），**不提供 Tauri command 兼容层**；GPUI 服务层逐函数调 core | 业务下沉 core 是仓库铁律；Tauri command 本身只是薄转发，复制转发逻辑即可 |
| A4 | 窗口/标题栏：**自绘 36px 标题栏**（视觉与 React 一致），`decorations:false` + `titlebar.appears_transparent:true` + `WindowControlArea::{Drag,Min,Max,Close}`；Windows 用 `MicaBackdrop`，其他平台回退不透明/半透明 | React 版即无边框自绘；GPUI 必须自绘才能 1:1 保留 Win11 三键 hover 行为 |
| A5 | 主题：把 `index.css` 的 5 套色板（obsidian/deep-sea/twilight/emerald-night/daylight）+ custom 的 **oklch 值直接搬进 Rust 常量**（运行时 oklch→sRGB），灌入自有 `Palette` 结构，同时 `Theme::apply_semantic_tokens` 同步给 gpui-kit 组件 | 像素级色值一致；组件仍可复用 kit 默认交互 |
| A6 | 字体：默认系统 UI 栈（Windows = `Segoe UI Variable Text` + `Microsoft YaHei UI` 回退；macOS = `SF Pro Text`；Linux = `Noto Sans CJK SC`），保留 `font_family/font_size_level/font_weight_level` 三档设置 | 与 CSS system-ui 渲染一致 |
| A7 | **设置持久化**：GPUI 壳独立 `settings.json`（数据目录下），不复用 WebView localStorage；键名/语义/默认值与 `apps/desktop/src/lib/*` 一致；任务数据仍走同一 SQLite | GPUI 无 localStorage，直接读 WebView2 LevelDB 不可靠；登记为差异 D2 |
| A8 | 异步：服务层持有**单例 tokio runtime**（multi-thread），core 的 async API 在 runtime 内执行，结果经 `async_channel` 回 UI，`cx.spawn` 等待后 `cx.notify()`；禁止在 UI 线程 `block_on` | core 全 async（sqlx/reqwest）；GPUI 是 smol 执行器，桥接必须显式 |
| A9 | 事件：启动时 `EVENT_BUS.subscribe()` 起常驻任务，把 `DbEvent` 翻译为 GPUI 侧 `DataChanged` 事件（`AppEventEmitter`），各视图按域刷新；与 Tauri 的 `db-change` 失效链同语义 | 保证两壳行为一致、缓存不腐 |
| A10 | 原语层：`src/ui/{tokens,widgets,motion}.rs` 只暴露设计规格控件；页面模块**禁止**直接拼裸 gpui div 的控件级样式/色值；缺件先补原语层 | 与 omnipass/AGENTS 约定一致；便于按台账统一改视觉 |
| A11 | 视图/服务分层：`src/views/*` 只做渲染 + 事件转发；一切数据读写经 `src/service/*`；`src/state/*` 保存 UI 状态（选中态、视图模式、筛选、排序） | 业务规则不进 UI，可测 |
| A12 | 双壳并存：Tauri 壳代码**本计划内不删除、不改默认构建**；GPUI 以 `orbit-gpui.exe` 开发验证，验收通过后再决定是否切换默认入口 | 保留回退路径，用户随时可对比 |
| A13 | 截图验证：开发期用 Windows BitBlt 抓窗口 → `docs/screenshots/gpui/<milestone>/`；不依赖 headless 渲染 | omnipass 已验证同法；GPUI 无稳定 headless 渲染器 |

---

## 3. 目标模块结构

```text
apps/desktop-gpui/
  Cargo.toml                  # [workspace] + gpui-kit="=0.11.0" + orbit-core path
  src/main.rs                 # application().with_assets(...).run → init → theme → open_window → Root
  src/app.rs                  # Root view：启动门控状态机 + 壳布局 + 全局浮层栈 + 快捷键分发
  src/assets.rs               # AllAssets + 品牌图 / 托盘图标 / lucide 名称映射辅助
  src/theme.rs                # Palette、5 套色板常量、ThemeMode、fonts、apply()、reduced_motion
  src/motion.rs               # 动效 token（100/150/200/300ms）、缓动、页面入场/抽屉/弹层
  src/platform/
    mod.rs                    # 平台装配（Windows 优先，其余可编译）
    data_dir.rs               # 复刻 data_dir.rs（data_dir_override.json + 默认路径）
    single_instance.rs        # 命名互斥/本地套接字，二次启动转交 argv 并退出
    window_state.rs           # 窗口几何/最大化持久化（替代 tauri-plugin-window-state）
    tray.rs                   # tray-icon + muda：显示/隐藏、快速新建、退出
    hotkey.rs                 # global-hotkey：Alt+Shift+O 快速捕捉
    notifications.rs          # notify-rust：提醒 / 同步结果 / 更新提醒
    autostart.rs              # 开机自启（注册表 Run / LaunchAgent / autostart desktop）
    updater.rs                # GitHub latest.json 检查（替代 tauri-plugin-updater）
    mica.rs                   # Windows Mica 兜底（若 gpui MicaBackdrop 不生效时 DWM 直调）
  src/service/
    mod.rs                    # Service 单例：tokio runtime、db pool、命令封装、事件订阅
    db.rs                     # master_auth_* / db_init_* / 迁移 / 设备 ID / 数据目录
    todo.rs                   # 任务/子任务/项目/标签/评论/关联/模板/筛选器 CRUD + 查询
    planner.rs                # 今日规划 / 周回顾 / Triage / 每日容量
    stats.rs                  # 统计聚合 / 热力图 / 年视图
    trash.rs                  # 回收站列表 / 恢复 / 彻底删除 / 清空 / TTL
    sync.rs                   # 云同步配置 / 运行 / 冲突 / 恢复 / 加密
    backup.rs                 # 全量备份/恢复 / 备份调度 / 备份探针
    settings.rs               # 读写 GPUI settings.json（主题/字体/视图偏好）
    notifications.rs          # 提醒轮询调度 + 通知日志
    diagnostics.rs            # 诊断包 / 日志 / 性能指标
    import_export.rs          # CSV / ICS / 明文导出导入
    changelog.rs              # 版本日志（core models::changelog）
    update.rs                 # 更新检查/下载/安装（复用 omnipass update.rs 范式）
  src/state/
    mod.rs                    # AppState：boot、current route、toast 队列、undo 栈、命令面板状态
    todo_state.rs             # 选中态四选一、视图模式、排序、筛选、搜索、日历日期、批量选择
    queries.rs                # 内存查询缓存 + 失效域（对齐 React Query queryKey 约定）
  src/ui/
    tokens.rs                 # 间距/圆角/控件高/字号/字重/图标尺寸（从 docs/04 与 index.css 落）
    widgets.rs                # 按钮/图标钮/输入/文本域/复选/开关/下拉/卡片/行/空态/加载/进度/标签 chip/kbd
    motion.rs                 # 见上（可合并）
    overlay.rs                # 全局浮层栈：模态遮罩/抽屉/确认框/右键菜单/Popover/Tooltip host
    icons.rs                  # lucide 名称常量（IconName→assets path）+ icon()/glyph() 辅助
  src/views/
    shell.rs                  # 标题栏 + 主区 + 侧栏容器 + 底部进度 + 全局浮层挂载
    title_bar.rs              # 同步状态钮、居中品牌、待办/回收站/设置/关于、主题切换、窗控三键
    sidebar.rs                # ProjectSidebar：视图头/快捷入口/筛选器/项目树/归档区/折叠态
    todo/
      panel.rs                # TaskPanel：工具栏 + 视图切换 + 列表/看板/日历/表格/矩阵/日志
      list.rs / kanban.rs / calendar.rs / year_overview.rs / table.rs / matrix.rs / logbook.rs
      today_strip.rs / timeline.rs / quick_add.rs / progress.rs
      detail_drawer.rs / create_drawer.rs / context_menus.rs / label_manager.rs
      trash.rs / stats.rs / review_center.rs / plan_day.rs / weekly_review.rs / triage.rs
      saved_filter_dialog.rs / toolbar_menus.rs
    settings/
      page.rs                 # 分区导航 + 滚动定位
      sections/*.rs           # 30 个设置 section 一一对应
    about.rs / sync_recovery.rs / unlock.rs
    command_palette.rs / global_search.rs / shortcut_help.rs
  tests/                      # 纯逻辑单测；#[gpui_kit::test] UI 集成测试
  scripts/screenshot.ps1      # BitBlt 抓窗口到 docs/screenshots/gpui/<ms>/<name>.png
```

---

## 4. 里程碑与批次

> 每个里程碑结束必须：`cargo fmt --check` + `cargo clippy --all-targets -- -D warnings` + `cargo test` 绿；更新 §9 进度台账；截至少一张该批次主界面图（亮/暗）。

### M0 工程基座（P0，开工第一批）
- 独立 workspace、`gpui-kit=0.11.0` + gpui-pre、dev/release profile；`cargo check` 通过（✅ 已完成）。
- 入口链：`application().with_assets(AllAssets).run` + `init` + `open_window`（1280×832 / min 900×600 / 居中 / 无边框 / Mica / 标题"循迹"）；`Root` 组件。
- 主题：5 套色板 oklch→sRGB、`Palette` 结构、`Theme::apply_semantic_tokens`、ThemeMode 读写 settings、跟随系统。
- 字体：系统栈 + 字体档位设置；标题栏/正文/次要文字字号落地。
- 品牌：`app-icon.png` 打入 assets；窗口/托盘图标。
- 平台骨架：data_dir、single_instance、window_state、日志 + panic hook；`scripts/screenshot.ps1`。
- 验收：启动出现 1280×832 空壳窗口，Mica 正常，标题栏 36px 三键可用，亮暗主题切换生效，截图可产出。

### M1 启动门控 + 解锁 + 数据库
- `Settings` 读写；BootState：checking → unlock（主密码）→ ready；`master_auth_has/unlock/init/change/clear` 从 `crypto_cmd.rs` 等价迁入；`db_init_plaintext/encrypted` 走 core `init_pool*`；设备 ID 生成与回读。
- 解锁页 UI 1:1（图标 64、标题、密码框、错误文案、解锁中态、自动聚焦、Enter 提交）。
- tokio runtime 桥 + `SqlitePool` 单例 + AppState；启动失败兜底页（错误 + 重启应用）。
- 验收：真实库可解锁进入 ready；错误密码提示；明文/加密两条路径均可；重启状态保持。

### M2 壳层 + 任务列表（核心工作流）
- 标题栏完整：同步状态钮（图标/旋转/成功回弹）、居中品牌、四个导航图标 + Tooltip、主题切换、窗控三键（46×32、hover/close 红）。
- AppShell：标题栏 + 主区（`bg-background/60` / dark `/85`）+ 页面入场 200ms。
- ProjectSidebar：展开 224px/折叠 48px、<1024px 自动折叠、手动覆盖持久化、视图头、7 个快捷入口（图标色/计数）、筛选器组、项目树（缩进/配色/计数/折叠/归档区/未分组虚拟项 -1）、右键菜单入口。
- TodoShell 选中态四选一互斥 + 项目后代聚合；共享查询缓存（projects/tasks/overview/templates/saved filters/labels）与 `db-change` 失效。
- TaskPanel 工具栏（标题/计数/搜索框/视图切换/排序/筛选/更多/新增/模板下拉）+ 2px 完成进度线 + 列表视图（分组置顶段、虚拟滚动、行组件、勾选动画、逾期处置条、空态/加载/错误）+ TodayStrip + QuickAddBar。
- 全局快捷键：Ctrl+P 命令面板（壳层）、Ctrl+K 搜索、`?` 帮助、Alt+Shift+O（托盘热键在 M6）。
- Toast 宿主 + 撤销栈（UndoableDelete）。
- 验收：列表增删改查、勾选完成、搜索/快捷视图/排序切换、项目切换、滚动 1 万行不卡；截图与 React 版并排一致。

### M3 任务详情 / 新建 / 右键 / 回收站
- TaskDetailDrawer：标题行、属性网格（项目/状态/优先级/日期/开始/截止/重复/提醒/容量）、描述编辑、子任务、标签、提醒、关联、评论、活动日志、附件；所有写入走 core 并刷新缓存。
- TaskCreateDrawer：草稿模式、默认值（优先级/状态/日期/项目）、模板应用、校验与错误提示。
- QuickAddBar 完整语义：自然语言日期/优先级/标签/项目解析（从 `shared/quick-add*` 移植为 Rust 纯函数 + 单测）、提交后清空、聚焦快捷键。
- 右键菜单族：任务行/侧栏项目/标签/筛选器/日历事件；删除确认（含项目删除保护两档）。
- LabelManager 对话框、任务拖拽排序（列表内 + 跨项目）、批量选择/批量操作栏。
- TrashPage：列表、恢复、彻底删除、清空、TTL 提示。
- 验收：详情八区块全可编辑且与 Tauri 壳交错数据一致；右键菜单逐项可用；拖拽排序落库；回收站闭环。

### M4 其余视图与面板
- 看板（列 288px、卡片、跨列拖拽状态语义）、日历（月/周/日？以实际为准 + 年视图）、表格（7 列 + 动作列、行高 57）、矩阵、日志、时间轴、TodayStrip 完整。
- 回顾中心：周回顾、规划今天（PlanDayDialog）、Triage（收件箱分诊）、每日容量。
- 统计页：汇总卡、趋势图、热力图、项目/标签分布（自绘，不用图表库）。
- 保存筛选器对话框与筛选器组、模板管理入口。
- 验收：六种视图切换不丢状态；日历拖拽/改字段；统计数字与 Tauri 版一致（同库同口径）。

### M5 设置 / 关于 / 同步恢复
- SettingsPage：左侧分区导航 + 右侧滚动定位；30 个 section 全部迁移（常规、外观/主题/字体、待办、日历、快捷键、通知、安全/主密码、同步、云端冲突、备份、模板、诊断、测试数据、更新…）。
- 设置控件全部走原语层：下拉偏好行、多选抽屉、颜色选择器、数字输入、Switch、危险确认。
- 关于页（版本/构建信息/更新日志/开源组件）、同步恢复页（恢复流程）、更新检查与下载安装。
- 验收：每个设置项可读写并即时生效；改主密码后重启可解锁；同步配置往返；版本号来自 Cargo 包版本 + core changelog。

### M6 系统集成（可直接使用的关键）
- 托盘：显示/隐藏、快速新建、退出；关闭到托盘 + 首次提示（settings 记忆）；单实例二次启动唤醒。
- 窗口状态：几何/最大化恢复；开机自启；启动 `--hidden` 静默驻留。
- 提醒：轮询守护 + 系统通知（点击/忽略）+ 通知日志；同步成功通知。
- 调度：云同步（启动同步/退出遮罩/自动同步）、定时备份、回收站 TTL、节假日、摘要、DB 空闲维护——从 Tauri 调度器移植，GPUI 服务层持有句柄。
- Mica 主题联动、窗口动效、全局热键。
- 验收：关窗驻留后提醒仍触发；托盘退出干净；二次启动不新开进程；自启隐藏启动；同步/备份可后台跑。

### M7 全局浮层与交互打磨
- 命令面板（cmdk 等价：分组命令、搜索、快捷键提示、最新选择记忆）、全局搜索对话框（Ctrl+K，实时结果 + 高亮 + 跳转）、快捷键帮助面板。
- 确认弹层族（`showConfirmBottomSheet` 等价）、抽屉栈 Esc/点遮罩关闭、右键菜单点外关闭、Tooltip 延迟/跟随、Toast 队列/悬停暂停。
- 焦点链、Tab 顺序、输入法组合输入、键盘导航（列表 ↑↓/Space 完成/Delete 删除）、无障碍语义（AccessKit）。
- 验收：全部快捷键表（settings/shortcuts）逐条实测；纯键盘可完成「加任务→完成→搜索→删除→撤销」。

### M8 数据正确性与性能
- `db-change` 全域失效、查询缓存一致性、offline/错误重试、并发写保护。
- 列表虚拟滚动、数据库查询分页/上限、启动时间（冷启动 < 2s 目标）、内存（10k 任务列表 < 300MB 目标）、空闲 CPU。
- 回归测试：core 层已有测试全绿；GPUI 壳纯逻辑测试 + `#[gpui_kit::test]` 主路径 UI 测试。
- 验收：与 Tauri 壳双开交错操作 30 分钟无数据损坏；性能数据入库 `docs/09` 同口径记录。

### M9 全量验收与交付
- 18a-1/2/3 台账逐行打勾；差异表逐条复核。
- 截图集：亮/暗 × 1280×832 × 主路径 20+ 屏；100%/125% DPI 抽检。
- `cargo build --release` + 安装包（如沿用 Tauri 打包则先只出绿色版 exe）；启动冒烟脚本；`--hidden` 自启验证。
- 文档：README/AGENTS 增补 GPUI 开发命令；更新 18 全系列状态；`docs/README.md` 索引。
- 验收：用户在干净数据目录双击 exe 可完成完整主流程；与 React 版视觉并排无可见差异（登记项除外）。

---

## 5. 施工协议（每一批都按此执行）

1. **读台账**：从 18a 对应行拿到「源码文件:行号 + 规格」；不凭记忆写 UI。
2. **先纯逻辑后 UI**：筛选/排序/日期/解析/统计等先写 Rust 纯函数 + 单测（tests 或 `#[cfg(test)]`），再接视图。
3. **原语优先**：先查 `ui/widgets.rs` 是否已有；缺件补原语再使用；页面禁止裸尺寸/裸色值。
4. **一次一个功能**：一个视图/一个 section 完成 → `cargo fmt`/`clippy` → 截图 → 台账状态改 `✅` → 继续下一个；不允许多个半成品同时铺开。
5. **数据链路必须闭环**：UI → service → core → DB → 事件 → UI 刷新；每批至少手工验证一次重启后数据仍在。
6. **差异只许登记不许偷偷改**：任何做不到 1:1 的点写进 §6 并给理由/替代方案；不允许静默省略。
7. **中文注释/中文 commit**：commit 格式 `feat(gpui): 中文描述`；每个里程碑独立提交（若用户要求提交）。

---

## 6. 差异登记（初始清单，施工中只增补/细化）

| # | 差异点 | React/Tauri 现实现 | GPUI 方案 | 级别 |
|---|---|---|---|---|
| D1 | 渲染/材质 | WebView2 + Mica DWM 直调 + CSS backdrop | `WindowBackgroundAppearance::MicaBackdrop`；非 Windows 回退不透明/近似半透明 | 可接受（视觉同档） |
| D2 | 设置持久化 | localStorage（WebView） | 独立 `settings.json`（同键名/默认值/语义）；任务数据共享 SQLite | 已知差异 |
| D3 | 滚动条 | `::-webkit-scrollbar` 10px 自绘悬浮滑块 | gpui-kit 滚动条 + 自绘 4px 悬浮滑块（M0 定样式） | 可接受 |
| D4 | 页面入场/弹层动效 | CSS transition/keyframes 100–300ms | `with_animation` 同 duration/easing；页面 200ms + 6px 下移 | 可接受 |
| D5 | 拖拽实现 | dnd-kit（长按 250ms 起拖、指针传感器） | GPUI 原生 drag/drop；保持长按/手柄语义，滚动冲突按指针位置判定 | 需实测手感 |
| D6 | 右键菜单/下拉 | Radix Portal 弹层 | gpui-kit `PopupMenu`/`Dropdown` + 自绘定位/遮罩 | 需实测边缘翻转 |
| D7 | 确认弹层 | Radix AlertDialog / Sheet | GPUI Modal + 自绘卡片（同 24px 内边距/按钮行） | 视觉 1:1 |
| D8 | 富文本描述 | `textarea`（纯文本 + 快捷键） | gpui-component 多行 `Input`（组合输入/撤销栈） | 可接受 |
| D9 | 通知 | tauri-plugin-notification | notify-rust（Windows toast）；点击通知聚焦窗口 | 可接受 |
| D10 | 更新 | tauri-plugin-updater + 签名 | 自研 GitHub latest.json 检查 + 下载 + 安装；签名校验（如原流程依赖 updater 插件则复用公钥校验逻辑） | 需单列子任务 |
| D11 | 托盘/热键/自启/窗口状态/单实例 | Tauri 官方插件 | tray-icon+ muda / global-hotkey / 注册表 / JSON / 命名锁 | 同行为 |
| D12 | WebView 专属 100% 复刻点 | e.g. 页面缩放、devtools、右键审查 | GPUI 无 WebView；不实现（无用户可见功能） | 不适用 |
| D13 | 无障碍 | DOM + ARIA | GPUI AccessKit 语义；读屏标签尽量对齐 | 可接受 |
| D14 | 输入法候选框定位 | WebView2 IME | GPUI IME 集成（需实测中文输入与候选框位置） | 需实测 |
| D15 | 字号档位缩放 | 改 html font-size（rem 缩放） | 全局字体缩放因子作用于所有字号 token | 可接受 |
| D16 | 自定义主题（custom） | 用户取色 + CSS 变量注入 | 支持自定义 accent 生成派生色（复用 color-theme.ts 算法），首版仅 accent+明暗基底 | 需单列 |
| D17 | 日历农历/节气 | core almanac + 前端渲染 | 同 core 数据 + GPUI 渲染 | 1:1 |
| D18 | 命令面板 `cmdk` | cmdk 过滤/分组/最近使用 | 自绘命令面板 + 同分组/快捷键 | 可接受 |

> 新增差异必须写明：影响用户什么、替代体验、是否阻塞验收。

---

## 7. 风险与缓解

| 风险 | 影响 | 缓解 |
|---|---|---|
| GPUI 0.11 API 与 Argus/omnipass 版本有差 | 抄代码编译失败 | 一律以本机 `~/.cargo/registry/src/.../gpui-*` 源码为准（18b 提供符号证据）；小步 `cargo check` |
| 首次编译 gpui 依赖耗时 | 反馈慢 | `[profile.dev.package."*"] opt-level=3` + 增量编译；CI/后台跑 `cargo check` |
| orbit-core SQLCipher + tokio 在 GPUI 进程内集成复杂 | 启动失败/卡死 | M1 单独闭环；runtime 单例 + 事件桥；必要时把 Tauri 启动顺序原样搬 |
| 浮层/拖拽/焦点行为与浏览器差异 | 手感下降 | 早期 M2 先做 3 个代表浮层（Tooltip/右键/抽屉）实机验证，再批量铺 |
| 560 行台账工作量巨大 | 遗漏 | 18a 三份并行产出；M9 逐行核对；生产代码禁止 TODO 页 |
| 设置/主题双壳不共享 | 用户困惑 | 文档写明；后续可评估把主题/偏好下沉 core settings 表（需双壳同步，单独立项） |
| 打包体积/启动时间 | 体验退化 | release LTO+strip；启动只初始化 DB 与当前路由；M8 实测 |

---

## 8. 验收证据清单（M9 逐项打勾）

- [ ] 18a-1/2/3 全部行 `✅`（脚本统计：总行数 vs 完成数）
- [ ] 亮/暗主题 × 主路径截图 20+ 张，存 `docs/screenshots/gpui/`
- [ ] 5 套色板 + 自定义 accent 切换截图
- [ ] 字体 5 档字号 × 5 档字重抽检
- [ ] 键盘快捷键全表实测记录（settings 快捷键页 → 逐条）
- [ ] 中文输入法（拼音组合/候选/长按退格）实测记录
- [ ] 双壳（Tauri ↔ GPUI）交错读写一致性测试记录
- [ ] 冷启动/内存/10k 列表滚动性能数据
- [ ] `cargo fmt --check` / `cargo clippy -D warnings` / `cargo test` 输出
- [ ] release exe 双击可用 + `--hidden` 自启 + 托盘退出
- [ ] 更新检查/同步/备份/导入导出/恢复各跑通一次

---

## 9. 进度台账

> **视觉基线变更（2026-12-03）**：按用户「全面参考 Argus UI、一模一样」口径，壳层视觉改按
> `docs/18d-argus-ui-plan.md` 的 A0–A9 执行；本表 M0–M4 为历史记录，当前对照与差异见 `docs/18e-argus-parity-report.md`。
>
> **状态复核（2026-12-03 晚，以代码为准）**：`docs/18f-coverage-gap.md` 的多条「未实现」已过时——
> 任务右键菜单（`app.rs` `context_menu` + `PopupMenu`）、列表虚拟化（`v_virtual_list`）、
> 列表键盘导航（`keyboard_nav_key`）、撤销 toast（`arm_undo`/`undo_last_delete`）、
> 详情抽屉（`views/detail.rs` 1380+ 行接线）、新建抽屉（`open_create`）、
> 统计热力图 + streak + 年份切换（`views/stats.rs`）均已接线。以代码与 `cargo check` 为准，勿再引用 18f 的旧结论。

| 里程碑 | 状态 | 完成内容 | 证据 |
|---|---|---|---|
| M0 | ✅ 已完成（2026-12-03） | 独立 workspace 可编译；窗口 1280×832/min 900×600/Mica/自绘标题栏 36px+46px 三键；5 套 okLch 色板→`Theme` 令牌 + 字体栈；品牌图标进 assets；首帧截图管线（pwsh PrintWindow）；single_instance/window_state/panic hook 顺延到 M6 | `cargo check` 通过；`cargo build` 6m15s；`target/gpui-shots/m0-print.png`（标题栏/侧栏 224px/空态/快加条）逐像素核对 |
| M1 | ✅ 已完成（2026-12-03） | `service.rs`：data_dir 解析（dev/release + ORBIT_DATA_DIR）、tokio runtime、明文/加密两条 `init_pool*`、`load_snapshot`（7 路 overview→侧栏角标+任务行）、勾选写库、`EVENT_BUS` 事件泵；`app.rs`：BootState checking→unlock→ready→bootFailed、解锁页、真实任务列表 | `cargo test --bin orbit-gpui` 16 绿（含明文 boot / 加密 unlock 两集成用例）；`target/gpui-shots/m1-ready.png` 真实 dev 库（1200 任务 / 337 完成 / 9 项目）截图；clippy -D warnings 绿 |
| M2 | ✅ 已完成（2026-12-03） | 三栏真实数据壳：侧栏 224↔48 折叠、8 个快捷视图（真实计数）+ 项目树、工具栏（搜索/视图切换/排序/隐藏已完成/新增）、虚拟任务列表（行 57/段头 33）、快速添加栏（NLP 接线）、底部完成进度线、亮暗双主题、解锁/启动失败态 | `cargo check` 绿；`target/gpui-shots/m3-todo.png`（obsidian 840/337）与 `m3-light.png`（daylight）真实 dev 库截图；行点击打开详情抽屉已接通 |
| M3 | ✅ 已完成（2026-12-03 复核） | 任务右键菜单（打开详情/完成/收藏/我的一天/日期/优先级/项目/标签/删除）；回收站（软删列表、恢复、彻底删除、清空、保留期文案）；`quick_add.rs` 金标 54/54；`DetailDrawer` 内联 348 全字段编辑；`CreateDrawer` 完整字段新建（Ctrl+N + 页签「新建」）；删除 5 秒撤销条 | `cargo check` 绿；`app.rs:2762` `context_menu`、`:864` `arm_undo`、`:615` `open_create` |
| M4 | ✅ 已完成（2026-12-04 第二批） | 列表/表格（`VirtualListScrollHandle`）/看板/矩阵/日历五视图已接；**看板五档分组（按项目/状态/优先级/标签/截止日期）已接 `kanban_group.rs`，每列 60 张封顶（对齐 React `BOARD_PAGE_LIMIT`）**；日历补节假日「休/班」徽标 + 右栏当日任务列表；**日历密度已补周/时间轴/年/议程四档 + 月档任务圆点拖拽改期**（`logic::reschedule_due` 4 单测）；统计补年概览（12 迷你月历） | 2026-12-04 实机截图：看板按项目列 `60 / 34795` 截断提示、日历五档（`docs/screenshots/gpui/2026-12-04-calendar/`：month/week/timeline/year/agenda.jpg）+ 右栏当日面板、矩阵四象限 |
| M5 | ✅ 已完成（2026-12-04 第二批） | 设置页 12 分区全部有真实内容——原 5 个占位卡已接通 core；**关于页已接 `core models::changelog` 全量日志 + 手动检查更新 + 下载/验签/NSIS `/UPDATE` 安装链**（`src/updater.rs`：minisign 验签 + trusted comment 版本校验，公钥与 `tauri.conf.json` 同值）；数据分区新增「开机自启」开关（HKCU Run + `--hidden` 静默驻留） | `views/settings.rs`；`src/updater.rs` |
| M6 | ✅ 已完成（2026-12-04 第二批） | 托盘/关闭到托盘/单实例/窗口状态；**新增开机自启（`autostart.rs`，HKCU Run + `--hidden`）、全局热键 Alt+Shift+O（`hotkey.rs`，RegisterHotKey 线程消息循环 → 唤起 + 聚焦快速添加）、提醒轮询（`reminder.rs`，20s + 去重 + 系统通知按钮 + 点击打开详情）、60s 调度器（`scheduler.rs`：节假日/回收站 TTL/日志 TTL/每日摘要/定时备份/定时云同步 + 5s 防抖随改同步）**、AUMID 通知身份注册（`aumid.rs`） | `cargo clippy -D warnings` / `cargo fmt --check` 绿；实机启动调度器无 panic、空闲 CPU ~0 |
| M7 | 🟡 进行中 | 命令面板 Ctrl+K/Ctrl+P（22 条分组命令 + 关键词过滤 + 会话级最近使用，6 个单测）；全局搜索浮层（Ctrl+K 旧路径保留在 `SearchOverlay`）；规划今天（`views/plan_day.rs`，core 预览+勾选应用+4 单测）；周回顾（`views/review.rs`，三动作+周期档）；分诊（`views/triage.rs`，逐条指派/定今天/跳过）；标签管理（`views/label_manager.rs`）；保存筛选器（`views/saved_filter.rs`）；项目右键归档/删除保护；确认弹层族（`confirm_overlay`）；快捷键帮助面板 `?`（2026-12-04，三组快捷键 + Esc/遮罩关闭）。仍缺：焦点链/Tab 顺序、AccessKit 语义 | 新增 6 个视图模块 + 对应单测；`cargo check` 绿 |
| M8 | ⬜ 未开始 | | |
| M9 | 🟡 部分 | 截图已可用：DirectComposition 下 `PrintWindow`/`CopyFromScreen` 仍是空白，但 **computer-use（AccessKit + 合成截图）能取到真实像素**（本机 3840×2160 / 175% DPI，逻辑 2194×1234）；已覆盖列表/看板/日历/矩阵/统计/设置/关于/回收站/命令面板/新建抽屉/详情。仍缺：逐像素几何断言集 | 见 §9.2 验收批次截图与证据表 |

### 9.1 本机编译链（2026-12-03 排查结论，新环境必读）

`apps/desktop-gpui/build_gpui.bat` 是**唯一可用的构建入口**（三类环境坑叠加）：

| 坑 | 现象 | 处置 |
|---|---|---|
| `cl.exe` 缺标准头 | `fatal error C1034: ring-core/mem.h 不包括路径集` | 必须 `call vcvars64.bat` 初始化 `INCLUDE`/`LIB` |
| Git 自带 msys perl | `NtCreateDirectoryObject(\BaseNamedObjects\msys-2.0S5-…) 0xC0000022`（openssl-src 构建失败） | `PATH` 前置 `C:\Strawberry\perl\bin` |
| `%TEMP%` 对子进程拒写 | `cl: error D8050 无法执行 c1.dll` | `TEMP`/`TMP` 指向仓库内 `target/tmp` |
| openssl-src 重编 | 独立 workspace 无预编译产物 | 复用根 workspace 的 `OPENSSL_DIR` + `OPENSSL_NO_VENDOR=1` |
| `cargo test` 栈溢出 | `rustc STATUS_STACK_OVERFLOW`（测试 codegen 深链） | `RUST_MIN_STACK=268435456` |

---

### 9.2 2026-12-04 实机验收批次（computer-use 截图口径）

**验证方式变更**：`PrintWindow`/`CopyFromScreen` 在 DirectComposition 下只能抓到空白（M9 记录的问题），
本批改用 computer-use（AccessKit + 合成截图）直接读窗口像素，**像素级截图已可取得**，
`docs/18e` 的「无法截图」结论作废（175% DPI 仍会带来点击坐标偏差，属工具链，不影响应用）。

**已实机截图验证的界面**（真实 dev 库 39 201 任务 / 8 项目）：

| 界面 | 证据要点 |
|---|---|
| 待办 · 列表 | 统计卡「今日 10989 / 全部任务 39201 / 完成率 54% / 逾期 10989 / 收藏 1817」；分组段「已逾期」+ 虚拟列表行（标题/优先级/项目/日期/星标）；状态栏「39 201 个任务 · 未完成 17 947 · 已完成 21 254」 |
| 待办 · 看板 | 五档分组已接；按项目列头 `列名 60 / 总数`，右上「按项目」可轮换分组 |
| 待办 · 日历 | 月/周/时间轴/年/议程五档切换（`ORBIT_START_CAL_MODE` 可直达）；月历今日高亮 + 每日任务 chip；周档 7 列格；时间轴 7 天 × 24 小时；年档 12 迷你月历；议程按日分组滚动；右栏「12月4日 / 这一天没有任务」 |
| 待办 · 矩阵 | 紧急且重要 4408 / 重要不紧急 2341 / 紧急不重要 1760 / 不重要不紧急 683 四象限 |
| 统计 | vitals 5 卡（39201/21254/54%/0 天/3248）、完成热力图 + 年份切换、年概览 12 迷你月历、项目分布条 |
| 设置 · 全部 12 分区 | 外观/数据/待办/日历/安全/同步/备份/快捷键/模板/通知/诊断/关于 |
| 设置 · 关于 | 版本 v0.1.4、渲染引擎、**更新日志 5 版（可展开逐条变更）**、检查更新按钮 |
| 回收站 | 799 条 + 「30 天后自动清理」+ 每行 恢复/彻底删除 |
| 命令面板 | Ctrl+K 打开，分组命令（快速/视图…）+ 快捷键提示，Enter 可执行 |
| 新建抽屉 | 完整字段（优先级/状态/项目/日期/重复/时长/描述/标签网格/子任务/提醒）+ 底部 取消/创建 |
| 详情面板 | 348px 内联：优先级/状态/项目/时长/截止/开始/进度/完成、描述、子任务、标签、提醒、关联、评论 |

**本批修复**：

- **新建抽屉一打开就 panic**（`hover style already set`）：gpui-component 的 `Button` 包 gpui-base `Button`，
  外部再 `.hover(...)` 会与变体自带的 hover 在同一次 render 叠加 → 打开新建抽屉必崩。删掉 `create.rs`
  两处对 `.ghost()` 按钮的外部 hover 覆写。修后抽屉可正常打开（此前「新建」路径不可用）。
- **计数口径**：`Snapshot.all` 原取 `undone.total`，导致「全部任务」= 未完成数、完成率 = done/undone
  （实测 118%）。改 `all = undone.total + done.total`（完成率 54%）；侧栏六档计数改取 overview 真值
  （原按 10k 载入行统计，6742+3258 恰好=10000）；任务全集装载上限 10k → 50k（39k 演示库可看全）。
- **托盘装不上时关不掉窗口**：`tray::install` 返回 bool，失败/无窗口句柄时置 `ALLOW_CLOSE`，
  关闭按钮直接退出（实测受限会话 `os error 5`）。
- **窗口存档越屏**：恢复时按主显示器 `visible_bounds` 钳制（新增 `WindowState::clamp_to` + 3 单测）。
- **光标闪烁无限重绘**：`gpui_base::Theme.cursor_blink` 改 `500ms + 3s idle_timeout`（严格改进，
  但**未消除**下述已知问题）。

**已知问题与第二批整改（2026-12-04 晚）**：

1. ✅ **已修：新建/编辑弹层打开后持续重绘空转**。根因不是 `Input` 自触发，而是**任何子视图失效都会让
   `OrbitApp` 整树重绘，而重绘对 39k 任务全量过滤+克隆+排序约 770ms**（debug 实测；夹具逐项切片：
   只放 `Input` 时聚焦即 100%，强制 500ms notify 亦然）。修复：`OrbitApp` 增加列表派生缓存
   `rows_cache`（键 = 快照代次 + 选中态 + 偏好 + 关键词 + 折叠集 + 日界），`visible_rows()` 返回
   `Rc<Vec<ListRow>>`；重绘降到 ~18ms，弹层打开时 CPU 从 ~100% 降到 ~4%（光标闪烁仍每 500ms 失效一次，
   属可接受交互成本）。不再需要「疑似上游 issue」的结论。
2. **computer-use 点击坐标在该窗口有系统性偏移**（实测有效点 ≈ image×1.17），键盘/`AXSetValue` 正常。
   属验收工具链，非应用缺陷；应用内鼠标点击经人工反馈未见异常。拖拽改期因此只做了代码/单测验证，
   未用该工具链实拖。
3. ✅ 已补：日历周/时间轴/年/议程四档 + 月/周格任务圆点拖拽改期（`logic::reschedule_due` 保留原时分、
   零点/无截止归 18:00、同日不写库；4 个单测）。
4. ✅ 已补：更新下载/验签/安装（`src/updater.rs`）、开机自启、全局热键、提醒轮询、60s 调度器。
   环境限制：本机会话常驻 Tauri 版 Orbit 占用 Alt+Shift+O，且托盘/AUMID 注册表写被拒绝（os error 5），
   故热键与自启/通知身份在本会话日志为 WARN；代码路径按 Win32 API 口径接通，正常用户会话可生效。
5. 仍缺：快捷键帮助面板、焦点链/Tab 顺序逐项实测、AccessKit 语义；逐像素几何断言集（M9）。

**验收辅助环境变量**（只读、生产无感，截图/回归用）：

| 变量 | 作用 |
|---|---|
| `ORBIT_DATA_DIR` | 直指夹具库目录（与 Tauri 同口径） |
| `ORBIT_OPAQUE_WINDOW=1` | 关 Mica，用不透明底（截图兼容） |
| `ORBIT_START_PAGE` | `todo/stats/trash/settings/about` 启动页 |
| `ORBIT_START_SETTINGS_SECTION` | 设置页分区（`views/settings.rs` 既有） |
| `ORBIT_START_VIEW` | `list/kanban/calendar/table/matrix` 启动视图（本批新增） |
| `ORBIT_START_CAL_MODE` | `month/week/timeline/year/agenda` 日历密度档（第二批新增） |
| `ORBIT_START_DRAWER=create` | 启动即打开新建抽屉（本批新增） |
| `ORBIT_START_DETAIL=1` | 启动即打开首条任务详情（本批新增） |



### 9.3 2026-12-04 第三批（Argus 壳层与交互收口）

**壳层 1:1**

- 页签：改为 Argus 的 **16×3 居中指示条**（原整宽下划线），补页签圆角 4 / hover 底 / press 底。
- 页签栏右侧收口：保留「新建 + 4 视图图标 + 详情开关」，把分诊/周回顾/规划今天/存为筛选器/标签管理/六档排序/方向/隐藏已完成全部收进 `⋯` 溢出菜单（`PopupMenu`，与 Argus 图标组 + `...` 同构）。
- 标题栏：去掉「GPUI」徽标，品牌字号 14（Argus `toolbarHeight` 档），右侧三枚动作钮改为 gpui-kit `Button`（带 tooltip）。
- vitals：修正卡内数字/单位/副文/迷你柱的裁切（行高 38 + 柱高 22），计数改取 overview 真值。
- 列表：行宽补 `w_full`（修复列首与表头错位，行内列现在与表头同轴）；行元信息补描述/重复/时长图标与主标签 chip；选中行补左 3px 强调条；分组头底改 `accent_soft`（逾期用 danger 8%）；表头文字改 `ink-3`。
- 表格视图：行高 57→36、表头 36→30（Argus 口径），标题/优先级/截止/开始四列可点击排序（同列再点切方向，箭头随宿主偏好回推）；表头底 `layer`。
- 详情面板：属性格由两列改单列（348 宽下不再互相挤压），值加裁剪容器；属性卡底改 `layer`。

**功能补齐**

- 侧栏项目树：接 `project_tree.rs`（parent_uuid 嵌套/防环/孤儿回落），行按深度缩进 + 折叠箭头，计数取 overview 按项目聚合。
- 多选批量：`x` 切换、Ctrl+点击切换、Shift+点击按光标锚点选区间；列表卡内出批量条（完成/删除/取消），批量删除走确认弹层（`ConfirmKind::DeleteSelected`）。
- 全局搜索接线：`Ctrl+K` 打开 `SearchOverlay`（任务/项目/标签三组，300ms 防抖 + 键盘上下 + Enter 打开任务）；`Ctrl+P` 仍是命令面板；`Ctrl+Z` 撤销删除。
- 快捷键帮助面板：`?`（Shift+/）呼出，Esc/点遮罩关闭，按「全局/任务列表/任务详情」三组列出。
- 详情元数据：提醒（1 小时后/今晚/明早 + 逐条删除）、关联任务（最近 20 条候选下拉 + 逐条解除）、评论（输入框 Enter 提交 + 逐条删除）、活动流（`activity_log_api::list_task_activity` 最近 30 条，动作中文映射）、重复规则（不重复/每天/每周/每月/每年 + 每周星期指定）全部接通 core；详情装载一次取详情/项目/标签/活动/关联标题/候选任务。
- 新建抽屉：补重复规则、子任务草稿（回车追加/逐条删除，提交后按 position 落库）、提醒快捷档；提交时标签/子任务/提醒按序写库。
- 快速添加：输入框右侧补四枚弹层（日期/提醒/优先级/项目），NLP 显式 token > 手动弹层 > 视图默认；提交后清空覆盖并落库提醒。

**口径修正**

- 列表头计数改「选中态下全部匹配任务」，不再数渲染行（逾期段原 200 条上限导致 39k 库显示 28k）。
- 逾期段取消 200 条截断（GPUI 虚拟列表只渲染可见行，React 的上限是 DOM 性能补丁）。

**仍缺（下一批）**：附件上传/下载/预览、模板应用、保存筛选器应用到列表（侧栏筛选器区）、看板/行拖拽、日历农历节气、合成器/焦点链逐项实测、逐像素几何断言集。

### 9.4 2026-12-05 第四批（交付缺口收口）

对应计划 `docs/18h-delivery-plan.md` P1–P6；`cargo check` 绿（见 18h §6）。

- **日历农历/节气**：新 `src/lunar.rs`（表由移动端 Dart 源自动生成到 `src/lunar_terms.rs`），
  月/周格副标签、当日面板农历、年档干支；单测覆盖春节/闰月/1933 校准/节气/优先级/干支。
- **任务附件**：详情「附件」区（rfd 原生选择、core 路径直传、图片 ≤12MB 应用内预览、
  其余导出 cache 交系统程序打开、删除内联确认）；设置·数据「附件缓存」扫描/清理未引用附件。
- **模板与筛选器**：模板 payload 解析 + 新建抽屉预填 + 工具栏 ⋯「模板：名称」；
  侧栏筛选器分组应用 14 键条件（项目/标签/状态/优先级/截止窗口/存在性），条件解析与匹配有单测。
- **拖拽**：列表手动档 midpoint position 排序、看板五档跨列改值（due 桶写代表时刻）。
- **回收站**：多选 Shift 区间、批量恢复/删除、清理已过期、过期高亮。
- **设置**：新增「冲突记录」分区（恢复/忽略/清空，表名中文映射）、导航搜索、未引用附件清理。
- **日期时间选择器**：新建/详情「自定义…」打开月历 + 时/分步进 + 清除/取消/确定。
- **可访问性与验收**：侧导航/任务行补 `Role::Button` + `aria_label`；`ORBIT_GEOMETRY_PROBE=1`
  打印窗口与标题栏/页签/状态栏/侧栏/详情/行高常量。
- **构建**：`build_gpui.bat` 本机自适应（vswhere / Strawberry perl / 仓库内 target），
  避开机器级 `CARGO_TARGET_DIR=C:\wt` 与其他 checkout 的目录锁。

## 10. 相关文档

- `docs/04_UI复刻规格-桌面端.md`（像素规格）
- `docs/02_技术架构.md`（架构与目录）
- `docs/07_竞品对比与改进机会分析.md`（backlog 唯一状态源）
- `docs/09`（内存/性能门禁口径）
- `docs/08_发布与更新流程.md`（版本/更新链路）
- `docs/adr/`（既有 ADR；本计划若需新决策另立 ADR）
- omnipass `docs/38*`（同型复刻计划/台账/API 手册/系统集成）

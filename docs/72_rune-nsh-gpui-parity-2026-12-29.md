# Rune / NSH 对齐 GPUI 视觉真值 + 两壳追新（2026-12-29）

> 目标：`apps/desktop-rune` 与 `apps/desktop-nsh` 的样式、布局、UI 按 `apps/desktop-gpui`
> 源码逐项复刻（GPUI 为唯一视觉真值），并把两壳升到当日最新上游技术（Rune dev / NSH nightly）。
> 本轮收口：令牌/色板、壳层几何、共享原语、设置 14 分区、表格 5 列结构、门禁校准与测试回归。

## 一、基线

- **视觉真值**：`apps/desktop-gpui/src/skin.rs`（浅色 Feishu / 深色 Linear 双色板 + Arke 固定
  `ShapeTokens` / `TypographyTokens`）、`theme.rs`、`ui/tokens.rs`、`ui/settings.rs`、
  `ui/segmented.rs`、`views/settings.rs`、`views/table.rs`、`app/task_row.rs`。
- **上游追新**：
  - Rune / Rune Kit `ea6b329c` → **`3a1c368dc7fddbf0cf7d3998d3397309da29fafa`**（2026-12-29 01:57 +1100，
    跟踪 dev HEAD；Cargo.toml 五处 rev + Cargo.lock + 关于页 OSS 版本 `dev 3a1c368d`）。
  - NSH `nsh 0.11.1 (5bed94a nightly 2026-12-28)`（已为当前最新 nightly，未降级替代）。
- **工作分支**：`rune/gpui-visual-parity`（worktree `orbit-wt-rune`）。

## 二、令牌 / 色板 / 几何

### Rune（`apps/desktop-rune`）

- `src/theme.rs`：`Palette::of` 逐字段对齐 GPUI `skin.rs`（Feishu 浅色 `#f5f6f7/#1f2329/#646a73/#8f959e/#dee0e3/#3482ff/#d93025/#de7802`
  与 Linear 深色 `#0e0e10/#161618/#1d1d20/#ededef/#a0a0a8/#75757d/#277af7/#5daaff/#f2784b/#4cb782/#f0bf4c`
  + chart/priority/status/quick_view/calendar 扩展色逐项对齐）。
- `with_increased_contrast` 同 GPUI `apply_high_contrast`（浅色白底黑字 / 深色黑底白字 + 描边加强）。
- 旧外观入口保留兼容但不再生效：`with_preset` / `with_accent` 为 no-op；`theme_presets.rs` 精简为
  legacy id/标签/亮暗元数据（不再携带 token 覆盖）；字号档位 `[12/13, 1, 14/13, 15/13, 16/13]`、
  标签 `很小/小/标准/大/很大`（GPUI `font_scale_for_level` 同值）。
- 新增 Arke 几何函数：`paper_gap`（2/4/8）、`paper_radius`（6/8/12）、`list_inset`（12/16/20）、
  `default_details_width`（内容宽 22% clamp 280–380）、`clamp_details_width`（280–640 且 ≤ 视口 45%）、
  `resolve_details_width`、`clamp_nav_width`（180–420）、`details_overlay_mode`（内容宽 < 620 覆盖抽屉）。
- `src/ui/tokens.rs` 逐值对齐 GPUI `ui/tokens.rs`：控件高 32/26/30/24、行高 32、表头 30、分组头 30、
  Logbook 日头 34、设置行 68、字号 11/12/14/15/20/24、圆角 4/8/12/999、标题栏 48、页面工具行 44、
  侧栏 248/52/内缩 8、详情 348（min 280 / max 640 / share 0.45 / 覆盖阈值 620）、窗控 32×32 / gap 2 / 右 8。
- 新增 `TEXT_PAGE_TITLE`（24 / 600 / lh 38.4）、`Palette::nav_selection`（墨色 10% 叠纸面）。

### NSH（`apps/desktop-nsh`）

- `themes/orbit.json` + 生成的 `app/theme.ts`：Arke 形状/字阶/色板 token 全量替换（control 32 / card 8 /
  radius 4·8·12 / button·input 8 / checkbox 4 / dialog·menu 12 / menu-item 8 / snackbar 12；
  footnote2 11 / body1 14 / title1 24；亮暗色板逐字段 = GPUI `skin.rs`），新增 `nav-selection` token。
- `app/layout.ts`：`NAV_EXPANDED_WIDTH 248 / NAV_COLLAPSED_WIDTH 52 / min 180 / max 420`、
  `DETAIL_PANE_WIDTH 348 / min 280 / max 640 / share 0.45 / CONTENT_MIN_WIDTH_WITH_DETAILS 620`、
  `PAPER_GAP 4 / PAPER_RADIUS 8 / PAGE_INLINE_GUTTER 16`，并补 `clampNavWidth` / `defaultDetailsWidth` /
  `clampDetailsWidth` / `resolveDetailsWidth` / `detailsOverlayMode` 纯函数（与 Rune / GPUI 同口径）。
- `app/store.ts`：`themeTokens` 恒为 `undefined`（GPUI 已停用预设/自定义主题/强调色覆盖，旧数据保留但不生效）。

## 三、壳层布局

### Rune

- 根视图：标题栏 48 + 侧栏 248/52 + 纸面 + 详情 348，**撤底部状态栏**与顶部页签。
- 标题栏：品牌块、居中搜索 30% 视口宽 clamp 280–480（control 面 + 1px 描边，聚焦/填充转强调色，
  `Ctrl+F` 键帽，填充态浅蓝底 + 强调色图标）、工具钮组、caption 32×32 圆角 8 gap 2 贴右 8（垂直居中于
  48 标题栏；非关闭档 hover 强洗底、关闭档 danger 底 + on_danger 图标）。
- 侧栏：平面布局（无外层浮卡/外边距），行 32 高 mx 8 px 8 gap 8 圆角 8；选中中性纸面底 + 1px hairline
  （深色 ink 7% 叠层 / 浅色卡片白），未选透明底 hover 洗底；图标 16；计数 11px。侧栏底部图标钮 32×32
  圆角 8（选中纸面 + 轻阴影）。
- 纸面：右/下留 4、圆角 8、1px stroke、layer 底 + 轻投影；详情栏宽度按 GPUI 规则解析/拖拽夹取，
  内容宽 < 620 时改右缘覆盖抽屉。

### NSH

- `App.tsx`：主区包纸面（`mr-[4px] mb-[4px] rounded-[8px] border border-border bg-card`，背景改
  `bg-background`）；**撤 StatusBar 与 BottomNav**（GPUI 已撤）；详情栏 348 + 纸面留白。
- `app/ui.tsx`：标题栏 48，品牌块 248（"循迹" + 24×24 圆角 8 徽标），搜索 30% clamp 280–480，
  窗控 32×32 圆角 8 gap 2 贴右 8；侧栏 248/52、行 32/px8/gap8/圆角 8 选中中性纸面 + 描边、
  图标 16/文字 14/计数 11；底部设置/关于/统计/回收站图标钮常驻（带 `accessibilityLabel`）；
  侧栏常驻（`railVisible` 恒真，<1200 自动折叠为 rail，不隐藏也不切底栏）。
- `app/settings.tsx`：设置左导航 208、行 32/px12/圆角 8/gap 8/14px（选中 `nav-selection` 中性底）、
  内容列 max 1000 + px24/py24。

## 四、原语与页面

### Rune

- `ui/widgets.rs`：`icon_button`（rail 条目 accent_soft + accent 图标）、`foot_icon_button`（32×32 纸面 +
  hairline + 轻阴影）、`icon_button_small`（透明底 hover 浅灰 + ink，圆角 8）、`toolbar_icon_button`
  （32×32 安静图标钮，透明底无描边）、`nav_row`（32 高 / mx8 / px8 / gap8 / 圆角 8，中性选中 + 描边）、
  `count_pill`（20 高 px6 圆角 4 11px MEDIUM 浅蓝底主蓝字）、`soft_chip`/`neutral_chip`（20 高圆角 4
  11px MEDIUM）、`panel`（8 圆角弱面板）、`action_button`（32 高 px16 圆角 8 14px MEDIUM 主/次钮）。
- 分段控件（`widgets::segmented`）：轨道 32 / 选项 28 / pad 2 / gap 2 / 圆角 8（选中块 6 + 轻阴影），
  选中文字 `ink`、未选 `muted`（GPUI `ui/segmented.rs` 同口径）。
- **设置页**：14 分区（新增「测试数据」，关于前分隔线）；GPUI 外壳（左导航 208 + 内容列 max 1000 +
  px24/py24，搜索框移至内容区顶部，分区名作 24/600 H1 页标题）；外观页撤主题预设/自定义主题 UI；
  dev seed 从诊断迁入「测试数据」分区（无 dev 入口时提示生产构建不提供）；搜索目录/动态索引同步
  （OSS/更新日志 → 分区 13，测试数据 → 分区 12）。
- **表格视图**：重写为 GPUI 结构——标题弹性列（checkbox 18 + 标题 + 完成百分比）、5 个可选列
  （项目 96 / 标签 104 / 开始 96 / 截止 96 / 时长 58，min 48–60 max 400）、尾部 160（排序菜单 +
  列显隐菜单 + 我的一天/收藏 24 钮）、表头 34、行高随密度、无横滚容器（标题列 flex 压缩）、
  列宽偏好 5 列（旧 6 列 prefs 忽略回落默认）；列拖宽改为右缘内嵌 7px 热区。
- **列表行**：提醒/关联元信息不再被压扁（移除 min_w(0)/shrink），title-cell 加 `clip_x` 收口极端
  窄窗 + 最大字号档的元信息溢出；`matrix-info` 同口径收口；todo 内容区在表格视图铺满纸面（GPUI 无外留白）。
- 测试与守卫同步：字号档 30→32 / 阈值 1.05 切的纵向紧凑行、预设/自定义主题测试改为「legacy 忽略」、
  侧栏行宽 232、表格列显隐经菜单、日历 chip 容量 1（Arke 字阶）、设置 14 分区断言等。

### NSH

- `app/kit.tsx`：语义字阶改 Arke（main 15 / paragraph 14·22 / body1 14 / body2 12 / footnote2 11 /
  headline1 20 / title1 24 / title2 20 / title3·4 15）、按钮 8 圆角 + 主蓝实心主操作 / 控件面次操作 /
  控件面红字破坏性、图标钮透明底圆角 8 + muted 图标、输入框 32 高 px10 圆角 8、SearchBar 圆角 8 +
  填充浅蓝底/强调描边、`SettingsTitle` 15 semibold、`SmallTitle` 对齐。
- 详情面板纸面改为 8 圆角无阴影（与主纸面同档）。
- 设置页新增「测试数据」独立分区（DEV-only 播种/清除 + 生产构建提示），并把标签新建入口补进
  「待办 → 标签管理」（侧栏标签树随 GPUI 撤离后不再有新建入口）。
- 无头用例随新壳层更新：`label:` 选导航（设置/统计/回收站/侧栏项）、品牌文案「循迹」、标题栏几何
  （搜索 384/288、窗控 108 宽 32×32）、设置导航 208、断点常量（248/52/348/16）、14 分区、
  legacy 主题预设不再暴露、标签经设置创建、时间轴/月历目标日稳健化。

## 五、门禁校准（GPUI 为真值）

- `perf-metrics/cross-shell-geometry.mjs`：重写为「GPUI 源码 → Rune + NSH」。38 项几何/控件/字阶/圆角
  + 亮暗色板 48 项语义映射逐字段比对；NSH 壳层锚点（标题栏 48 / 品牌 248 / 侧栏 248·52 / 页头 44 /
  窗控 32 / 详情 348 / 纸面圆角 8 / 无状态栏底栏 / token 17 项）。
- `perf-metrics/rune-style-audit.mjs`：重写为对照 GPUI 的 Arke 审计（色板 19 项、形状/字阶/控件/壳层
  几何、旧 Apple 色板禁用、原语样式约束、预设/自定义主题退场、接入面守卫），129/129。
- `perf-metrics/nsh-style-audit.mjs`：校准旧 Apple 断言（卡片圆角 8、窗控 32×32 圆角 8、设置标题 15、
  侧栏底部图标钮、Feishu/Linear muted 色），76/76。
- `perf-metrics/gpui-style-audit.mjs`：移除已撤状态栏检查项，121/121。
- `perf-metrics/ui-entry-parity.mjs`：Rune/NSH 均 14 分区（`test-data → 测试数据`），三壳 14/14/14。
- `perf-metrics/nsh-parity.mjs`：移除已接通的 `holiday_api::subscribe_holiday_progress` 白名单项；
  跨壳几何门禁锚点改为新脚本文案。

## 六、验证

- **Rune**：`cargo fmt -p orbit-rune -- --check` 0（`--all` 会顺带重排 `crates/` 既有非 rustfmt 文件，
  属噪音、本批不回写）；`cargo clippy --all-targets --features tooling -- -D warnings` 0；
  `cargo test --lib -- --test-threads=1` **281 passed ×2**（26.73s / 74.23s）。
- **NSH**：`nsh check . --format json` `ok:true, errors:0, warnings:0`；`node scripts/test.mjs`
  **164/164（2m41s）**；同日另一次重跑 162/164（并发 GPUI 会话磁盘负载下 2 例时序等待超时，单独复跑通过）。
- **静态门禁**（rebase 到 main 后重跑）：`cross-shell-geometry` OK；`rune-style-audit` **129/129**；
  `nsh-style-audit` **76/76**；`gpui-style-audit` **125/125**（并入 GPUI R71 后）；`rune-parity` /
  `nsh-parity` / `ui-entry-parity`（14/14/14）/ `audit-unbounded` 全绿；门禁复跑两遍一致。
- **合入**：分支 `rune/gpui-visual-parity` rebase 到 `main`（含 CMP R47 与 GPUI R71 增量）无冲突，
  业务提交 `feat(rune,nsh): 对齐 GPUI 视觉真值…` + 文档提交。

## 七、残余差距（如实登记）

- 页面级仍存在「令牌已对齐、内部结构仍沿用旧实现」的视图：看板列/卡片、日历（含时间轴/年视图）、
  详情抽屉内部、四象限、统计、全局搜索、命令面板、弹层/对话框内部排版尚未逐像素按 GPUI 重排；
  Rune 设置分区卡仍是 `settings_card`（15 卡头）而非 GPUI `group_header` 13 分组头；
  NSH 设置分区标题仍为 15（GPUI 页标题 24 只对齐在 Rune 外壳）。
- NSH 无窗口置顶（pin）钮（GPUI caption 4 钮，NSH 3 钮）；NSH 标签管理仍在设置「待办」分区而非
  GPUI 独立管理弹层（已补新建入口）；NSH 设置无跨分区搜索框（Rune 已对齐）。
- 两壳未重打 release 发行产物 / NSIS / 安装包（本轮只到 debug 测试与静态门禁）；截图目检未重采。

## 八、续作（2026-12-29 12:00）：列表双行 56 / 设置分组 / 上游 4cade4172

> 承接 §七残余差距继续按 GPUI 当前源码逐项复刻；本节为最新增量（与 §一–§七同一状态源）。

### Rune（`apps/desktop-rune`）

- **上游追新**：Rune / Rune Kit dev `3a1c368d` → **`4cade4172af66cd95f8d1ce423bacc948552a9ce`**（2026-12-29 01:35 UTC，`git ls-remote` 实证；Cargo.toml 五处 rev 同步，关于/诊断 OSS 版本串 `dev 4cade417`）；本地离线用 `.cargo/local.toml` 指向同 rev checkout，`cargo check --all-targets --features tooling` / `clippy -D warnings` / `test --lib` 281 passed。
- **普通列表对齐 GPUI R71**：`views/list.rs` 普通列表改双行留白行（`theme::list_row_height()` 44/56/64，标准 56；标题 15 MEDIUM / 进行中 ink、完成 faint+删除线；元信息 12 muted 顺序：逾期徽标 → 标签（≤2 + `+N`，`tag_bg/tag_fg` 同公式）→ 描述/重复/关联 → 项目 → 提醒（Bell/BellRing + HH:mm）→ 截止（Clock + 相对日期）→ 完成度 → 时长）；左 32 勾选槽（未完成描边 = 优先级色）、右 56 槽位「我的一天 / 收藏」（激活或当前行常显，其余行 `hover_group` + `group_opacity` 悬停显现）；行底 hairline、`px list_inset()`、左右与表头/分组头共线；**普通列表不再套 `widgets::card`（纸面即唯一表面）且不渲染列头**；Logbook（已完成）保留 `logbook_task_row` 列式账本 + 列头（行高 `theme::row_height()` 24/32/40 + `list_inset`）。
- **密度/几何**：`ui/tokens.rs` 新增 `LIST_ROW_HEIGHT 56` / `CALENDAR_TASK_ROW_HEIGHT 44`；`theme.rs` 新增 `row_height()`（24/32/40，原 `list_row_height` 语义），`list_row_height()` 改 44/56/64；表格 / 回收站 / 日历改用 `row_height()` / `CALENDAR_TASK_ROW_HEIGHT`；表格默认列宽对齐 GPUI R71 **120/140/120/120/52**（行加 `clip_x` 收口 900 最小窗溢出）；看板列宽 **288**；字体回退链补齐 GPUI `FALLBACK` / `MONO_FALLBACK`（SF Pro/Inter/PingFang SC/HarmonyOS Sans SC/Noto Sans SC/Yu Gothic UI/Meiryo 等）；新增 TIMER 图标。
- **按钮/分段**：主按钮 / ghost 按钮 / 空态 CTA 改 Arke 8 圆角、实心强调色（hover/press `mix(accent, on_accent, .08/.14)`）、14 MEDIUM、图标 14；页工具行视图切换改 Arke 分段（32 轨道 / 2 内距 / 2 gap / 8 圆角无边框 / 暗底 `background` 亮底 `ink 6%`、28 高纯图标选项 32 宽、选中片 6 圆角 + `thumb_shadow`、选中 ink / 未选 muted）。
- **设置页**：去掉卡内 15px `card_header`，改 GPUI `section_card`（卡外 13 muted 说明 + 卡片）与 `group_header` / `group_box`（二级分组「通知历史」「同步账本」）；外观页重排为 GPUI 同序同文案（主题模式 / 字体族 / 字号 / 字重 / 界面密度 / 减弱动态效果 + 卡脚注「设置文件：…」），数据目录 / 开机自启迁入「数据」分区并移除侧栏折叠 / 本地优先旧行；搜索目录与 `setting_meta` 同步；`settings_row_group` key 带行数（避免 Rune 键控复用残留旧行导致筛选后行位置错乱）。

### NSH（`apps/desktop-nsh`）

- **设置页标题**：`SettingsTitle` 改 GPUI `page_title` 口径 **24px / 600 / 行高 38 / 下距 8**（原 15px 卡内标题）。
- **列表双行对齐**：`app/ui.tsx` TaskRow 改 GPUI 双行 56 高（`h-[56px]` / `px-[16px]` / 8 gap / 发丝分隔线）：左 32 勾选槽、中「标题 15 MEDIUM + 元信息 12 muted」（逾期徽标、标签 ≤2、描述 tooltip、重复、关联、项目、提醒 HH:mm、截止、完成度、时长）、右 56 槽位「我的一天 / 收藏」（悬停/激活显现，`setMyDay` / `toggleFavorite`）；移除宽窗固定列与列表列头（原 34 高表头）；`List estimatedItemSize` 与滚动/可见行计算 30 → **56**；`icons.ts` 补 `Sun` 图标。
- **测试适配**：无头用例视图高度 832 → **1400**（56 高双行列表下 List 挂载窗口覆盖共享库累计数据；虚拟化/拖拽仍单独断言）；拖拽排序落点由文字高度改为行高 70% 下半区（标题在双行行上半部，旧 0.85×文字高会落进上半区判成前置）。

### 门禁

- `rune-style-audit.mjs`：密度检查改为「表格行高 24/32/40 + 双行列表行高 44/56/64」双断言（129/129）；
- `nsh-style-audit.mjs`：列表检查改为双行 56 / 行尾 56 槽位 / 我的一天·收藏 / 设置标题 24 / 行高 38（76/76）；
- `cross-shell-geometry` / `rune-parity` / `nsh-parity` / `ui-entry-parity` 保持全绿。


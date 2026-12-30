# Rune / NSH 全量复刻 GPUI 计划与对照台账（2026-12-30 起）

> 本文件是「Rune + NSH 在样式/布局/UI/动效/性能/菜单/图标/展示效果上与 `apps/desktop-gpui` 1:1」的
> 唯一施工计划与状态台账。视觉与交互真值只取 GPUI；两壳用各自最新上游能力原生复刻，不复刻业务逻辑、
> 不引入共享渲染库。历史对齐记录见 [`docs/72`](72_rune-nsh-gpui-parity-2026-12-29.md) 与
> [`docs/74`](74_rune-1000x-upgrade.md)。

## 一、基线（W0）

| 项 | 值 | 锁定位置 |
| --- | --- | --- |
| GPUI 视觉真值 | `127a20cfdaacb479f8ac862a500d075a3e1e6ba6`（2026-12-30，含 R72；相对 `fd05882a` 仅多密钥包/升级会话缓存无 UI 变更） | `perf-metrics/three-shell-baseline.json#gpui`；11 个参考源文件 Git blob sha256 + 已提交 `src` 无漂移 |
| Rune / Rune Kit | dev `6346b81f25e4edb0dd250752346fdb8bce78de80`（2026-12-30 12:19 +1100 拉取，`refs/heads/dev`） | `apps/desktop-rune/Cargo.toml` 五处 rev；`src/views/settings.rs` 关于/OSS 串 `dev 6346b81f` |
| Rune 工具链 | Rust `1.99.1` | `apps/desktop-rune/rust-toolchain.toml` |
| NSH | `nsh 0.11.1 (152dd30 nightly 2026-12-29)`（`nsh upgrade nightly` 升级） | `apps/desktop-nsh/app/about.ts` |
| NSH 核心 | `nsh-core = "=0.11.1"` | `apps/desktop-nsh/ext/orbit-native/Cargo.toml` |
| NSH 工具链 | Rust `1.99.1` | `apps/desktop-nsh/rust-toolchain.toml` |
| 当前门禁 | `node perf-metrics/three-shell-parity.mjs` → `THREE_SHELL_PARITY_OK（25/25）`；`--self-test` 6/6 | 新增，W0 |

信息架构以 GPUI 当前源码为准：**设置 13 分区 + 独立关于页 4 标签**（[`views/settings.rs`](../apps/desktop-gpui/src/views/settings.rs)
`SettingsSection::ALL`、[`app.rs`](../apps/desktop-gpui/src/app.rs) `AboutTab`）。`docs/72` 的“14 分区”为旧记录，不再采用。
`docs/72 §八` 的 Rune 上游 `4cade4172` / NSH `5bed94a` 已被本轮基线取代。

### 状态图例

- `✅` 已有当前基线的截图/几何/交互或静态门禁证据，可关闭；
- `◐` token/外层结构已对齐，但内部结构、状态或动效未逐项验证；
- `☐` 尚未按 GPUI 逐项复刻；
- `⚠` 已知缺口（仍须修，不属于宿主例外）。

## 二、验收口径

1. **视觉**：应用自绘区域（含自绘标题栏、纸面、详情与全部弹层）的尺寸、位置、间距、圆角、色/透明度、
   描边、阴影、字体族/回退链/字重/字号/行高、图标路径/尺寸/描边、截断换行、滚动条、焦点环与 GPUI 一致；
   结构几何 0px 偏差。仅系统窗口外阴影、原生文件选择器/系统通知外观可作宿主差异；文字抗锯齿差异须落在
   GPUI 自身复拍噪声带内，且差异图证明无布局/颜色/图标偏移。不得靠放宽阈值掩盖差异。
2. **场景矩阵**：明暗；900×600 / 1280×832 / 1920×1080；100% / 125% / 150% DPI；字号档 0/2/4；三档密度；
   减少动效；普通/空/加载/错误/选中/多选/悬停/按下/键盘焦点/拖拽/长文本/大数据。
3. **交互**：所有菜单、弹层、按钮、快捷键、Tab 顺序、焦点归还、Esc、点外关闭、子菜单、日期/时间选择、
   拖拽阈值、滚动惯性、输入法、剪贴板与错误态一致；菜单逐项核对动作、顺序、分隔、图标、快捷键、勾选与
   禁用条件。
4. **性能**：同机同夹具同窗口对照 GPUI：冷/暖启动、工作集、空闲 CPU、20k/50k/100k、切换/搜索/筛选、
   交互/render/present p95、滚动帧耗时；默认红线是不慢于 GPUI 同场景基线（含预注册噪声带）且满足 60fps；
   既有阈值不得放宽，宿主边界单列实测与归因。
5. **最新技术**：阶段开工与终验前检查最新 Rune/Rune Kit dev HEAD 与 NSH nightly，全部锁定；
   用最新原生渲染/布局/动效/无障碍能力，不保留旧路径作为默认，不用旧版/降级替代。
6. **范围边界**：不改 `orbit-core` 业务与数据模型；不改 Tauri/移动；不引入 WebView/嵌入式 GPUI；
   NSH 只用 nsh 原生元素 + `nsh/base`；不升版本、不发版、不推送/tag。UI 验收只用测试数据目录。

## 三、阶段进度

| 阶段 | 状态 | 交付摘要 |
| --- | --- | --- |
| W0 基线与对照门禁 | ✅ 完成 | 两壳上游已追新并锁版；`three-shell-parity` 基线门禁 25/25 + 自检 6/6；`three-shell-visual-parity` 21 项通过 + 自检 4/4；三壳 8 场景基线截图 + Rune 布局树；Rune 294 单测 / NSH 164 测试通过 |
| W1 基础原语与壳层 | ✅ 完成 | 壳层/侧栏/标题栏/外观设置/关于页结构已完成本轮切片（详见 §七 W1）；残余「未分组」虚拟项与减少动效全局 CSS 覆写分别并入 W2/W6 |
| W2 待办核心视图 A | ✅ 本轮完成 | 回收站/今日条/页工具行/Logbook/详情单行头与分区顺序/NSH 未分组虚拟项/Rune 字体族下拉均对齐 GPUI（2026-12-30～12-31，详见 §七） |
| W3 待办核心视图 B | 🟡 部分完成 | 看板列 248/卡片/四象限格、统计页 vitals 卡·热力格·分布卡已完成对齐；日历五档与回顾/分诊仅既有功能面，内部逐像素未排入本轮 |
| W4 全局层、菜单与弹层 | 🟡 部分完成 | 菜单/Dialog 几何 8/12 圆角、右键分组、Rune 搜索/命令面板入场、NSH 搜索 2.0/命令面板 2.0 顶置浮层已完成；新建/日期/标签管理弹层与全表面右键未逐项核对 |
| W5 设置、关于与系统 UI | 🟡 部分完成 | 13 分区 + 跨分区搜索（双壳）/关于四标签与内容/外观与数据细节/快捷键列序/测试数据 3s 冷静期已完成；数据·备份·安全确认细项仍待清 |
| W6 动效、交互与无障碍收口 | 🟡 部分完成 | NSH kit 原语接应用内减少动效覆写（transition-none/Dialog none/Spinner 冻结），Rune 既有全局 reduced_motion；逐帧 motion 时间线与页面级内联 transition 未全量覆盖 |
| W7 性能、最终追新与终验 | 🟡 本轮终验完成 | Rune 297 测试 / clippy / fmt 0；NSH 167 测试全绿 + check 0；style 150/150、90/90 与几何/入口/跨壳/无界门禁绿；同机同夹具性能表未重跑，three-shell-parity 24/25（并发 GPUI 提交漂移）见 §八 |

每个切片 **Rune 先对齐 → NSH 同片对齐 → 对照门禁通过** 才关闭；动效与性能随切片接入，不在末尾补。

## 四、逐项台账

### 4.1 壳层

| 项 | GPUI 真值 | Rune | NSH | 状态 / 下一步 |
| --- | --- | --- | --- | --- |
| 亮暗色板 / Arke token / 字号档 / 密度 | `skin.rs`、`theme.rs`、`ui/tokens.rs` | `src/theme.rs`、`src/ui/tokens.rs` | `themes/orbit.json`、`app/theme.ts`、`app/layout.ts` | ◐ 常量与色板由 `cross-shell-geometry` 锁；高对比/密度切换交互待截图验证 |
| 标题栏 48 / 品牌 248 / 搜索 30% clamp 280–480 / 3 窗控 | `app/chrome.rs` | `src/app.rs` | `App.tsx`、`app/ui.tsx` | ◐ 基础已对齐；NSH 搜索聚焦/填充态与标题栏拖动待核 |
| 窗控第 4 钮（置顶） | `window_pin.rs` + caption | 已有 | W1 已补（`Window.set level` + `orbit_window_pinned`；测试覆盖） | 🟡 交互/图标待截图对照 |
| 标题栏动作组（云同步/刷新/主题）与品牌图 | `app/chrome.rs` | 已有（云/刷新/主题） | W1 已补刷新钮/主题图标/`Image` 品牌图；仍有侧栏钮、搜索 Ctrl+F 键帽待对齐 | 🟡 |
| 侧栏 248/52、项目树、rail、调宽 180–420 | `app/sidebar.rs` | `src/app.rs` | `app/ui.tsx` | ◐ 基本几何已对齐；项目树/rail 全状态与滚动条待截图 |
| 纸面 gap 4 / r8 / 1px stroke / 轻投影 | `app.rs` | `src/app.rs` | `App.tsx` | ◐ 需逐状态截图（窄窗/暗色） |
| 详情栏 348、22% 默认、280–640、<620 覆盖 | `app/detail_pane.rs` | `src/app.rs`、`views/detail.rs` | `app/detail.tsx` | ◐ 宽度函数已对齐；内部字段排版见 4.4 |
| 自绘滚动条 / 惯性 / 焦点环 / Tooltip 宿主 | `ui/{scrollbar,smooth_scroll,tooltip}.rs` | `src/ui/widgets.rs` | `app/kit.tsx` | ☐ W1 原语统一后逐页验证 |
| 旧主题预设 / 自定义强调色入口清理 | GPUI 已移除 | 保留 no-op / legacy 数据 | `themeTokens` 恒 undefined | ◐ W1/W5 清可见入口并锁测试 |

### 4.2 顶层页面

| GPUI 页面 | GPUI 源 | Rune | NSH | 状态 |
| --- | --- | --- | --- | --- |
| Todo | `app/todo_page.rs` 等 | `src/app.rs` + `views/*` | `App.tsx` + `app/*` | ◐ 外部/列表已部分对齐，内部视图见 4.3 |
| Stats | `views/stats.rs` | `views/stats.rs` | `app/stats.tsx` | ✅ 双壳对齐：5 张 128 高 vitals 卡 + 连续完成条、11px 热力格/月份标签/图例、项目·优先级·星期分布（W3 片二，2026-12-31） |
| Trash | `app/trash_view.rs`、`app.rs` | `views/trash.rs` | `app/views.tsx` TrashView | ✅ 双壳对齐：44 固定行、勾选+Shift 区间、批量恢复/彻底删除、刷新、保留期/过期文案、空态与页头（2026-12-30 W2 片一） |
| Settings | `views/settings.rs`、`ui/settings.rs` | `views/settings.rs`、`ui/settings.rs` | `app/settings.tsx`、`app/settings_advanced.tsx` | ◐ W5；13 分区顺序、跨分区搜索、外观/快捷键/测试数据细节已对齐；数据/备份/安全细项待续 |
| About | `app/about_view.rs`（4 标签） | `views/settings.rs`（4 标签） | `app/about_view.tsx`（4 标签 + 208 左导航） | ✅ W5 已完成 4 标签 + 208 左导航、应用信息品牌头与许可/组件交互 |

### 4.3 Todo 视图

| 视图 | GPUI 源 | Rune | NSH | 状态 |
| --- | --- | --- | --- | --- |
| 列表 + TodayStrip + 分组头 | `app/todo_page.rs`、`app/task_row.rs` | `views/list.rs` | `app/ui.tsx` TaskRow | ◐ 双行 56 已对齐；分组头/今日条/全状态待截图 |
| 悬浮快速添加 + NLP chips | `app/todo_page.rs` | `src/app.rs`、`quick_input.rs` | `app/actions.tsx`、`app/nlp.ts` | ◐ 功能已对齐；结构/动效待核 |
| 表格 5 列 + 尾部 160 | `views/table.rs` | `views/table.rs` | `app/views.tsx`（表格） | ◐ 列宽/行高基础；完整状态 W2 |
| 看板 | `app/kanban_view.rs`、`views/kanban.rs` | `views/board.rs` | `app/more_views.tsx` | ◐ 列宽 248/透明列/卡片 8 圆角与列头已对齐（W3 片一）；拖拽/空列等状态待截图核对 |
| 四象限 | `app/matrix_view.rs`、`views/matrix.rs` | `views/matrix.rs` | `app/more_views.tsx` | ◐ 8 圆角/顶带/18 徽标/等高分栏已对齐（W3 片一）；状态待截图核对 |
| 日历五档（月/周/时间线/年/议程） | `app/calendar_view.rs` | `views/calendar.rs` | `app/calendar.tsx` | ☐ W3 |
| Logbook | `app/todo_page.rs` / `cards.rs` | `views/list.rs` | `app/views.tsx` | ◐ W2 |
| 项目 / 标签 / 保存筛选器管理 | `views/{saved_filter,label_manager}.rs`、`app/sidebar.rs` | `src/app.rs`、`views/settings.rs` | `app/settings.tsx`、`app/saved_filter_dialog.tsx` | ☐ W3/W4；NSH 标签管理层级需改独立弹层 |
| 项目回顾 / 周回顾 / 规划今天 / 分诊 | `views/{review,weekly_review,plan_day,triage}.rs` | `views/review.rs`、`views/dialogs.rs` | `app/actions.tsx`、`app/plan_day.ts` | ☐ W3 |

### 4.4 弹层、辅助页与菜单

| 项 | GPUI 源 | 状态 / 下一步 |
| --- | --- | --- |
| 全局搜索 2.0 / 命令面板 2.0 | `views/{search,command_palette}.rs` | ◐ Rune 已有分类/高亮/最近搜索/最近命令与入场动效；内部分类滑块像素待截图 | NSH 搜索 2.0/命令面板 2.0 已顶置浮层对齐（W4 片二） |
| 新建抽屉 / 日期时间 / 重复规则 / Markdown / 评论 / 附件 | `views/{create,date_picker,repeat_editor,markdown}.rs` | ☐ W4 |
| 标签管理 / 保存筛选器 / 项目回顾 / 周回顾 / 规划日 / 分诊 | `views/*.rs` | ☐ W4；NSH 标签管理当前在设置「待办」 |
| 确认 / 输入 / 项目编辑 / 设置全窗模态 / 同步恢复 / 退出遮罩 | `app/overlays.rs`、`ui/{scrim,presence}.rs` | ☐ W4/W5 |
| Toast / 撤销条 / Tooltip | `ui/{toast,tooltip}.rs` | ☐ W4 |
| 统一菜单宿主与全表面右键/左键菜单（列表/看板/日历/项目树/标签/回收站/附件/评论/表格） | `app/menus.rs`、`ui/menu.rs` | ☐ W1 建原语，W4 逐表面按 GPUI 条目核对 |
| 动效原语与减少动效 | `ui/motion.rs`、`scrim/presence/flip/icon_motion` | ◐ Rune 已有全局 reduced_motion 与部分弹簧/方向；NSH kit 原语已接 appReduceMotion（W6 片一），页面级内联 transition 未全覆盖 |

### 4.5 设置 13 分区（GPUI `SettingsSection::ALL`）

| # | 分区 | Rune | NSH | 状态 |
| --- | --- | --- | --- | --- |
| 1 | 外观 | `views/settings.rs` | `app/settings.tsx` | 🟡 NSH 已补字体家族/密度/减少动效三行（字体族继承与列表密度已运行测试）；Rune 字体族仍是输入+应用（GPUI 下拉），NSH 减少动效仅落盘待 W6 全局 CSS 覆写 |
| 2 | 数据 | 同上 | 同上 | ◐ |
| 3 | 待办 | 同上 | 同上 | ◐ NSH 标签新建入口已补，独立弹层待 W4 |
| 4 | 日历 | 同上 | 同上 | ◐ |
| 5 | 安全 | 同上 | 同上 | ☐ 危险确认/密码弹层统一 |
| 6 | 同步 | 同上 | 同上 | ☐ 同步表单/恢复/账本状态 |
| 7 | 备份 | 同上 | 同上 | ☐ |
| 8 | 快捷键 | 同上 | 同上 | ☐ |
| 9 | 模板 | 同上 | 同上 | ☐ |
| 10 | 冲突记录 | 同上 | 同上 | ☐ |
| 11 | 通知 | 同上 | 同上 | ☐ |
| 12 | 诊断 | 同上 | 同上 | ◐ NSH 运行时信息已有，层级待核 |
| 13 | 测试数据 | 同上 | 同上 | ◐ DEV 步骤/确认已在；状态一致待核 |

另：NSH **无跨分区设置搜索**（Rune/GPUI 已有）→ W5。`SettingsTitle` 24/600/38 已对齐（`app/kit.tsx`）。

### 4.6 关于页

| 项 | GPUI | Rune | NSH | 状态 |
| --- | --- | --- | --- | --- |
| 独立页 208 左导航 + max 1000 + H1 24 | `app/about_view.rs` | 4 页签分段 + 关于卡 | W1 已改 208 左导航 | 🟡 Rune 仍为分段页签，W5 统一左导航 |
| 4 标签：应用信息/更新日志/开源许可/开源组件 | 4 | 4（`const TABS`） | W1 已补 4 标签（`TABS` + 左导航） | 🟡 内容细项 W5 |
| 更新日志折叠行 + 分类计数 | 已有 | 已有 | 已有（`about_view.tsx` 折叠） | ◐ 结构是否一致待截图 |
| 版本/通道/检查更新/链接 | 已有 | 已有 | 已有 | ◐ W5 截图核对 |

### 4.7 图标 / 动效 / 性能

- **图标**：GPUI = Lucide SVG（`gpui_kit::assets::AllAssets`）+ 16×16/1.3 描边窗控；Rune = `src/ui/icons.rs` 静态子集；
  NSH = `app/icons.ts` Canvas Path2D。☐ W0/W1 提取 GPUI 实际引用清单为契约，统一 path/尺寸/描边并加清单门禁。
- **动效**：GPUI `ui/motion.rs` 为唯一源（时长/曲线/弹簧/焦点环/阴影）。Rune 已有 `theme.rs` 部分弹簧/方向转场；
  NSH 无统一时间线。☐ W1 建原语，W6 逐帧采样收口。
- **性能**：GPUI 记分板/探针（`gpui-scorecard`、`present-probe`、`perf-probe`）；Rune（`rune-scorecard`、`perf_interact`、
  `perf_probe.py`、`present_probe.py`）；NSH（`perf-probe*.mjs`）。☐ W7 统一夹具与同表对照；
  W0 先补两壳截图/几何采集。

### 4.8 已登记宿主边界（非豁免 UI 差异）

- 非 Windows 真机（macOS/Linux 托盘/keyring/IME/UIA）、真实签名升级、系统原生文件选择器/通知外观、窗口外阴影。
- 其余差异（含 NSH 置顶缺失、关于页结构、设置搜索、标签管理层级）均为待修项，不得写成平台边界。

## 五、关键文件

- GPUI 真值：`apps/desktop-gpui/src/{skin,theme}.rs`、`ui/{tokens,motion,widgets,scrollbar,settings}.rs`、
  `app/{chrome,sidebar,overlays,menus,todo_page,task_row,kanban_view,matrix_view,calendar_view,detail_pane,about_view}.rs`、
  `views/*.rs`、`assets.rs`。
- Rune：`apps/desktop-rune/src/{app,theme,state,service}.rs`、`src/ui/{tokens,widgets,icons,settings}.rs`、`src/views/*.rs`、
  `Cargo.toml`、`rust-toolchain.toml`、`scripts/{perf_probe,present_probe}.py`、`examples/{scorecard,perf_interact}.rs`。
- NSH：`apps/desktop-nsh/App.tsx`、`app/{kit,ui,store,layout,theme,icons,settings,settings_advanced,about_view,views,calendar,detail,dialogs,actions,more_views}.tsx|ts`、
  `themes/orbit.json`、`scripts/gen-theme.mjs`、`nsh.json`、`ext/orbit-native/Cargo.toml`。
- 对照门禁：`perf-metrics/{three-shell-parity,cross-shell-geometry,gpui-style-audit,rune-style-audit,nsh-style-audit,ui-entry-parity,rune-parity,nsh-parity}.mjs`；
  新增 `perf-metrics/three-shell-baseline.json`。

## 六、验证命令

```bash
# 三壳基线（W0 新增）
node perf-metrics/three-shell-parity.mjs --self-test
node perf-metrics/three-shell-parity.mjs
node perf-metrics/three-shell-visual-parity.mjs --self-test
node perf-metrics/three-shell-visual-parity.mjs

# 三壳 1280×832 基础场景截图（写入 gitignore 的 docs/screenshots/parity/；测试夹具）
# GPUI（apps/desktop-gpui 下）：powershell -ExecutionPolicy Bypass -File scripts/capture-parity-scenes.ps1
# Rune（apps/desktop-rune 下）：powershell -ExecutionPolicy Bypass -File scripts/capture-screens.ps1
# NSH（apps/desktop-nsh 下）：powershell -ExecutionPolicy Bypass -File scripts/capture-screens.ps1

# Rune
cd apps/desktop-rune
cargo check --all-targets --features tooling
cargo clippy --all-targets --features tooling -- -D warnings
cargo test --lib -- --test-threads=1
cargo fmt -- --check

# NSH（必须应用目录执行）
cd apps/desktop-nsh
nsh check . --format json
node scripts/test.mjs
node scripts/perf-probe.mjs

# 现有门禁
node perf-metrics/cross-shell-geometry.mjs
node perf-metrics/gpui-style-audit.mjs
node perf-metrics/rune-style-audit.mjs
node perf-metrics/nsh-style-audit.mjs
node perf-metrics/ui-entry-parity.mjs
node perf-metrics/rune-parity.mjs
node perf-metrics/nsh-parity.mjs
node perf-metrics/gpui-scorecard.mjs --gate
node perf-metrics/rune-scorecard.mjs --gate
node perf-metrics/audit-unbounded.mjs --gate
```

## 七、施工记录

### W0（2026-12-30，完成）

- **上游追新**：
  - Rune / Rune Kit `4cade417` → **`6346b81f`**（五处 Cargo rev、关于/OSS 版本串、`.cargo/local.toml` 本地补丁路径）；
    `cargo check --all-targets --features tooling` 0；`cargo clippy --all-targets --features tooling -- -D warnings` 0（仅 `orbit-core` 既有 deprecated 警告）；
    `cargo test --lib -- --test-threads=1` **294 passed / 0 failed**（22.37s）。上游库自身有 unused/dead_code 警告（非本壳代码，未改上游）。
  - NSH `5bed94a` → **`152dd30`（nightly 2026-12-29）**（`nsh upgrade nightly`，0.11.1）；`app/about.ts` 版本串更新；
    `nsh check` ok；`node scripts/test.mjs` **164/164**（8m34s，需 `TEMP/TMP`+`OPENSSL_DIR` 复用 GPUI 预构建 OpenSSL，否则 MSYS perl 配置失败）。
- **契约校准**：GPUI 当前设置 13 分区 + 独立关于 4 标签；`three-shell-parity` 锁 GPUI 11 个参考源文件 Git blob 哈希 +
  已提交 `src` 相对基线无漂移（并发未提交 WIP 不触发误报；主线已前进到 `127a20cf` 的密钥包会话缓存提交，无 UI 变更，基线随之重定）、Rune 五处 rev/工具链/版本串、NSH 版本/nsh-core/工具链、三壳设置分区顺序、
  GPUI/Rune 关于页签。结果 **25/25**，自检 **6/6**。
- **三壳截图/几何基线**：
  - 共享场景清单 `perf-metrics/three-shell-scenes.json` 8 场景（明暗列表、看板、日历、设置外观、关于、统计、回收站）。
  - 新增采集脚本：GPUI `scripts/capture-parity-scenes.ps1`、Rune `scripts/capture-screens.ps1`（`--snap --tree --script`，每场景独立数据目录 + 固定主题）、
    NSH `scripts/capture-screens.ps1`（UIA 点击 + 前台屏幕拷贝，规避 Mica 上 PrintWindow 长阻塞）。
  - 产物落 `docs/screenshots/parity/{gpui,rune,nsh}/`（gitignore）：GPUI 8×2264×1468、Rune 8×2560×1664、
    NSH 5×2264×1470；Rune 另出 8 份 `*.tree.json` 布局树。
  - `three-shell-visual-parity`：Rune 布局树锚点校验（标题栏 48 / 搜索 384×32 / 侧栏 248×784 / 置顶钮 32×32）
    + GPUI/NSH 产物校验，**21 项通过 / 0 失败**，自检 **4/4**（1px/2px/缺锚点均被拦）。
  - GPUI 同场景重拍像素级一致（100% 像素差为 0；PNG 字节哈希因编码/元数据不同），W0 静态场景噪声带取 0。
- **现场发现的差距（已回填台账）**：
  - NSH 默认/列表页结构：视图标题区重复（页面头 + 卡头两套「今天/最近7天」）、无 GPUI 页工具行（新建/模板/视图分段）、
    侧栏快捷视图顺序与图标不同（缺「回顾」「未分组」，收件箱归位不同）、空态与底部快速添加不同；默认快捷视图为今天/最近7天而 GPUI 默认全部任务。
  - NSH 外观设置缺字体族下拉/密度/减少动效；关于页无 4 标签左导航（单页堆叠）。
  - Rune 设置外观：字体族是输入+应用而非 GPUI 下拉、页首多一行说明；标题栏动作组与 GPUI 接近。
  - Rune/NSH 的截图像素比例不同（Rune `--snap` 2.0×；GPUI 2264×1468；NSH 2264×1470）→ 后续像素对照需先按逻辑尺寸归一。

### W1（2026-12-30，主体完成）

- **默认视图对齐 GPUI**：Rune `quick: QuickView::Today` 与 NSH `view="today"` 均改为默认「全部任务」（GPUI 默认 `QuickView::All`）。
- **NSH 置顶钮**：`app/store.ts` 新增 `windowPinned`/`setWindowPinned`（`Window.get("main")?.set({ level: "aboveDock" | "normal" })`，
  持久化 `orbit_window_pinned`，启动 `loadPreferences` 恢复）；`app/ui.tsx` 标题栏 4 钮顺序 pin/min/max/close，
  `app/icons.ts` 补 Pin；宽 142（4×32+3×2+右 8）、组 x=1138；`App.test.tsx` 断言同步并覆盖切换后无障碍名「取消窗口置顶」。
- **NSH 标题栏补齐**：品牌图改 `Image`（`assets/icon.png`，对齐 GPUI 使用真实应用图标）、主题钮图标随模式
  Monitor/Sun/Moon（原 Palette）、补刷新钮（`refreshData`）；侧栏折叠钮从标题栏移到侧栏「视图」分组头（GPUI chrome 口径），
  折叠轨补「展开侧栏」按钮；`kit.tsx` SearchBar 补 `Ctrl+F` 键帽并接入标题栏搜索。
- **NSH 侧栏**：快捷视图顺序/标签对齐 GPUI（我的一天/全部任务/未完成/已完成/今天/计划内/近7天/收藏/回顾；补「回顾」入口），
  分区改「视图 → 筛选器 → 项目」；筛选器分组常驻 + 添加按钮；项目行由色点改 folder 图标、选中改中性纸面底+描边
  （原蓝底白字）、筛选器行同口径。**剩余**：「未分组」虚拟项目项（需 store 增加 ungrouped 视图过滤）。
- **NSH 外观设置**：`AppearanceSection` 重排为 GPUI 同序文案（字体家族/字号/字重/界面密度/减弱动态效果）；
  `fontFamily`/`density`/`reduceMotionPref` 信号 + 持久化 + 共享偏好镜像 `font_family`；`ThemeScope` 注入字体族（容器继承），
  默认值 `ThemeScope` 用运行时验证 `spanStyle.fontFamily=Inter`；字号标签对齐 GPUI「很小/小/标准/大/很大」；
  密度联动列表行高 44/56/64 与虚拟列表估计高度。**剩余**：减少动效三态已落盘/暴露 `appReduceMotion`，但既有 CSS `motion-reduce:`
  仍只跟系统媒体查询，全局覆写并入 W6 统一动效引擎；表格/日历密度档并入 W2/W3。
- **NSH 关于页**：改为 208 左导航 + 4 标签（应用信息/更新日志/开源许可/开源组件），默认应用信息；更新日志标签保留折叠版本行与
  「展开 vX 更新日志」无障碍名；`App.test.tsx` 更新为点击「更新日志」标签后断言折叠；补 `MIT` 文本断言。
- **单测**：新增「applies appearance font family and list density from settings」覆盖字体族/密度持久化与 `spanStyle` 继承；
  NSH 全套 **165 tests**；Rune `cargo test --lib` **295 passed / 0 failed**。
- **W2 首片（NSH 表格）**：`store.ts` 新增 `tableRowHeight()`/`tableRowHeightClass()`（密度 24/32/40，默认 32），
  `more_views.tsx` 表格行改随密度、表头 34→30、`List.estimatedItemSize` 同步；定向表格排序用例通过。
- **W2 片一（回收站，Rune + NSH）**：
  - **Rune**：`views/trash.rs` 重写为 GPUI `app/trash_view.rs` 结构——页内 12 留白 + 卡片、页头 40（Trash 图标 16 danger / 标题 14 semibold / 计数胶囊 / 保留期摘要 / 刷新 / 清理已过期 / 清空回收站）、批量条（已选 N 项 + 恢复选中/彻底删除/取消）、固定 44 行（24 勾选槽 + 标题 14 muted + 150 宽保留期 11px + 恢复/彻底删除 28 高）、空态 GPUI 文案；`State` 新增 `trash_selected`/`trash_anchor`、`toggle_trash_selected(_shift)`、`restore_trash_selected`、`purge_trash_selected`、`refresh_trash`，`ask_trash_restore/purge` 走确认弹层，`ask_trash_purge_expired` 无过期项时只提示不弹确认；`logic::trash_expires_label` 对齐 GPUI（`—`/`删除于`/`N 天后`/`即将`）；`ui/widgets.rs` 新增 `ActionKind` + `action_button_sized`（Primary/Secondary/Ghost/Danger/DangerGhost），`empty_state` 改 GPUI 口径（32 faint 图标/15 medium muted/12 faint/py48）；`icons::TRASH` 新增。
  - **NSH**：`views.tsx` TrashView 重排为同结构（页头 40 / 批量条 / 44 行 / 空态），`store.ts` 新增 `refreshTrash`/`restoreTasks`/`purgeTasks`（批量 5s 撤销窗）；`kit.tsx` Button 增 `danger-ghost` 档与 `row` 28 高尺寸、Icon 增 `xl`(32)；`icons.ts` 补 `Trash`；`trash.ts` 补 `trashRetentionSummary` 并把缺失删除时间改 `—`；保留原有单条恢复/彻底删除/清空两段确认 Dialog 与 `trash-*` testID。
  - **验证**：Rune `cargo test --lib` **297 passed / 0 failed**（新增回收站多选/批量/文案 2 例）；`cargo clippy --all-targets --features tooling -- -D warnings` 0；`cargo fmt -- --check` 0；`rune-style-audit` **141/141**；NSH `nsh check` ok（0 error/0 warning）；`nsh test --filter trash` **3/3**；`nsh-style-audit` 77/77；`three-shell-parity` 25/25、`cross-shell-geometry`、`ui-entry-parity`、`rune-parity`、`nsh-parity`、`audit-unbounded` 全绿。
- **W2 片二（今日条 + 页工具行 + Rune Logbook）**：
  - **Rune**：`today_strip` 改 GPUI Callout（mx8 my6 min_h32 px12 py6 gap10 radius8 accent_soft、INFO 16 accent、14 图标 + 分段文案、1×12 accent 20% 分隔、64×22 容量输入）；列表页移入 `list_card` 首子项，其余视图仍页级；`selection_heading` 改 18px 视图/筛选图标（快捷视图八色/项目色/未分组 muted）+ 15 semibold 标题 + 条件已完成数 + Logbook「筛选自 X 条」+ 搜索/筛选胶囊（点按清筛选，`clear_list_filters`）；Logbook 过滤条固定 40 高（分段 + 32 高项目钮含 chevron/激活强调 + 24 清除 + 28 重置 + 「活跃 N 天 · 最近完成 X」）；列头改 任务/标签 164/优先级 92/项目 118/完成 64/行尾 48；日头改 34 高 accent_soft/accent 胶囊；行改 34 元信息槽（提醒/重复/关联/描述汇总 tooltip）+ 14 标题 + 独立标签列（`Palette::tag_bg/tag_fg`、最多 2 枚 + +N/—）+ 完成时刻列（HH:mm + 完成/原截止 tooltip）+ 行尾「恢复为待办 + 更多」（`open_task_menu_keyed` 锚定 `more-{id}`）；`empty_state` 与 `widgets::pill` 补 GPUI 口径；新增 `WRAP/LIST_CHECKS/ARCHIVE_RESTORE` 图标。
  - **NSH**：`ViewHeader` 收编排序/过滤/批量工具（`ListToolbarControls`，保留 `列表过滤`/`按任务标题排序` 等无障碍名）与完成进度线；`TaskList` 去掉重复 40px 卡头与 26 圆角内卡（直接铺纸面、12 内距），`TodayStrip` 由 App 移入列表卡首项并改 GPUI Callout（8/6 外边距、min-h32、accent_soft、INFO 16、分段/分隔/64×22 容量输入 `TextField size=inline`）；空态改 32px faint 图标/15 medium muted/12 faint + 默认「暂无任务」给主按钮「新建任务」、搜索空态「没有符合条件的任务」；分组头改 chevron-down + 7px 点 + 12 semibold + 11 faint；逾期头改 danger 8% 底 + TriangleAlert + 12 semibold + 24 高顺延；普通行选中 `bg-accent`/悬停 `bg-muted` + 批量态左缘 4px 优先级条 + 标签用 `tagBg/tagFg` 混色 + 元信息图标换 GPUI 同源（Wrap/Repeat/Bell·BellRing/ListChecks/Timer）+ 我的一天/收藏动态无障碍名；`format.ts` 新增 `tagBg/tagFg`；`icons.ts` 补 BellRing/Repeat/Wrap/ListChecks/Timer/TriangleAlert/ArrowUpDown/ArchiveRestore。
  - **验证**：Rune `cargo test --lib` **297 passed / 0 failed**（Logbook 测试改用 `more-1`；修一处月视图测试跨月日期敏感）；`cargo clippy --all-targets --features tooling -- -D warnings` 0；`cargo fmt -- --check` 0；`rune-style-audit` **142/142**；NSH `nsh check` 0 error；`nsh test` 定向 8/8（标题栏搜索/虚拟列表/Logbook 分组/批量/今日条/过滤排序/看板批量/日历）；`nsh-style-audit` **78/78**；三壳门禁全绿。
- **W2 片三（NSH Logbook + Rune 列表行细节）**：
  - **NSH**：`store.ts` 新增 `logbookRange`/`logbookProject`/`logbookSummary`/`logbookFiltersActive` 与 `setLogbookRange`/`setLogbookProject`/`resetLogbookFilters`，`visibleTasks` 在 done 视图按完成日范围（全部/7/30/90 天）与项目（全部/未分组/项目）过滤；`ui.tsx` 新增 `LogbookFilterBar`（32 高分段 + 项目下拉 + 清除/重置 + 「活跃 N 天 · 最近完成 X」）、`LogbookColumnHeader`（勾选 26 / 任务 pl34 / 标签 164 / 优先级 92 / 项目 118 / 完成 64 / 48，30 高 layer 底）、`LogbookDayHeader`（34 高、Check ok、今日 accent_soft/accent 胶囊、11px faint 计数 + 分隔线）、`LogbookRow`（26 勾选 + 34 元信息槽（提醒/重复/关联/描述 tooltip）+ 14 划线标题 + 164 标签列（tagBg/tagFg、最多 2 枚 + +N/—）+ 92 优先级 + 118 项目 + 64 完成时刻（HH:mm + 完成/原截止 tooltip）+ 48「恢复为待办 + 更多」）；TaskList 在 done 视图渲染专属过滤/列头/日头/行与空态（筛选空给清除筛选、未筛选给完成历史提示）；列表行 `estimatedItemSize` done 视图 34。
  - **Rune**：普通列表行勾选框改 20px（`widgets::checkbox_sized`，勾 13px；原 18px 保留给表格/回收站/Logbook），多选态左缘 4px 优先级竖条，完成闪底 alpha 0.14→0.20；元信息图标改 GPUI 同源（描述 WRAP、重复 REPEAT、进度 LIST_CHECKS），标签统一 `p.tag_bg/tag_fg`；行尾图标改 SUNRISE、激活色用 `p.my_day/p.favorite`、无障碍名随状态（加入/移出我的一天、收藏/取消收藏）；空态按 GPUI 分支（Logbook 筛选空给清除筛选、Logbook 空/搜索空不给操作、计划内/默认文案、默认主按钮「新建任务」）。
  - **验证**：Rune `cargo test --lib` **297 passed / 0 failed**；`cargo clippy --all-targets --features tooling -- -D warnings` 0；`cargo fmt -- --check` 0；`rune-style-audit` **142/142**；NSH `nsh check` 0 error；`node scripts/test.mjs` 全量 **165/165**（1m45s）；`nsh-style-audit` **79/79**；三壳门禁全绿。
- **W2 片四（NSH 未分组虚拟视图 + Rune 字体族下拉）**：
  - **NSH**：`ViewKey` 新增 `"ungrouped"`，`viewTitle` 返回「未分组」，`visibleTasks` 在未分组视图按 `project_id == null` 过滤（并沿用隐藏已完成规则）；侧栏项目区补「未分组」NavRow（Inbox 图标 + 全库未分组未完成计数），加入持久化恢复白名单；`icons.ts` 补 `Inbox`；新增无头用例「ungrouped virtual view lists only tasks without project」验证项目内任务被排除。
  - **Rune**：外观页「字体族」由 TextInput + 应用/清除改为 GPUI `settings-font-family-select` 口径下拉（`State::open_font_family_menu` 基于 `font-family-select` 锚点 popup：系统默认 + 常见系统字体 + 现有自定义值补齐，选中即应用/落盘/镜像共享键；`set_font_family_value` 公共入口）；单测 `appearance_font_family_applies_clears_and_mirrors_shared` 同步调整。
  - **验证**：Rune `cargo test --lib` **297 passed / 0 failed**；`cargo clippy --all-targets --features tooling -- -D warnings` 0；`cargo fmt -- --check` 0；`rune-style-audit` **143/143**；NSH `nsh check` 0 error；`nsh test --filter "ungrouped virtual view"` **1/1**；`nsh-style-audit` **80/80**；三壳门禁全绿。剩余：NSH 减少动效全局覆写并入 W6（NSH 运行时无 app 级 reduce-motion 覆写 API，需逐原语过渡门控）；详情内部与 W3–W7 继续。
- **W5 片一（NSH 设置跨分区搜索 + Rune 关于页左导航）**：
  - **NSH**：新增 `app/settings_catalog.ts`（按 13 分区整理 120+ 可检索设置项与关键词 + `searchSettings` 多 token 命中）；`SettingsView` 右列改为 flex 容器，内容区顶部固定 `SearchBar`（`搜索设置`，填充态清空钮），输入即跨分区展示分组结果（分区标题 + 32 高命中行，点击切分区并清空查询），空结果显示「没有找到匹配的设置」；新增无头用例「searches settings across sections and jumps to the hit」。
  - **Rune**：`about_page` 重排为 GPUI `app/about_view.rs` 口径——208 宽左导航（`about-nav`，四页签 32 高行、图标 16、选中 `nav_selection` + medium）+ 内容列 max 1000 / px24 / pt24 / pb24 / H1 24 置顶；`about-tabs` 分段行撤除；新增 `SCROLL_TEXT/BOOK_OPEN/CODE` 图标；更新日志变更行补 `min_w(0)+shrink` 保证 900×600 最大字号档不逃逸。
  - **验证**：Rune `cargo test --lib` **297 passed / 0 failed**；`cargo clippy --all-targets --features tooling -- -D warnings` 0；`cargo fmt -- --check` 0；`rune-style-audit` **144/144**；NSH `nsh check` 0 error；`nsh test --filter "searches settings"` 1/1；`nsh-style-audit` **81/81**；三壳门禁全绿。剩余设置内容条目/关于内容细项（应用信息品牌头、许可/组件交互、NSH 各分区行）并入后续 W5 片。
- **W5 片二（NSH 关于页内容对齐）**：
  - **NSH**：`nsh.json` 增 `capabilities.openUrl`；`app/about.ts` 补 `LICENSE_ROWS`（10 项）与 `formatChangelogCategory`；`about_view.tsx` 应用信息重排为 GPUI 口径——64px 品牌图标 + 「循迹」+ 定位/版本行 + LICENSE/源码仓库/开源许可链接，信息卡 6 行（应用名称/版本号/数据库模式/技术栈/界面框架/数据策略，均带 20px 图标列）、「更新与运行时」组（检查更新 + 运行时平台/构建态）、「产品能力」4 行；更新日志每个版本显示分类计数、每条变更加分类胶囊（新增/修复/优化/其他）；开源许可改为 `LICENSE_ROWS` 可点行（64 高、主页链接 + 许可 pill、点击 `openUrl` 打开）；开源组件标签补 260 宽筛选框 + 名称 A→Z 排序 + 折叠详情（主页/复制链接按钮、空匹配提示）；新增 `Row` icon 槽。
  - **验证**：Rune `cargo test --lib` **297 passed / 0 failed**；`cargo clippy --all-targets --features tooling -- -D warnings` 0；`cargo fmt -- --check` 0；`rune-style-audit` **144/144**；NSH `nsh check` 0 error；`nsh test` 关于两项（standalone about view / shell,database diagnostics）均通过；`nsh-style-audit` **82/82**；三壳门禁全绿。
- **W4 片一（NSH 统一菜单几何/右键分组 + Rune 搜索/命令面板动效）**：
  - **NSH**：`kit.tsx` 菜单/对话框统一切回 Arke/GPUI 口径——`DropdownMenu` 卡面 `min-w 160 / max-w 420 / max-h 420 / 8 圆角 / p4`，行 30 高 `r4 px8` 14px，分隔线 `my2`，SubTrigger 同步；Dialog 卡面 26→12 圆角。`ui.tsx` 右键菜单卡面 234/248 宽均 26→8 圆角，`ContextRow`/返回行改 30 高 `r4 px8` 14px + 11px hint；任务右键主面板补「快捷优先级」「快捷日期」分组标题，优先级快捷条按钮 28×28 r4。
  - **Rune**：`search_overlay` 加 scrim 160ms 淡入 + 搜索卡 200ms 淡入/8px 上移；`palette_overlay` 同口径（scrim 淡入 + 命令卡淡入上移），与 GPUI 搜索/命令面板入场节奏一致。
  - **验证**：Rune `cargo test --lib` **297 passed / 0 failed**；`cargo clippy --all-targets --features tooling -- -D warnings` 0；`cargo fmt -- --check` 0；`rune-style-audit` **145/145**；NSH `nsh check` 0 error；`nsh test --filter "context menu"` **2/2**；`nsh-style-audit` **83/83**；三壳门禁全绿。
- **W3 片一（看板 + 四象限）**：
  - **Rune**：`views/board.rs` 列宽 288→**248**（拖拽步长随常量），列由 `widgets::panel` 卡改透明列（7px 点 + 12 semibold 标题 + 11px faint 计数文本，去 count_pill），卡片 gap 8→6、padding 12→10、标题 14→12；`views/matrix.rs` 去外层卡与 40px「四象限」卡头（标题在页工具行），象限格改 8 圆角 + 1px stroke + `p.card()` 底 + 顶缘 3px 带 + 18px 徽标（18% 象限色底 + 11 medium 罗马字）+ 14 semibold ink 标题 + 12 medium muted 计数；两行 `.grow()` 等高铺满，格内仍虚拟滚动。
  - **NSH**：`more_views.tsx` 看板列 260→**248**、去 `rounded-[22px] bg-muted` 与 10px 内距，列头改 7px 点 + 12 semibold + 11px 计数；卡片 `rounded-[18px] gap-3 text-13` → `rounded-[8px] gap-6 text-12`，拖拽预览 18→8 圆角；四象限格 `rounded-[26px] shadow` → `rounded-[8px]` 无阴影 + 顶带 3px + 18px 罗马徽标 + 14 semibold 标题 + 12 semibold 计数。
  - **验证**：Rune `cargo test --lib` **297 passed / 0 failed**（看板 5 / 矩阵 4 定向）；`cargo clippy --all-targets --features tooling -- -D warnings` 0；`cargo fmt -- --check` 0；`rune-style-audit` **146/146**；NSH `nsh check` 0 error；`nsh test --filter board` 8 项通过（stats 一项因隔离空库夹具失败，全量套件共享库不受影响）；`nsh-style-audit` **84/84**；三壳门禁全绿。
- **W5 片三（NSH 外观主题模式/脚注/数据单 H1 + Rune 关于品牌头/信息行）**：
  - **NSH**：`settings.tsx` 外观页主题 TabRow 包成「主题模式」行（Row 标题+说明）并补卡尾「设置文件：{dataDir}/ui_preferences.json」；数据分区顺序改 `DataSection` → `GeneralSection`，通用分区标题从 24px H1 降为 13px 分组小标题（保留「通用」文案与内容），消除双 H1。
  - **Rune**：`views/settings.rs` 关于页应用信息补 `about-brand` 品牌头（64 圆角徽标 + 循迹 20 semibold + 定位 + 版本/Rune Kit + MIT/源码仓库/开源许可链接，链接行 `flex_wrap` 防大字号逃逸）；信息卡补「应用名称 / 界面框架 / 数据策略」行。
  - **验证**：Rune `cargo test --lib` **297 passed / 0 failed**；`cargo clippy --all-targets --features tooling -- -D warnings` 0；`cargo fmt -- --check` 0；`rune-style-audit` **147/147**；NSH `nsh check` 0 error；`nsh test` 外观字体/系统集成 2 项通过；`nsh-style-audit` **85/85**；三壳门禁全绿。
- **W2 片五（详情单行头 + 分区顺序）**：
  - **NSH**：`detail.tsx` 删 44px「任务详情」顶栏，把勾选 + 标题 `TextField`（保留 `testID=detail-title` / `label=任务标题`）+ 收藏/我的一天/复制/删除 + 1×14 分隔 + 关闭合进单行头（`flex-row items-center gap-[8px] p16`），打开/编辑/删除确认路径不变；`detail` 定向 9 项全过。
  - **Rune**：`views/detail.rs` 详情头间距改 `px16 pt16 pb12 gap12`，我的一天图标 `SUNRISE` + 动态无障碍名，动作组与关闭间补 1×14 分隔；正文分区顺序按 GPUI 重排：属性→描述→子任务→标签→附件→提醒→关联→评论→活动。
  - **验证**：Rune `cargo test --lib` **297 passed / 0 failed**；`cargo clippy --all-targets --features tooling -- -D warnings` 0；`cargo fmt -- --check` 0；`rune-style-audit` **148/148**；NSH `nsh check` 0 error；`nsh test --filter detail` **9/9**；`nsh-style-audit` **86/86**；三壳门禁全绿。
- **W3 片二（统计页 vitals 卡 + 热力格 + 星期竖柱）**：
  - **Rune**：`views/stats.rs` 页首副题对齐「完成趋势与分布」；顶部 7 张 hero 卡换 GPUI `summary_cards` 口径——5 张 128 高 vitals 卡（今日/全部任务/完成率/逾期/收藏，6px 色点 + 12 muted 标题 + 28 semibold 数值 + 单位 + 11 faint 副文 + 22 高七柱迷你柱；逾期非 0 转 danger）与下方「连续完成 / 近 30 天完成」分隔条；`stats_week_cache` 扩为近 7 天新建/完成 + 今日完成单遍缓存；删除独立「近 7 天完成」柱卡；热力格 14→11px、间距 2、圆角 2、格距 13，行标 30 宽「周一/周三/周五」；星期分布改 96 高 18 宽竖柱；分布卡顺序项目→优先级→星期，卡头带计数胶囊（项目 N 个 / N 个任务 / 已完成 N）。
  - **NSH**：`app/stats.tsx` 重写为 GPUI 结构——固定页头（统计 / 完成趋势与分布，24+14px，底部描边）+ 内容区 max-w 1000 / p24 py16 / gap24；5 张 VitalCard（今日/全部任务/完成率/逾期/收藏 + 迷你柱，基于 counts + tasks 单遍 computed 得近 7 天新建/完成/今日完成/逾期）；连续完成+近 30 天完成分隔条；热力图卡头带 ◀ / 年份下拉 / ▶，11px 格 + 2 间距 + 月份标签 + 周一/周三/周五行标 + 少→多图例；项目/优先级/星期分布改卡内头 + 计数胶囊、双段条（done 色 + pending 28% 透明）与 96 高星期竖柱，空分布给 GPUI 占位文案。
  - **验证**：Rune `cargo test --lib` 统计定向 3/3、`cargo check` 0；NSH `nsh check` 0 error、`nsh-style-audit` **87/87**、`rune-style-audit` **149/149**；`nsh test` 统计用例隔离空库夹具失败（既有共享库依赖，全量套件复核）。
- **W4 片二（NSH 搜索 2.0 + 命令面板 2.0 顶置浮层）**：
  - **NSH**：`actions.tsx` 的 `GlobalSearchDialog`/`CommandPaletteDialog` 从居中 Dialog 改 GPUI 顶置浮层——全窗 scrim + 卡片宽 560（`left` 按窗宽居中、top 84/96）、8 圆角/描边/阴影/溢出裁切；输入行 44 高、`TextField size="bare"`（`kit.tsx` 新增无边框输入档）40 高 15px、图标 + Esc 键帽；搜索体：空输入展示跨会话最近搜索（最多 8、清空、点击/Enter 重搜，落盘 `orbit_recent_searches`）或空态「输入关键词开始搜索」；有输入展示分类滑块（全部/任务/项目/评论/标签 + 计数，Ctrl+1–5）、分组结果行 40 高（任务/项目/评论/标签图标 + 关键词高亮子串 + 副标题）、任务/项目/评论/标签（标签本地按名称过滤，点击 `selectView("label", null, id)`）、「在列表中查看全部」入口（点击/Ctrl+Enter 写回列表 `searchQuery`）、底部提示行「↑↓ 选择 · Enter 打开 · Ctrl+1–5 分类 · Esc 关闭」+ 结果计数；输入防抖 250ms/代际守卫保留，提交/激活时写入最近搜索；Enter 由输入框 `onSubmit` 承载（避免焦点在输入时 keymap Enter 校验竞态）。
  - 命令面板：命令表对齐 GPUI 分组（动作/视图/页面/设置与导航/设置分区 + 兼容保留跳转分组与既有「设置：XX」「视图：XX」label 供存量用例）、子序列模糊匹配（连续/词边界/前缀加分 + 命中区间高亮）、最近任务 5 条置顶（updated_at top-k）+ 最近命令 5 条跨会话落盘 `orbit_recent_commands`（执行即记住）、结果行 36 高 8 圆角、选中 `bg-accent` + 左缘 2px 主色条、快捷键键帽、底部 30 高提示（↑↓ 选择 / Enter 执行 / Esc 关闭）。
  - **验证**：NSH `nsh check` 0 error；`nsh test --filter "searches globally"` 1/1、`--filter "opens settings from the command palette"` 1/1、`--filter "navigates lists and the command palette"` 1/1（含全局搜索 Enter 打开详情）；`nsh-style-audit` **88/88**；`three-shell-parity` 24/25（唯一失败为并发会话 GPUI 新提交导致「GPUI 已提交 src 相对基线提交无漂移」漂移，与本轮无关）。
- **W5 片四（快捷键列序 + NSH 测试数据 3s 冷静期）**：
  - **Rune**：`views/settings.rs` 快捷键卡由 `setting_row`（标签左/键帽右）改为 GPUI `shortcuts_card` 版式——行 min-h 38 / px16 / gap12 / 底描边，左列宽 128 放 `widgets::kbd`、右列 14px ink 动作文案；保留 `setting-{label}` 键供帮助面板测试定位。
  - **NSH**：`settings.tsx` 快捷键键帽列改 128 宽分片键帽（`Ctrl+Enter` 按 `+` 拆分成独立 22 高 4 圆角 1px 边框+2px 下底的键帽，gap4）；`kit.tsx` Dialog 新增 `confirmDisabled`；`settings_advanced.tsx` 测试数据两步确认第 2 步加 3 秒倒计时冷静期（确认钮禁用 + 文案「请阅读后果（Ns）」，倒计时结束恢复「确认生成/确认清除」，取消/关闭/执行清理定时器，组件卸载清理）；`App.test.tsx` 对应等待 3s 倒计时后确认。
  - **验证**：Rune `cargo test --lib` 快捷键定向 1/1；`cargo fmt`；NSH `nsh check` 0 error；`nsh test --filter "supports dev test data seeding"` 1/1、`--filter "shows system integration settings"` 1/1；`rune-style-audit` **150/150**、`nsh-style-audit` **89/89**。
- **W6 片一（NSH 应用内减少动效覆写原语）**：
  - **NSH**：`kit.tsx` 全部动效原语改读 `appReduceMotion()`（应用内「开启/跟随系统/关闭」三态 + 系统偏好合成，原只读系统 `reduceMotion()`）：Button / IconButton / Toggle 轨道与拇指 / DropdownMenu 弹层 / ColorSwatches 色点追加 `transition-none`，Dialog 动画随减少动效切 `none`，Spinner rAF 相位冻结在首帧。
  - **验证**：NSH `nsh check` 0 error；`nsh-style-audit` **90/90**（新增覆写守卫）。
- **待办**：W3 片三 日历五档/回顾/分诊残余；W5 余下设置行（数据/备份分区内容与安全重声明细项）；W6 动效无障碍残余（NSH 页面级内联 transition 未全覆盖）；W7 性能终验与全量测试收口。

### W7 片一（2026-12-31 第 15 轮终验与收口）

- **修复**：Rune 快捷键卡 900×600 大字号横向逃逸——紧凑档键帽行改用全宽 `clip_x`，桌面档 128 宽键帽列加 `clip_x`；`stats_week_cache` 提为 `StatsWeekCache` 类型别名过 clippy `type_complexity`。NSH「快速添加项目」用例把「未分组」定位改为 `nth=1`（与侧栏虚拟项区分）；「任意日期选择器」「多行描述」两用例创建后先 `waitForTaskByTitle` + 列表搜索再定位行，避免全量套件下虚拟窗只渲染前 24 行的顺序依赖（隔离运行本来通过）。
- **终验读数**：
  - Rune：`cargo test --lib --features tooling -- --test-threads=1` **297 passed / 0 failed**；`cargo clippy --all-targets --features tooling -- -D warnings` 0；`cargo fmt -- --check` 0。
  - NSH：`nsh check . --format json` 0 error / 0 warning；`node scripts/test.mjs` **167 tests / 167 passed / 0 failed**（1m50s，单跑）。
  - 静态门禁：`rune-style-audit` **150/150**、`nsh-style-audit` **90/90**、`cross-shell-geometry` OK、`ui-entry-parity` OK、`rune-parity` OK、`nsh-parity` OK、`audit-unbounded --gate` 0 违例。
  - 已知例外：`three-shell-parity` **24/25**，唯一失败为并发会话在 GPUI 上新增提交（`4c3ed5b`/`77449ae`/`0d9933c` 等）导致「GPUI 已提交 src 相对基线提交 `f9d92448` 无漂移」失败；基线刷新属 GPUI 参考仓维护方动作，本轮未改 GPUI 真值或基线。
- **未完成/后续（诚实登记）**：日历五档逐像素、回顾/分诊内部；新建/日期/标签管理弹层与全表面右键；设置数据/备份/安全重声明细项；NSH 页面级内联 transition 全覆盖与逐帧 motion 时间线；三壳同机同夹具性能表实测；`three-shell-visual-parity` 截图采集（本机 `docs/screenshots/parity` 未重拍）。

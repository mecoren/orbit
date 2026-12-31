# 81 GPUI R77：交互走查与响应式/在途态/悬停/退场收口（2026-12-31）

> 目标：在测试环境对本轮 GPUI 桌面壳做一次「核心功能 + 主要交互路径」全量走查（点击 / 悬停 / 滚动 / 切换 / 表单输入与提交 / 加载状态 / 弹窗 / 响应式 / 过渡动画），把 R74–R76 动效体系收口之后仍存在的响应式叠字、异步在途态缺失、可点控件无悬停反馈、撤销条退场/让位生硬四类问题逐项修正；动效与视觉基准沿用 Arke/Argus 既有曲线与色阶（参考 stringers.io/motion 的「进柔出脆 / 连续重排」原则，不引入 3D、逐帧模糊、粒子等装饰性方案）。
>
> 基准与边界：GPUI 是**桌面壳**，本轮「移动端适配」沿用窄窗口径——最小窗 900×600 + 最大字号档 4 + 高 DPI；活跃移动壳 `apps/mobile-cmp` 未改动、不做手机真机验收。不改变静态终态像素（常规 1280×832 日历视图逐像素复核差 0）、不改布局几何与高光热路径。

## 一、测试环境与方法

| 项 | 说明 |
| --- | --- |
| 真机环境 | Windows 交互会话（175% DPI，逻辑窗 1280×832 与最小窗 900×600）；debug 构建（MSVC 14.51 / Rust 1.100.1）；数据目录为 `target/tmp/` 下夹具副本（`ORBIT_DATA_DIR`），不触碰正式实例与开发库 |
| 走查方式 | 沿用 `target/tmp/` 既有探针（`r75drv.py` / `motion_probe.py` / `uia_cli.exe`）：UIA 读取控件矩形后按屏幕坐标真实鼠标点击/悬停/输入 + `PrintWindow` 截窗；新增 `r77_*.py` 批量场景脚本，测试产物与截图均在 gitignore 的 `target/tmp/`（不入库） |
| 场景矩阵 | 五档视图（列表/看板/日历/表格/矩阵）× 五档日历（月/周/时间轴/年/议程）；四页（统计/回收站/设置/关于）；设置 13 分区；命令面板 / 全局搜索 / 新建抽屉 / 详情面板 / 日期选择器模态；1280×832、900×600、字号档 4；明暗主题；悬停/点击/提交/撤销条 |
| 自动化与静态门禁 | `cargo fmt -- --check`、`cargo clippy --offline --lib -- -D warnings`、`cargo check --offline --bins --examples`、`pure_logic`（242）、`workflow`（4）、`ui_behavior --features ui-test`（33）、`gpui-style-audit`（142 → 146）、`gpui-gate`（14 项）、`gpui-parity`、`ui-entry-parity`、`parity-report`（14/14）、`audit-unbounded --gate` |
| 测试运行口径 | PowerShell 直跑测试 exe，`TEMP/TMP/TMPDIR` 指向预建 `target/tmp/r77-temp`（沿用 R75 结论，避开系统 Temp 下 SQLite 建库假失败） |

## 二、交互走查覆盖与结论

| 类别 | 本轮实测 / 复核路径 | 结果 |
| --- | --- | --- |
| 点击 | 任务行选中 → 详情栏 / 切另一行；勾选框完成任务 → 行闪底 + 今日条 + 撤销条；右键菜单；侧栏四页导航；视图切换；设置分区切换；快速添加悬浮加号展开 → 输入 → Enter 提交 → 新任务置顶 + Toast | 全部命中；发现 A4（撤销条退场/让位） |
| 悬停 | 任务行悬停快捷动作、按钮/图标钮图标微动效、侧栏与工具栏提示浮层；逐项扫描 `cursor_pointer` 可点控件 | 主体正常；发现 A3（7 类可点 chip / 折叠行 / 年份选择 / 时间轴块无悬停反馈）并补齐 |
| 滚动 | 列表平滑滚行、看板列纵向 / 板面横向、设置内容区滚动、日历时间轴纵向滚动、年视图新增矮窗纵向滚动 | 无回退；年视图矮窗原无法滚动（A1）已补 |
| 切换 | 五档视图、四页路由、设置 13 分区、五档日历（月/周/时间轴/年/议程）、明暗主题 | 正常；R76 切换轻过渡保持 |
| 表单 | 快速添加（展开 32↔400 宽度过渡、提交、Toast）、新建抽屉（标题/字段/禁用态）、详情字段、设置同步配置与备份操作、日期选择器模态（含最大字号） | 快速添加/抽屉/日期模态在 900×600 与字号 4 下无溢出；发现 A2（同步/备份异步按钮无在途态与重入守卫） |
| 加载 | 启动检查态、搜索/统计/详情骨架、各模态 spinner_text、标签/筛选器加载、同步/备份按钮 | 骨架与既有转圈正常；A2 已补按钮级转圈与防重入 |
| 弹窗 | 右键/页头菜单、命令面板（Ctrl+P）、全局搜索（Ctrl+K）、新建抽屉（Ctrl+N）、确认框、日期选择器、分诊等 | R74–R76 的进出场、残影退场、退场窗状态机保持；本轮未改根级对话框与二级模态原语 |
| 响应式 | 900×600 下五档视图、五档日历、四页、设置 13 分区、命令面板 / 搜索 / 抽屉 / 日期选择器、字号档 4 | 发现 A1（月视图农历行被裁半行、年视图 12 月块日号叠压）；修复后月视图紧凑档可读、年视图滚动可读，字号 4 月视图只留日期不裁字 |
| 过渡 | 视图/页面/模态/浮层/Toast/撤销条/收起-展开/折叠行交互反馈 | 发现 A4（撤销条收起无退场、Toast 栈底距瞬跳 58px）并修复；其余沿用 R74–R76 实测结论 |
| 性能 | 本轮改动仅增加渲染期条件分支、轻量状态字段与一次 180ms 过渡，不触热路径分配与同步白名单；`gpui-gate` 14 项与 20k/50k/100k 记分板保持 | 无回退（沿用基线读数：20k 674ms/96.7MB、50k 499ms/114.5MB、100k 143.8MB/0.59ms） |

## 三、发现的问题与修正（按影响排序）

### A1（响应式，高）日历月 / 年视图在最小窗（900×600）与最大字号档下裁字 / 叠字

- **现象**：月视图 6 行日格在 900×600 下被压到约 55px 高，格内「日期 18px + 农历 11px + 圆点行 16px + 间距」需约 74px，农历/节气行被行高裁成半行、圆点行只露上半截；字号档 4 下更严重。年视图 4 行 × 3 列月块在 600 高下每月块仅约 83px，6 行周日号每行只剩约 7px，相邻行数字直接叠压不可读（1280×832 正常）。
- **修正**：
  - `logic.rs` 新增视口纯函数：`calendar_month_cell_height`（固定壳层 270px 推导 6 行日格高）、`calendar_month_cell_density`（按单元格高与字号缩放逐级决定是否显示农历行 / 圆点行，含 2px 余量与非法输入钳制）、`calendar_year_month_height` / `calendar_year_scrollable` / `calendar_year_min_grid_height`（年视图中最小月块 132px，常规 1280×832 不触发）。
  - `calendar_view.rs`：`calendar_card` / `calendar_month_card` / `calendar_year_card` 接入窗口视口尺寸；月视图按紧凑档条件渲染副行（`900×600` 默认档隐藏农历、保留任务圆点；字号 4 仅留日期，间距同步收紧到 2px）；年视图矮窗/大字号改为年网格固定最小高度 + 纵向滚动（自绘滚动条 + 滚轮滑行）；渲染期写回 `calendar_year_scrollable` 标记，滚动模式下滚轮只滚年网格、不切年，切年时重置滚动偏移；常规窗维持原结构、无滚动条且逐像素不变。
  - `app.rs` 新增 `calendar_year_scroll`（ScrollHandle）与 `calendar_year_scrollable`（Cell<bool>）。
- **效果**：900×600 月视图不再出现被裁半行的农历字；年视图 1–9 月可读且可滚动浏览 12 个月；字号 4 月视图日号完整；1280×832 月/年视图对比修改前截图采样差 0（逐像素一致）。

### A2（加载状态，中）设置页同步 / 备份异步操作无在途按钮态、可重复触发

- **现象**：设置页「立即同步」在途只改 `sync_message` 文本，`sync_running` 字段只写不读，按钮不转圈也不拦截重入；「测试连接」连点会并发多次探测；备份「导出本地 / 导出并上传云端」无忙碌标记，连点会并发启动多次导出（`export_backup` 也无入口守卫）。
- **修正**：
  - `ui/widgets.rs` 新增 `button_busy` 原语（与 `button` 同一 `button_face` 外观；忙时左侧 14px 主题前景色 HyperOS 转圈 + 忙文案，aria 标签同步切换）。
  - `views/settings.rs`：「测试连接 / 立即同步 / 导出本地 / 导出并上传云端」接入 `button_busy`；新增 `sync_testing: bool` 与 `backup_exporting: Option<bool>` 状态，异步回调完成时收口；`test_sync_connection` / `run_sync_now` / `export_backup` 入口加在途重入守卫（与 `force_sync` 内部忙时等待/跳过语义互补）。

### A3（悬停反馈，中）一批可点控件只有手型光标、无悬停视觉变化

- **扫描方式**：对 `src/**/*.rs` 中所有 `.cursor_pointer()` 逐处做邻近上下文检查（8 行前 / 10 行后无 `hover` / `group_hover`），排除死代码模块后确认 7 类真实缺口。
- **修正**：统一按现有 hover 色阶补悬停底、不改变静态布局与默认像素——快速添加可取消 chip（强调色 18%）、新建抽屉标签 chip（未选中 `palette.hover` / 选中强调色 20%）、保存筛选器项目与标签 chip（同上）、统计页年份下拉（`palette.hover`）、时间轴任务块（项目色淡染 16% → 26%）、设置页同步账本 / 同步历史 / 节假日年份折叠行（`palette.hover`）；顺手移除统计页年份下拉的 no-op `.when(true, _)` 占位调用。

### A4（动效，中）撤销条收起无退场动画，Toast 栈为撤销条让位时瞬跳 58px

- **现象**：撤销条 5 秒到期、点「撤销」或 Ctrl+Z 后当帧从渲染树摘除，与 Toast 120ms 右滑淡出不对称；Toast 栈底距按 `undo_delete.is_some()` 在 40 / 98 间瞬时切换，撤销条出现 / 消失时若栈内有 Toast 会整块瞬跳 58px。
- **修正**：
  - `app.rs` 新增 `UndoExit { entry, at, seq }` 与 `undo_exit` / `undo_exit_seq` 字段；`app/writes.rs` 收敛出 `show_undo`（新条入场上旧退场、作废旧定时器）与 `retire_undo`（120ms 退场窗，代次令牌核对后清空，减少动效当帧清空零残影），三处 arm 写入与四处清空全部收口到这两个入口。
  - `app/overlays.rs` 抽取 `undo_bar(p, undo, live, cx)`：现场卡面挂「撤销」按钮与 180ms 上移淡入；退场残影为无 id / role / 监听 / 焦点的纯静态卡面（按钮外观与小按钮 Secondary 同几何），由 `toast_exit_pose` 驱动 120ms 右滑 24px + 淡出，与 Toast 退场同曲线；`toast_layer` 底距改走 `base::motion::transition`（180ms `ease_move`）连续让位，减少动效/零时长直接落位。

### A5（已确认无需改动）

- R74–R76 已收口的主浮层残影退场、根级对话框 presence、二级模态 `ui::modal`、菜单/提示入场、Toast 精确退场与槽位收起、日历密度档切换轻过渡、关于页/日期面板切换轻过渡、详情错峰揭示、骨架/Spinner 均未回退。
- 悬停换色保持即时（R74 口径）、按钮/图标钮图标微动效、滚动条与平滑滚行、快速添加 32↔400 宽度过渡、分诊/标签管理/保存筛选器等模态在 900×600 下均正常（本轮抽查 900×600 设置 13 分区 / 五档日历 / 日期选择器模态 / 字号 4 命令面板与搜索均无溢出）。
- 日期选择器/抽屉/命令面板/搜索在字号 4 下仅做截断与换行，无横向溢出；`ORBIT_START_PALETTE` 启动钩子在字号 4 下未呈现（沿用 R75 登记：测试辅助钩子边界，非产品路径，已改用真实 Ctrl+P/Ctrl+K 等价验证）。

## 四、改动清单（按提交）

| 提交 | 文件 | 改动 |
| --- | --- | --- |
| `fix(gpui): 日历月/年视图矮窗自适应` | `src/logic.rs`、`src/app/calendar_view.rs`、`src/app/todo_page.rs`、`src/app.rs`、`tests/pure_logic.rs` | 日历视口纯函数与紧凑档/滚动逻辑、年视图滚动句柄与滚轮让位、纯逻辑用例 `calendar_month_and_year_view_adapt_to_short_viewport` |
| `feat(gpui): 设置页同步/备份异步操作在途态与重入守卫` | `src/ui/widgets.rs`、`src/views/settings.rs` | `button_busy` 原语、`sync_testing` / `backup_exporting` 状态、三处入口重入守卫、四处按钮接入忙态 |
| `fix(gpui): 补齐可点控件的悬停反馈` | `src/app.rs`、`src/app/calendar_view.rs`、`src/views/settings.rs`、`src/views/create.rs`、`src/views/saved_filter.rs`、`src/views/stats.rs` | 快速添加 chip、抽屉标签 chip、筛选器 chip、年份下拉、时间轴块、同步账本/历史/节假日折叠行悬停底 |
| `fix(gpui): 撤销条退场淡出与 Toast 栈平滑让位` | `src/app.rs`、`src/app/writes.rs`、`src/app/overlays.rs` | `UndoExit` 状态机、`show_undo` / `retire_undo` 收口、`undo_bar` 现场/残影卡面、Toast 栈 180ms 连续让位 |
| `test(gpui): R77 守卫与验收记录` | `perf-metrics/gpui-style-audit.mjs`、`docs/81…`、`CHANGELOG.md`、`docs/README.md`、`AGENTS.md` | R77 四项守卫（142→146/146）与文档同步 |

## 五、验证结果

| 检查 | 结果 |
| --- | --- |
| `cargo fmt -- --check` | **0** |
| `cargo clippy --offline --lib -- -D warnings` | **0** |
| `cargo check --offline --bins --examples` | **0**（无警告） |
| `pure_logic`（PowerShell 直跑） | **242 passed / 0 failed**（+`calendar_month_and_year_view_adapt_to_short_viewport`） |
| `ui_behavior --features ui-test` | **33 passed / 0 failed** |
| `workflow` | **4 passed / 0 failed** |
| `node perf-metrics/gpui-style-audit.mjs` | **146/146**（+4 R77 守卫） |
| `gpui-gate --gate` / `gpui-parity` / `ui-entry-parity` / `parity-report` / `audit-unbounded --gate` | 14 项 OK / 138·24·15 OK / OK / 14/14 OK / 0 命中 |
| 真窗响应式复核（debug 构建） | `900×600` 月视图：修改前农历行被裁半行、圆点行部分裁切 → 修改后日期 + 任务圆点/`+N` 完整显示、农历收起；`900×600` 年视图：修改前 12 个月 6 行日号叠压 → 修改后月块 132px 最小高可读、右侧出现滚动条、可滚动浏览 12 月；`900×600` 字号 4 月视图：修改前农历行被裁 → 修改后日号完整、只留日期；`1280×832` 月/年视图与修改前截图逐像素采样差 **0**（月 0/0、年 0/0） |
| 真窗交互复核 | 勾选完成任务 → 今日条 + 行闪底 + 撤销条（含「撤销」按钮）正常；5 秒到期后撤销条退场（active 帧 ~0.9s → 5.01s 仍在 → 5.26s 已消失；120ms 退场窗短于 PrintWindow 约 25–45ms 抓帧粒度，中间帧未单采，曲线复用 `toast_exit_pose` 且 `ToastHost` 既有精确退场用例保持全绿）；设置页 13 分区、五档日历、日期选择器模态、命令面板/搜索（Ctrl+P / Ctrl+K 实际键盘）在 900×600 与字号 4 下无溢出 |

截图与探针产物均在 `apps/desktop-gpui/target/tmp/r77_shots/`（如 `before/cal_month.png`、`after_cal_month.png`、`before/cal_year.png`、`final_cal_year.png`、`final_f4_cal_year.png`、`after_f4_cal.png`、`undo_v2_active.png`），不入库。

## 六、环境边界（如实登记）

- 本轮为 debug 构建上的走查与验证；未重跑 release 构建 / NSIS 安装包 / release 到屏几何与 20k 探针（`gpui-gate` 14 项与既有记分板已通过），未在 macOS / Linux 真机验收。
- GPUI 是桌面壳：本轮「移动端适配」为 900×600 最小窗 + 最大字号档 4 + 175% DPI 的窄窗/大字号验证；`apps/mobile-cmp` 与 `apps/mobile-flutter` 未改动、未做手机真机验收。
- 字号档 4 + 900×600 年视图：纵向叠压已由滚动修复；受年视图卡片仅占约半宽（右栏 50:50）限制，单个月块的 7 列日号在最大字号下仍较紧凑（未改左右分栏比例，避免影响常规尺寸布局）；月/周/时间轴/议程与列表视图无此问题。
- 撤销条 120ms 退场窗在 175% DPI 下短于 `PrintWindow` 单帧耗时（约 25–45ms），本轮只采到「在场 → 已消失」两端状态，未像 R76 的 250ms 模态入场那样逐帧列步数；退场姿态由 `toast_exit_pose` 纯函数（R75 已有断言）与代码路径保证。
- 沿用的测试环境边界：启动截图类 `ORBIT_START_*` 钩子在本会话个别组合（如 `ORBIT_START_PALETTE=1` + 字号 4）不呈现，已改用真实鼠标/键盘注入等价验证；UIA 在部分重页面切换后 dump 不稳定，响应式场景统一用 `PrintWindow` 截图 + 像素采样式复核。
- 并发会话 WIP：本轮仅改动 `apps/desktop-gpui`、`perf-metrics/gpui-style-audit.mjs` 与本轮文档；收尾核对 `git status` 与 `git log` 归属，未触碰其它壳与 `orbit-core`。

# 28 GPUI 第 38 轮交互与数据一致性缺陷审计修复（2026-12-17）

> 触发：同轮第 38 轮开发中并行执行两路只读全量审计（Tauri 功能面对照 / GPUI 布局·性能·UX 缺陷），
> 叠加五档截图与本机二进制目检，筛出可本机闭环的高置信缺陷逐项修复。
>
> 口径继承 `docs/27`、`docs/25`、`docs/22`、`docs/18aj`：信息架构与功能面取 Tauri 桌面实现，
> 共享原语/动效取 Argus；`docs/18o §2.3` 有意差异与 `docs/18ab §8` 宿主边界不重复施工；
> 本轮只修「可复现、可编译、可测试」的缺陷，不伪造宿主环境结论。

## 0. 完成判据（Oracle）

| # | 判据 | 验证方式 |
| --- | --- | --- |
| G38D-1 | 静态检查全绿 | `build_gpui.bat check --bins --examples`、`clippy --lib -- -D warnings`、`cargo fmt --check` 退出码 0 |
| G38D-2 | 测试只增不减且全绿 | `pure_logic` ≥141 ×2、`workflow` 3 ×2、`ui_behavior` 5 ×2 |
| G38D-3 | 审计 P1/P2 缺陷闭环 | 下述 13 组提交逐项覆盖；每条有代码位置与修复方式 |
| G38D-4 | 视觉无回归 | debug/release 截图（日历五档、列表、新建抽屉、详情、日志）目检通过 |
| G38D-5 | 门禁全绿 | `parity-report` 12/12、`gpui-parity`、`ui-entry-parity`、`cross-shell-geometry`、`audit-unbounded --gate`、`gpui-gate --gate`、`oss-parity --gate`、`bump:check` |
| G38D-6 | 文档链一致 | 本文件、`docs/22 §12.2`、`docs/README`、`AGENTS`、`CHANGELOG`、账本一致 |

## 1. 审计范围与方法

- **功能面**：以 `apps/desktop-tauri/src/features/todo/{desktop,shared}`、`components/settings` 为基准，
  逐视图对照 `apps/desktop-gpui/src/{app,views,logic,quick_add,reminder,service}`。
- **体验/性能面**：GPUI 渲染路径每帧克隆/扫描、虚拟列表行高一致性、弹层焦点与键盘链路、
  模态遮罩事件传播、状态（多选/详情栏）边界条件。
- **视觉面**：`scripts/capture-screens.ps1` 五档日历与列表/新建/详情/日志截图逐张目检。
- **去重**：已登记的有意差异（`docs/18o §2.3`）、宿主边界（`docs/18ab §8`、`docs/22 §6`）
  与 `docs/27` 日历对齐项不重复立项。

## 2. 修复清单

### 2.1 P1（4 项）

| # | 问题（根因） | 修复 | 提交 |
| --- | --- | --- | --- |
| D38-1 | 命令面板 `open()` 聚焦面板根焦点句柄而非 `InputState`：Ctrl+P 后键入字符到不了输入框；点击输入框后 Input 键绑定吞掉 ↑↓/Enter/Esc，导航与 Esc 失效 | 聚焦 `input.focus_handle`；注册 App 级 `intercept_keystrokes` 拦截 ↑↓/Enter/Esc（与 SearchOverlay 同口径），关闭/执行/打开任务时释放订阅 | `e0274fdb` |
| D38-2 | CSV 导入预览与同步密钥恢复弹层卡片 `on_click` 为空 listener（不吞事件）：点击正文/控件冒泡到遮罩直接关闭弹层，丢失已选文件/恢复上下文 | 卡片补 `on_mouse_down` 与 `on_click` 双 `stop_propagation`（与日期选择器/标签管理弹层一致）；另补根层 Esc 关闭（见 D38-14） | `d6b66666` |
| D38-3 | 快速添加创建任务后标签挂载/提醒创建使用 `?`：任一失败返回「创建失败」而不清空输入，重试会重复创建任务 | 任务落库后标签逐条容错、提醒失败仅 toast 提示不回滚；成功路径始终清空输入与快捷态（reset_quick_add） | `468f10ee` |
| D38-4 | 提醒贪睡用 `remind_at + minutes` 而非 `max(remind_at, now) + minutes`：延迟点击产生过去时间立即再响；删除旧提醒失败则中止新建 | 新增纯函数 `logic::snooze_remind_at`（含 3 条边界用例），站内 toast 与系统通知两条路径统一；`service::snooze_reminder` 与通知回调忽略删除失败继续新建 | `cb397365` |

### 2.2 P2（7 项）

| # | 问题（根因） | 修复 | 提交 |
| --- | --- | --- | --- |
| D38-5 | 分诊弹层打开不聚焦（根节点 on_key_down 收不到键）、项目回顾无 Focusable/焦点陷阱/Esc 且每帧 clone 行、规划今天卡片低窗口/大字号下按钮被裁切 | 分诊/回顾 render 时聚焦自身焦点句柄 + `focus_trap` + Esc 关闭；回顾按引用遍历；根层 Esc 链兜底分诊/回顾；规划今天卡片 `track_scroll` + `overflow_y_scroll` | `7e279fe3` |
| D38-6 | Logbook 日头虚拟行高 30 而实际渲染 34（日头后行错位、内容总高偏小）；矩阵每帧对四象限行高全量求和 | 新增 `LOGBOOK_DAY_HEIGHT=34` 虚拟行高与渲染同源；`MatrixCache` 预计算四象限总高 | `0e5db6fb` |
| D38-7 | 多选 `selected_ids` 切项目/筛选后不裁剪（计数虚高且劫持点击）；Shift 区间并集而非替换且锚点随点击漂移；工具栏状态/优先级/标签筛选在项目/未分组视图误生效；详情栏窄窗进度分母用存储宽度导致永久半透明/偏移 | 渲染期按可见任务 Rc 变化裁剪选区并清空锚点；新增 `selection_anchor`（Shift 替换区间，普通点击/勾选更新锚点）；工具栏筛选按 `Selection::QuickView` 门控；详情进度分母改生效目标宽度 | `8663c037` |
| D38-8 | 右栏任务行虚拟高度 30 与实际内容不一致；总高每帧重算；选中日无任务行时每帧全表扫描 | 行高改 44 与 `CalendarTaskRow` 一致；总高入 `CalendarPanelCache`；无匹配行也记已处理 | `59c7e56c` |
| D38-9 | 日历周视图缺滚动容器/滚轮事件归属、日格文本条溢出、工具栏与今日条被半宽卡裁切 | 月/周格改优先级圆点行（≤4 + N）、外层全宽工具栏与今日条上移、周视图 `track_scroll`/`overflow_y_scroll`、周标题截断与动作组防挤压；详见 `docs/27` | `59c7e56c` / `c82ad1d5` |
| D38-10 | 设置页瞬态弹层（CSV/同步恢复）无 Esc 关闭入口 | 新增 `SettingsPage::dismiss_overlay`（忙碌态不关闭），根层 Esc 优先消费 | `66e69ace` |
| D38-11 | 逾期一键顺延首错中止且把未改成功条目也写进撤销快照 | 逐条容错统计失败并提示「N 条中 M 条失败」；撤销只保留成功改期条目的原截止快照 | `70dace65` |

### 2.3 P3（6 项）

| # | 问题（根因） | 修复 | 提交 |
| --- | --- | --- | --- |
| D38-12 | 快速添加缺显式「添加」按钮与 Esc 重置；提醒菜单缺 Tauri 相对截止档；NLP 多标签合并为单 chip/单关闭键 | 尾部加主按钮「添加」并保留 Enter；焦点在快加时 Esc 走 `reset_quick_add`；提醒菜单在已选截止时前置 `logic::reminder_presets` 相对档；标签逐项独立 chip 与独立 dismissed 键 | `328d20ef` |
| D38-13 | 容量偏紧阈值 85% 而 Tauri 为 80%（80–84% 被判 ok）；列表行时长徽标显示原始分钟（90m）而非 `1h30m`；行聚焦 Space 切换完成而非打开详情 | 阈值改 `>=0.80` 并补 159/200、160/200 边界断言；时长复用 `logic::format_minutes_short`；Space 与 Enter 同为 `select_task` | `88ef2434` / `8b9689ba` |
| D38-14 | 新建抽屉持续提醒固定用全局默认间隔，无法按提醒选 1/5/10/15/30/60 分钟档 | 新增 `reminder_interval_min` 字段与间隔偏下行（开启持续提醒时显示），提交使用所选间隔 | `d323984a` |

## 3. 落地提交

| 组 | 提交 | 说明 |
| --- | --- | --- |
| CLI/弹层 | `e0274fdb`、`d6b66666`、`7e279fe3`、`66e69ace` | 命令面板焦点/拦截器、模态卡片点击不冒泡、三态弹层焦点/Esc/滚动、设置页 Esc |
| 数据正确性 | `468f10ee`、`cb397365`、`70dace65` | 快速添加创建后容错清理、贪睡锚点与删失败容错、逾期顺延逐条容错/局部撤销 |
| 状态/筛选 | `8663c037` | 多选收敛/Shift 替换、工具栏筛选门控、详情栏进度分母 |
| 列表/性能 | `0e5db6fb` | Logbook 日头虚拟行高、矩阵总高预计算 |
| 快捷添加/行为 | `328d20ef`、`88ef2434`、`8b9689ba`、`d323984a` | 快加按钮/相对提醒/Esc/独立标签 chip、容量阈值、时长格式/Space、新建抽屉持续间隔档 |
| 日历 1:1 | `59c7e56c`、`a45daa91`、`c82ad1d5` | 日历五档对齐与任务行版式（详见 `docs/27`） |

## 4. 终验证据（2026-12-17）

> 命令在 `apps/desktop-gpui` 下经 `build_gpui.bat` 执行；发布构建与探针结果汇总见 `docs/27 §4`。

| 检查 | 结果 |
| --- | --- |
| `cargo fmt --check` | 退出码 0 |
| `build_gpui.bat check --bins --examples` | 退出码 0 |
| `build_gpui.bat clippy --lib -- -D warnings` | 退出码 0 |
| `build_gpui.bat test --test pure_logic -- --test-threads=1` ×2 | **141 passed / 0 failed**（新增贪睡锚点/容量边界/星期工具） |
| `build_gpui.bat test --test workflow -- --test-threads=1` ×2 | **3 passed / 0 failed** |
| `build_gpui.bat test --features ui-test --test ui_behavior` ×2 | **5 passed / 0 failed** |
| `parity-report.mjs` | `PARITY_REPORT_OK（12/12）` |
| `gpui-parity.mjs` / `ui-entry-parity.mjs` / `cross-shell-geometry.mjs` | `GPUI_PARITY_OK` / `UI_ENTRY_PARITY_OK` / `CROSS_SHELL_GEOMETRY_OK（10 项）` |
| `audit-unbounded.mjs --gate` / `gpui-gate.mjs --gate` / `oss-parity.mjs --gate` | 0 命中 / `GPUI_GATE_OK（12 项）` / 通过 |
| 几何门禁 | debug/release `check-geometry.mjs` ×2：`window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34` |
| 视觉目检 | `docs/screenshots/gpui/2026-12-17-r38/`（本机 gitignore）：01 列表、06 月、07 周、08 时间轴、09 年、10 议程、13 新建、14 详情、29 日志无裁切/错位回归 |

## 5. 继续登记（不宣称完成）

> 第 39 轮（2026-12-17）已关闭本条设置页模态遗留：CSV 导入预览/同步恢复浮层已提升到根级全窗模态并补 Esc 拦截与焦点归还，详见 `docs/29`。

- **设置页浮层遮罩范围**：CSV 导入 / 同步恢复浮层仍挂在 `SettingsPage` 子树内（覆盖设置内容区，
  标题栏/应用侧栏仍可点击）；本轮已修点击不冒泡与根层 Esc，升至根级全窗模态需把浮层状态上提
  `OrbitApp`，作为独立批次登记。
- **逾期顺延任务集**：GPUI 取当前视图可见未完成逾期任务（Tauri 为带当前视图谓词的 overdue 查询）；
  常规列表/项目/快筛下集合等价，极端「隐藏已完成 + 自定义筛选」组合以后续核对为准。
- **宿主边界**：GPUI 仍无 WebDriver 等价桌面 e2e；签名 Release 跨版本升级、mac/Linux 真机、
  NVDA/VoiceOver/Orca、175% DPI 矩阵沿用 `docs/18ab §8`、`docs/22 §6`、`docs/27 §5` 登记。

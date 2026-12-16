# 27 GPUI 第 38 轮：日历五档 1:1 对齐与交互性能收口（2026-12-17）

> 触发：用户要求执行完整端到端 GPUI 开发任务（代码限定 `apps/desktop-gpui`、
> 技术栈使用互联网最新可达的 GPUI / GPUI Kit、以 Tauri 桌面实现为唯一基准 1:1
> 复刻布局/交互/业务能力、并做针对性体验与性能优化，交付可编译运行的生产级版本）。
>
> 口径继承 `docs/24`、`docs/25`、`docs/22`、`docs/18aj`：信息架构与功能面取 Tauri，
> 原语/材质/动效取 Argus；`docs/18o §2.3`、`docs/18ab §8` 已登记的有意差异与宿主
> 边界不重复施工；本轮只收口本机可验证的日历缺口，不把宿主边界写成已完成。

## 0. 完成判据（Oracle）

| # | 判据 | 验证方式 |
| --- | --- | --- |
| G38-1 | 编译/静态检查全绿 | `build_gpui.bat check --bins --examples`、`clippy --lib -- -D warnings`、`cargo fmt --check` 退出码 0 |
| G38-2 | 既有测试只增不减且全绿 | `build_gpui.bat test --test pure_logic` ≥141 passed ×2；`workflow` 3 passed ×2；`ui_behavior` 5 passed ×2 |
| G38-3 | 引擎锁版为互联网最新可达版本 | 稀疏索引查询 `gpui-kit` 最新 `1.0.0`、`gpui` 最新 `0.3.0`，与 `Cargo.toml` / `Cargo.lock` / `about_data` / `docs/20` 一致；`parity-report` engine 12/12 |
| G38-4 | 日历五档 Tauri 1:1 + 交互收口 | 外层工具栏（标题/开始截止二档/五档图标密度/时间跨度内嵌/议程今天+节假日）、月周头部动作（上/下/回到今天/更新节假日）、月历填满高度与休班/周末/选中态、日格圆点行、右栏 50:50 + 日头/月节/空态、`CalendarTaskRow` 行版式、年视图 `YearOverviewPanel` 版式、议程日头与自动定位今天、时间轴跨度入工具栏 |
| G38-5 | 体验/性能有证据 | 右栏虚拟列表缓存命中不重建；月历/年历填满高度无滚动条抖动；release 20k 探针 3 轮启动 578/1346/669ms（中位 669ms）、首帧 587/1342/684ms（中位 684ms，首轮热缓存 578/587ms，次轮冷盘/Defender 扫描偏高）、WS 118.6–119.5MB、稳态空闲 CPU 中位 0.078s(5s)；五档截图目检通过（`docs/screenshots/gpui/2026-12-17-r38b/` 本机留存） |
| G38-6 | 门禁与文档链全绿 | `parity-report`（12/12）、`gpui-parity`、`ui-entry-parity`、`audit-unbounded --gate`、`oss-parity --gate`、`gpui-gate --gate`、`cross-shell-geometry`、`bump:check`；本文件 + `docs/22` + `docs/README` + `AGENTS` + `CHANGELOG` + 账本一致 |
| G38-7 | 可运行生产交付 | `build_gpui.bat build --release --locked` 成功；`check-geometry.mjs` ×2 通过（release exe）；debug/release 五档日历截图目检无回归 |

## 1. 基线与上游追新证据（2026-12-17）

| 项 | 结果 |
| --- | --- |
| 分支 | `gpui/r38-calendar-parity`（工作树基线含 WIP 日历重排，已并入本轮提交） |
| `gpui-kit` / `gpui` 最新可达版本 | 稀疏索引（`mirrors.tuna.tsinghua.edu.cn/crates.io-index`，与 crates.io 索引同源）最新：`gpui-kit 1.0.0`、`gpui 0.3.0`；本仓 `Cargo.toml` 已精确锁 `=1.0.0` / `=0.3.0`，`Cargo.lock`、`about_data::ENGINE_LABEL`、`docs/20` 同版，无 vendor patch 残留 |
| `build_gpui.bat check --bins --examples` | 退出码 0 |
| `pure_logic` | 140 → **141 passed**（新增 `date_utils_weekday_cn_matches_local_day`） |
| `workflow` / `ui_behavior` | 3 passed / 5 passed |
| 门禁 | `PARITY_REPORT_OK（12/12）`、`GPUI_PARITY_OK`、`UI_ENTRY_PARITY_OK`、`audit-unbounded` 0、`oss-parity` 通过、`GPUI_GATE_OK（12 项）`、`CROSS_SHELL_GEOMETRY_OK（10 项）` |

## 2. 差距审计与处置（Tauri `calendar-view.tsx` / `month-calendar.tsx` / `year-overview.tsx` 对照）

| # | 档 | 缺口（证据） | 处置 |
| --- | --- | --- | --- |
| R38-1 | P1 | 日历工具栏塞在半宽月历卡头里：标题/密度条/更新节假日被裁切；Tauri 外层工具栏在视图上方（标题 + 开始/截止二档 + 五档图标 + 时间轴内嵌跨度档 + 议程/时间档的今天/节假日） | 新增外层 `calendar_toolbar`（48 高、18px 标题），`calendar_mode_bar` 改 32 高图标+文字分段（时间轴跨度档嵌在「时间」与「年」之间），`CalendarDateField` 补 `开始/截止` 短标签与 `开始日期/截止日期` 全称；`calendar_go_today(keep_mode)` 按 Tauri 语义（月/议程切回月档，周/时间保留档位） |
| R38-2 | P1 | 月/周卡头仍是「标题+计数+今天文字钮」旧版；月格固定 80 高带滚动，不随窗口填满；选中态是淡底+粗边而非 Tauri 1.5px 主色描边；悬浮/休班底色与配色口径不一致 | 月/周卡头改 Tauri 版式：大号月份/周范围标题 + 相对日副标 + 上/下翻页 + 回到今天（LocateFixed）+ 更新节假日（RefreshCw）四个 32px 图标钮（带 tooltip）；月历 6 行 `flex_1` 填满高度、选中只描主色边、休/班/工作日/今天/周末色对齐 Tauri；日格内改「优先级圆点行（≤4 枚 6px + N）+ 农历副标」 |
| R38-3 | P1 | 右栏固定 348 宽、日头仅「今天/M月D日 周X + 数字胶囊」、空态通用文案、缺「点击日期定位」与年视图月节头 | 右栏改 `flex_1` 与左栏 50:50（间距 12）；头部标题对齐 Tauri 文案（`2026年12月的任务` / `本周任务` / `2026年的任务`）+ `N 条` 胶囊 + 「点击日期定位」；日头实现 `DayHeaderRow` 1:1（选中左主色竖条 + 极淡底、日期/星期/相对日/今天描边徽标/N 条）；议程日头带休/班语义徽标（success/warning 15% 底）与分隔线；空态按档位输出「本月/本周/本年没有带{截止日期|开始日期}的任务」+ 引导（议程档含收件箱圆底与新建任务按钮）；选中日定位改 `ScrollStrategy::Top` |
| R38-4 | P1 | 右栏任务行是旧简化行：单标签、无 +N、无描述/提醒/逾期提示、无分隔点、无星期 | 抽 `calendar_task_row` 对齐 Tauri `CalendarTaskRow`：行高 44、左缘 3px 优先级竖条、标题 13px（完成弱化划线）、元信息（标签 ≤2 枚 10px 色点+名+`+N`、项目间 `·` 分隔、提醒铃铛+时刻悬停提示、有描述图标提示）、行尾 36 宽 HH:mm 或逾期红色「日历图标+MM-dd」徽标（悬停显示「已逾期 · 截止 X月X日 HH:mm」）；议程与右栏共用 |
| R38-5 | P1 | 年视图是 42 格补位卡网格（非 Tauri `YearOverviewPanel`）：缺周三行/春节初一一级图例/填满高度等分/今天方块 | 重写年档：大年份（点击回月视图）+ 干支生肖 + 春节红/初一蓝图例 + 上下年箭头（1901–2100 钳制）；12 个迷你月 3×4 等分高度、仅本月日期、周一为首列、今天 = 85% 高度主色方块、周末蓝字、农历初一/春节底杠；右侧年任务列表保留按月分节 |
| R38-6 | P2 | 议程档不自动滚到今天；时间轴跨度档在卡内重复一行；切换次日/口径后「已滚动」标记不复位 | 议程首挂/换月按 Tauri `scrollToToday` 定位「今天或最近未来日」（`VirtualListScrollHandle` 延迟滚动、`agenda_scrolled_month` 一次性置位，进档复位）；删除时间轴卡内重复跨度栏（统一工具栏内嵌）；选中日定位改为对齐顶部 |
| R38-7 | P2 | 日期头缺中文星期全称工具函数；周标题在 50:50 半宽下与四个动作钮相撞被裁切 | `date_utils::weekday_cn` + 纯逻辑单测（141 passed）；周头标题块 `flex_1 + min_w_0 + truncate`、动作组 `flex_shrink_0`，窄窗省略而不溢出 |

> 不重复施工：`docs/18o §2.3` 有意差异（卡片式布局、内嵌详情栏 348、卡头快捷添加、状态栏等）与
> `docs/18ab §8` 宿主边界（真实签名升级、mac/Linux 真机、NVDA/VoiceOver/Orca、175% DPI 矩阵）
> 不在本轮改造范围；月/周/年视口滚轮接管沿用既有 `calendar_wheel_input`（24px 累积 + 150ms
> 节流），年档改为容器监听滚轮切年。

## 3. 落地记录

| 提交 | 内容 | 验证 |
| --- | --- | --- |
| `59c7e56c` | 日历视图对齐 Tauri 布局与 `CalendarTaskRow` 行版式（工具栏/月周头/月历填满高度/圆点行/右栏 50:50 与日头空态/任务行/年视图/议程日头） | check/clippy/fmt 0；`pure_logic` 140 passed；五档截图目检 |
| `a45daa91` | `date_utils::weekday_cn` 中文星期 helper + 纯逻辑单测 | `pure_logic` **141 passed** ×2；fmt 0 |
| `c82ad1d5` | 议程自动定位今天、周标题窄宽截断与动作组防挤压、选中日定位对齐顶部、时间轴跨度栏收口到工具栏 | check/clippy/fmt 0；截图 `07/08/10` 目检；`pure_logic` 141、`workflow` 3、`ui_behavior` 5 全绿 |

## 4. 终验证据（2026-12-17）

| 检查 | 结果 |
| --- | --- |
| `cargo fmt --check` | 退出码 0 |
| `build_gpui.bat check --bins --examples` | 退出码 0 |
| `build_gpui.bat clippy --lib -- -D warnings` | 退出码 0 |
| `build_gpui.bat test --test pure_logic` | **141 passed / 0 failed** ×2（约 2.0–2.3s） |
| `build_gpui.bat test --test workflow` | **3 passed / 0 failed** ×2 |
| `build_gpui.bat test --features ui-test --test ui_behavior` | **5 passed / 0 failed** ×2 |
| 门禁 | `PARITY_REPORT_OK（12/12）`、`GPUI_PARITY_OK`、`UI_ENTRY_PARITY_OK`、`audit-unbounded` 0、`[oss-parity] 通过`、`GPUI_GATE_OK（12 项）`、`CROSS_SHELL_GEOMETRY_OK（10 项）`、`VERSION_SYNC_OK: 0.1.4` |
| release 构建 | `build_gpui.bat build --release --locked` 成功（最终 HEAD `567cd809` 后重编，含并发提交 `66e69ace`）；`target/release/orbit-gpui.exe` **62,584,320 B** |
| 几何门禁（release） | `check-geometry.mjs` ×2 均 OK：`window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34` |
| 性能探针（release，20k 数据） | 3 轮（首轮热缓存 / 重建后首轮冷扫描 / 再跑热缓存）：`startup_ms=578/1346/669`（中位 669）、`first_frame_ms=587/1342/684`（中位 684）、`ws_mb=119.5/119/119`、`private_mb=114/113.9/113.9`、`idle_cpu_s=0.062/0.078/0.281`（中位 0.078）、`early_idle_cpu_s=0.125/0.094/0.078`、`scroll_cpu_s=1.812/1.938/2.328` |
| 截图目检（本机 gitignore） | `docs/screenshots/gpui/2026-12-17-r38b/`：月/周/时间轴/年/议程五档 2264×1468 出帧；已修复周头按钮裁切并复采周/时间轴/议程；月历填满无溢出、年视图 3×4 等分完整、议程自动定位与节假日按钮可见 |

## 5. 边界与遗留

- GPUI 仍无 WebDriver 等价桌面 e2e；日历交互（右键新建、拖拽改期、月历滚轮翻月、年档滚轮切年）
  以既有 `pure_logic`/`ui_behavior` 纯函数与逻辑测试 + 截图/手工路径覆盖为主。
- 周视图在 50:50 半宽 + 大字号下范围标题按 Tauri `text-2xl` 可能省略为 `12月14日…`（防挤压策略），
  完整范围仍见外层工具栏与右栏；如需完整标题可在窄窗用更小字号档，后续按真机反馈决定。
- 官方 `gpui 0.3.0` 绘制期子树变换/合成层等 API 边界沿用 `docs/20` 登记，不在本轮改动。

# 80 GPUI R76：二级模态弹层统一进出场与切换轻过渡（2026-12-31）

> 目标：承接 R74（`docs/78` 入场姿态 / 单次弹簧 / 错峰线性时钟）与 R75（`docs/79` 三主浮层非阻塞退场 / Toast 精确重排），对 GPUI 桌面壳再做一轮「核心交互全量走查 + 动效体系补齐」。R74/R75 已收口主浮层（菜单 / 提示 / 根级对话框 / 命令面板 / 全局搜索 / 新建抽屉 / Toast），本轮集中解决余下**二级模态弹层**与**内容切换**两类体系性硬切：日期选择器、标签管理、保存筛选器、规划今天、项目回顾、周回顾、分诊七个模态，以及设置页「同步恢复 / CSV 导入预览」两个全窗浮层，此前打开和关闭都是单帧硬切、遮罩 `bg(p.scrim)` 满格瞬切；关于页 4 标签切换与日期选择器面板切换同样无过渡。
>
> 基准与边界：动效常量 / 曲线全部沿用既有 `ui::motion`、`ui::presence`、`ui::scrim`（不引入新曲线或新时长档，不照搬 stringers.io/motion 的 3D、逐帧背景模糊、粒子等装饰性方案）；不改布局几何与静态终态像素。GPUI 是**桌面壳**，移动端对应活跃壳为 `apps/mobile-cmp`（Compose Multiplatform），本轮未改动移动壳、不虚报手机真机覆盖。

## 一、测试环境与方法

| 项 | 说明 |
| --- | --- |
| 真机环境 | Windows 交互会话（175% DPI，逻辑窗 1280×832，物理 2240×1456）；debug 构建（MSVC 14.51 / Rust 1.100.0） |
| 被测二进制 | 新构建 `apps/desktop-gpui/target/debug/orbit-gpui.exe`（89,395,712 B）；对照基线 `target/tmp/r75-rustfix.exe`（R75 收口构建，同一台机、同一夹具、同一脚本） |
| 逐帧采样 | 沿用 `fgrab.exe`（`PrintWindow(PW_RENDERFULLCONTENT)` 全尺寸直抓 + QPC 时间轴，单帧约 25ms，实际采样间隔 20–45ms）；`analyze_grab` 以**首变帧锚定 onset** 统计可视步数（相邻像素差 ≥1.2）、首变→收敛跨度与 200–600ms 残余相邻差 |
| 输入注入 | Python ctypes 物理鼠标点击 / `SendInput` 键盘（`fast_press`），外部子进程 `CREATE_NO_WINDOW`；测试窗置顶 + PrintWindow 抓窗，不受外部遮挡污染 |
| 数据隔离 | 所有实例 `ORBIT_DATA_DIR` 指向 `target/tmp/` 下独立测试数据副本（复制自 `uia-probe-data`），不触碰正式实例与开发库 |
| 无头与静态验证 | `pure_logic`、`workflow`、`ui_behavior --features ui-test`（`TestAppContext` 真派发）；`cargo fmt -- --check`、`cargo clippy --offline --lib -- -D warnings`、`cargo check --offline --bins --examples`、`gpui-style-audit`（137 → 142 项守卫）、`gpui-gate` / `gpui-parity` / `ui-entry-parity` / `parity-report` / `audit-unbounded` |
| 测试运行口径 | PowerShell 直跑测试 exe，`TEMP/TMP/TMPDIR` 指向预建工作区目录（沿用 R75 结论，避免系统 Temp 下 SQLite 建库 `2570` 假失败）；`ui_behavior` 默认并行线程跑通 33/33 |

## 二、交互走查覆盖（本轮）

本轮先做**全量静态走查**（对 `src/ui/*` 原语与 `src/app/*`、`src/views/*` 全部点击/悬停/滚动/表单/加载/弹窗/切换面逐项核对动效与反馈口径），再用真窗逐帧抓帧验证有代表性的三级交互路径。

| 类别 | 本轮实测 / 复核路径 | 结果 |
| --- | --- | --- |
| 点击 | 任务行 → 详情栏；详情「截止」→ 快速日期菜单（`MenuHost` 140ms 入场）→「自定义…」→ DatePicker；命令面板 `Ctrl+P` → 输入「标签」→「标签管理」行；侧栏「关于」→ 关于页标签 | 全部命中，状态正确；DatePicker / 标签管理 / 关于页截图确认渲染正常（`r76_new_picker_open.png` / `r76_new_label_open.png` / `r76_new_about_changelog.png`，测试产物不入库） |
| 悬停 | 复核 R74/R75 结论（行列悬停即时换色、图标微动效、提示浮层 110ms 淡入 + 2px 上浮、菜单项悬停即时） | 本轮未改悬停路径，无回归 |
| 滚动 | DatePicker 滚轮扫月保持**即时**（不挂切月过渡，连续滚动不闪白）；弹层列表沿用 `scrollbar::scrolled` + `smooth_scroll` 滑行；R75 残影滚轮穿透用例仍绿 | 无回归 |
| 切换 | 关于页 4 标签（应用信息 → 更新日志）；DatePicker 面板（月历 ↔ 月选择 ↔ 年选择）；设置分区 / 详情换任务 / 日历密度档（既有 160ms `switch_reveal`） | 关于标签由 1 帧硬切改为 160ms 轻落位；日期面板同档接入 |
| 表单 | 标签管理 / 保存筛选器 / 规划今天 / 分诊 / 周回顾 / 目标回顾 / 设置的关闭入口（Esc / 遮罩 / 关闭按钮 / 完成态）统一走延迟收口：退场窗内继续渲染淡出帧，窗末才释放数据并归还焦点 | 状态机用例锁定（幂等、重开作废旧定时器、收口一次） |
| 加载 | 标签管理打开时的异步载入在退场窗内不被误清（数据释放推迟到 `finish_modal_close`）；DatePicker 不涉异步 | 正常 |
| 弹窗 | **本轮主修复**：7 个二级模态 + 2 个设置全窗浮层统一进出场姿态与遮罩淡变（详见 §三 M1）；根级对话框 / 三主浮层 / 菜单 / 选择器 / Toast 保持 R74/R75 口径 | 真窗逐帧见 §6.2 |
| 响应式 | 本轮只改绘制期姿态（opacity / `top` 偏移 / 遮罩透明度）与动画 key，不改任何布局几何、尺寸与命中区域；R75 的 900×600 / 字号 4 横向溢出 0 结论沿用（本轮未重跑） | 无布局回归面 |
| 过渡 | 二级模态入场 250ms `settle` 淡入 + 8px→0 上浮、退场 100ms 淡出；遮罩 167ms 线性淡入 / 100ms 线性淡出；关于标签 / 日期面板 160ms `switch_reveal`；减少动效全部即时落位 | 真窗实测 + 纯函数断言 |

## 三、发现的问题与修正（按影响排序）

### M1（系统性，高）二级模态弹层打开/关闭完全硬切，遮罩满格瞬切

- **现象/成因**：R74/R75 只覆盖了根级对话框（确认/评论/帮助/编辑项目，走 `ui::presence` + `dialog_card`）与三主浮层（命令面板/搜索/新建抽屉）。其余 **9 个全窗模态**——`views/date_picker.rs`（日期时间选择器，详情/新建/保存筛选器共用）、`views/label_manager.rs`、`views/saved_filter.rs`、`views/plan_day.rs`、`views/triage.rs`、`views/weekly_review.rs`、`views/review.rs` 与 `views/settings.rs` 的「同步恢复」「CSV 导入预览」——都各自渲染 `div().absolute().inset_0().occlude().bg(p.scrim)` + 卡面，打开当帧从无到有、关闭当帧从渲染树摘除：
  - 打开：背景从 0 瞬间跳到全暗、卡片「啪」地出现，与 140ms 菜单 / 250ms 对话框 / 260ms 主浮层观感割裂；
  - 关闭：单帧消失（实测 R75 基线：DatePicker 开/关各 **1 帧**、相邻差 37.4；标签管理关 **1 帧**、差 54.96），没有任何「进柔出脆」的收场；遮罩同样满格瞬切。
- **修正（共享 `ui::modal` 原语 + 9 处接入）**：
  - 新增 `src/ui/modal.rs`：
    - `ModalMotion`（`presence` + `leaving` + `seq` 代次令牌，`Copy`，渲染闭包可直接捕获）：`open()` 重置入场时钟并作废旧定时器；`begin_leave()` 首次返回本次代次、重复关闭幂等返回 `None`；`still_leaving(seq)` 供定时器醒来核对；`settle()` 收口后可再次打开。
    - `ModalClose` trait 提供统一关闭流程 `begin_modal_close(cx)`：正常路径进入 **100ms 退场窗**（`LEAVE_MS = presence::EXIT_FADE_MS`），经 `after_leave` 排后台定时器，到期且代次未变才调用实现的 `finish_modal_close`（原 `close()` 函数体整体搬入：释放数据、发 `Closed`、归焦点、notify）；`leave_wait_ms(true) == 0` 时（减少动效）当帧收口，**不进入退场窗、不留残影、不挂零时长动画**。
    - `scrim_alpha(entered_ms, left_ms, reduced)` 纯函数 + `scrim_bg(palette, motion)`：遮罩 **167ms 线性淡入**（与根级共享遮罩 `ui::scrim` 的 `FADE_MS` 同源）/ **100ms 线性淡出**；入场未满就关闭时从当前值继续收（不跳回满格）；减少动效恒实色；`NaN`/负值钳到安全值。
    - `animated_card(motion, id, card)`：按 `presence::pose()` 每帧应用淡入淡出 + `motion::dialog_rise(scale)`（8px→0 上浮，与根级对话框同一映射）；动画 id 带进退场状态与代次，每次开关都是新动画；减少动效直接返回原元素。
  - 接入方式：
    - 六个「列表/桶/预览」型模态（标签管理、保存筛选器、规划今天、分诊、周回顾、项目回顾）实现 `ModalClose`：`open()` 调 `motion.open()`；`close()` 改为 `begin_modal_close(cx)`；遮罩换 `modal::scrim_bg`、卡面换 `modal::animated_card`。逻辑收口（清空集合、发 `Closed`、归还根焦点）延后到退场窗末，与根级确认弹层「延迟收口」模型一致；周回顾「向导完成」路径因渲染期立即不再持有桶（`current_list_shared`），保留即时收口并 `motion.settle()`。分诊的键盘动作在退场窗内整体屏蔽（`motion.is_leaving()` 直接吞键），连按 `D/Delete` 不会在淡出帧里误删。
    - 日期选择器保持**逻辑立即关闭**语义：`close()` / `cancel()` / `confirm()` / 清除 统一走 `begin_leave(event, cx)`——`is_open()` 当帧 false、`Picked`/`Closed` 事件立即发出（宿主写回与快捷键守卫零延迟），视觉层仍渲染 100ms 淡出帧，退场结束后的下一帧才归还 `previous_focus`；未打开时 `cancel()` 为 no-op（不会凭空起残影）；退场窗内重复 Esc/点遮罩不再重复发事件；`confirm` 的面板复位推迟到退场窗末，淡出帧保持用户最后看到的面板。
    - 设置页两个全窗浮层（`recovery_motion` / `csv_motion`）：`open_recovery` 与 4 处 `recovery_open = true` 收口到 `show_recovery()`；6 处 `recovery_open = false` 收口到 `begin_close_recovery(cx)`；4 处 `csv_import_file = None` 收口到 `begin_close_csv(cx)`；收口点唯一（样式守卫断言全文各仅剩 1 处赋值），`finish_*` 里做逻辑收口与 notify。
- **为什么不统一改成 R75 的「逻辑立即关 + 静态残影」**：这 9 个模态关闭时清空的是自身渲染依赖的数据（列表、桶、预览表、草稿），做静态残影要么深拷贝整份快照（标题/行/高亮/选中/页脚/输入实体）要么重写 9 套 `render_exit_ghost`，收益不及复杂度；采用与根级对话框一致的 100ms 延迟收口模型，玩家感知（淡出 100ms 后消失、窗内重开不被旧定时器拆）与 R75 等价。日期选择器因宿主依赖 `is_open()` 做「选完即写回/快捷键让位」，单独保留逻辑立即关 + 退场窗渲染。

### M2（中）关于页 4 标签切换、日期选择器面板切换完全硬切

- **现象/成因**：设置分区切档与详情换任务已有 160ms `switch_reveal`（0.60→1.0 不透明度 + 4px 上移），但关于页 4 标签（应用信息 / 更新日志 / 开源许可 / 开源组件）与 DatePicker 的「月历 ↔ 月选择 ↔ 年选择」都是整块瞬时替换——分段控件/左导航在动、内容却跳变；实测基线关于标签切换仅 **1 帧**（差 9.1）。
- **修正**：
  - `app/about_view.rs`：内容列包一层 `with_animation`，动画 id 带标签序号（`about-tab-switch-{tab}`）切档即重播，闭包用 `motion::switch_reveal(progress)`（`motion::SWITCH_MS`=160ms）；减少动效直接落位。
  - `views/date_picker.rs`：面板 body 以 `date-picker-panel-{calendar|month|year}` 为动画 id 套同档 `switch_reveal`；**月份翻页/滚轮扫月保持即时**（不把动画挂在 month 键上——与主日历「滚轮翻页即时、密度档切换轻落位」口径一致，连续扫月不闪白）。

### M3（低）已确认无需改动的部分

- 按钮 / 图标钮 / 分段胶囊 / 开关拇指 / 侧栏导航指示条 / 行选中与悬停换色 / 滚动条悬停变粗：即时或既有 167–250ms 过渡，行为与档位一致。
- 骨架呼吸（900ms）、Spinner 绕行（800ms 线性）、数值滚动（400ms）、错峰揭示（18ms 步长封顶 180ms + 单项 220ms）、视图切换 / 日历翻页 / 完成闪底与勾选弹跳（280ms 单次弹簧）、Toast 入场 260ms / 退场 120ms、三主浮层 120ms 残影、菜单 / 选择器 / 提示：R74/R75 已实测，本轮未回退。
- 各弹层卡面样式（圆角、投影、宽度、焦点陷阱、Esc 与点外关闭）一律未动；仅增加绘制期姿态与遮罩透明度。

## 四、设计取舍（参考 stringers.io/motion 的吸收与排除）

- **吸收**：「进柔出脆」——入场沿用 250ms `settle` + 淡入 + 短距上浮（体感是「落位」而非「弹入」），退场收敛到 100ms 淡出，不拖尾；遮罩与卡面同时起落但各自按自己速度淡变（167ms 入 / 100ms 出）；切换轻过渡只做「微微落位 + 提亮」不做整块闪白；连续内容（滚轮扫月、滚轮翻页）保持即时，不给高频交互加过渡。
- **排除**：3D 翻转、逐帧背景模糊采样、粒子 / 彩带、>200ms 退场弹簧尾、给 9 个模态逐个做静态残影快照（成本高、回归面大）；也不把 `with_animation` 的时长归零交给 GPUI 处理（零时长除法 NaN 断言，减少动效走即时收口分支并在挂动画前显式返回）。

## 五、改动清单

| 文件 | 改动 |
| --- | --- |
| `apps/desktop-gpui/src/ui/modal.rs`（新增） | `LEAVE_MS`、`leave_wait_ms`、`scrim_alpha`、`ModalMotion`、`after_leave`、`ModalClose`、`scrim_bg`、`animated_card` |
| `apps/desktop-gpui/src/ui/mod.rs` | 注册 `pub mod modal;` |
| `apps/desktop-gpui/src/ui/presence.rs` | 新增 `Presence::entered_ms()` / `left_ms()` 访问器，`pose()` 复用 |
| `apps/desktop-gpui/src/ui/scrim.rs` | 公开 `pub const FADE_MS: u64 = 167`（二级模态遮罩同源） |
| `apps/desktop-gpui/src/views/date_picker.rs` | 接入 `ModalMotion` + `begin_leave`（逻辑立即关/退场窗/幂等/no-op 守卫）+ `scrim_bg` + `animated_card` + `is_leaving_visual()`；面板切换 `switch_reveal` |
| `apps/desktop-gpui/src/views/label_manager.rs` | `ModalMotion` 字段 + `open` 调 `motion.open()` + `impl ModalClose` + 遮罩/卡面接入 |
| `apps/desktop-gpui/src/views/saved_filter.rs` | 同上（`finish_modal_close` 保留 `date_picker.cancel`） |
| `apps/desktop-gpui/src/views/plan_day.rs` | 同上 |
| `apps/desktop-gpui/src/views/triage.rs` | 同上 + 退场窗内键盘动作整体屏蔽 |
| `apps/desktop-gpui/src/views/weekly_review.rs` | 同上 + 向导完成路径即时收口（`motion.settle()`） |
| `apps/desktop-gpui/src/views/review.rs` | 同上 |
| `apps/desktop-gpui/src/views/settings.rs` | `recovery_motion` / `csv_motion` + `show_recovery` / `begin_close_*` / `finish_close_*` 唯一收口点 + 两浮层遮罩/卡面接入 |
| `apps/desktop-gpui/src/app/about_view.rs` | 关于标签内容切换 `switch_reveal`（`about-tab-switch-{tab}`） |
| `apps/desktop-gpui/tests/pure_logic.rs` | 新增 `r76_modal_motion_scrim_and_reentry_contract`（退场窗同源 / 遮罩淡变曲线 / 减少动效 / 代次状态机与幂等重入） |
| `apps/desktop-gpui/tests/ui_behavior.rs` | 新增 `secondary_modal_close_window_is_delayed_idempotent_and_reentrant`（`ModalClose` 延后收口 / 退场窗内幂等 / 重开作废旧定时器 / 收口一次 + `animated_card`/`scrim_bg` 退场窗内可渲染）与 `date_picker_modal_leave_window_and_reentry`（`is_open` 立即 false + 视觉退场窗 + 窗内重开存活 + 到期干净卸载） |
| `perf-metrics/gpui-style-audit.mjs` | 137 → 142 项：新增 R76 原语守卫（1）、日期选择器接入守卫（1）、切换轻过渡守卫（1）、六辅助模态接入守卫（1）、设置两浮层唯一收口守卫（1） |

## 六、验证结果

### 6.1 自动化与静态门禁

| 检查 | 结果 |
| --- | --- |
| `cargo fmt -- --check` | **0** |
| `cargo clippy --offline --lib -- -D warnings` | **0**（首轮抓出 `derivable_impls` / `needless_borrow` 各 1 处，已修并复跑） |
| `cargo check --offline --bins --examples` | **0**（无警告） |
| `pure_logic` | **241 passed / 0 failed**（+1：`r76_modal_motion_scrim_and_reentry_contract`） |
| `ui_behavior --features ui-test` | **33 passed / 0 failed**（+2；默认并行线程跑通） |
| `workflow` | **4 passed / 0 failed** |
| `node perf-metrics/gpui-style-audit.mjs` | **142/142**（137 + 5，含「七个二级模态无硬切遮罩 / 设置浮层唯一收口点」） |
| `gpui-gate --gate` / `gpui-parity` / `ui-entry-parity` / `parity-report` / `audit-unbounded --gate` | 14 项 OK / 138·24·15 OK / OK / 14/14 OK / 0 命中 |
| debug 构建 | `cargo build --offline --bins` 0；`target/debug/orbit-gpui.exe` 89,395,712 B |

### 6.2 真窗逐帧曲线（PrintWindow 直抓，onset 锚定，相邻差阈值 1.2）

同一脚本（`target/tmp/r76_verify.py`，不入库）分别跑 R75 收口构建（旧基线）与本轮最终 debug 构建：

| 场景 | R75 基线（旧） | R76 最终构建（新） |
| --- | --- | --- |
| 日期选择器打开（详情「截止」→ 快速菜单 →「自定义…」） | **1 步**：84.6ms，相邻差 37.4（单帧硬切） | **4 步**：61.2 → 240.0ms（约 179ms 跨度），相邻差 15.71 → 16.45 → 12.42 → 7.66（淡入 + 上浮，逐步收敛） |
| 日期选择器 `Esc` 关闭 | **1 步**：30.1ms，相邻差 37.4（单帧瞬切） | **3 步**：27.6 → 158.2ms，相邻差 6.2 → 29.46 → 19.92；200–600ms 残余相邻差 **0.0** |
| 标签管理打开（命令面板 →「标签管理」） | 4 步：59.4 → 170.5ms（含打开后的异步载入刷新，不能单独归因动画） | **4 步**：80.5 → 241.4ms，相邻差 16.27 → 15.83 → 12.5 → 4.81 |
| 标签管理 `Esc` 关闭 | **1 步**：26.7ms，相邻差 54.96（单帧瞬切） | **3 步**：29.0 → 133.2ms，相邻差 2.45 → 30.88 → 29.93；200–600ms 残余相邻差 **0.0** |
| 关于页标签切换（应用信息 → 更新日志） | **1 步**：68.5ms，相邻差 9.1（单帧硬切） | **5 步**：50.6 → 231.3ms，相邻差 7.35 → 4.95 → 5.01 → 3.63 → 3.6 |

- 关闭后状态核对（UIA）：DatePicker 关闭后「确定」按钮消失；标签管理关闭后「标签管理」对话框条目消失——均为 `true`。
- 快照留证（`target/tmp/r75_shots/`，不入库）：`r76_new_picker_open.png`（遮罩 + 居中日期卡正常）、`r76_new_picker_closed.png`、`r76_new_label_open.png` / `_closed.png`、`r76_new_about_changelog.png`；结果 JSON 为 `r76_new_verify.json` / `r76_old_verify.json`。
- 采样说明：`fgrab` 在本机约 20–45ms/帧（PrintWindow 全尺寸），100ms 退场窗内只能采到 2–3 帧，步数少于 250ms 入场属采样率边界；收敛后残余相邻差 0.0 证明无尾帧残留或二次跳动。

## 七、环境边界（如实登记）

- 本轮仅以 **debug 构建**完成真窗与无头验证，未重打 release 构建 / 安装包，未重跑 release 到屏几何探针与 20k 性能记分板（`gpui-gate` 已通过）；未在 macOS / Linux 真机验收。
- 未改动布局几何与静态终态像素，响应式（900×600 / 字号 4 / 窄窗）沿用 R75 实测结论、本轮未重跑；移动端活跃壳 `apps/mobile-cmp` 未改动、未做手机真机验证。
- 全局 `theme::set_reduced_motion_override` 在并行测试下会影响同进程其它 `with_animation` 用例（GPUI 在 `cx.reduce_motion=false` 但业务侧时长归零时触发 `animated value should be finite` 断言）；本轮新增的无头用例不切 `Some(true)` 覆盖，减少动效分支由 `leave_wait_ms(true)==0`、`scrim_alpha(.., true)==1` 纯函数断言覆盖，`ui_behavior` 并行 33/33 全绿。
- 本轮未改 `ui/menu.rs` / `ui/tooltip.rs` / `ui/toast.rs` / 三主浮层的退场残影模型；`command_palette.rs` 与 `app.rs` 退出遮罩仍保留各自既有 `bg(p.scrim)`（前者为活体浮层遮罩 + 残影用 `pose.scrim`，样式守卫按七个二级模态范围断言，不误伤）。
- 测试探针脚本与截图均在 gitignore 的 `apps/desktop-gpui/target/tmp/`（`r76_verify.py`、`r76_new_verify.json`、`r76_old_verify.json`、`r75_shots/r76_*`），不入库。

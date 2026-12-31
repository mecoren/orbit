# 79 GPUI R75：浮层非阻塞退场与 Toast 平滑重排深化（2026-12-31）

> 目标：承接 R74（`docs/78`，入场姿态 / 单次弹簧 / 错峰线性时钟 / 日历切档过渡），对 GPUI 桌面壳做深化走查，集中攻克 R74 未闭环的四类残余问题——**浮层关闭硬切、关闭后立即可重入但旧定时器会误拆新会话、Toast 退场卡在淡出完成后才由 ticker 边界摘除导致的延迟跳位、以及「减少动效」模式下的残余退场帧**。只吸收 stringers.io/motion 与 Arke/Argus 体系相容的连续重排、短距位移与平滑退场，不引入 3D、逐帧毛玻璃、粒子或长按弹簧尾。
>
> 基准与边界：布局以 Tauri 参考壳为准，组件 / 样式 / 动效 / 性能以 Argus/Arke 为基准；Tooltip 保持 flyout 底 ink 字；不改静态终态像素、不改布局几何、不改高频悬停即时反馈；菜单与 Tooltip 关闭保持即时（输入即时性优先）。GPUI 是**桌面壳**，本轮「移动端」口径仅为**窄窗 + 键盘/触控等价可达性**验证；活跃移动壳为 `apps/mobile-cmp`（Compose Multiplatform + Miuix），本轮未改动移动壳，不虚报手机真机覆盖。

## 一、测试环境与方法

| 项 | 说明 |
| --- | --- |
| 真机环境 | Windows 交互会话（session 1，175% DPI，逻辑窗 1280×832，物理客户区约 2240×1456）；debug 构建（MSVC 14.51 / Rust 1.100.0，`--features ui-test`） |
| 被测二进制 | 产品真窗走查用 `apps/desktop-gpui/target/tmp/r75-rustfix.exe`（10:56 编译，已核对 mtime 晚于全部 R75 产品 `src/**/*.rs`，之后仅做 rustfmt 纯格式调整）；无头测试用 11:38 及收尾修正后重编的集成测试二进制（绑定最终格式化源码） |
| 逐帧采样 | 自研 `fgrab.exe`（C++，MSVC `/O2`）：改为 **`PrintWindow(hwnd, …, PW_RENDERFULLCONTENT)` 直抓目标窗口全尺寸内存 DC 再 `StretchBlt` 缩放**，单帧约 25ms（实测约 30fps），产出带 QPC 时间戳的 BMP 序列与 JSON 时间轴；窗口设 `HWND_TOPMOST` 并叠加 PrintWindow，保证画面 100% 来自被测窗口自身，不受同屏其他窗口遮挡污染 |
| 曲线分析口径 | **onset 锚定**：以 `fgrab` 自身 QPC 时间轴找首个相邻像素差 ≥1.2 的变化帧作为 0ms，统计到终态收敛（与末帧差 <0.5 且后续相邻差 <0.5）的可视步数、首变到收敛跨度与收敛后最大相邻差；规避跨进程 `time.time()` 与文件 mtime 对时漂移 |
| 输入注入 | Python ctypes 物理点击 + 键盘发送（`fast_press`），所有外部子进程（测试 App、`uia_cli`、`fgrab`）一律以 `CREATE_NO_WINDOW`（`0x08000000`）启动防止控制台窗口抢前台与退出后焦点回弹（**不加** `SW_HIDE` startupinfo，避免 GPUI 主窗继承隐藏）；测试前先真实点击侧栏「全部任务」建立 GPUI 内部 FocusHandle；快捷键采用「发送后安静等待 ≥250ms 再单次查 UIA、最多重试 3 次」的低频检查，禁止 40ms 密集 UIA 轮询饿死主线程 |
| 数据隔离 | 全部实例使用 `ORBIT_DATA_DIR` 指向 `target/tmp/` 下独立测试数据副本；全程**未触碰用户正在运行的正式实例 `orbit.exe`（PID 17672）**，收尾只清理本探针自行启动且已 `terminate` 的测试进程 |
| 无头与静态验证 | `pure_logic`、`workflow`、`ui_behavior`（`--features ui-test`）集成测试；`cargo fmt -- --check`、`cargo clippy --offline --lib -- -D warnings`、`cargo check --offline --bins --examples`、`gpui-style-audit`（137 项守卫）与仓库 parity / gate 门禁 |

## 二、交互走查覆盖（真实窗口）

| 类别 | 实测路径 | 结果 |
| --- | --- | --- |
| 点击 | 勾选任务完成 → 出现含「撤销」按钮的轻提示 → 点「撤销」；真实右键首行任务打开 F3 右键菜单（14 个 MenuItem：快捷日期 6 宫格、优先级 6 宫格、子菜单、删除任务等）→ Esc 关闭；Toast 右上角 `×` 关闭；新建抽屉脏草稿确认条「继续编辑 / 放弃」点击 | 全部命中且状态正确：勾选后行像素差 5.4、撤销后回到初始（差 0.21）且撤销 Toast 消失；右键菜单 Esc 关闭后与打开前基线像素差仅 0.04 |
| 悬停 | 悬停侧栏「统计」图标 0.9s → 出现 `统计` 提示浮层 → 移开消失；悬停 Toast 卡 5.2s 保持不自动消失 → 分步移回窗口内空白标题栏后 3.4s 内自动退场 | 正常（Tooltip 为 flyout 底 ink 字；UIA 中 Tooltip 非 ToolTip controlType 50021，故以截图确认）；Toast 悬停暂停/恢复语义正确 |
| 滚动 | 残影播放期间对底层列表派发滚轮（无头 `ui_behavior` 测试） | 残影零 hitbox、滚轮穿透底层正常滚动，不被残影截获 |
| 切换 | 侧栏 `Ctrl+P` / `Ctrl+K` / `Ctrl+N` 交叉切换、`Esc` 关闭后立即开另一浮层、关闭 120ms 窗口内重开同一浮层；键盘 Tab 遍历 `未完成 → 已完成 → 今天 → 计划内` | 重入零串扰，焦点链正常；模态打开时背景 UIA `IsOffscreen` 在关闭后偶发滞后，探针用 2px 窗口微移触发几何同步恢复（仅测试辅助，非产品缺陷） |
| 表单 | 新建抽屉输入脏标题 → `Esc` 弹出内联「放弃 / 继续编辑」确认（抽屉不关）→ 点「继续编辑」确认消失 → 再按 `Esc` 确认重现（证明草稿保留）→ 点「放弃」平滑退场 → 重开抽屉 | 重开后无确认条、标题已清空、直接 `Esc` 不再弹确认；表单状态清理与退场解耦正确 |
| 弹窗 / 对话框 | 命令面板（`Ctrl+P`）、全局搜索（`Ctrl+K` 并输入 `0005` 关键字）、新建抽屉（`Ctrl+N`）、快捷键帮助（`Shift+/`）、设置页（`Ctrl+,`）、F3 右键菜单 | 前三个浮层关闭均为 120ms 平滑退场；帮助弹窗开关正常（像素差 46.69）；设置页正常打开 |
| 响应式 | 900×600 逻辑最小窗下 main / 命令面板 / 全局搜索 / 新建抽屉横向溢出检查；请求 760×560；最大字号档 4（`ORBIT_START_FONT_SIZE=4`）下 900×600 main 与抽屉 | 900×600 四个场景横向溢出**全部 0**；字号 4 下 main/抽屉溢出也**全部 0**（侧栏自动折为 52px 图标轨道栏、页头收窄、抽屉字段/标签正常换行）；请求 760 宽被 OS `WM_GETMINMAXINFO` 夹回最小窗物理宽 1599（桌面最小窗约束真实生效，如实登记） |
| 减少动效 | 开启减少动效后命令面板 `Esc` 关闭、抽屉关闭、Toast 点 `×` | 面板 1 个可视步、跨度 0.0ms、零残影；抽屉立即关；Toast 下一次 UIA 查询即由 2 变 1，无退场尾帧 |

> 留证截图与帧序列均在 gitignore 的 `apps/desktop-gpui/target/tmp/`（如 `real-ctx-open.png`、`real-tooltip-hover.png`、`v-900-*.png`、`v-900-font4-main.png`、`r75_shots/v-*`），结果 JSON 为 `r75_func_v9.json`、`r75_verify_r75_trans_v8.json`、`r75_verify_r75_resp_v7.json`，均不入库。

## 三、发现的问题与修正（按影响排序）

### M1（系统性，高）命令面板 / 全局搜索 / 新建抽屉关闭完全硬切，且关闭即释放交互但视觉瞬间抽空

- **现象与成因**：R74 只补了入场姿态，三处主浮层关闭时直接把 `open` 置 false 并在当帧从渲染树移除——像素在 1 帧内全部跳回背景（R74 基线关闭曲线仅 1 帧瞬切、相邻帧差约 50–57），视觉上「啪」地抽走，与 140–260ms 的柔和入场不对称。
- **修正（非阻塞静态残影退场模型）**：
  - 新增 `motion::OVERLAY_EXIT_MS = 120`、`ExitKind::{Center, Drawer}` 与纯函数 `motion::overlay_exit_pose(left_ms, kind, reduced) -> ExitPose { opacity, scrim, rise, slide_x, done }`：`opacity`/`scrim` 线性 `1-t`，居中浮层（`Center`）附带 `-4px * ease_in(t)` 轻微上收，抽屉（`Drawer`）附带 `12px * ease_in(t)` 向右收拢。
  - **交互状态立即生效**：`close()` 当帧把 `open` 置 false、释放 `intercept_keystrokes`、清业务草稿/最近态、发 `Closed` 事件或调 `restore_root_focus` 把焦点还给根节点——不等 120ms 播完。业务命令零延迟。
  - **视觉残影与活体完全隔离**：关闭前抓取纯文本快照（关键词、前 8 行文本与高亮区间、选中底色、分组头、页脚；抽屉记录标题快照、搜索记录过滤 chip/最近搜索/底部计数），由 `render_exit_ghost` 渲染**纯静态快照**：零 `.id()` / role / aria_label、零 `.occlude()`、零监听器、零 `.hover`/`.cursor_pointer`、零 `track_focus`/`focus_trap`、零 `track_scroll`，且**绝不放入 `InputState`/`DatePicker` 等输入实体**。GPUI 静态元素不生成 hitbox，点击/滚轮直接穿透底层。
  - **帧推进**：仅残影在场时调用 `window.request_animation_frame()`，只标脏当前 `CommandPalette`/`SearchOverlay`/`CreateDrawer`/`ToastHost` Entity，不触发整树重建。

### M2（高）关闭动画窗口内快速重开 / 交叉切换：旧关闭定时器误拆新会话（重入竞态）

- **现象与成因**：引入延迟 120ms 摘层后，若在 120ms 内重新打开同一浮层，旧的关闭定时器醒来会无条件下清 `leaving_at`/关状态，把刚打开的新会话拆掉（用户体感「按了快捷键闪一下又没了」）。
- **修正**：三浮层与 Toast 统一引入代次令牌 `leave_seq: u64`（Toast 用按 id 的精确移除 + leaving 状态守卫）。`open()` 与 `close()` 均递增 `leave_seq` 并在 `open()` 清掉旧残影；`close()` 排 `motion::EXIT` 后台定时器，醒来后仅当 `this.leave_seq == seq && this.leaving_at.is_some()` 才清残影并 `cx.notify()`。
- **真窗验证**：残影未播完立即 `Ctrl+P`→Esc→`Ctrl+K` 成功开搜索；搜索 Esc→`Ctrl+N` 成功开抽屉；抽屉关闭后 120ms 内重开并跨过旧定时器触发点仍保持打开；逻辑关闭在下一次 UIA 查询时已生效。

### M3（高）Toast 退场三处割裂：淡出 167ms 与摘除时刻脱节、栈位延迟跳变、退场卡仍可交互并叠双动画

- **现象与成因**：
  1. 旧退场用 `toast-out` 动画淡出，但实体从列表移除由 ticker 边界或固定延时驱动（硬编码 167ms 与 `motion::EXIT` 120ms 不一致），出现「已经淡没的空盒在原地停留，随后下方卡片突然跳上来」。
  2. ticker 同时负责停留倒计时和摘除，悬停/新到期/手动关闭交错时节奏不可控；`self.ticker` 布尔标记会被误复位导致重复起 ticker。
  3. 正在退场的 Toast 仍挂 hover/click/`occlude` 与入场动画，退场中用户再点 `×` 或悬停会触发重复逻辑。
- **修正**：
  - **精确时长单源**：`LEAVE_DURATION_MS = motion::EXIT.as_millis() as u64`（120ms），纯函数 `toast_exit_pose(elapsed_ms, reduced)`；`dismiss`、溢出挤占、停留到期统一收口到 `begin_leave_by_id` → `schedule_leave_removal` 排精确 120ms 移除定时器（`leave_ms(reduced)=0` 时当场 `retain` 移除）。
  - **停留与退场合账**：`advance_dwell_reporting` 只扣减非退场且未悬停卡的 `remaining_ms`，新到期卡返回 `newly` id 列表交给移除调度；`set_hover` 仅对未退场卡重置停留；`self.ticker` 只在 ticker 自身退出时置 false。
  - **连续槽位收起（无延迟瞬跳）**：非退场卡在外层 `.on_prepaint` 实测卡高存入 `heights: Rc<RefCell<HashMap<u64, f32>>>`；退场卡槽位用 `h(h0*pose.slot).mb(px(-8.*(1.-pose.slot))).overflow_hidden()`——负下边距精确抵消列表 `.gap(px(8.))`，让上方腾出的空间随退场进度连续收起；内层卡片做 `left(pose.offset_x)`（0→24px 向右轻滑出）+ `.opacity(pose.opacity)`。退场卡不再挂 `occlude`/hover/click，移除旧 `toast-out` 双动画，仅在有活动退场卡时 `window.request_animation_frame()`。
  - **栈方向事实说明**：Toast 栈锚定右下、卡从上往下排；点掉上方那张时，下方卡槽顶位置不变（实测 `sibling_top_shift_px == 0`，上方空间向上收起），不会出现下方兄弟卡下跳或先跳后稳。

### M4（中）「减少动效」模式下仍有退场残影 / 时长归零引发 GPUI 内部 NaN 断言风险

- **现象与成因**：一是减少动效开启时浮层/Toast 若仍设 `leaving_at` 或留退场卡，会残留 1 帧以上幽灵画面；二是 GPUI 0.3 的 `with_animation` 只看 `cx.reduce_motion()` 决定是否跳过除法，若仅切业务侧 `theme::set_reduced_motion_override` 而没同步 `cx.set_reduce_motion`，`motion::duration` 归零会被 GPUI 除以 0 得 NaN，触发 `debug_assert!(delta.is_finite())`（测试 `toast_host_removes_on_exact_exit_not_ticker_boundary` 首跑实测踩中）。
- **修正**：`reduced_motion()` 为 true 时三浮层 `close()` 不设 `leaving_at`、零残影当帧消失；Toast `leave_ms(reduced)=0` 当场移除。测试与生产 `app.rs` 一致，在切换减少动效 override 时同步 `cx.set_reduce_motion(...)`（用例结束恢复 `false`）。

### M5（低）已确认无需改动的部分

- 菜单与 Tooltip **关闭保持即时**（不做退场残影）：输入路径（方向键切换菜单、鼠标离开提示即点下一处）优先于视觉尾巴。
- 入场侧沿用 R74 成果不回退：命令面板/搜索 260ms 单次弹簧入场、菜单 140ms 淡入+4px 上浮、提示 110ms 淡入+2px 上浮、对话框 presence 入场/退场、Toast 260ms 弹簧入场（`toast-in`，不透明度不随弹簧过冲）。
- 视图切换 180ms 方向位移、日历切档 160ms `switch_reveal`、分段胶囊滑动、开关拇指、侧栏指示条、`smooth_scroll` 滚轮滑行均保持现状。
- 本轮**未改对话框卡（确认/帮助/评论）的退场**：其原有 presence 退场模型在 R74 已对齐 167ms 窗，本轮真窗 `Shift+/` 帮助与右键菜单开关实测正常。

## 四、设计取舍（参考 stringers.io/motion 的吸收与排除）

- **吸收**：连续重排（Toast 槽位随高度连续收起，不做「淡出完再瞬移」）、退场短距方向延续（居中浮层轻微上收、抽屉顺原滑入方向向右收 12px、Toast 向右滑出 24px）、时长与入场轻重对称但更快（入场 250–260ms，退场统一 120ms ease_in 位移 / 线性透明，符合「进柔出脆」的现代桌面动效节奏）。
- **排除**：3D 翻转、逐帧背景模糊采样、粒子/彩带、超过 200ms 的退场弹簧尾（退场拖尾会让用户对「到底关了没」产生不确定，且拉长重入竞态窗口）。
- **为什么残影用纯静态快照而不是把活组件留着淡出**：活组件含 `InputState`/`focus_trap`/`track_scroll` 与业务回调，即便加 `occlude` 也会抢焦点或拦滚轮；纯静态快照从结构上（无 hitbox、无 id、无监听器）保证了「看得见淡出、摸不着也点不着」。

## 五、改动清单

| 文件 | 改动 |
| --- | --- |
| `apps/desktop-gpui/src/ui/motion.rs` | 新增 `OVERLAY_EXIT_MS = 120`、`ExitKind`、`ExitPose`、`overlay_exit_pose`（复用 `ease_in`、`NUDGE`、`PAGE_ENTER_SHIFT` 常量体系，reduced 第 0ms 即 `done`） |
| `apps/desktop-gpui/src/ui/toast.rs` | 引入 `LEAVE_DURATION_MS`、`leave_ms`、`toast_exit_pose`、`advance_dwell_reporting`；`ToastEntry.leaving_at`；`ToastHost.heights` 实测高度缓存与 `len()`/`is_empty()`；精确 120ms 移除定时器；退场槽位负下边距收起 + 内层右移淡出；退场卡去交互与旧 `toast-out` 双动画 |
| `apps/desktop-gpui/src/views/command_palette.rs` | `leaving_at`、`leave_seq`、`exit_keyword`、`exit_rows` 快照；`close` 立即释放交互 + 静态残影 + 代次守卫定时器；`is_leaving()` 与零 hitbox 的 `render_exit_ghost` |
| `apps/desktop-gpui/src/views/search.rs` | `leaving_at`、`leave_seq` 与 `exit_*` 快照（关键词/前 8 命中/选中/过滤 chip/最近搜索/footer 计数）；`close_impl` 统一收口全部 6 处关闭与遮罩点击；`is_leaving()` 与 `render_exit_ghost` |
| `apps/desktop-gpui/src/views/create.rs` | `leaving_at`、`leave_seq`、`exit_title`；`open` 清残影；`close` 幂等守卫 + 立即释放 Esc interceptor / 重置草稿 / `restore_root_focus` + 静态残影与代次定时器；`is_leaving()` 与 `render_exit_ghost`（右侧 560 宽纯静态抽屉，不含日期/输入实体与 focus_trap） |
| `apps/desktop-gpui/tests/pure_logic.rs` | 新增 `overlay_exit_pose_curves_and_reduced_motion_contract`、`toast_exit_pose_and_leave_duration_alignment`（收尾去 1 处 `u64` 冗余 cast） |
| `apps/desktop-gpui/tests/ui_behavior.rs` | 新增 `command_palette_exit_window_nonblocking_and_reentrant`（`is_open` 立即 false、残影期滚轮穿透、50ms 重开跨旧定时器存活、最终干净摘层）；`toast_host_removes_on_exact_exit_not_ticker_boundary` 同步 `cx.set_reduce_motion` 并扩减少动效用例；收尾去新增测试中 1 处 `redundant closure` |
| `perf-metrics/gpui-style-audit.mjs` | R73 Toast 守卫锚点更新为 `LEAVE_DURATION_MS`；新增 4 条 R75 守卫（退场曲线统一且禁 167ms 硬编码、三浮层 `leaving_at`/`leave_seq` 顺序契约、`render_exit_ghost` 函数体禁 `occlude`/`focus_trap`/`on_click`/`on_mouse_down`/`track_focus`/`track_scroll`、Toast 精确移除/负 mb 槽收起/无 `toast-out`/新测试登记） |

## 六、验证结果

### 6.1 自动化与静态门禁

| 检查 | 结果 |
| --- | --- |
| `cargo fmt -- --check` | **0**（EXIT=0） |
| `cargo clippy --offline --lib -- -D warnings` | **0**（EXIT=0） |
| `cargo check --offline --bins --examples` | **0**（EXIT=0，23.59s 完成，无警告） |
| `clippy --features ui-test --test ui_behavior --test pure_logic -- --cap-lints warn`（增量复核本轮新增测试代码） | 本轮新增行段（`ui_behavior` ≥1868、`pure_logic` ≥6618）告警 **0**（首轮抓出的 1 处 `redundant_closure` 与 1 处 `unnecessary_cast` 已修掉并重跑测试确认；未改动的存量旧测试行仍有告警，详见 §七） |
| `pure_logic`（PowerShell 直跑 + 预建工作区 `TEMP` 目录） | **240 passed / 0 failed**（含新增 2 条与 `master_password_*` 全过） |
| `ui_behavior --features ui-test` | **31 passed / 0 failed**（含新增重入/滚轮穿透测试与 Toast 精确退场测试） |
| `workflow` | **4 passed / 0 failed** |
| `node perf-metrics/gpui-style-audit.mjs` | **137/137**（R74 133 + 新增/调整共 4 条 R75 守卫） |
| `gpui-gate --gate` / `gpui-parity` / `ui-entry-parity` / `scripts/parity-report.mjs` / `audit-unbounded` | 14 项 OK（20k 674ms / 96.7MB，50k 499ms / 114.5MB，p95 0.44ms）/ OK（138/24/15）/ OK / **14/14 OK** / 0 命中 |

### 6.2 真窗逐帧曲线（PrintWindow 直抓，onset 锚定，相邻差阈值 1.2）

| 场景 | 可视步数（差 ≥1.2） | 首变到收敛跨度 | 收敛后最大相邻差 | 相邻帧差序列（首变起 → 收敛） |
| --- | --- | --- | --- | --- |
| 命令面板 `Esc` 关闭 | **4** | **102.5ms** | **0.0** | 31.006 → 35.694 → 24.547 → 0.0（对比 R74 基线 1 帧瞬切 diff≈50–57） |
| 全局搜索（含关键词 `0005` 与结果行）`Esc` 关闭 | **5** | **130.9ms** | **0.0** | 38.198 → 38.193 → 31.879 → 15.201 → 0.0 |
| 新建抽屉干净草稿 `Esc` 关闭 | **5** | **133.8ms** | **0.0** | 11.313 → 19.156 → 19.818 → 9.851 → 0.0 |
| 减少动效：命令面板 `Esc` 关闭 | **1** | **0.0ms** | **0.0** | 10.644 → 0.0 → 0.0（纯单帧瞬切，零残影） |

- 以动作墙钟锚定的独立采样批次（`r75_verify_r75_trans_v8.json`）同样确认：面板/搜索/抽屉在 200–600ms 窗口的 `max_late_adj_diff` 均为 **0.0**（无残余闪烁或二次跳动）。
- Toast 点上方 `×`：活跃变化帧位于 65.9–143.5ms，之后相邻差收敛至 `0.074`（采样量化级噪声，无延迟跳变）；关闭数精确 `2 → 1`，下方「云同步失败」卡保留且 `sibling_top_shift_px = 0`。
- 抽屉「放弃」脏草稿退场：在 180.2ms 处收敛至 0，`max_late_adj_diff_200_600ms = 0.0`。
- 抽屉 Esc 后 **20ms** 物理点击被残影盖住的侧栏「统计」：成功切到统计页（内容区与全部任务基线差 11.49）且抽屉保持关闭（`passthrough_drawer_still_closed = true`）——视觉残影完全可穿透。

## 七、环境边界与对 R74 旧结论的修正（如实登记）

- **推翻 R74「SQLite 新建库必报 2570/PermissionDenied」结论**：`pure_logic` 的 `master_password_*` 与 `workflow` 4/4 在**通过 PowerShell 直接启动测试 exe、并把 `TEMP`/`TMP`/`TMPDIR` 指向预先创建的工作区内目录**（如 `target/tmp/r75-final-temp`）时全部通过。此前失败是因为经 Python `subprocess` 包一层并把临时文件落到 `C:\Users\A\AppData\Local\Temp` 触发 `create_dir_all` 权限拒绝，非 SQLite 本身在本机不可用。
- **推翻 R74「键盘 SendInput 不能送达 GPUI」结论**：快捷键此前送不到，实为四个工具链叠加因素：① Python 启动 console 子进程弹出控制台抢前台、子进程退出后焦点回弹到 WorkBuddy/其他窗口（修法：`CREATE_NO_WINDOW`，且不可给 GUI 传 `SW_HIDE` startupinfo）；② 桌面残留全屏置顶 PixPin 截图遮罩盖在测试窗上方截走物理输入（修法：测试窗 `HWND_TOPMOST` + PrintWindow 抓窗不抓屏）；③ 仅 OS 前台但 GPUI 内部无子 FocusHandle 聚焦时快捷键被丢（修法：先真实点击侧栏「全部任务」）；④ 每 40ms 一次的全树 `uia_cli FindAllBuildCache` 占用 GPUI 主线程处理 accesskit 请求导致丢键（修法：低频检查 + 重试上限）。本轮所有键盘路径（`Ctrl+P`/`Ctrl+K`/`Ctrl+N`/`Esc`/`Shift+/`/`Ctrl+,`/`Tab`）均已在真实窗口实测走通。
- **抓帧工具链修正**：旧 `fgrab` 抓屏幕区域 `StretchBlt(GetDC(NULL))` 会把中途弹出的其他窗口（实测抓到会话中弹出的 `Wait Home` 习惯追踪窗口）拍进去，制造 239ms 处 32.9 假峰与 7.86 假残差；改 `PrintWindow(PW_RENDERFULLCONTENT)` 后三类曲线全部干净收敛到 0.0。该 `fgrab` 仅位于 `target/tmp/`，不入库。
- **四个启动截图钩子未呈现（仅测试辅助，非本轮产品改动）**：`ORBIT_START_TOOLTIP` / `ORBIT_START_TASK_MENU` / `ORBIT_START_MENU=more` / `ORBIT_START_CONFIRM` 在本会话启动后未显示出对应 UI（`ORBIT_START_TOAST` 正常；从窗口出现第 0ms 连续抓 3.5s 也未出现，代码位于 `src/app.rs:4784–4889` 渲染段，本轮未改该钩子逻辑）。已改用**真实右键、真实悬停、真实 `Shift+/` 与 `Ctrl+,`** 等价完成右键菜单、Tooltip、对话框与设置验证。
- **760 宽窗口未单独成立**：请求 760×560 时窗口被 `WM_GETMINMAXINFO` 夹回最小窗尺寸（物理 `[60,40,1599,1062]`），故 `w760_*` 数据与 900×600 相同，不虚报 760 独立窗覆盖。
- **测试目标范围说明**：本轮未重跑 `cargo test --lib` 单元测试 harness（单独编译 lib 单测时单个 `rustc`/`clippy-driver` 跑 >10 分钟未完成——实测 `clippy --lib --tests` 中 lib 单测 target 单个进程烧 348s CPU 仍未结束，且同机有其他并发会话编译抢 CPU，为避免占锁超时主动终止并精确清理了本批进程树；新增纯函数断言全部放在 `pure_logic` 并已通过）。全量 `clippy --features ui-test --lib --tests -- -D warnings` 会命中测试代码存量 lint（`redundant closure`/`needless_borrow`/`useless_vec` 等，存量旧测试行 72 处；本轮新增的 2 处已修掉并以 `--cap-lints warn` 复核新增行段告警为 0，剩余旧测试 lint 不在本轮动效修改范围，不为凑 clippy 全绿制造无关测试文件噪音）；产品代码以 `cargo clippy --offline --lib -- -D warnings` 为准（已通过，EXIT=0）。
- **构建与平台边界**：本轮真窗与测试均基于 debug 构建（含全部 R75 产品代码），未重跑 release 构建、release 到屏几何探针与 20k 性能记分板（`gpui-gate` 已通过）；未在 macOS/Linux 实测；未改 `apps/mobile-cmp` 移动壳、未做手机真机验证；`TaskStop` 只杀外层 shell 不杀子进程树，后台 cargo 任务取消后需额外核对并清理本批残留的 `cargo`/`rustc` 子进程。

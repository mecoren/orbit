# 78 GPUI R74：核心交互全量走查与动效体系修正（2026-12-31）

> 目标：在测试环境对 GPUI 桌面壳的核心功能与主要交互路径（点击 / 悬停 / 滚动 / 切换 / 表单 / 加载 / 弹窗 / 响应式 / 过渡动画）逐项实测，把「生硬、卡顿或不符合设计语言」的动效系统性问题找出来并集中修正；参考 stringers.io/motion 的现代运动设计（弹簧落位、入场姿态、错峰揭示、内容切换轻过渡），只取能提升体验且不损性能与可用性的部分。动效常量沿用 Arke/Argus 设计语言（120/180ms、NUDGE 4、ease_out/ease_in/ease_move），不引入装饰性噱头。

## 一、测试环境与方法

| 项 | 说明 |
| --- | --- |
| 真机走查 | Windows 交互会话（session 1，175% DPI，逻辑窗 1280×832）；debug 构建 `target/debug/orbit-gpui.exe`（`build_gpui.bat` 同款 MSVC 环境，见 §五 环境边界） |
| 输入注入 | 自写 Python 探针（`target/tmp/motion_probe.py`，ctypes + `SendInput`）真实驱动鼠标：悬停 / 左键 / 滚轮 / 拖拽；`PrintWindow(PW_RENDERFULLCONTENT)` 截图（原生分辨率 2264×1468，裁剪定位坐标） |
| 数据隔离 | 所有启动指向 `target/tmp/*` 下的测试副本（复制自 `target/tmp/parity-fixture` 的 `orbit.db`），不触碰开发库与正式库 `cn.wait.orbit` |
| 无头验证 | `cargo test --test pure_logic`（动效纯函数与全量逻辑）、`--test workflow`、`--test ui_behavior --features ui-test`（TestAppContext 真派发键鼠/滚轮） |
| 结构验证 | `cargo fmt -- --check`、`cargo clippy --lib -- -D warnings`、`cargo check --bins --examples`、`gpui-style-audit`（133 项守卫） |
| 键盘边界 | 本会话 `SendInput` 键盘事件不能送达 GPUI 窗口（鼠标注入正常，`SetForegroundWindow` 后键入无效）——键盘路径改由 `ui_behavior` 无头测试与 `ORBIT_START_*` 启动钩子覆盖，如实登记 |

## 二、交互走查覆盖（真实窗口）

| 类别 | 实测路径 | 结果 |
| --- | --- | --- |
| 点击 | 任务行 → 选中并打开详情栏 / 切换另一行 → 详情内容切换；勾选框完成 → 行闪底 + 轻提示（含撤销）；视图切换器（列表/看板/日历/表格/矩阵）；`新建` 抽屉；`⋯` 页面菜单；侧栏底部（统计/回收站/设置/关于）图标导航 | 全部命中且状态正确；详情/看板/统计/回收站等页面渲染正常 |
| 悬停 | 任务行悬停 → 行悬停底 + 行尾快捷动作显现；工具栏图标悬停 → 图标微动效 + 500ms 后提示浮层；侧栏底部图标提示 | 表现正常；提示浮层原为「瞬显」，见 §三 M5 |
| 滚动 | 任务列表滚轮（含平滑滑行）、看板列（纵）/板面（Shift 横）| 已有 `smooth_scroll` 滑行与 `ui_behavior` 滚轮轴测试；本轮未改动滚动内核 |
| 切换 | 视图切换、页面切换（侧栏/快捷键）、日历密度档（月/周/时间轴/年/议程）、设置分区与详情换任务 | 视图/页面切换已有方向感知转场；**日历密度档切换原为完全硬切**，见 §三 M4 |
| 表单 | 快速添加展开（宽度过渡）、新建抽屉、详情字段、设置项开/关（拇指 167ms 滑动）| 过渡在位，行为正常 |
| 加载 | 统计页数值滚动/卡片错峰揭示/分布条增长、骨架呼吸、Spinner | 揭示时钟被二次缓动压缩，见 §三 M2 |
| 弹窗 | `⋯` 页面菜单、右键菜单、命令面板、全局搜索、确认/评论/帮助/编辑项目对话框、视图选项 | 打开姿态见 §三 M1/M3 |
| 响应式 | 1280×832 常规窗；`ORBIT_START_WINDOW=900x600` 最小窗（R73 已修表格横向滚动与页头截断）；详情栏 348px 内联 / 窄窗覆盖模式 | 未回归；本轮动效只改绘制期相对偏移，不改布局几何 |
| 过渡 | 以上全部转场的时长/缓动/端点/减弱动效闸门 | 系统性缺陷见下 |

> 真实走查留证截图：`apps/desktop-gpui/target/tmp/motion_probe/`（`t3_*.png` 走查批、`dbg_*.png` 菜单/命令面板批；测试产物不入库）。

## 三、发现的问题与修正（按影响排序）

### M1（系统性，高）弹簧被二次套用：280ms 动画约 150ms 撞到终值后空转

- **现象/成因**：9 处弹簧动画都写成 `Animation::new(dur).with_easing(motion::spring_ease())`，闭包里又调 `spring_progress(delta)`。GPUI 的 `Animation::easing` 会把线性时间映射成输出值，所以闭包收到的是 `spring_progress(t)`，再被 `spring_progress` 套一次。
- **量化**（脚本对拍）：单次弹簧 t=0.10/0.20/0.30/0.50 → 0.215/0.566/0.833/1.032；二次套用后 → 0.613/1.038/1.009/1.000。即 **0.2 处已过冲撞线，0.3 之后全程停在 1**，280ms 窗口的后 ~130ms 空转（完成闪底 220ms 同理被压到 ~120ms）。
- **影响面**：视图切换横移（todo_page）、日历翻页横移（calendar_view）、批量条入场（cards）、看板/四象限/列表完成闪底（kanban_view / matrix_view / task_row）、勾选弹跳（task_row）、搜索浮层与命令面板入场（search / command_palette）。
- **修正**：新增 `motion::spring_animation(ms)`（线性时长时钟，减弱动效时长归零），闭包内**只取一次** `spring_progress(delta)`；9 处全部改走它。完成闪底是单调衰减，改用一次 `ease_out` 驱动 `flash_opacity`（不让透明度跟着过冲）。

### M2（系统性，中）错峰揭示同样二次缓动：错峰几乎不可见

- **成因**：`Animation::new(REVEAL_TOTAL_MS).with_easing(ease_out)` + `reveal_progress_or(delta, index)`，而 `reveal_progress` 期望的是**线性总体进度**（`elapsed = overall * 460ms`）。`ease_out` 先把 overall 提前，全部条目在 ~40% 时长内播完，错峰被压扁。
- **影响面**：统计页卡片揭示、分布条增长、详情节区揭示（stats / detail）。
- **修正**：时钟改线性（`motion::duration(REVEAL_TOTAL_MS)`，不挂 easing）；缓动下放到**单项局部进度**：新增 `reveal_ease(progress)`，`reveal_opacity` / `reveal_offset` 内部使用它，分布条改用 `reveal_ease(local)`。现在 0.39 时末尾项尚未起步、0.40 时首项 0.75+ 而末尾刚起步（新纯逻辑断言锁定）。

### M3（中）菜单/提示/对话框/Toast 入场姿态生硬

| 浮层 | 原实现 | 修正（R74） |
| --- | --- | --- |
| 菜单（右键/页面 ⋯/模板/下拉） | 80ms 纯淡入，像「突然出现」 | 140ms（`motion::MENU_ENTER_MS`）ease_out 淡入 + 4px 上浮归位（`menu_enter_offset`，复用 `NUDGE`）；落位几何与翻转型不变 |
| 提示浮层（tooltip） | 500ms 延迟后瞬显、瞬隐 | 110ms（`TOOLTIP_ENTER_MS`）ease_out 淡入 + 2px 上浮（`tooltip_enter`），按 `state.seq` 每次重播；消失仍即时（输入/滚轮立即收起） |
| 对话框卡（帮助/评论/确认/编辑项目） | 83ms 内淡到满、无位移；退场 100ms 淡出，动画窗 180ms 短于缩放姿态 250ms | 时长与 `presence` 姿态窗对齐（入场 250ms / 退场 167ms）；`pose.scale` 96%→100% 映射成 8px→0 上浮（`dialog_rise`），保留「入场中途关闭从当前姿态续收」的既有语义 |
| Toast | 180ms ease_out 直线升起 16px | 260ms（`TOAST_ENTER_MS`）弹簧单次驱动：位移带上浮过冲（≈0.5px 后回落，`toast_enter`），不透明度钳在 0..1 不跟着过冲；退场保持 120ms ease_in |

> 官方 GPUI 0.3.0 没有任意子树绘制期缩放（只有 SVG 可变换，`docs/20` 已登记边界），所以「缩放落位」统一用短距上浮承担；stringers.io/motion 的「居中缩放模糊弹窗」不照搬（不做逐帧背景模糊，避免性能与可读性代价）。

### M4（中）日历密度档切换完全硬切

- **成因**：密度档点击把 `calendar_reveal_dir = 0`「即时落位」，本意是修滚轮连续翻页的闪动，但把月/周/时间轴/年/议程之间的切换也变成无过渡——分段钮在滑、内容却跳变。
- **修正**：新增 `calendar_mode_seq`，密度档**真正变化**时递增并在内容区播一次 `motion::switch_reveal`（160ms，0.60→1.0 不透明度 + 4px 上移，与详情换任务/设置换分区同档，不会整页闪白）；滚轮翻页与「回到今天」不递增，仍即时落位。

### M5（低）已确认无需改动的部分

- 视图切换、页面切换（present 锚定 180ms 位移）、分段控件胶囊滑动（250ms ease_move）、开关拇指（167ms ease_move）、侧栏导航指示条（250ms，从当前视觉位置续播）、快速添加展开（32↔400 宽度过渡）、详情栏宽度（250ms）、设置分区/详情换任务轻过渡（160ms）、骨架呼吸（900ms）、Spinner、滚动条（10px 槽 / 4px 拇指，悬停/拖拽变 6px 与原生一致保持即时）、`smooth_scroll` 滚轮滑行：行为与档位一致，本轮保留。
- 悬停换色保持即时（Linear/飞书同口径，GPUI `.hover` 闭包无时钟）；有表现力的悬停反馈由图标微动效（`icon_motion`）+ 提示淡入承担。

## 四、改动清单

| 文件 | 改动 |
| --- | --- |
| `src/ui/motion.rs` | 新增 `spring_animation`、`reveal_ease`、`MENU_ENTER_MS`/`menu_enter_offset`、`TOOLTIP_ENTER_MS`/`tooltip_enter`、`DIALOG_RISE_PX`/`dialog_rise`、`TOAST_ENTER_MS`/`toast_enter`；`reveal_opacity`/`reveal_offset` 改用单项 ease-out |
| `src/app/todo_page.rs`、`app/calendar_view.rs`、`app/cards.rs`、`app/task_row.rs`、`app/kanban_view.rs`、`app/matrix_view.rs`、`views/search.rs`、`views/command_palette.rs` | 9 处弹簧改为单次取用；三处完成闪底改一次 ease_out |
| `src/views/stats.rs`、`views/detail.rs` | 错峰揭示改线性总体时钟 + 单项缓动 |
| `src/ui/menu.rs` | 菜单入场 140ms 淡入 + 4px 上浮 |
| `src/ui/tooltip.rs` | 提示浮层 110ms 淡入 + 2px 上浮 |
| `src/app/overlays.rs` | 对话框卡入场/退场时长对齐姿态窗 + 8px→0 上浮 |
| `src/ui/toast.rs` | Toast 入场上浮改弹簧单次（260ms） |
| `src/app.rs`、`src/app/calendar_view.rs` | `calendar_mode_seq` + 密度档切换轻过渡 |
| `tests/pure_logic.rs` | 新增 `r74_overlay_enter_poses_and_single_spring_clock`（姿态纯函数 + 单次弹簧分布 + 错峰线性时钟） |
| `perf-metrics/gpui-style-audit.mjs` | 守卫更新：禁止 `with_easing(spring_ease())` 二次套用；R74 浮层入场姿态/错峰线性时钟/日历密度档轻过渡三项新守卫（129 → 133 项） |

## 五、验证结果

| 检查 | 结果 |
| --- | --- |
| `cargo fmt -- --check` | 0 |
| `cargo check --offline --bins --examples` | 0（无警告） |
| `cargo clippy --offline --lib -- -D warnings` | 0 |
| `cargo test --offline --test pure_logic` | **237 passed / 1 failed**（新增 `r74_overlay_enter_poses_and_single_spring_clock` 通过；失败项 `master_password_setup_unlock_and_clear_roundtrip` 为改动前基线同样失败的环境项，见 §六） |
| `cargo test --offline --test ui_behavior --features ui-test` | **29 passed / 0 failed**（含 `menu_hover_switches_to_new_rows_submenu` / `menu_hover_within_submenu_keeps_it_open`——首版菜单上浮写成 `.top(偏移)` 覆盖了绝对落位 `origin.y`，被这两条用例当场抓住，已改为 `origin.y + 偏移` 后复跑全绿） |
| `cargo test --offline --test workflow` | 0 passed / 4 failed：4 条均在同一行 `init_pool_unencrypted` 报 SQLite `code 2570 disk I/O error`（环境项，见 §六） |
| `node perf-metrics/gpui-style-audit.mjs` | **133/133**（新增 R74 弹簧单次/浮层姿态/错峰线性时钟/日历密度档轻过渡守卫；旧「spring_ease 存在」守卫改为 `spring_animation`） |
| `gpui-gate --gate` / `gpui-parity` / `ui-entry-parity` / `parity-report` | 14 项绿 / 138·24·15 绿 / 绿 / 14/14 绿 |
| debug 构建 | `cargo build --offline --bins` 0；`target/debug/orbit-gpui.exe` 89,188,352 B |
| 真实窗口复验（新 debug 构建） | 列表悬停、`⋯` 页面菜单（落位与原截图逐像素一致，仅多 140ms 上浮入场）、工具栏提示（110ms 淡入）、行选中→详情栏、切另一行、勾选完成→轻提示、五档视图切换、`新建` 抽屉、滚轮、统计/回收站/设置/关于四页：全部正常；`ORBIT_START_PALETTE` / `ORBIT_START_CONFIRM` / `ORBIT_START_DRAWER` / `ORBIT_START_DETAIL` 启动钩子下命令面板/确认对话框/抽屉/详情渲染正常 |
| 响应式复验 | `ORBIT_START_WINDOW=900x600`（逻辑 900×600）：侧栏自动折成 52px 轨道栏、页头工具行收窄（视图切换折成图标+下拉）、列表/视图选项浮层（矩阵视图）均正常，无溢出与截断 |

> 复验说明：菜单入场修正后，动画落定帧与改动前基线截图逐字节一致（`PrintWindow` 抓取同场景），可确认新增动效不改任何静态布局/像素基线；动画中间帧在本会话只能靠 `PrintWindow`（单次约 0.3s，慢于 140–280ms 动效窗）无法逐帧采样，运动曲线由纯函数断言 + 无头测试锁定。

## 六、环境边界（如实登记）

- **SQLite 新建库在测试二进制内失败（环境项，非本轮引入）**：`pure_logic` 的 `master_password_setup_unlock_and_clear_roundtrip` 与 `workflow` 4 条用例都卡在首次建库 `init_pool_unencrypted` → `code 2570 (SQLITE_IOERR_DELETE_NOENT)`；改动前基线复跑结果完全相同（`236 passed / 1 failed`、`workflow 0/4`）。同一台机器、同一函数（`service::boot_dir` → `init_pool_unencrypted`）由 debug 应用在空目录 `target/tmp/fresh-check` 首次建库并正常起窗（探针实测 `window ok`），因此判定为测试二进制/本机环境边界，不记为产品缺陷。
- 本机安全策略禁止 `reg.exe`（`vcvars64.bat` 不可用）与 PowerShell `Add-Type`：构建改用仓库既有 `target/tmp/gpui_env.sh` 同款环境变量直连 MSVC 工具链；截图/注入改用 Python ctypes 探针（不依赖 `Add-Type` 的 `capture-screens.ps1` 在本会话不可运行）。`capture-screens.ps1` 本身未改动。
- 键盘 `SendInput` 在本会话不能送达 GPUI 窗口（焦点/前台限制），键盘闭环由 `ui_behavior` 无头测试覆盖；未重跑仓库既有 `e2e-smoke.ps1`（依赖 PowerShell UIA/SendKeys）。
- 未在 macOS / Linux 真机验收；未重录 150% DPI 视觉基线；未重打 NSIS 安装包。
- 未重跑 release 构建 / release 到屏几何探针 / 20k 探针：本轮为动效与交互修正（不触发布局几何与热路径分配），按仓库「启动与写数据默认用测试环境」口径以 debug 构建完成实测与截图；`gpui-gate` 基线与 `gpui-parity` / `ui-entry-parity` / `parity-report` 静态门禁全绿。

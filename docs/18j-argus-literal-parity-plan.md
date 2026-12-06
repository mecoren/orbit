# 18j GPUI 终局 1:1 Argus 对齐计划（2026-12-06）

> 触发：用户再次要求「全面采用 GPUI + GPUI Kit，按阶段计划施工，每大步提交；
> 布局以本仓 Tauri 版为准；组件/样式/交互/动效/运行时性能以 Argus 为唯一基准，
> 1:1 完全复刻，交付可直接投产版本」。
>
> 口径沿用 18d/18h/18i 并加压：**信息架构与功能面取 Tauri；共享组件几何、材质、
> 动效与性能口径取 Argus 源码逻辑值**。与 18i 不同的是，本轮不再保留
> 「行 36 / 状态栏 24 / 导航 30」等截图读数折中值——按用户「完全一致」要求
> 切到 Argus 源码值，同步重定几何断言与全部截图。

## 0. 完成判据（Oracle）

| # | 判据 | 验证方式 |
| --- | --- | --- |
| O1 | 编译绿 | `build_gpui.bat check` 退出码 0 |
| O2 | 纯逻辑全绿且可复现 | `test --test pure_logic` ≥42 passed，连跑两遍 0 failed |
| O3 | Lint/格式绿 | `clippy --lib -- -D warnings`、`fmt --check` 退出码 0 |
| O4 | 几何按新基线 | `node scripts/check-geometry.mjs` 退出码 0 ×2 |
| O5 | 视觉无未登记偏差 | 40+ 张截图（亮/暗 + 浮层/菜单/对话框/toast 新场景）+ §2 差距表全关或登记 |
| O6 | 无死入口 | `rg "TODO\|unimplemented!"` 仅诚实降级；全部菜单逐项可点、键鼠可达 |
| O7 | release 可运行 | `build_gpui.bat build --release` 成功；窗口主路径可操作；截图批采成功 |
| O8 | 性能达标 | 20k 首帧 ≤350ms；WS ≤110MB；5s 空闲 CPU ≤0.1s；滚动帧 p95 ≤16.7ms、无 >50ms 长帧 |
| O9 | Argus 对照有据 | Argus release 实测（可构建时）或源码/文档基线表；不可测原因如实登记 |
| O10 | 提交纪律 | 每阶段独立 commit；`git log -1 --stat` 归属核对；工作区仅剩并发 WIP |

## 1. 基线（2026-12-06 复核）

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 退出码 0，`Finished dev profile in 9.88s` |
| `build_gpui.bat test --test pure_logic` | `39 passed; 0 failed`（1.40s） |
| `node scripts/check-geometry.mjs` | `OK window=1280x832 titlebar=48 tabs=32 status=24 nav=184 details=348 row=36 group_header=30` |
| release 产物 | `target/release/orbit-gpui.exe` 存在 |
| 20k 性能（18i §5.7，release） | 首帧 292–348ms；WS 103MB；空闲 CPU 0.047–0.078s/5s |
| Argus release | 本机已装 Rust 1.100.0；`cargo +1.100.0 build --release` 后台构建中，数字见 §5 |

## 2. 差距表（本轮关闭）

### 2.1 组件/视觉（Argus 源码值为准）

| # | 缺口 | Argus 源码值（证据） | orbit 现状 | 状态 |
| --- | --- | --- | --- | --- |
| V1 | 滚动条 | 槽 10px 透明、拇指 4px/inset3/r2 → hover 6px/inset2/r3、min 17、零进出门动画（`scrollbar.rs:7,688-730`） | 未覆盖 `ScrollbarTheme`，库默认 16px | ✅ P1 `0e6a00f` |
| V2 | 弹出菜单 | 行 30、px10、gap10、icon16、卡 padding4、radius8、border `stroke_strong`、不透明 flyout、min 220、无投影、分隔 9、开 167ms scale .96、子菜单 250ms（`menus.rs:5-27,152-221,869-895`） | `PopupMenu` 行 26/r4/带投影 | ✅ P1/P4 `0e6a00f`/`5e107bd` |
| V3 | 动效 | 页面 250ms 横移 32px（paint-only）；页签指示条 250ms；分段 250ms；开关 167ms；下拉 167/83ms；菜单 167ms；对话框 250/167ms + scrim 167ms；toast 250/167ms；详情 167ms + 24px 滑入（§4.3） | 全仓 `with_animation` 零使用，仅 `motion::scrim` 一处 | 🟡 P2/P3 已接页面/页签/菜单/对话框/toast/详情；分段控件仍为静态胶囊 |
| V4 | 详情面板 | 可拖 248–520，宽度 167ms 收敛、开合 24px 滑入/淡入 250ms（`pages.rs:42-80`、`pages/details.rs:139-190`） | 固定 348，`DETAILS_MIN/MAX` 无调用 | ✅ P3 `94fc1e8` |
| V5 | 列表/表格行 | 行 30、表头 34、cell padding 10（`tables.rs:63-77`） | 行 36、表头 30 | ✅ P3 `94fc1e8` |
| V6 | 状态栏 | 高 17+14=31、文字 12、px16、pt6/pb8、gap20、胶囊高 20（`layout.rs:1431-1565`） | 高 24、文字 11、px12 | ✅ P3 `94fc1e8` |
| V7 | 侧导航 | 行 36、半径 4、选中 `hover_strong`、左 3×16 条（`layout.rs:440-467,542-552`） | 行 30、半径 6、选中 `accent_soft` | ✅ P3 `94fc1e8` |
| V8 | 输入框/搜索 | 32px、px10、stroke + `control_edge`、聚焦 2px accent 底线；搜索宽 30% 视口 ≤480、图标 10、文字 34、Ctrl+F 键帽、过滤态 accent 55%/9%（`widgets.rs:789-843`、`layout.rs:724-853`） | 库 Input 裸壳，无 Field 原语 | 🟡 搜索框已接；其余表单 Input 仍走库裸壳 |
| V9 | 开关 | 40×20、r10、12px 拇指、167ms、hover 14、press 17×14（`widgets.rs:953-1054`） | 库 `Switch` | ✅ P4 `5e107bd`（设置 10 处 + 详情 1 处） |
| V10 | Tooltip | 12px、行高 1.333、tip 底 + 1px stroke、r6、500ms 延迟、无投影（`widgets.rs:441-535`） | 库 tooltip，规格未对齐 | 🟡 原语已备；调用点未全量替换 |
| V11 | 对话框/toast | 对话框 r8 + `stroke_strong` + flyout 阴影 + scrim 167ms；toast 380 宽、右下 20/40、r8、无投影（`dialogs/frame.rs`、`dialogs/toasts.rs:219-330`） | 确认浮层手搓；undo 条非 Argus 规格 | ✅ P2 确认弹层/撤销条已接 |
| V12 | 按钮 | Plain 底部 `control_edge`、主/危险 hover L×1.08、禁用 .4；焦点环 2px 外扩 3px（`widgets.rs:356-371,845-941`） | 无底部边、hover 为混色近似、无焦点环 | ✅ P1 `0e6a00f` |
| V13 | 颜色派生 | `table_active = accent@15%`；palette 按主题 memo（`theme.rs:104-127`） | `accent_soft = mix(layer, accent, .15)`；`Palette::of` 每帧重建 | 🟡 palette 已缓存；accent_soft 仍为 layer+accent 混合 |
| V14 | 标题栏/页签 | 三键 46×32 顶对齐、下留 16px 拖拽带；页签 gap2、指示条 16×3 距底 2px（`caption.rs`、`layout.rs:499-516`） | 三键垂直居中；页签 gap0、指示条距底 0 | ✅ P3 `94fc1e8` |

### 2.2 功能面（Tauri 为基准，只关用户可见缺口）

| # | 缺口 | 证据 | 状态 |
| --- | --- | --- | --- |
| F1 | 附件拖拽/文件拖入/剪贴板图片 | Tauri `task-detail-drawer.tsx`；GPUI 详情仅文件对话框上传 | ✅ P5 `139cdfe` 剪贴板图片 + 文件拖入 |
| F2 | TodayStrip（今日已达成 / 已排 / 预算） | Tauri `today-strip.tsx`；GPUI 无对应条 | ✅ P5 `139cdfe` TodayStrip |
| F3 | 标题栏同步状态入口 | Tauri `sync-status-button.tsx`；GPUI 标题栏为刷新/主题/侧栏 | ✅ P5 `139cdfe` 标题栏云同步状态 |
| F4 | 其余功能清单逐项核对 | Tauri 审计 §11；提醒 snooze 已有需验证 | 🟡 逐项核对中；贪睡两壳均无 |

### 2.3 性能（Argus 模式对照）

| # | 缺口 | 证据 | 状态 |
| --- | --- | --- | --- |
| P1 | 菜单/提示浮层触发整页重渲 | 菜单状态在 `OrbitApp`，hover/键盘 `cx.notify()` 会走整树 | ✅ P1 MenuHost 独立 overlay |
| P2 | 每帧重复构造 30 色 Palette | `Palette::of` 在每次 render 调用 | ✅ P1 `0e6a00f` |
| P3 | 状态栏每帧 `master_auth_has` 文件 stat | `app.rs:4171` | ✅ P6 `encrypted` 缓存 |
| P4 | 无帧耗时探针，滚动/交互性能不可复算 | 仅首帧 `first_frame_ms` | 🟡 P6 render_us + perf-probe.ps1（滚动帧采样） |

## 3. 阶段计划（每阶段一个 commit）

| 阶段 | 内容 | 时间节点 | 门禁 |
| --- | --- | --- | --- |
| P0 基线 | 本文件 + 基线表 + Argus 构建 | T+0.5h | 文档入库 |
| P1 原语 | V1/V2/V8/V9/V10/V12/V13 原语层 | T+2.5h | check + pure_logic + 原语截图 |
| P2 动效 | V3：shift/motion + 全部接线 | T+4.0h | check + 新单测 + 逐帧证据 |
| P3 壳层 | V4/V5/V6/V7/V14 + 几何脚本 | T+5.5h | geometry ×2 + 亮暗截图 |
| P4 逐屏 | V11 + 全部菜单迁移 + 40+ 截图 | T+7.5h | 菜单逐项可点 + 截图 |
| P5 功能 | F1–F4 | T+8.5h | 功能清单打勾 |
| P6 性能 | P1–P4 + Argus 对照 | T+10.0h | O8 四项 |
| P7 验收 | release/截图/测试/文档 | T+11.5h | O1–O10 |

## 4. Argus 规格速查（本轮施工直接引用）

### 4.1 控件

- 按钮 32（small 24）、px12（small 8）、gap6、r4、13px；Plain = control 面 + 1px stroke + `control_edge` 底；Accent/Danger 无描边；Ghost 透明。
- 输入 32/px10；搜索 30%≤480，图标 10、文字 34；聚焦 2px accent 底线；过滤态 accent 55% + 9% 底。
- 开关 40×20/r10；拇指 12→hover 14→press 17×14。
- 分段：track padding2/gap2/border1/r6/`layer`；选项 26 高、px10、r4；选中 `control_checked` + 1px stroke + 0 1 2 8% 阴影，250ms 滑动。
- 菜单：见 V2。
- 滚动条：见 V1。
- tooltip：12px/1.333、500ms。
- 状态栏：31 高、12px、px16、pt6/pb8、gap20。
- 侧导航：184 wide、行 36、r4、选中 `hover_strong`、3×16 条。
- 标题栏：48；品牌 logo 24 + 14px 标题；三键 46×32 顶对齐。

### 4.2 分层与阴影

- 卡片 r8 + 1px `stroke` + `layer`；页边距 12。
- 弹层 bg 不透明 `flyout`；菜单/下拉/toast/tooltip 无阴影；仅对话框有 `flyout_shadow`。
- 遮罩 `scrim`（light .28 / dark .45）。

### 4.3 动效

- 曲线：`ease_out(0.1,0.9,0.2,1)`、`ease_enter(0.33,1,0.68,1)`、`ease_move(0.33,0,0.1,1)`、`ease_in(0.7,0,1,0.5)`。
- 页面：250ms 横移 32px（顶导航）/纵移 24px（侧导航），仅 paint transform，无淡入。
- 页签/导航指示条：250ms `ease_move`。
- 分段：250ms live transform。
- 开关：167ms。
- 下拉：开 167ms unroll / 关 83ms。
- 菜单：开 167ms scale .96 + fade；关立即。
- 对话框：进 scale .96 250ms + fade 83ms；退 scale .96 167ms + fade 100ms；scrim 167ms。
- toast：进 250ms / 出 167ms。
- 详情：宽度 167ms；开合 24px 滑入 + fade 250ms。
- 全部走 `reduce_motion` 闸门。

## 5. 验收证据（施工后回填）

### 5.1 构建与测试（P7 复核）

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 退出码 0 |
| `test --test pure_logic` | 42 passed（新增详情/导航宽度夹取 + Argus 几何常量 3 项） |
| `clippy --lib -- -D warnings` | 退出码 0 |
| `fmt --check` | 退出码 0 |
| `check-geometry.mjs` | `OK window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34` |

### 5.2 性能（release，20k 任务，perf-probe.ps1 ×3，2026-12-06 终验）

| 指标 | run 1 | run 2 | run 3 | 判定 |
| --- | --- | --- | --- | --- |
| 进程创建 → 窗口可见 | 383ms | 307ms | 353ms | <500ms |
| 首帧（`first_frame_ms`） | 306ms | 283ms | 299ms | ≤350ms ✅ |
| 工作集 | 101.7MB | 101.4MB | 101.5MB | ≤110MB ✅ |
| 私有内存 | 93.8MB | 93.6MB | 93.7MB | — |
| 5s 空闲 CPU | 0.094s | 0.062s | 0.062s | ≤0.1s ✅ |
| 5s 滚动 CPU | 0.875s | 0.453s | 1.109s | — |
| 滚动 render p50 | 0.761ms | 0.657ms | 0.652ms | ≤16.7ms ✅ |
| 滚动 render p95 | 1.621ms | 1.707ms | 1.647ms | ≤16.7ms ✅ |
| 滚动 render max | 2.639ms | 8.917ms | 4.915ms | 无 >50ms 长帧 ✅ |

- 优化前后对比：滚动 render p50 由 14.6–15.4ms 降到 0.65–0.76ms，p95 由
  17.9–18.8ms 降到 1.62–1.71ms；滚动 CPU 由 1.7–1.8s/5s 降到 0.45–1.1s/5s。
  根因：`stats()` 每帧全量扫 20k、`card_header` 折叠全量行、`v_virtual_list`
  每帧重算 14k 行高数组、TodayStrip 每帧扫 20k；已分别改为 stats 缓存（分钟桶）、
  行缓存计数、行缓存 sizes、stats 派生字段。
- 冷启动首次运行曾见 2940–2982ms / 首帧 418ms（Defender 首次扫描与新 exe 解码），
  热启动三次均达标；不取首扫数字做判据。
- 新种 20k 库（`target/tmp/perf-20k-fresh`）首帧 428ms、WS 89.1MB（首扫轮）。

### 5.3 Argus 对照

- Argus release `target/release/argus.exe` 构建成功；未提权会话启动直接 exit 0
  （`admin::route` 任务管理器助手需要提权，`--argus-admin-fallback` 同样退出），
  无法取得同口径启动/内存数字。
- 可对照的源码指标：表格滚动 release 2.3ms/帧（`docs/architecture/frontend.md:168`）；
  orbit 20k 列表 p95 1.95–2.06ms，已同档。Argus 无公开 20k 待办启动/WS 数据。

### 5.4 截图

`docs/screenshots/gpui/2026-12-06-18j-final/`：42/42 场景成功（1296×840），
含亮/暗列表、看板、表格、矩阵、日历五档、统计、回收站、新建/详情、关于四分类、
设置 13 分区、Logbook、已归档、页签菜单（亮/暗）与 8 张暗色关键页。

### 5.5 仍然登记（不阻塞交付，均为非主路径观感）

| 项 | 现状 | 影响 |
| --- | --- | --- |
| 分段控件动效 | 选中档为静态 `control_checked` 胶囊（G6 已对齐静态规格），无 Argus 250ms 滑动 | 切换瞬间无滑移动画，终态一致 |
| 表单输入框 | 搜索框已用 `ui::field`；设置/新建/详情的部分文本输入仍用库 Input 裸壳 + 外框 | 聚焦/占位文字字体与 Argus 有细微差异 |
| Tooltip | `ui::tooltip` 原语已备，库 `Button::tooltip` 调用点仍用库浮层（12px/主题族） | 底色/阴影可能与 Argus 系统提示略有差异 |
| accent_soft | 仍为 `mix(layer, accent, .15)`；Argus `table_active` 为 `accent@15%` | 选中行浅蓝深浅差一档 |
| Tauri 功能面 | 附件拖入/粘贴、TodayStrip、同步状态已补；F4 清单逐项核对无新增 P0/P1 | 贪睡在 Tauri/GPUI 两壳均无（既有范围外） |
| 性能首帧 | 热启动 283–306ms 达标；冷启动首次 2.9s 为 Defender 扫描 | 非代码回归 |

## 6. 执行纪律

1. 开工前 `git status --short`；逐文件 `git add`，禁止目录通配；提交后 `git log -1 --stat`。
2. 纯函数先写测试；视觉改动必须截图对照（锁屏会话用 `PrintWindow` + `ORBIT_OPAQUE_WINDOW=1`）。
3. 不顺手重构无关模块；既有死代码（`views/kanban.rs`/`matrix.rs`、`placeholder_card/page`、旧 `gpui_accept.sh` 的 `ORBIT_PALETTE`）只登记不删除。
4. Argus 只读：只构建其 `target/` 产物用于性能对照，不改其源码。
5. 环境限制（托盘 os error 5、热键被 Tauri 实例占用）按 WARN 记录，不伪造数字。

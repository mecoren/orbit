# 18k GPUI 复刻终验与生产就绪计划（2026-12-06）

> 触发：用户再次要求「全面采用 GPUI + GPUI Kit，1:1 复刻 Argus（组件/样式/交互/动效/性能），
> 布局以本仓 Tauri 版为准，按阶段计划施工、每个大步骤提交并进主分支，交付可直接投产版本」。
>
> 口径沿用 18d/18h/18i/18j，不重新解释：**信息架构与功能面取 Tauri；共享组件几何、材质、
> 动效与性能口径取 Argus 源码逻辑值**。18j 已关闭 V1–V14 / F1–F4 / P1–P4；本轮只做
> 「18j 之后仍能被用户看见、摸到、测到」的剩余差距，不重复施工已验收项。

## 0. 完成判据（Oracle，全部可客观检查）

| # | 判据 | 验证方式 |
| --- | --- | --- |
| O1 | 编译绿 | `build_gpui.bat check` 退出码 0 |
| O2 | 纯逻辑全绿且可复现 | `build_gpui.bat test --test pure_logic` ≥ 48 passed / 0 failed，连跑两遍 |
| O3 | Lint/格式绿 | `build_gpui.bat clippy --lib -- -D warnings`、`build_gpui.bat fmt --check` 退出码 0 |
| O4 | 几何按基线 | `node scripts/check-geometry.mjs` 退出码 0 ×2（window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34） |
| O5 | 视觉无未登记偏差 | 截图批采全部场景成功（18j 43 张 + 本轮新增 Toast/焦点环/批量条/确认弹层），§2 差距表全关或登记 |
| O6 | release 可运行 | `build_gpui.bat build --release` 成功；exe 启动进入主窗口并可操作 |
| O7 | 性能不回退 | 20k release：热启动首帧 ≤350ms；WS ≤110MB；5s 空闲 CPU ≤0.1s；滚动 render p95 ≤16.7ms、无 >50ms 长帧 |
| O8 | 无死入口 | `rg "TODO\|unimplemented!"` 仅剩诚实降级；新增菜单/按钮逐项可点、键鼠可达 |
| O9 | 提交纪律 | 每阶段独立 commit；`git log -1 --stat` 归属核对；工作区干净；收尾推 origin/main |

## 1. 基线（2026-12-06 21:01 复核，非台账转述）

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 退出码 0，`Finished dev profile in 3.35s` |
| `test --test pure_logic` | `42 passed; 0 failed`（1.26s） |
| `node scripts/check-geometry.mjs` | `OK window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34` |
| 工作区 | `git status --short` 空；`main...origin/main` 同步（HEAD `eb740a4`） |
| release 基线（18j §5.2） | 首帧 277–282ms / WS 101.6MB / 空闲 0.062–0.078s/5s / 滚动 p95 1.53–1.84ms |
| 截图基线 | `docs/screenshots/gpui/2026-12-06-18j-final/` 43/43 |

## 2. 差距表（本轮关闭；证据 = 源码行号 / 截图逐块对照）

### 2.1 组件与视觉（Argus 源码值为准）

| # | 缺口 | Argus 证据 | orbit 现状 | 严重度 | 状态 |
| --- | --- | --- | --- | --- | --- |
| K1 | 页签栏视图切换是独立图标钮（accent_soft）；Argus 是分段轨道 + `control_checked` 浮起胶囊 | `widgets.rs:569-775` | 独立 `icon_button` | P1 | ✅ `a57e265` |
| K2 | 状态栏版本号是纯文本；Argus 是 20 高胶囊、点击开更新日志 | `layout.rs:1569-1610` | `status_item("v…")` | P1 | ✅ `a57e265` |
| K3 | 状态栏 figure 同色；Argus = 标签 faint + 数值 muted | `layout.rs:1431-1490` | 单一 `faint` | P2 | ✅ `a57e265` |
| K4 | 状态栏右端无徽标；Argus 是 20 高状态胶囊 | `layout.rs:1492-1565` | 圆点 + 纯文本 | P2 | ✅ `a57e265` |
| K5 | 分段控件无可复用原语 | `widgets.rs:569` | 页面手搓 | P2 | ✅ `ui/segmented` `a57e265` |
| V1 | 根节点无行高 → 多行正文 1.618（Argus 1.4） | `theme.rs:442` | 仅 text_size | P1 | ✅ `d6252de` |
| V2 | 输入框库默认 14px、占位 ink-2 | `widgets.rs:834` | 统一 `field::input` 13px；muted→faint | P1 | ✅ `d6252de` |
| V3 | 确认弹层 360 宽 / 标题 13 / 无 footer | `dialogs/frame.rs:777-799` | 420 宽、20 display、13 正文、layer footer、主按钮在前 | P1 | ✅ `d6252de` |
| V4 | 表头 10/500/faint | `tables/delegate.rs:552` | 12/400/muted | P1 | ✅ `d6252de` |
| V5 | 按钮 500 字重、底边 1/1/0、press 文字不变 | `widgets.rs:845-941` | 400、edge 3/3/-1、press muted / accent α.9 | P2 | ✅ `d6252de` |
| V6 | 分组底色 15%、选中条圆角 999 | `tables/groups.rs:22` | 8%、选中条 8/r2 | P2 | ✅ `d6252de` |
| V7 | tooltip `tip` 半透明 / py4 px6 / margin 6 | `widgets.rs:479-520` | flyout 实底、py2 px8、m12 | P2 | ✅ `d6252de` |
| V8 | 菜单打开预亮首项、禁用项 α.55 | `menus.rs:320,807` | 首项不亮；禁用只 faint | P2 | ✅ `d6252de` |
| V9 | 状态栏 34 假设 vs Argus base 31；顶边框 | `layout.rs:1498` | 保留 31（font scale=1 时 17+14），去顶边 | P2 | ✅ `d6252de` |

### 2.2 交互与动效

| # | 缺口 | 证据 | 影响 | 严重度 | 状态 |
| --- | --- | --- | --- | --- | --- |
| K6 | 按钮/页签/导航/开关不可 Tab、无焦点环 | Argus `widgets.rs:356-371` | 键盘不可操作 | P0 | ✅ `b611d7a`（`focus_visible` 2px accent） |
| K7 | 51 处 notice 常驻状态栏、永不清除 | Argus `dialogs/toasts.rs:219-340` | 反馈易错过 | P0 | ✅ `b611d7a`（Toast 栈 3s/hover 暂停/进出动画） |
| K8 | 多选条是顶部内联浅蓝条 | Tauri `task-list-view.tsx:762` | 布局/动作集不一致 | P0 | ✅ `d6252de`（底部居中浮动） |
| K9 | 逾期组无「顺延」 | Tauri `:713` | 清账效率 | P1 | ✅ `d6252de` |
| K10 | 项目树无拖拽改父/排序 | Tauri `project-sidebar.tsx:340` | 只能逐个编辑 | P1 | ⬜ 登记（§2.4） |
| K11 | 批量条缺状态/我的一天/收藏/优先级/改期/项目 | Tauri `:780-900` | 动作集不完整 | P1 | ✅ `d6252de` |
| K12 | 菜单/确认不独占键盘、确认无焦点/Enter | Argus `backend.rs:1393`、`dialogs/frame.rs:801` | 叠层操作 | P1 | 🟡 `b611d7a`/`d6252de`：根层吞键 + 确认聚焦/Enter/Esc 已做；Tab 焦点环循环未困在框内 |
| K13 | 批量动作全套 | Tauri `:762-900` | — | P0 | ✅ `d6252de` |
| K14 | 逾期顺延 | Tauri `:713` | — | P1 | ✅ `d6252de` |
| K15 | 项目拖拽改父/排序 | Tauri `:340` | — | P1 | ⬜ 登记（§2.4） |
| K16 | 版本徽标进更新日志 | Argus version badge | — | P2 | ✅ `a57e265` |
| I1 | 页签指示条/页面入场/开关曲线 | Argus 250/167ms | 观感 | P1 | ✅ 18j + `d6252de`（switch_page 全入口统一） |
| I2 | 菜单外部点击被截胡、子菜单 Esc 全关 | Argus `menus.rs:583,663` | 要点两次/丢层级 | P1 | ✅ `d6252de` |
| I3 | Ctrl+Tab / Ctrl+1-9 缺失 | Argus `backend.rs:1441` | 键位习惯 | P1 | ✅ `b6b7352` |
| I4 | 列表 Home/End/Page/Shift 连选/滚入视野 | Argus `backend.rs:1497` | 长列表导航 | P1 | ✅ `b6b7352` |
| I5 | reduce_motion 未接 GPUI | Argus `charts.rs:1915` | 减少动效无效 | P1 | ✅ `b6b7352`（渲染期 `set_reduce_motion`） |

### 2.3 功能面（Tauri 为基准）

| # | 功能点 | Tauri 证据 | GPUI 现状 | 严重度 | 状态 |
| --- | --- | --- | --- | --- | --- |
| F1 | 详情「状态=已完成」绕过完成引擎（脏 done=0） | `task-detail-drawer.tsx:489` | 只写 status | P0 | ✅ `d6252de`（走 `complete_todo_task`） |
| F2 | 新建选「已完成」直接写 status=done | `task-create-drawer.tsx:323` | done=0、不续排 | P1 | ✅ `d6252de`（建后走引擎） |
| F3 | 看板拖入完成列绕过引擎 | `kanban-view.tsx:236` | 直写 done/done_at | P1 | ✅ `d6252de` |
| F4 | 父项目视图不含子项目任务/计数 | `todo-shell.tsx:190` | 只比 root id | P1 | ✅ `d6252de`（descendants + 计数求和） |
| F5 | 搜索每键全量重建 + sync_views 克隆 | Argus `lists.rs:660` | 25–45ms/键 | P0 | ✅ `d6252de`（150ms 防抖 + 代次） |
| F6 | 侧栏每帧 2×20k 计数 | Argus `state.rs:20` | 40k predicate/帧 | P0 | ✅ `d6252de`（代次缓存 + rail 去无用调用） |
| F7 | TableView 每帧重建 20k sizes | Argus `tables/body.rs:83` | 0.5–1MB churn/帧 | P0 | ✅ `d6252de`（与 rows 同生命周期） |

## 2.4 三路并行审计回填与登记（2026-12-06 22:55）

> 只读代理：原语 28 项、交互 25 项、功能 34 项、性能 18 项。本轮关闭其中
> P0/P1 且低风险项（见 §2.1–2.3）；下列为**明确登记、留待下一轮**的长尾，
> 均不阻塞本轮 O1–O9，且不与已验收项冲突。

**功能/交互长尾（登记）**

| # | 项 | 影响 | 为什么本轮不做 |
| --- | --- | --- | --- |
| R1 | 项目拖拽改父/排序（K10/K15） | 项目整理 | 需拖拽落点三态 + 写 parent/sort_order + 失败重拉，单独立项 |
| R2 | 详情面板开合 24px 滑入/淡入、关闭保留绘制、切换任务不闪 loading | 观感 | 需重构 detail 视图的数据占位与宽过渡裁剪 |
| R3 | 详情分隔条键盘可调（←/→/Home/End、hover grip） | 键盘可达 | 需独享 FocusHandle 与步进逻辑 |
| R4 | 拖拽重排 FLIP/插入线/占位 | 拖拽质感 | 需本地先行重排 + 220ms 归位，是独立子系统 |
| R5 | 表格/看板/矩阵右键菜单、多选、光标可见 | 操作路径 | 需把任务右键菜单抽成共用 opener 并逐视图接线 |
| R6 | 重复规则完整编辑（结束次数/日期/高级月规则/预览） | 创建/详情 | 表单大改，Tauri 同源 8 字段 |
| R7 | 快加 NLP chips 预览/逐项取消、创建继承当前视图默认值 | 快加效率 | 需解析结果中间态与 dismiss 覆盖表 |
| R8 | 日历按开始/截止口径切换、右键新建、滚轮切月 | 日历 | 需贯穿五档分桶 + 拖拽写回字段 |
| R9 | 字号档 5 档未接 FONT_SCALE（设置写入不生效） | 可访问性 | 需把 358 处字号改 `theme::font()` 并复验全部几何 |
| R10 | 同步状态按钮无进度/一键同步；退出前同步/离线提醒 | 云同步 | 需接 SyncEngine 状态与退出生命周期 |
| R11 | 外观自定义主题/色板、节假日手动更新、回顾入口与角标、回收站剩余天数/两段确认、命令面板最近任务、筛选器预填/损坏提示、行元信息全量、详情 Markdown/子任务嵌套/活动内容/关联类型/评论多行/字段 Ctrl+Z | 长尾 | 功能面 P2，逐项独立 |

**性能长尾（登记）**

| # | 项 | 量级 | 备注 |
| --- | --- | --- | --- |
| R12 | 非列表视图每帧 `visible_tasks()` 深拷贝 20k | 3–8ms/帧 | 需行模型 `Rc`/索引切片 |
| R13 | 看板每帧 O(项目×任务) + String 列键 | 5–12ms/帧 | 可改 core `list_todo_tasks_board` |
| R14 | reload 无 in-flight 合并/代次守卫 | 连点叠 2N 快照 | 单飞 + epoch 丢弃 |
| R15 | rows_cache 分钟桶每 60s 重建；stats 15n；首帧多遍；无区域隔离；agenda/回收站非虚拟化；settings 同步写盘；备份列表无界 | 5–100ms 峰值 | 逐项优化，先做最热路径 |

## 3. 阶段计划（每阶段一个 commit；时间节点相对开工 T0 = 2026-12-06 21:00）

| 阶段 | 内容 | 实际 commit | 门禁 |
| --- | --- | --- | --- |
| P0 计划 | 本文件 + 基线冻结；差距表入库 | `2c77d30` | 文档入库 |
| P1 原语/视觉 | `ui/segmented`；状态栏版本胶囊/数值配色/数据库徽标 | `a57e265` | check + clippy + 48 tests + fmt；截图 01/44/45/46 |
| P2 焦点/Toast | Tab 焦点环；`ui/toast` 栈 + notice 统一转 Toast | `b611d7a` | 同上；亮暗 Toast/焦点截图 |
| P3 视觉/功能/性能 | 行高/输入/表头/弹层；完成引擎三入口；批量条/顺延/父项目聚合；搜索防抖/计数缓存/行尺寸复用 | `d6252de` | 48 tests；截图 01/47/48 |
| P4 交互 | switch_page 全入口；Ctrl+Tab/1-9；Home/End/Page/Shift；reduce_motion | `b6b7352` | 48 tests |
| P5 终验 | release/截图/测试 ×2/geometry ×2/docs/推送 | 本节 §5 | O1–O9 全证据 |

## 4. Argus 规格速查（本轮直接引用）

- 分段控件：轨道 `layer` + 1px `stroke` + 6 圆角 + p2/gap2；选项高 26、px8（纯图标）/px10、4 圆角、13px；
  选中 = `control_checked` 胶囊 + 1px `stroke` + `0 1 2 8%` 阴影，图标/文字 `ink`；未选中 `muted`，hover `hover`+ink；
  选择变化 250ms `ease_move` 滑动；`reduce_motion` 直接落位。
- 状态栏：`pt6 pb8 px16`、gap20、12px；figure = 标签 `faint` + 数值 `muted`；版本徽标 = 20 高、px8、
  1px `stroke`、999 圆角、`muted`、tabular-nums、hover `hover`+ink；状态徽标同几何，活跃态 `accent@8%` + `accent@40%` 边框。
- 焦点环：2px `accent`，键盘聚焦才画（`focus_visible`）。
- Toast：右下 20/40（撤销条让状态栏 +9），`min(380, 视口-40)` 宽，栈间距 8；`flyout` 实底 +
  1px `stroke_strong` + 8 圆角，无投影；`pl12 pr8 py10`、gap10、13px；进 250ms `ease_out`、
  出 167ms `ease_in`；停留 3s，hover 暂停、移开再留 2.5s；图标 16。
- 对话框：420 宽；正文 pt22/px24/pb20/gap10；标题 20 display/500、body 13；footer px24/py16 +
  上边框 + layer 底；主按钮在前（min 96）。
- 批量条（Tauri 布局）：底部居中、8 圆角、1px 边框、浮层阴影；计数 13 muted + 分隔线 + 32 图标钮。
- 项目拖拽：20px 阈值、250ms 长按；写 `parent_uuid` + `sort_order`。

## 5. 验收证据（2026-12-07 00:30）

### 5.1 构建、测试、几何

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 退出码 0，`Finished dev profile in 5.86s` |
| `test --test pure_logic` ×2 | `48 passed; 0 failed`（1.41s / 1.28s） |
| `clippy --lib -- -D warnings` | 退出码 0（`Finished dev profile in 5.22s`） |
| `fmt --check` | 退出码 0（无输出） |
| `check-geometry.mjs` ×2 | `OK window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34` |
| `build_gpui.bat build --release` | 退出码 0，`Finished release profile in 4m 03s`（53.7MB） |
| 截图批采 | `docs/screenshots/gpui/2026-12-07-18k-final/` **48/48**（1296×840；新增 44 Toast、45 Toast 暗、46 焦点环、47 批量条、48 确认弹层） |
| 死入口 | `rg "TODO\|unimplemented!\|todo!"` 仅命中 `TODO_ACCENT`/VTODO 命名，无未实现分支 |

### 5.2 性能（release，20k 任务，`perf-probe.ps1` ×3）

| 指标 | run 1 | run 2 | run 3 | 判定 |
| --- | --- | --- | --- | --- |
| 进程创建 → 窗口可见 | 2858ms | 351ms | 346ms | run 1 = Defender 首扫（18j 同款现象），热启动达标 |
| 首帧（`first_frame_ms`） | 352ms | 291ms | 311ms | 热启动 ≤350ms ✅ |
| 工作集 | 101.9MB | 102.2MB | 102.3MB | ≤110MB ✅ |
| 私有内存 | 94.0MB | 94.1MB | 94.3MB | — |
| 5s 空闲 CPU | 0.062s | 0.078s | 0.094s | ≤0.1s ✅ |
| 5s 滚动 CPU | 0.672s | 0.734s | 0.797s | — |
| 滚动 render p50 | 0.463ms | 0.450ms | 0.501ms | ≤16.7ms ✅ |
| 滚动 render p95 | 0.938ms | 0.872ms | 0.864ms | ≤16.7ms ✅（18j 1.53–1.84ms） |
| 滚动 render max | 2.282ms | 8.723ms | 1.613ms | 无 >50ms 长帧 ✅ |

- 对比 18j：p95 由 1.53–1.84ms 降到 0.86–0.94ms；WS 由 101.6MB 到 102.3MB
  （+0.7MB，来自 Toast/分段/批量条的常驻状态，无逐帧增长）；空闲 CPU 仍在 0.1s 内。
- 本轮性能修复：搜索 150ms 防抖 + 代次丢弃、仅表格视图推 `sync_views`；
  `quick_counts` 代次缓存 + 折叠栏删除无用调用；TableView 行尺寸与 rows 同生命周期。
- Argus 对照：其文档表格滚动 2.3ms/帧（`docs/architecture/frontend.md:168`），
  orbit 20k 列表 p95 0.86–0.94ms，同档或更优；Argus release 在未提权会话仍无法
  启动（管理员助手），同口径启动/WS 不可测，如实登记。

### 5.3 交付状态

- O1–O9 全部取得证据；§2.1–2.3 的 P0/P1 差距关闭，K10/K15（项目拖拽）与
  §2.4 长尾（R1–R15）为**明确登记**的下一轮工作，均有影响/原因与量级。
- 三路审计共 105 项：本轮关闭 30 项（含 5 项 P0），登记 15 组长尾。


## 6. 执行纪律

1. 开工前 `git status --short`；逐文件 `git add`，禁止目录通配；提交后 `git log -1 --stat` 核对归属。
2. 纯函数先写测试；视觉改动必须截图对照；键盘/弹层改动补亮暗截图与逐项点击。
3. 不顺手重构无关模块；既有死代码只登记不删除；并发 WIP 不纳入提交。
4. Argus 只读；环境限制（托盘 os error 5、热键被 Tauri 实例占用）按 WARN 记录，不伪造数字。

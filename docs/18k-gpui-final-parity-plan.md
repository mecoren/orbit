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
| O5 | 视觉无未登记偏差 | 截图批采全部场景成功（18j 43 张 + 本轮新增焦点环/Toast/批量条/顺延菜单 ≥4 张），§2 差距表全关或登记 |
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
| K1 | 页签栏右侧视图切换是 4 个独立图标钮（选中 `accent_soft` 底 + accent 图标）；Argus 是**分段控件轨道**（`layer` 底 + 1px `stroke` + 6 圆角 + 2 内边距/2 间距），选中是 `control_checked` 浮起胶囊（1px `stroke` + `0 1 2 8%` 阴影）、图标 `ink`，250ms `ease_move` 滑动 | `widgets.rs:569-775`（segments）、`layout.rs:980-1010` | `app.rs:3532-3546` 独立 `icon_button`；`ui/widgets.rs:146-156` 选中 `accent_soft`+`accent` | P1 | ⬜ |
| K2 | 状态栏版本号是纯文本；Argus 是 20 高胶囊（px8 / `stroke` 1px / 999 圆角 / muted / tabular-nums / hover `hover`+ink / 点击打开更新日志） | `layout.rs:1569-1610` | `app.rs:4405-4410` `status_item("v…")` | P1 | ⬜ |
| K3 | 状态栏 figure 数值与标签同色（都 faint）；Argus = 标签 faint + 数值 muted | `layout.rs:1431-1490` | `ui/shell.rs:221-230` 单一 `faint` | P2 | ⬜ |
| K4 | 状态栏右端无徽标；Argus 权限态是 20 高胶囊（px8/1px 边框/999 圆角；活跃态 accent 0.08 底 + accent 0.4 边框） | `layout.rs:1492-1565` | `app.rs:4435-4450` 圆点 + 纯文本 | P2 | ⬜ |
| K5 | 分段控件没有可复用原语，设置页各自手搓；页面无法直接取 Argus 分段规格 | `widgets.rs:569` | `views/settings.rs` 内联实现 | P2 | ⬜ |

### 2.2 交互与动效

| # | 缺口 | 证据 | 影响 | 严重度 | 状态 |
| --- | --- | --- | --- | --- | --- |
| K6 | 按钮/图标钮/页签/导航行/开关不可 Tab 聚焦，也无焦点环（只有输入框有）；Argus 所有可交互件有 2px accent 焦点环（外扩 3px、7 圆角） | Argus `widgets.rs:356-371`、`focus_for:943-950`；orbit `rg "tab_index\|focusable"` 零命中（`ui/field.rs:84` 仅输入框） | 键盘用户无法操作；与 Argus 交互面不一致 | P0 | ⬜ |
| K7 | 操作反馈 51 处写入 `notice` 且**永不清除**，只在状态栏显示一行字；Argus/Tauri 是右下角 Toast 栈（380 宽、8 圆角、1px strong 描边、无投影、3s、hover 暂停、进 250ms/出 167ms、图标按类型） | Argus `dialogs/toasts.rs:219-340`；Tauri `use-undoable-delete.tsx:108` 等 sonner toast | 反馈易错过、状态栏残留旧消息 | P0 | ⬜ |
| K8 | 多选工具条是列表顶部内联浅蓝条（accent_soft），只有完成/删除/清除；Tauri 是**底部居中浮动条**（计数 + 图标动作 + 分隔线 + 退出），含状态/我的一天/收藏/优先级/改期/移动项目/删除 | Tauri `task-list-view.tsx:762-900`；orbit `app.rs:5177-5215` | 与 Tauri 布局/动作集不一致，批量场景不可用 | P0 | ⬜ |
| K9 | 逾期分组头无「顺延」动作；Tauri 提供「顺延到今天/明天」两档，免逐条改期 | Tauri `task-list-view.tsx:713-740`、`rolloverOverdueTasks` | 日常清账效率缺口 | P1 | ⬜ |
| K10 | 项目树支持显示层级但不支持拖拽改父/排序；Tauri 20px 阈值 + 250ms 长按拖拽、落点改 `parent_uuid`/`sort_order` | Tauri `project-sidebar.tsx:340-380`、`1172-1181`；orbit `app.rs:4151` 仅点击 | 项目整理只能逐个编辑弹层 | P1 | ⬜ |
| K11 | 批量工具条缺状态（进行中/待办）、我的一天、收藏/取消收藏、优先级六档、改期（今天/明天/下周一/清除）、移动项目 | Tauri `task-list-view.tsx:780-900`；orbit `app.rs:5177` 只有完成/删除 | 批量动作集不完整 | P1 | ⬜ |
| K12 | 详情/列表等浮层与菜单在键盘 Esc 之外无焦点回退；Tab 不可达导致 `?` 帮助承诺的键盘可达性不成立 | `app.rs:9880+` 根键盘；K6 同源 | 与 K6 一并修复 | P1 | ⬜ |

### 2.3 功能面（Tauri 为基准）

| # | 功能点 | Tauri 证据 | GPUI 现状 | 严重度 | 状态 |
| --- | --- | --- | --- | --- | --- |
| K13 | 批量动作全套（K8/K11 同一批） | `task-list-view.tsx:762-900` | 仅完成/删除 | P0 | ⬜ |
| K14 | 逾期顺延（K9） | `task-list-view.tsx:713` | 缺失 | P1 | ⬜ |
| K15 | 项目拖拽改父/排序（K10） | `project-sidebar.tsx:340` | 缺失 | P1 | ⬜ |
| K16 | 状态栏版本徽标可点开更新日志（K2 的交互面） | Tauri 关于页 / Argus version badge | 纯文本 | P2 | ⬜ |

### 2.4 并行审计追加（施工前回填）

> 三路只读审计（原语 / 交互动效 / 功能面）与本轮自查并行；审计结论进来后逐条并入
> 上表并标注阶段，不改变已完成阶段的验收口径。P2 且无用户可见影响的只登记不施工。

### 2.5 性能（Argus 模式对照）

| # | 风险 | 现状 | 本轮动作 | 状态 |
| --- | --- | --- | --- | --- |
| K17 | Toast 栈引入常驻计时器/逐帧动画 | 无 Toast（K7） | 3s 单次计时 + 进出动画只在 250/167ms 窗口内；空闲零唤醒 | ⬜ |
| K18 | 分段滑动每帧重排 | 独立 icon_button 无动画 | 滑动用 250ms 动画只 paint transform；reduce_motion 直接落位 | ⬜ |
| K19 | 20k 主路径 | 18j 达标 | 新功能复用现有 rows 缓存；终验四项复测 | ⬜ |

## 3. 阶段计划（每阶段一个 commit；时间节点相对开工 T0 = 2026-12-06 21:00）

| 阶段 | 内容 | 时间节点 | 门禁 |
| --- | --- | --- | --- |
| P0 计划 | 本文件 + 基线冻结；差距表入库 | T+0.5h | 文档入库 + `git log -1 --stat` |
| P1 原语/视觉 | K1–K5：新增 `ui/segmented`（Argus 分段 + 滑动胶囊 + reduce_motion），页签栏视图切换改接；状态栏版本胶囊/数值配色/数据库徽标；审计视觉项 | T+2.5h | check + clippy + pure_logic；截图 01/16/23 + 分段特写；geometry ×2 |
| P2 焦点/Toast | K6/K7/K12：可交互件 Tab 可达 + 2px 焦点环；`ui/toast` 栈（Argus 规格、hover 暂停、成功/信息/错误图标），51 处 `notice` 逐批改 `toast`；审计交互项 | T+4.5h | check + clippy + pure_logic（Toast 队列纯函数）；截图焦点环/Toast 亮暗；空转 CPU 复查 |
| P3 批量/顺延/项目拖拽 | K8–K11/K13–K16：底部浮动批量条（全套动作 + 菜单）、逾期顺延、项目拖拽改父/排序、版本胶囊进更新日志；审计功能项 | T+6.5h | check + clippy + pure_logic（批量工具条/顺延纯函数）；截图批量条/顺延菜单；键盘 x/Shift 区间 |
| P4 性能 | K17–K19：20k release 复测；若回退先归因后最小修复 | T+8h | O7 四项 + 数字入账 |
| P5 终验 | release 全量、截图批采（43 + 新增）、测试 ×2、geometry ×2、docs/CHANGELOG、推送 | T+10h | O1–O9 全证据 |

## 4. Argus 规格速查（本轮直接引用）

- 分段控件：轨道 `layer` + 1px `stroke` + 6 圆角 + p2/gap2；选项高 26、px8（纯图标）/px10、4 圆角、13px；
  选中 = `control_checked` 胶囊 + 1px `stroke` + `0 1 2 8%` 阴影，图标/文字 `ink`；未选中 `muted`，hover `hover`+ink；
  选择变化 250ms `ease_move` 滑动（仅 transform，不重排）；`reduce_motion` 直接落位。
- 状态栏：`pt6 pb8 px16`、gap20、12px；figure = 标签 `faint` + 数值 `muted`；版本徽标 = 20 高、px8、
  1px `stroke`、999 圆角、`muted`、tabular-nums、hover `hover`+ink；权限/状态徽标同几何，
  活跃态 `accent@8%` 底 + `accent@40%` 边框。
- 焦点环：2px `accent`，相对控件外扩 3px，7 圆角（4 圆角控件）；键盘聚焦才画（鼠标点击不画）。
- Toast：右下 20/40（撤销条底边让状态栏 +9），`min(380, 视口-40)` 宽，栈间距 8；`flyout` 实底 +
  1px `stroke_strong` + 8 圆角，无投影；`pl12 pr8 py10`、gap10、13px；进 250ms `ease_out`
  （上移 16px + 淡入），出 167ms `ease_in`（左移 24px + 淡出）；停留 3s，hover 暂停、移开再留 2.5s；
  图标 16：成功/信息 accent、错误 danger。
- 批量工具条（Tauri 布局）：底部居中、`bottom-4`、`px2 py1.5`、8 圆角、1px 边框、浮层阴影；
  计数 13px muted + 分隔线 + 图标钮 32×32 + 两个下拉菜单（优先级/改期/项目）；执行即 toast。
- 项目拖拽：20px 移动阈值（防误触）、250ms 长按进入拖拽；落点三态：顶层 / 某项目之前 / 某项目之内；
  写 `parent_uuid` + `sort_order`，失败重拉真值。

## 5. 验收证据（施工后回填）

（待填：P1–P5 的构建/测试/截图/性能数字与 commit 哈希）

## 6. 执行纪律

1. 开工前 `git status --short`；逐文件 `git add`，禁止目录通配；提交后 `git log -1 --stat` 核对归属。
2. 纯函数先写测试；视觉改动必须截图对照；键盘/弹层改动补亮暗截图与逐项点击。
3. 不顺手重构无关模块；既有死代码只登记不删除；并发 WIP 不纳入提交。
4. Argus 只读；环境限制（托盘 os error 5、热键被 Tauri 实例占用）按 WARN 记录，不伪造数字。

# 94 GPUI R90 / CMP 第六十一轮：交互全量复测与缺陷修复（2027-01-02）

> 目标：围绕「点击 / 悬停 / 滚动 / 切换 / 表单输入与提交 / 加载状态 / 弹窗 / 响应式 / 过渡动画」，
> 在测试环境对 GPUI 桌面壳与 CMP 移动壳做全量交互复测，修复验证中发现的真实交互缺陷；
> 每项修复独立分支提交并 `--no-ff` 合入 `main`。本轮不改性能记分板指标与同步白名单。

## 1. 基线与方法

| 端 | 方式 | 说明 |
| --- | --- | --- |
| GPUI 无头交互 | `cargo test --offline --test ui_behavior --features ui-test -- --test-threads=1` | gpui `TestAppContext` 真派发键盘 / 鼠标 / 滚轮事件 |
| GPUI 纯逻辑 / 流程 | `pure_logic`、`workflow`、`clippy --lib -D warnings`、`fmt --check` | 交互状态机与工具函数回归 |
| GPUI 静态 / 性能门禁 | `gpui-style-audit`、`gpui-scorecard --gate`、`audit-unbounded --gate` | 锚点守卫与性能基线 |
| CMP 交互 / UI | `:composeApp:desktopTest`（Skiko Compose UI 测试，真实点击 / 长按 / 文本输入 / 按键 / 鼠标悬停 / 像素捕获） | 全量 UI/交互套件 + 本轮新增 3 套 4 例 |
| CMP 静态门禁 | `parity-check` / `style-check` / `ktlint-check` / `token-parity` / `parity-report` / `release-readiness` / `release-log-check` / `deps-check` | 全量复跑 |

改动前基线：GPUI `ui_behavior` 41、`pure_logic` 248、`workflow` 4、`gpui-style-audit` 176/176、
`gpui-scorecard --gate` 绿；CMP UI/交互套件 50 套 100 例全绿 + 五项静态门禁全绿；工作区干净。

## 2. 交互覆盖矩阵（实测 + 静态守卫）

| 类别 | GPUI 实测 / 校验 | CMP 实测 / 校验 |
| --- | --- | --- |
| 点击 | 聚焦按钮 Enter/Space；命令面板键盘闭环；**本轮关联选择器 ↑↓/Enter/Esc 闭环**（新增 `keep_index_visible` 单测 + 锚点）；**日历口径/跨度/视图 pill、统计年份步进/下拉、表格可排序列表头补齐 keyboard_focus 与 Role/aria**（Enter/Space 同 on_click 路径） | 新建/勾选/批量/长按动作菜单；**命令面板「切换隐藏已完成」即时展开/收起已完成折叠卡（新增 UI 用例）**；**弹层打开时列表 j/k/Enter/Space 不再穿透（新增 UI 用例）** |
| 悬停 | 既有按钮/图标钮/菜单/行 hover 与图标动效守卫；本轮不新增装饰动效 | Round54 共享控件悬停环；**本轮扩展 `orbitHoverFocusRing` Shape 重载（轮廓内缩描边）+ `OrbitCardSegment.segmentShape`**，侧栏快捷视图/功能入口/新建项目/已归档/项目行、看板卡片、表格行、搜索结果/回收站行、命令面板行统一接入悬停/焦点环 + 按压高光（新增像素差异用例） |
| 滚动 | 选择器长列表滚轮、看板纵/横滚、日期选择月/年/时/分滚轮联动与越界钳制、背景滚轮隔离；**切换快捷视图/项目/筛选/排序/关键词后主列表滚回顶部（ListQuerySig 签名）** | 列表滚动定位/分页、日历各档滚动、滚动条与页头双击回顶、弹层内滚动隔离 |
| 切换 | 视图/页面/密度/快捷视图切换转场守卫；**查询签名变化复位主列表滚动**；列头/工具栏键盘可达 | 模块页签与宽屏导航轨切换、视图档切换动效、任务列表视图菜单；**命令面板快捷视图/隐藏已完成切换与列表状态同源** |
| 表单输入与提交 | 快速添加/新建抽屉/详情表单/规划今天 IME 组合态守卫；**内联评论与子任务：在途锁防重复提交、成功才清草稿/收起撰写区、失败保留草稿并提示、空评论提示、输入清过期错误、评论按钮 `button_busy` 在途态** | 快速添加/通用弹层 Ctrl/Cmd+Enter、退场窗提交闸、标签去重、规划今天锁存、关联筛选、密码/筛选器表单错误清除 |
| 加载状态 | 统计页骨架、按钮 `button_busy`、详情附件/标签/评论在途态；**评论提交在途「提交中…」** | 同步/备份/导入在途态与进度条、骨架语义、减弱动效静态占位 |
| 弹窗 | 二次模态延迟退场幂等重入、日期/命令面板/菜单退场窗非阻塞、根级 Esc 链；**关联选择器 Esc 只收浮层再关详情；详情写失败错误不再被自动重载清空** | 快速添加/居中弹层退场完成前保留层与连续收层、根级 Esc 单层归属；**弹层打开时全局快捷键让位（只保留 Esc/BACK 逐层关闭），不在现有弹层上叠层或切走底层模块（新增 UI 用例）** |
| 响应式 | 既有 1280×832 / 900×600 真窗几何基线；本轮未改布局几何 | 412×915 手机与 1200×800 宽屏用例回归；分段行圆角按首/中/尾段形状适配 |
| 过渡动画 | 既有弹簧/错峰揭示/浮层进出场/退场残影/减弱动效直落守卫；本轮不改动效体系 | 既有 `orbitTransition` / 减弱动效直落 / 列表项动效回归；本轮新增按压高光与悬停反馈只动绘制层、不改布局/语义 |

## 3. 发现与修正

### 3.1 GPUI R90：详情写失败错误提示被自动重载清空（中高）

- **成因**（`views/detail.rs`）：`spawn_write_then` 失败分支先写 `error` 再调用 `reload_detail` 对账，
  而 `reload_detail` 成功分支无条件 `this.error = None`，把刚写入的失败提示立即抹掉；子任务/评论/标签/
  提醒/关联/附件失败均表现为「毫无提示」。
- **修复**：`reload_detail` 成功分支不再清 `error`（清错由各成功路径显式负责）；附件选择/粘贴/拖入成功分支
  补 `else { this.error = None; }`，失败提示保留。
- **守卫**：`gpui-style-audit` 增加 `reload_detail` 函数体不含 `error = None` 与三处附件成功清错锚点（177/177）。

### 3.2 GPUI R90：详情关联选择器缺键盘闭环与滚动跟随（中）

- **成因**（`views/detail.rs`）：关联搜索浮层只支持鼠标点选；输入框把 ↑↓/Enter 绑定为光标动作，键盘无法
  在候选间移动/添加，Esc 还可能落到详情根级 `handle_escape` 直接关闭抽屉；搜索失败复用全局 `error` 且改词不消。
- **修复**：
  - 新增 `relation_highlight` / `relation_error` 与 `relation_candidates()`；`handle_relation_key` 实现
    ↑↓ 高亮移动（`logic::next_cursor_index` 边界夹取）、Enter 添加当前候选、Esc 只收关联浮层不关详情；
  - `DetailDrawer::new` 注册按键拦截器（按键分派前接管，仅浮层展开、搜索框持焦且非输入法组合态时生效），
    `handle_escape` 同步补 `relation_open` 分支兜底；
  - 高亮行 `accent_soft` 底色；滚动跟随抽出 `logic::keep_index_visible`（只滚到刚好露出该行并按内容总高夹取），
    `pure_logic` 新增 `keep_index_visible_scrolls_minimally_and_clamps`；
  - 搜索失败改写入独立 `relation_error` 行内展示（danger 色），改词/重新搜索/关闭即清，不污染写库 `error`。
- **守卫**：`gpui-style-audit` 增加关联键盘/组合态/焦点/滚动/错误隔离锚点（178/178）。

### 3.3 GPUI R90：详情内联评论/子任务提交无在途守卫、失败丢草稿（中）

- **成因**（`views/detail.rs`）：`submit_subtask` / `submit_comment` 在写库前即清空输入并收起评论撰写区，
  无在途锁；写库失败后草稿丢失、重试退化为空白；空评论提交静默无反馈；输入变更不清过期错误。
- **修复**：
  - 新增 `subtask_busy` / `comment_sending` 在途锁（`loading` 同样守卫），成功后才清空输入/收起评论并
    归还根焦点；失败写入「添加子任务失败：…」/「提交评论失败：…」并保留草稿与父级标签/撰写区；
  - 在途期间改过内容则保留新草稿（与 R88 新建标签同口径）；`collapse_comment` 在提交在途时忽略取消/Esc；
  - 空评论提交提示「请输入评论内容」；两个输入框 `InputEvent::Change` 清除过期错误；评论提交按钮在途
    切换 `button_busy`「提交中…」并在加载/切任务时复位。
- **守卫**：`gpui-style-audit` 增加提交锁/失败文案/空校验/取消守卫/`button_busy`/输入清错锚点（179/179）。

### 3.4 GPUI R90：切换视图/筛选/排序/关键词后列表停留在旧滚动位置（中）

- **成因**（`app.rs`）：主列表 `VirtualListScrollHandle` 跨查询复用；虚拟列表只按内容高度夹取旧偏移，
  在长列表滚动后切到较短视图（如「今天」）会直接停在底部而非顶部；关键词防抖在列表视图下未走 `sync_views`。
- **修复**：新增 `ListQuerySig`（选中态 / 保存筛选器 id / 状态·优先级·标签筛选 / Logbook 范围与项目 /
  排序键与方向 / 隐藏已完成 / 视图档 / 关键词），`sync_views` 入口检测签名变化即 `list_scroll.set_offset(0)`；
  数据刷新（完成/删除/同步）签名不变不打断当前滚动；关键词防抖与 Esc 清空同步调用 `sync_views`。
- **守卫**：`gpui-style-audit` 增加 `ListQuerySig` / 重置入口 / keyword 无条件 sync 锚点（180/180）。

### 3.5 GPUI R90：日历工具栏/统计年份/表格列头键盘不可达（中低）

- **成因**（`app/calendar_view.rs`、`views/stats.rs`、`views/table.rs`）：日历开始/截止口径、时间轴跨度、
  五档视图 pill，统计热力图年份步进钮/年份下拉，表格可排序列头（含固定首列）均只有裸 `div().on_click`，
  无 `tab_index` / 焦点环 / `Role::Button` / aria 语义；键盘用户无法切日历档位、切年份或点列头排序。
- **修复**：统一套 `widgets::keyboard_focus(…, accent)` + `Role::Button` + 中文 `aria_label`（沿用 GPUI
  Enter/Space 触发同一 `on_click` 路径）；统计年份步进钮仅在可用时纳入焦点链。
- **守卫**：`gpui-style-audit` 增加三处 keyboard_focus / aria 锚点（181/181）。

### 3.6 CMP 第六十一轮：命令面板「切换隐藏已完成」对列表不生效（中高）

- **成因**（`navigation/OrbitAppState.kt`、`ui/screens/TaskListScreen.kt`）：R60 新增命令 `TOGGLE_HIDE_COMPLETED`
  只取反 `settings.hideCompleted`，但列表已完成区改由 `doneSectionOpen` 折叠卡承载且查询强制
  `hideCompleted=false`，命令执行后当前列表无任何变化；折叠卡展开态还是 `remember(spec)` 快照，不响应外部变更。
- **修复**：`toggleHideCompleted` 改为切换 `doneSectionOpen` 并同步 `hideCompleted = !open`；列表已完成折叠卡
  直接读 `state.repo.settings.doneSectionOpen`，⋮ 菜单与命令面板共用 `setDoneExpanded`（同时同步两个字段）。
- **用例**：新增 `Round61FeatureUiTest`：命令面板执行「切换隐藏已完成」→ 当前列表即时展开并显示今天已完成
  任务「整理桌面」→ 再次执行收起并隐藏；`hideCompleted` 偏好同步翻转。
- **守卫**：`parity-check` 增第六十一轮锚点；`ktlint` 基线随行号位移重建。

### 3.7 CMP 第六十一轮：弹层打开时全局快捷键与列表键盘穿透（中高）

- **成因**（`App.kt`、`ui/screens/TaskListScreen.kt`）：根装配消费 `PendingShortcuts` 未检查弹层栈，弹层打开时
  Ctrl+N / Ctrl+P / Ctrl+F / Ctrl+设置等仍会再叠一层快速添加/命令面板或切走底层模块；列表键盘
  `handleListKey` / `ListKeyboardGuard` 也不检查弹层，j/k/Enter/Space 会落到弹层背后的列表（完成/打开任务）。
- **修复**：`App.kt` 弹层打开时仅放行 `BACK`（Esc 逐层关闭），其余全局快捷键让位；`handleListKey` 入口与
  `ListKeyboardGuard` 回调在 `overlay.content != null` 时返回未处理。
- **用例**：新增 `Round61OverlayShortcutUiTest` 2 例：① 快速添加打开时 PALETTE/SEARCH/SETTINGS 均被忽略，
  BACK 仍关闭且底层保持今天列表；② 任务动作弹层打开时 Space 不得把背后光标任务标记完成。
- **守卫**：`parity-check` 增锚点；`ktlint` 基线随行号位移重建。

### 3.8 CMP 第六十一轮：屏幕级可点行桌面悬停/焦点反馈缺口（中）

- **成因**：Round54 只把 `orbitHoverFocusRing` 接入共享控件；侧栏快捷视图/功能入口/新建项目/已归档/项目行、
  看板卡片、表格行、搜索/回收站结果行、命令面板行仍是裸 `clickable` / `combinedClickable`（部分无按压高光），
  desktop JVM 上鼠标悬停无弱强调描边、Tab 聚焦无焦点环；分段卡片行若套单一圆角矩形环还会把首尾段圆角画歪。
- **修复**：
  - `OrbitAdaptive.kt`：`orbitHoverFocusRing` 增加 `Shape` 重载（按 `Shape.createOutline` 路径双倍描边裁切出
    沿轮廓内缩的 1dp / 2dp 环），原 `cornerRadius` 重载委托给 `RoundedCornerShape`，既有调用零改动；
  - `OrbitCardSegment.kt`：新增 `OrbitCardEdge.segmentShape(radius=16.dp)`（首/单段含上圆角、尾/单段含下圆角）；
  - 侧栏五类行、`TaskViews` 看板卡片与表格行、`SearchTrashScreens` 结果行、`OrbitCommandPalette` 结果行统一
    接入 `orbitPressHighlight` + `orbitHoverFocusRing`（共享同一 `interactionSource`，只动绘制层）；
  - 新增 `Round61HoverFocusUiTest`：分段行悬停前后像素差异断言描边实际绘制；既有 `Round54HoverFocusUiTest` /
    `OrbitUiSmokeTest` / `SidebarParityTest` 回归通过。
- **守卫**：`parity-check` 增第六十一轮悬停锚点；`ktlint` 基线重建。

## 4. 动效参考（stringers.io/motion）取舍

沿用 R84 已复核的取舍口径：只吸收「短时长、低位移、只动绘制层、尊重减弱动效」的收尾原则；本轮修复
均为交互状态机、键盘可达、滚动复位与悬停/焦点反馈，不新增装饰性动效，不引入 Shader / 3D / 粒子 / 外链资源。
新加的按压高光（径向高光弹簧收回）与悬停/焦点环复用既有 `orbitPressHighlight` / `orbitHoverFocusRing`，
不改布局与语义，移动端触屏无 hover 时不出现。

## 5. 提交链（均合入 `main`）

| 步骤 | 分支 | 功能提交 | 合并提交 |
| --- | --- | --- | --- |
| 一 GPUI 详情写失败错误保留 | `gpui/r90-detail-error-keep` | `f9e3658` | `1d03ca8` |
| 二 GPUI 关联选择器键盘导航 | `gpui/r90-relation-keyboard` | `e14d037` | `a455d2f` |
| 三 GPUI 详情内联表单提交守卫 | `gpui/r90-detail-form-guards` | `06fc0ad` | `8cb706f` |
| 四 GPUI 列表查询切换滚动复位 | `gpui/r90-list-scroll-reset` | `d657b66` | `531af72` |
| 五 GPUI 工具栏/列头键盘可达 | `gpui/r90-toolbar-keyboard` | `ea7df6e` | `6b53fa6` |
| 六 CMP 隐藏已完成同源生效 | `cmp/r61-hide-completed` | `758bc59` | `f911b9d` |
| 七 CMP 弹层快捷键/列表键让位 | `cmp/r61-overlay-shortcut-guard` | `7249bce` | `aafaee1` |
| 八 CMP 屏幕级行悬停焦点反馈 | `cmp/r61-hover-focus-sweep` | `e446fa3` | `2ada793` |
| 九 收口 | `docs/r90-r61-closeout` | 本文档 / PLAN / CHANGELOG / 索引 / 账本 | 见终验合并提交 |

## 6. 验证结果（2027-01-02）

| 检查 | 结果 |
| --- | --- |
| GPUI `cargo fmt -- --check` / `clippy --offline --lib -- -D warnings` | 0 / 0（两遍） |
| GPUI `ui_behavior --features ui-test` | **41 passed / 0 failed ×2** |
| GPUI `pure_logic` / `workflow` | **249 passed** / **4 passed** ×2（新增 `keep_index_visible_scrolls_minimally_and_clamps`） |
| GPUI `gpui-style-audit` / `gpui-scorecard --gate` / `audit-unbounded --gate` | **181/181** / `GPUI_SCORECARD_OK` / 0 命中 |
| CMP 新增定向（Round61Feature + Round61OverlayShortcut + Round61HoverFocus + Round54HoverFocus + Round60Feature） | 全部 `BUILD SUCCESSFUL` |
| CMP 全量 UI / 交互套件（`*UiTest` + QuickAddFlowTest + OrbitUiSmokeTest + OrbitA11yTest + OrbitTaskRowTest + PlanDaySheetTest） | **53 套 104 passed / 0 failed**（`BUILD SUCCESSFUL`，10m 08s） |
| CMP 定向回归二遍（Round61 ×3 + Round54HoverFocus + QuickAddFlow + Round60Feature） | **6 套 8 passed / 0 failed ×2**（`BUILD SUCCESSFUL`；二遍 `--rerun` 强制重跑） |
| CMP 静态 / 发版门禁 | `PARITY_OK` / `style-check` 通过 / `KTLINT_OK` / `TOKEN_PARITY_OK` 85/85 / `PARITY_REPORT OK` / `RELEASE_READINESS_OK` / `RELEASE_LOG_OK` / `DEPS_LATEST_OK` 13/13 |

## 7. 环境边界（如实登记）

- GPUI 为 Windows 11 下 `cargo fmt/clippy/check/test`（无头 `TestAppContext`）+ 样式/记分板/无界审计实测；
  本轮未重跑真窗几何探针、截图、release 构建、安装包与 20k 探针（未改布局几何与运行时性能路径）；
  未在 macOS / Linux 验收。
- CMP 以桌面 JVM Skiko Compose UI 测试实测（真实点击 / 长按 / 输入 / 按键 / 鼠标悬停 / 像素捕获）；
  未在 Android / iOS 真机或模拟器验收，未做真机 GPU 帧采样；未跑完整 500+ 纯逻辑 `desktopTest` 套件
  （本轮以全部 UI/交互套件 + 静态/发版门禁为准）；三端打包产物未重打。
- 本轮未新增性能指标；`gpui-scorecard` / `cmp-scorecard` 维持既有基线。
- 清理本机测试日志 `round61-*.log` / `final-cmp-ui-1.log` / `target/tmp/final*-*.log` 等 gitignore 产物
  （未触及源码或正式数据目录）。

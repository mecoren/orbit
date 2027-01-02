# 96 GPUI R92 / CMP 第六十三轮：可访问性 / 悬停反馈 / 窄屏布局收口（2027-01-02）

> 目标：对 GPUI 桌面壳与 `apps/mobile-cmp` 继续做核心功能与交互路径复测（点击 / 悬停 / 滚动 / 切换 /
> 表单输入与提交 / 加载状态 / 弹窗 / 响应式 / 过渡动画），以真实代码审计与无头交互测试定位并修复
> 用户可见缺陷；每项修复独立分支提交并 `--no-ff` 合入 `main`；不引入外链资源 / 新依赖，不改性能记分板
> 既有指标与同步白名单。

## 1. 基线与方法

| 端 | 方式 | 说明 |
| --- | --- | --- |
| GPUI 无头交互 | `cargo test --offline --test ui_behavior --features ui-test -- --test-threads=1` | gpui `TestAppContext` 真派发键盘 / 鼠标 / 滚轮事件 |
| GPUI 纯逻辑 / 流程 | `pure_logic`、`workflow`、`clippy --offline --lib -- -D warnings`、`fmt --check`、`check --offline --lib` | 状态机、工具函数与核心流程回归 |
| GPUI 静态 / 性能门禁 | `gpui-style-audit`、`gpui-scorecard --gate`、`audit-unbounded --gate` | 样式/锚点守卫与性能基线 |
| CMP 交互 / UI | `:composeApp:desktopTest`（Skiko Compose UI 测试，真实点击 / 长按 / 输入 / 按键 / 悬停 / 像素捕获） | 本轮新增 4 套 4 例 Round63；全量 `desktopTest` 回归另跑 |
| CMP 静态门禁 | `parity-check` / `style-check` / `ktlint-check` / `token-parity` / `parity-report` / `release-readiness` / `release-log-check` / `deps-check --check` | 全量复跑 ×2 |

改动前基线：GPUI `ui_behavior` 41、`pure_logic` 249、`workflow` 4、`gpui-style-audit` 189/189、
`gpui-scorecard --gate` 绿、`audit-unbounded --gate` 0；CMP 定向 UI/交互测试与静态门禁全绿；工作区干净。

## 2. 交互覆盖矩阵（实测 + 静态守卫）

| 类别 | GPUI 实测 / 校验 | CMP 实测 / 校验 |
| --- | --- | --- |
| 点击 | 保存筛选器档位行/项目标签 chips、搜索浮层清空/查看全部/分类标签接入键盘焦点后 Enter 可激活 | 快速添加工具档/更多/创建、关于页列表行、表格排序/加载更多、统计年份档、四象限星标改走 `orbitClickable`，行为不变 |
| 悬停 / 焦点 | 保存筛选器 chip `focus_visible` 描边；`widgets::keyboard_focus` 统一焦点环 | 快速添加工具栏（工具档/更多/创建）、关于页三分段列表、看板/表格加载更多、表格排序表头、统计年份档、四象限行与星标、搜索最近历史/结果行、回收站恢复/删除、保存筛选器命中预览行、设置色板与标签改色圆钮统一 `orbitHoverFocusRing` + `orbitPressHighlight` |
| 滚动 | 既有平滑滚动/滚动条/查询切换复位回归（ui_behavior 41） | 编辑操作预览行与快速添加工具栏同口径横向滚动，320dp 全档位不越出卡片；既有列表窗口化/Virtual 回归 |
| 切换 | 搜索浮层 Tab 可达清空历史/查看全部/分类标签（保留 Ctrl+1–5） | 编辑操作预览与底部工具栏镜像 |
| 表单输入与提交 | 既有表单回归通过；筛选器条件表单键盘可达 | 既有 QuickAddFlow / 提交防抖 / 弹层提交闸回归通过 |
| 加载状态 | 既有加载态回归通过（`ui_behavior`/`pure_logic`） | 既有骨架/在途态回归通过 |
| 弹窗 | 既有弹层进出场与焦点圈定回归通过 | 既有弹层退场/返回链回归通过 |
| 响应式 | 既有窄窗/响应式回归通过 | 320dp 全档位编辑操作预览行横向滚动不溢出（新增用例） |
| 过渡动画 | 既有弹簧/错峰/退场残影/减弱动效守卫不变 | 既有 `orbitTransition`/`orbitItemMotion`/减弱动效直落不变；本轮不新增装饰性动画 |

## 3. 发现与修正

### 3.1 GPUI R92：保存筛选器条件表单档位行与项目/标签 chips 键盘不可达（中）

- **成因**：`views/saved_filter.rs` 的 `cycle_row`（仅收藏/有提醒/有附件/有未完成子任务）与
  `condition_menu_row`（状态/优先级下限/截止范围）只有 `.hover` + `.on_click`，没有 `tab_index(0)` /
  `focus_visible` / `Role::Button` / `aria_label`；项目、标签多选 chips 同样只有点击，键盘与读屏都无法操作。
- **修复**：两个行构造统一套 `widgets::keyboard_focus(…, p.accent)` + `Role::Button` + 中文 `aria_label`
  （`{label}：{value}，点击切换/选择`）；项目/标签 chips 补 `Role::Button` + `aria_label` + `aria_toggled`
  + `tab_index(0)` + `focus_visible` 描边（与日期字段/标签色板同档）。
- **守卫**：`gpui-style-audit` 增 R92 锚点（190/190）。

### 3.2 GPUI R92：搜索浮层清空历史/查看全部/分类标签不在 Tab 链（中）

- **成因**：`views/search.rs` 的 `search-history-clear`、结果底部 `search-show-all` 与 `search-filter`
  分类标签均标注了 `Role::Button`/`Role::Tab` 并支持鼠标点击，但没有 `tab_index(0)`；清空历史在键盘上
  完全无入口（其余有 Ctrl+1–5 / Ctrl+Enter 快捷路径）。
- **修复**：三处统一经 `widgets::keyboard_focus(…, p.accent)` 接入 Tab 链与焦点环，分类标签保留
  `aria_selected` 并保持 `Ctrl+1–5` 快捷切换。
- **守卫**：`gpui-style-audit` 再增 R92 锚点（191/191）。

### 3.3 CMP 第六十三轮：编辑操作预览行 320dp 极窄屏溢出（中高）

- **成因**：`SettingsScreens.kt` 的 `QuickActionsScreen` 预览 `Row(horizontalArrangement = spacedBy(14.dp))`
  没有任何滚动或换行；启用全部 8 档（日期/提醒/优先级/标签/项目/图片/模板/全屏）时在 320dp 极窄屏
  内容宽度超过卡片，图标与文字会画到卡片外。
- **修复**：预览行改为 `.fillMaxWidth().testTag("quick-actions-preview").horizontalScroll(rememberScrollState())`
  （与「快速添加」工具栏同口径横向滚动），卡片内不越界。
- **用例**：新增 `Round63QuickActionsPreviewUiTest`：320dp 全 8 档启用，断言预览行具横向滚动动作且
  `bounds.right <= 320f`。

### 3.4 CMP 第六十三轮：快速添加工具栏工具档/更多/创建按钮无悬停与焦点反馈（中）

- **成因**：`QuickAddSheet.kt` 的工具栏 `QuickToolbarButton`（图标圆形 / 已选胶囊）、右侧「更多操作」
  ⊙ 与「创建任务」发送钮仍裸 `.clickable`，桌面 JVM 悬停无反馈、无可访问角色。
- **修复**：三处统一接 `orbitPressHighlight` + `orbitHoverFocusRing`（圆形/胶囊同圆角）+ `orbitClickable`
  （`Role.Button`），与 `OrbitIconButton`/屏幕级行同源；移除不再使用的 `clickable` 导入。
- **用例**：新增 `Round63QuickAddHoverUiTest`：打开快速添加，悬停工具栏「提醒」与「更多操作」，
  像素差异 > 0；既有 `QuickAddFlowTest`/`Round55QuickAddSubmitUiTest`/`Round56QuickAddSettingsUiTest`/
  `Round59SheetShortcutUiTest` 回归通过。

### 3.5 CMP 第六十三轮：屏幕级剩余裸 `.clickable` 无悬停/焦点环（中）

- **成因**：关于页更新日志/开源组件/开源许可三分段列表行、看板/表格「加载更多」、表格 `SortHeaderCell`、
  统计热力图年份档、四象限任务行（只有按压高亮没有悬停环）与行内星标钮仍是裸 `.clickable`。
- **修复**：关于页三处使用 `OrbitCardEdge.of(...).segmentShape()` 形状环 + `orbitPressHighlight`；
  看板/表格加载更多与统计年份档接 `OrbitShapes.small` / 6dp 圆角环；排序表头接 `OrbitShapes.xs` 环 +
  `Role.Button`；四象限行补 `orbitHoverFocusRing`，星标钮接 `CircleShape` 环与 `Role.Button`。
- **用例**：新增 `Round63ScreenHoverUiTest`：渲染更新日志，悬停首行，根像素差异 > 0。

### 3.6 CMP 第六十三轮：搜索/回收站/保存筛选器/设置色板仍为裸 `.clickable`（中低）

- **成因**：`SearchTrashScreens.kt` 的最近搜索「清除」与词条行、搜索结果项目/评论行、回收站「恢复/删除」
  胶囊；`SavedFiltersScreen.kt` 命中预览任务行；`SettingsScreens.kt` `ColorSwatchRow` 三处色点与 `LabelRow`
  改色圆钮仍裸 `.clickable`，桌面 JVM 无悬停/焦点反馈。
- **修复**：统一接入 `orbitPressHighlight` + `orbitHoverFocusRing` + `orbitClickable`（列表行用
  `OrbitShapes.small`/10dp/8dp 圆角、圆形色点用 `CircleShape`），保留既有 `semantics` / `contentDescription`；
  移除不再使用的 `clickable` 导入。
- **用例**：新增 `Round63SearchHoverUiTest`：渲染搜索页并预置最近搜索词，悬停词条行，根像素差异 > 0。

## 4. 动效参考（stringers.io/motion）取舍

沿用 R84 已复核的目录口径：只吸收「短时长、低位移、只动绘制层、尊重减弱动效」的收尾原则。本轮新增改动均为
键盘可达 / 悬停与焦点反馈 / 窄屏滚动容器，不新增装饰性动效，不引入 Shader / 3D / 粒子 / 外链资源；
所有悬停环与按压高亮走既有 `orbitHoverFocusRing` / `orbitPressHighlight`（`LocalOrbitReduceMotion` 下关闭动画），
`SettingsScreens` 预览行仅加横向滚动不改视觉尺寸。移动端触屏无 hover 不增加额外形态，桌面端悬停不改默认静态像素。

## 5. 提交链（均合入 `main`）

| 步骤 | 分支 | 功能提交 | 合并提交 |
| --- | --- | --- | --- |
| 一 GPUI 保存筛选器条件表单键盘可达 | `gpui/r92-saved-filter-keyboard` | `4bbb63f` | `314c19a` |
| 二 GPUI 搜索浮层操作键盘可达 | `gpui/r92-search-overlay-keyboard` | `8af5ff2` | `8010a9a` |
| 三 CMP 编辑操作预览行窄屏滚动 | `cmp/r63-quick-actions-preview-narrow` | `cd94028` | `589362e` |
| 四 CMP 快速添加工具栏悬停反馈 | `cmp/r63-quick-add-hover` | `1989610` | `34b8472` |
| 五 CMP 屏幕级悬停焦点环补齐 | `cmp/r63-screen-hover-ring` | `8d207a9` | `5fe6638` |
| 六 CMP 搜索/回收站/筛选器/色板悬停环 | `cmp/r63-search-trash-settings-hover` | `deb7340` | `0c708e1` |
| 七 收口 | `docs/r92-r63-closeout` | 本文档 / PLAN / CHANGELOG / 索引 / 账本 | 见终验合并提交 |

## 6. 验证结果（2027-01-02）

| 检查 | 结果 |
| --- | --- |
| GPUI `cargo fmt -- --check` / `clippy --offline --lib -- -D warnings` / `check --offline --lib` | 0 / 0 / 0（两遍） |
| GPUI `ui_behavior --features ui-test` | **41 passed / 0 failed ×2** |
| GPUI `pure_logic` / `workflow` | **249 passed** / **4 passed** ×2 |
| GPUI `gpui-style-audit` / `gpui-scorecard --gate` / `audit-unbounded --gate` | **191/191** ×2 / `GPUI_SCORECARD_OK` ×2 / 0 命中 ×2 |
| CMP 定向回归（Round63 ×4 套 + Round62 ×6 套 + Round61 ×3 套 + QuickAddFlow + Round55QuickAddSubmit + Round56QuickAddSettings + Round59SheetShortcut + OrbitUiSmoke + MatrixParity + ViewModesParity + Round57InteractionFix + Round54HoverFocus + PlanDaySheet + AttachmentPreview） | **24 套 32 passed / 0 failed ×2**（二遍 `--rerun-tasks`） |
| CMP 全量 `desktopTest --rerun-tasks` | **190 suites / 591 passed / 0 failed / 0 skipped**（`BUILD SUCCESSFUL`，13m54s） |
| CMP 静态 / 发版门禁 ×2 | `PARITY_OK` / `style-check` 通过 / `KTLINT_OK` / `TOKEN_PARITY_OK` 85/85 / `PARITY_REPORT OK` 14/14 / `RELEASE_READINESS_OK` / `RELEASE_LOG_OK` / `DEPS_LATEST_OK` 13/13 / `cmp-scorecard --gate` `SCORECARD_OK`（`--self-test` `SELF_TEST_OK`） |

## 7. 环境边界（如实登记）

- GPUI 为 Windows 11 下 `cargo fmt/clippy/check/test`（无头 `TestAppContext`）+ 样式/记分板/无界审计实测；
  本轮未重跑真窗几何探针、截图、release 构建、安装包与 20k 探针（未改布局几何与运行时性能路径）。
- CMP 以桌面 JVM Skiko Compose UI 测试实测（真实点击 / 输入 / 按键 / 悬停 / 像素捕获）；未在 Android / iOS
  真机或模拟器验收，未做真机 GPU 帧采样；未重打三端打包产物；`parity-report` 生成文档的 `生成时间` 行在验证后
  回滚，保持既有基准文件不因时间戳漂移。
- 本轮未新增性能指标；`gpui-scorecard` / `cmp-scorecard` 维持既有基线。
- 审计登记但未纳入本轮的项目（后续可评估）：CMP 详情页内联可点块（标题/描述/提醒胶囊/关联/子任务标题）与
  任务列表页剩余裸 `.clickable` 的悬停/焦点环；CMP 320dp 极窄屏深层子任务行 4 个图标钮挤压标题的布局；
  GPUI 日期选择器月格/重复规则等弹层内非 Tab 停靠控件与已有方向键路径的焦点可见性统一。

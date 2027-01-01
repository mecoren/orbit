# 88 GPUI R84 / CMP 第五十四轮：交互全量复测与 IME / 悬停 / 过渡收口（2027-01-01）

> 目标：在 R83 / 第五十三轮基础上继续对 GPUI 与 CMP 做全量交互复测（点击 / 悬停 / 滚动 / 切换 / 表单输入与提交 /
> 加载状态 / 弹窗 / 响应式 / 过渡动画），对照 [stringers.io/motion](https://stringers.io/motion/) 动效目录复核
> 可借鉴的现代运动设计，只采纳与本仓 Arke / Linear 设计语言一致、且不伤性能 / 可用性 / 无障碍的方案。每项修复独立分支
> 提交并 `--no-ff` 合入 `main`；本轮不改性能记分板指标与同步白名单。

## 1. 基线与方法

| 端 | 方式 | 说明 |
| --- | --- | --- |
| GPUI 无头交互 | `cargo test --offline --test ui_behavior --features ui-test -- --test-threads=1` | gpui `TestAppContext` 真派发键盘 / 鼠标 / 滚轮事件；本轮新增真实 marked text 组合输入（`EntityInputHandler::replace_and_mark_text_in_range`）用例 |
| GPUI 纯逻辑 / 流程 | `pure_logic`、`workflow` | 246 + 4 用例回归 |
| CMP 交互 / UI | `:composeApp:desktopTest`（Skiko Compose UI 测试，真实点击 / 按键 / 鼠标悬停 / 像素捕获） | 20 套 48 例回归（含本轮新增 2 套 3 例） |
| CMP 静态门禁 | `style-check` / `parity-check` / `ktlint` / `token-parity` / `parity-report` / `release-readiness` | 全量复跑 |
| 动效参考 | `curl https://stringers.io/motion/catalog.json` + `index.tsv` | 100 条交互（82 signature / 18 essential）按类别复核 |

本轮基线（改动前）：GPUI `ui_behavior` 34 passed、`pure_logic` 246、`workflow` 4；`gpui-style-audit` 157/157；
CMP `Round53InteractionUiTest` / `Round54` 目标套件可跑通；主线 `main == origin/main == 9b8bf04` 工作区干净。

## 2. 发现与修正

### 2.1 GPUI R84：IME 组合态 Esc / ↑↓ 越过候选（中，全输入面）

- **成因**：R83 只给命令面板 / 全局搜索的回车加了 `is_composing()` 守卫。仓库里多处用 `cx.intercept_keystrokes`
  先于 InputState 的 `escape` 绑定处理 Esc（面板 / 搜索 / 新建抽屉 / 设置搜索 / 设置恢复模态），另有详情抽屉、
  标签管理、保存筛选器、规划今天卡片级 `on_key_down` 以及根级 `on_key_down` 兜底——这些路径都不检查输入法组合态：
  中文候选未上屏时按 Esc（期望取消候选）会关闭抽屉 / 命令面板 / 搜索浮层、显示「放弃草稿」确认、清空搜索词或重置快速添加；
  组合期间按 ↑↓ 还会移动命令面板 / 搜索结果高亮而非切换候选。
- **修正**：
  - `ui/field.rs` 新增共享原语 `cancel_input_composition` / `cancel_textarea_composition`：输入框处于
    `is_composing()` 时调用 `EntityInputHandler::unmark_text` 取消候选并返回 `true`，调用方据此消费该 Esc、不再执行外层动作；
  - 命令面板 / 全局搜索：Esc 先走取消组合（组合期不关闭面板 / 不关搜索），↑↓ 在组合期返回未处理（不移动高亮）；
  - 新建抽屉、设置搜索、设置恢复密码模态：Esc 拦截器先尝试取消组合；描述编辑态 / 关闭抽屉 / 清空搜索 / 关闭模态在其后；
  - 详情抽屉、标签管理、保存筛选器、规划今天：各自新增 App 级 Esc 守卫，仅在自身输入框组合态时取消组合并
    `stop_propagation`（只检查自有 InputState，不会与其他视图互扰）；
  - 根级输入（快速添加、列表关键词、评论框、编辑项目标题、新建项目、内联标题 / 描述、容量预算、开源组件筛选、主密码）
    由 `OrbitApp::new` 一处 App 级 Esc 守卫统一覆盖，组合期不会再触发快速添加重置 / 清空关键词 / 关闭所在弹层。
- **用例**：`ui_behavior` 新增 2 例：
  - `command_palette_ime_composition_guards_enter_arrows_and_escape`：写入 marked text「view」→ Enter 不执行、
    ↓ 不移动高亮、Esc 只取消组合（面板保持打开）→ 取消组合后 Enter 执行首条命中 `ViewList`；
  - `search_overlay_ime_composition_escape_cancels_without_closing`：组合态 Esc 不关闭搜索浮层且不发 `Closed`，
    非组合态 Esc 正常关闭并发出 `Closed`。
- **守卫**：`gpui-style-audit` 新增 R84 组合态 Esc/方向键守卫检查（157 → 158）。

### 2.2 GPUI R84：新建抽屉校验错误红条输入后滞留（低）

- **成因**：空标题按回车提示「请先填写标题，再创建任务」后，标题 `InputEvent::Change` 只做 200 字钳位，没有清除错误；
  用户开始补标题时过期红条仍留在页脚上方直到再次提交。
- **修正**（`views/create.rs`）：标题输入 `Change` 时 `error.take()` 并重绘，开始修正即刻收起红条。
- **守卫**：`gpui-style-audit` R84 增加错误清除检查（158 → 159）。

### 2.3 CMP 第五十四轮：共享控件桌面端悬停 / 焦点反馈缺口（中）

- **成因**：`orbitHoverFocusRing` 已存在但只接在 `OrbitTaskRow` 与 `OrbitIconButton` 两处；`OrbitPrimaryButton` /
  `OrbitTonalButton` / `OrbitTextButton` / `OrbitActionRow` / `OrbitInfoRow` / `OrbitChip` / `OrbitSettingsRow` /
  `OrbitColorSwatches` 均未接入，桌面 JVM 上鼠标悬停无弱强调描边、键盘 Tab 聚焦无主题色焦点环。
- **修正**（`ui/components/OrbitComponents.kt`）：
  - Miuix `Button` / `BasicComponent` 传入独立 `MutableInteractionSource` 并挂同源 `orbitHoverFocusRing`
    （悬停 1dp accent 32% 描边、焦点 2dp accent 描边，与任务行 / 图标钮同口径）；
  - 操作行 / 信息行 / 筛选标签 / 色板补 `orbitHoverFocusRing`（信息行仅可点击时挂、设置行 `onClick != null` 才传
    interactionSource），色板同时补 `orbitPressHighlight`；所有 hover / focus 状态只影响绘制，不改布局 / 语义 /
    移动端触控（触屏无 hover 时不出现）。
- **用例**：新增 `Round54HoverFocusUiTest`：headless 捕获 `OrbitActionRow` / `OrbitPrimaryButton` / `OrbitChip`
  三代表控件悬停前后像素图，断言存在差异（描边实际绘制）；`parity-check` 增第五十四轮锚点。

### 2.4 CMP 第五十四轮：命令面板键盘导航与滚动跟随回归（测试补齐）

- **背景**：CMP 命令面板 `Card.onPreviewKeyEvent` 已实现 ↑↓ / Enter / Esc，行内 `BringIntoViewRequester` 负责滚动跟随，
  但此前无任何键盘导航用例（Round39 只覆盖点击与输入过滤）。
- **验证**（新增 `Round54PaletteKeyboardUiTest` 2 例，无需改产品代码）：
  - `arrowKeysNavigateScrollIntoViewAndEnterExecutesSelectedCommand`：空查询下 ↓ 12 条选中 `CommandCatalog.all[12]`
    （回收站）且 `assertIsDisplayed()` 证明列表已滚动跟随；↑ 回退到第 12 条（完成历史）；Enter 执行并关闭面板切到对应页面；
  - `filteredResultsKeepKeyboardSelectionAndScrollToTop`：↓↓↓↓ 后输入筛选词高亮复位到首条命中（主题切换），Enter 执行生效。
- **守卫**：`parity-check` 增第五十四轮键盘导航锚点。

### 2.5 CMP 第五十四轮：宽屏 /「更多」模块切换无过渡（低）

- **成因**：紧凑底栏前 4 模块走 `HorizontalPager` 弹簧切页；宽屏导航轨与紧凑「更多」面板模块走
  `key(state.activeModule) { OrbitNavHost(...) }` 直接换树，切换生硬（GPUI 同场景已有 `switch_reveal`）。
- **修正**：
  - `ui/components/OrbitMotionPrimitives.kt` 新增 `Modifier.orbitSwitchReveal(revealKey)`：key 变化时 160ms 淡入
    （0.60 → 1）+ 4dp 上浮（`orbitTween(fast, decelerate)`，首次组合直落终态、减弱动态直落终态），只作用 `graphicsLayer`；
  - `ui/shell/HomeShell.kt` 非 Pager 分支外层 Box 挂 `orbitSwitchReveal(state.activeModule)`；分栏内栈深变化
    activeModule 不变不重播；Pager 分支保持原弹簧切页不变。
- **守卫**：`parity-check` 增第五十四轮模块切换锚点；定向导航 / 宽屏 / 冒烟用例全绿。

## 3. 动效参考（stringers.io/motion）取舍

- 目录 100 条（82 signature / 18 essential）以 SwiftUI / Expo 演示片为主；与本仓待办场景同域且可借鉴的条目集中在
  `menus_sheets`（multi-detent spring sheet / blur-scale modal / dynamic pill toast / contextual quick-action popover）、
  `card_layout`（grid-to-list morph / calendar week-month morph / shared-element card expand）、`controls_nav`
  （elastic quantity stepper）与 `action_buttons`（send-paper-plane micro feedback / hold-to-confirm）。
- **采纳**：仅吸收「短时长、低位移、只动绘制层、尊重减弱动效」的收尾原则——本轮 CMP 模块切换的 160ms / 4dp 揭示即与
  GPUI `switch_reveal` 同档；悬停 / 焦点反馈复用既有 `OrbitHoverFocusRing` 不改动效体系。
- **明确不采纳**：Shader / 液态玻璃噪声、3D 翻转 / 透视卡片、无限微粒 / 光球、惯性拖拽多档吸附重排等重特效——
  与本仓 Arke / Linear 克制的产品语言不一致，且在移动 / 低端 GPU 上会损害帧率与可读性；现有 Miuix OS4 玻璃底栏 /
  页头已承担材质层级表达。列表项已有 `orbitItemMotion` 淡入 / 重排弹簧，不再叠加错峰入场（避免长列表性能与视觉噪声）。

## 4. 提交链（均合入 `main`）

| 步骤 | 分支 | 功能 / 测试提交 | 合并提交 |
| --- | --- | --- | --- |
| 一 GPUI R84 IME 组合态 Esc / 方向键守卫 | `gpui/r84-ime-escape` | `f4da6ec` | `b8fb04f` |
| 二 CMP 第五十四轮共享控件悬停 / 焦点反馈 | `cmp/r54-hover-focus` | `681e342` | `96b7a62` |
| 三 CMP 第五十四轮命令面板键盘导航回归 | `cmp/r54-palette-keyboard` | `5b4b221` | `c1f671b` |
| 四 GPUI R84 全局搜索 IME 组合态回归 | `gpui/r84-search-ime-test` | `25da344` | `814e761` |
| 五 GPUI R84 新建抽屉校验错误清除 | `gpui/r84-form-error-clear` | `33c9e33` | `757649a` |
| 六 CMP 第五十四轮宽屏 / 更多模块切换轻过渡 | `cmp/r54-module-switch-reveal` | `73621cc` | `c47fd83` |
| 七 收口 | `docs/r84-c54-closeout` | 本文档 / CHANGELOG / 索引 / 账本 | 见终验合并提交 |

## 5. 验证结果

| 检查 | 结果 |
| --- | --- |
| GPUI `ui_behavior --features ui-test` | **36 passed / 0 failed**（新增 2 例真实 marked text 组合回归；×2 复跑） |
| GPUI `pure_logic` / `workflow` | **246 passed** / **4 passed** |
| GPUI `cargo fmt -- --check` / `clippy --offline --lib -- -D warnings` / `check --offline --lib` | 0 / 0 / 0 |
| GPUI `gpui-style-audit` | **159/159** |
| GPUI `gpui-gate --gate` / `gpui-parity` / `ui-entry-parity` / `parity-report` / `audit-unbounded --gate` | 14 项 OK / `GPUI_PARITY_OK`（138 共享 · 24 · 15） / `UI_ENTRY_PARITY_OK` / 14/14 OK / 0 命中 |
| CMP 交互 UI 回归（20 套含 `Round54HoverFocusUiTest` / `Round54PaletteKeyboardUiTest`） | **48 passed / 0 failed / 0 skipped**（BUILD SUCCESSFUL，5m33s）；二遍定向复跑 7 套 **17 passed / 0 failed / 0 skipped**（含 R54 ×2 套 + R53 + R39 命令面板 + R49 + 冒烟 + 宽屏工作区） |
| CMP `style-check` / `parity-check` / `ktlint-check` / `token-parity` / `parity-report` / `release-readiness --self-test` | 通过 / `PARITY_OK` / `KTLINT_OK` / 85/85 / 14/14 OK / 12 项→13 检出 OK |

## 6. 环境边界（如实登记）

- GPUI 本轮验证以无头交互测试 + 静态门禁 / 记分板门禁为主；未重跑真窗几何探针 / 截图、release 构建、安装包与
  20k 探针（本轮不触布局几何与运行路径指标）；未在 macOS / Linux 验收。
- CMP 以桌面 JVM Skiko Compose UI 测试（含悬停像素捕获）实测；未在 Android / iOS 真机或模拟器验收，未做真机 GPU
  帧采样与完整 500+ `desktopTest` 全量回归（仅交互 / UI 相关 20 套 48 例 + 静态门禁）；性能记分板未重录（无运行时路径改动）。
- IME 组合态回归使用 gpui 平台输入协议注入 marked text（验证状态机与事件派发），不驱动真实 OS 输入法候选窗。
- `stringers.io/motion` 仅作为动效取舍参考，未引入任何外链资源 / 运行期依赖。

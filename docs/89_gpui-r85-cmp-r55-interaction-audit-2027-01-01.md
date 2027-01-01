# 89 GPUI R85 / CMP 第五十五轮：交互复测与表单 / 键盘 / 可访问性收口（2027-01-01）

> 目标：在 R84 / 第五十四轮基础上继续对 GPUI 与 CMP 做全量交互复测（点击 / 悬停 / 滚动 / 切换 / 表单输入与提交 /
> 加载状态 / 弹窗 / 响应式 / 过渡动画），重点核查桌面键盘与表单边界、弹层退场窗状态、可访问性与焦点归还。
> 每项修复先写回归用例或门禁锁定，再改产品代码；每个修复独立分支提交并 `--no-ff` 合入 `main`。本轮不改性能记分板
> 指标、同步白名单与布局几何。

## 1. 基线与方法

| 端 | 方式 | 说明 |
| --- | --- | --- |
| GPUI 无头交互 | `cargo test --offline --test ui_behavior --features ui-test -- --test-threads=1` | gpui `TestAppContext` 真派发键盘 / 鼠标 / 滚轮 / marked text；本轮新增设置页文本焦点识别用例 |
| GPUI 纯逻辑 / 流程 | `pure_logic`、`workflow` | 246 + 4 用例回归 |
| CMP 交互 / UI | `:composeApp:desktopTest`（Skiko Compose UI 测试，真实点击 / 输入 / 按键 / 语义树） | 36 套 78 例 UI/交互套件回归（含本轮新增 6 套 7 例） |
| CMP 静态门禁 | `style-check` / `parity-check` / `ktlint-check` / `token-parity` / `parity-report` / `release-readiness` | 全量复跑；本轮 `parity-check` 新增第五十五轮 3 项锚点 |

本轮基线（改动前）：GPUI `ui_behavior` 36、`pure_logic` 246、`workflow` 4、`gpui-style-audit` 159/159；
CMP 29 套 UI 交互套件 70 passed / 0 failed；工作区干净。

## 2. 发现与修正

### 2.1 CMP 第五十五轮：云同步超时输入逐字编辑被即时钳制打断（中）

- **成因**（`ui/screens/SyncBackupScreens.kt`）：请求超时字段直接以 `config.timeoutSeconds.toString()` 作受控值，
  每次 `onValueChange` 都把数字 `coerceIn(5, 600)` 并立刻回写配置；用户逐字输入 `120` 时，首字 `1` 被改写成 `5`，
  后续输入变成 `52 → 520`，无法正常输入。
- **修正**：拆出 `timeoutDraft` 草稿状态与已提交配置；仅接受数字且最多 3 位，草稿始终保留用户原文，只有落在
  `5..600` 才写回 `syncConfig.timeoutSeconds`；配置外部重置（如断开云同步）时草稿随键重置。
- **用例**：新增 `Round55FormInputUiTest`：输入 `1` 保留草稿且不落配置 → `120` 写回 → 越界 `700` 保留草稿不改配置
  → 下限 `5` 正常写回。

### 2.2 CMP 第五十五轮：文本编辑期间 Ctrl+Z / 重做被全局任务撤销吞掉（中高）

- **成因**（`desktopApp/.../DesktopMain.kt`）：桌面窗口级 `onPreviewKeyEvent` 无条件把 `Ctrl/Cmd+Z`、
  `Ctrl/Cmd+Shift+Z`、`Ctrl+Y` 映射为 `AppShortcut.UNDO / REDO` 并消费，光标在任意 `OrbitTextField` 时字段自身
  的文本撤销 / 重做栈永远收不到按键。
- **修正**：新增 `navigation/TextInputFocusGuard`：`OrbitTextField` 聚焦登记 token、失焦 / 离树释放；
  `AppShortcut.yieldsToTextEditing()` 判定撤销 / 重做是否让位。桌面壳仅在非文本编辑态派发这两个快捷键，
  其余全局快捷键不变。
- **用例**：新增 `Round55TextUndoGuardUiTest`（2 例）：快捷键归属纯函数断言；`OrbitTextField` 聚焦登记与离树释放。

### 2.3 CMP 第五十五轮：快速添加退场窗内重复提交产生重复任务（高）

- **成因**（`ui/sheets/QuickAddSheet.kt`）：`submit()` 无在途 / 已提交守卫；首次 `Ctrl/Cmd+Enter` 创建任务并触发
  `overlay.dismiss()` 后，面板仍在退场动画中保持组合，重复 `KeyDown` 或发送钮连点再次调用 `submit()`，创建两条任务
  并记两次撤销。
- **修正**：新增 `submitted` 本地提交闸，标题校验通过后先置位再建任务；发送钮可用态与提交闸同源，退场期间忽略键盘与点击重入。
- **用例**：新增 `Round55QuickAddSubmitUiTest`：同帧连续两次 `Ctrl+Enter` 只创建一条任务。

### 2.4 CMP 第五十五轮：命令面板接力打开的快速添加在选择器关闭后失焦（中高）

- **成因**（`QuickAddSheet.kt` + `OrbitOverlay.kt`）：快速添加以首次组合时的 `overlay.depth` 为焦点基线；经命令面板
  「新建任务」打开时旧面板仍在退场栈内（基线记为 2），旧层摘除后实际深度变 1，之后打开 / 关闭提醒等选择器深度
  在 1↔2 变化，永远不满足恢复条件，输入框失焦、IME 收起。
- **修正**：`OrbitOverlayState` 新增 `activeDepth`（不计退场中的旧层），快速添加以 `activeDepth` 记录基线；旧层退场
  不再抬高基线，选择器关闭回基线时恢复输入框焦点。
- **用例**：新增 `Round55QuickAddFocusUiTest`：命令面板 → 新建任务 → 输入 → 提醒选择器 → 点击预设 → 输入框保持焦点；
  既有 `QuickAddFlowTest` FAB 路径同步回归。

### 2.5 CMP 第五十五轮：月历日格仅 pointerInput，键盘 / 读屏不可激活（中）

- **成因**（`ui/components/OrbitMonthGrid.kt`）：日格声明 `Role.Button` 与 `contentDescription/selected`，但交互只有
  裸 `pointerInput { detectTapGestures }`，没有 OnClick 语义动作也不可聚焦；键盘用户与读屏无法选日期。
- **修正**：改走 `orbitCombinedClickable`（点击 / 长按，暴露 OnClick 语义与焦点）并接入 `orbitHoverFocusRing`；
  保留原 `contentDescription`、`selected` 与任务圆点独立点击区域。
- **用例**：新增 `Round55MonthGridA11yUiTest`：`assertHasClickAction` → 点击选中 → 长按新建入口仍触发。

### 2.6 CMP 第五十五轮：日期选择器跨年代后年代网格停在旧十年（中低）

- **成因**（`ui/sheets/OrbitSheets.kt`）：`decadeStart` 只在打开时初始化；年视图箭头只改 `year`，进入年代视图后
  仍渲染旧十年，当前年份从网格消失且无选中项。
- **修正**：年视图步进时同步 `decadeStart = (year / 10) * 10`；标题切到年代视图时按当前年份重锚，保留年代视图
  左右翻组独立步进。
- **用例**：新增 `Round55DatePickerDecadeUiTest`：2027 进入年视图 → 下一年 ×5 到 2032 → 切年代视图断言标题
  `2030 – 2041` 与年份格 `2032` 存在。

### 2.7 GPUI R85：侧栏行内新建项目 Enter + Blur 双重提交（高）

- **成因**（`app.rs` / `app/writes.rs`）：新建项目输入框 `PressEnter` 与 `Blur` 都调用 `create_project`，
  而 `create_project` 无在途守卫且成功前不清输入；连按 Enter 或 Enter 后立即点别处会并发创建两个同名项目。
- **修正**：`OrbitApp` 新增 `new_project_inflight`，`create_project` 入口守卫并在成功 / 失败分支复位；失败保留输入便于重试。
- **守卫**：`gpui-style-audit` 新增 R85 项目创建 / 编辑 / 评论守卫（159 → 163/163）。

### 2.8 GPUI R85：项目编辑校验红条输入后不消失、保存无在途态（中）

- **成因**（`app.rs` / `app/writes.rs` / `app/overlays.rs`）：与 R84 新建抽屉同类，`edit_project_title` 的 Change
  分支只做 50 字钳位未清 `edit_project.error`；`save_project_edit` 无 busy 守卫，异步期间可重复保存。
- **修正**：Change 时 `edit.error.take()` 并重绘；`EditProjectState` 增加 `busy`，保存入口防重入、成功后关闭、
  失败复位并保留错误；保存按钮改用 `button_busy` 显示「保存中…」。

### 2.9 GPUI R85：评论弹层空内容保存静默无反应、可重复提交（中）

- **成因**（`app/writes.rs` / `app/overlays.rs`）：`save_comment` 对空内容直接 `return` 无提示；保存按钮始终可用，
  关闭退场窗内可再次提交重复评论。
- **修正**：新增 `comment_error` 内联提示「请输入评论内容」及保存失败文案，订阅输入变化即清除；新增
  `comment_saving` 守卫、按钮 `button_busy` 在途态，成功 / 失败复位。

### 2.10 GPUI R85：设置页 / 关于页文本输入中 Ctrl+Z 与 `?` 仍触发全局动作（中）

- **成因**（`views/settings.rs` / `app/navigation.rs`）：根层 `text_field_focused` 只识别主壳 / 详情 / 新建输入，
  设置页搜索框、模板 / 同步 / 密码 / 备份输入与关于页开源组件筛选框聚焦时，`Ctrl+Z` 会触发「撤销上一次删除」，
  `?` 会呼出快捷键帮助。
- **修正**：`SettingsPage::has_text_focus` 覆盖全部 `InputState` / `TextareaState` 输入实体；根层
  `text_field_focused` 纳入设置页与 `components_filter`（亦纳入列表键盘导航让位判定）。
- **用例**：`ui_behavior` 新增 `settings_search_text_focus_is_detected_and_released`：设置搜索框聚焦识别为文本焦点、
  焦点移走后释放。

## 3. 动效参考（stringers.io/motion）取舍

- 本轮修复均属交互状态机 / 表单 / 键盘 / 可访问性，不新增装饰性动效；沿用 R84 已确立的「短时长、低位移、只动绘制层、
  尊重减弱动效」原则：弹层退场窗内维持状态一致、按钮在途态用既有 `button_busy` / `spinner`、焦点 / 悬停反馈复用
  `orbitHoverFocusRing` 与 `widgets::keyboard_focus`，未引入 Shader / 3D / 粒子等重特效。

## 4. 提交链（均合入 `main`）

| 步骤 | 分支 | 功能 / 测试提交 | 合并提交 |
| --- | --- | --- | --- |
| 一 CMP 云同步超时输入草稿 | `cmp/r55-sync-timeout-input` | `d85e864` | `76e0492` |
| 二 CMP 文本编辑撤销 / 重做让位 | `cmp/r55-text-undo-guard` | `0d0287e` | `a77c9cd` |
| 三 CMP 快速添加防重复提交 | `cmp/r55-quickadd-double-submit` | `ea7e04b` | `66a1a31` |
| 四 CMP 快速添加焦点基线 | `cmp/r55-quickadd-focus-baseline` | `604d0c7` | `25e1471` |
| 五 CMP 月历日格可访问性 | `cmp/r55-monthgrid-a11y` | `8345210` | `f9579ec` |
| 六 GPUI 侧栏新建项目在途守卫 | `gpui/r85-new-project-dedupe` | `9ac7fce` | `2c97e10` |
| 七 GPUI 项目编辑校验与在途态 | `gpui/r85-project-edit-busy` | `e287305` | `463b25b` |
| 八 GPUI 评论弹层校验与在途态 | `gpui/r85-comment-form` | `5c1738f` | `bd7cdcb` |
| 九 CMP 日期选择器年代同步 | `cmp/r55-datepicker-decade` | `bff0c85` | `162a606` |
| 十 GPUI 设置 / 关于页文本焦点让位 | `gpui/r85-text-focus-guards` | `e50f542` | `26ace7a` |
| 排版 | — | `6094b91`（rustfmt R85 改动文件） | — |
| 收口 | `docs/r85-c55-closeout` | 本文档 / CHANGELOG / 索引 / 账本 | 见终验合并提交 |

## 5. 验证结果

| 检查 | 结果 |
| --- | --- |
| GPUI `ui_behavior --features ui-test` | **37 passed / 0 failed ×2**（新增设置文本焦点识别 / 释放 1 例；二遍 `pure_logic` 246 ×2、`workflow` 4 ×2） |
| GPUI `pure_logic` / `workflow` | **246 passed** / **4 passed** |
| GPUI `cargo fmt -- --check` / `clippy --offline --lib -- -D warnings` / `check --lib` | 0 / 0 / 0 |
| GPUI `gpui-style-audit` | **163/163** |
| CMP 新增 + 相邻交互套件（10 套 13 例） | **13 passed / 0 failed / 0 skipped**；二遍定向（+OrbitUiSmokeTest，11 套 15 例）**15 passed / 0 failed** |
| CMP 全量 UI / 交互套件（36 套，含 Round55 ×6 与 QuickAddFlowTest） | **78 passed / 0 failed / 0 skipped**（BUILD SUCCESSFUL，7m42s） |
| CMP `desktopApp:compileKotlin` / `style-check` / `parity-check` / `ktlint-check` / `token-parity` / `parity-report` / `release-readiness --self-test` | 0 / 通过 / `PARITY_OK` / `KTLINT_OK` / 85/85 / 14/14 OK / 12 项→13 检出 OK |

## 6. 遗留登记（本轮审计发现但未改动，供后续批次）

- **CMP 命令面板 + 快捷键帮助双层 Esc（中）**：桌面窗口层 `onPreviewKeyEvent` 对 Esc 既发 `BACK` 又不消费，
  帮助层打开时焦点仍在命令面板输入框，面板 `Key.Escape` 与根级 `BACK` 会同一次按键各 `dismiss()` 一层，一次 Esc
  关掉帮助 + 命令面板。修复需要统一 Esc 单一归属（同时保留输入法候选取消），本轮未改。
- **GPUI 标签管理弹层键盘可达性（中）**：新建 / 行内色板缺 `tab_index/focus_visible/on_key_down`，纯键盘无法改色；
  名称框回车不提交、校验红字输入后不消失。与项目编辑弹层同一类修复，可抽共享色板原语后一次覆盖。
- **GPUI 保存筛选器 / 标签重命名失败状态提前复位（中）**：`spawn` 前清空输入并复位 editing/renaming，写库失败后
  重试会退化为新建；需把复位移到成功分支并补在途守卫，依赖可注入失败路径的测试夹具，本轮未改。
- **CMP 桌面真机窗口级快捷键未做端到端按键注入**：`TextInputFocusGuard` 与 `yieldsToTextEditing` 由纯函数 +
  UI 焦点登记测试与 `parity-check` 静态锚点锁定；`DesktopMain` 窗口包装层未在 Skiko 测试内直接驱动。

## 7. 环境边界（如实登记）

- GPUI 以无头交互测试 + 静态门禁 / 记分板门禁为主，未重跑真窗几何探针 / 截图 / release 构建 / 安装包 / 20k 探针；
  本轮未改布局几何与运行时性能路径；未在 macOS / Linux 验收。
- CMP 以桌面 JVM Skiko Compose UI 测试实测；未在 Android / iOS 真机或模拟器验收，未做真机 GPU 帧采样；未跑完整
  500+ `desktopTest` 纯逻辑套件（本轮以 UI/交互套件 + 静态门禁为准）；性能记分板未重录（无运行时路径改动）。
- `stringers.io/motion` 仅作为动效取舍参考，未引入任何外链资源 / 运行期依赖。

# 90 GPUI R86 / CMP 第五十六轮：交互缺陷审计与状态机收口（2027-01-01）

> 目标：继续对 GPUI 桌面壳与 CMP 移动壳做全链路交互复测（点击 / 悬停 / 滚动 / 切换 / 表单输入与提交 /
> 加载状态 / 弹窗 / 响应式 / 过渡动画），以真实代码审计 + 无头交互测试找出并修正用户可见缺陷。
> 每项修复独立分支提交并 `--no-ff` 合入 `main`；不改性能记分板、同步白名单与布局几何。

## 1. 基线与方法

| 端 | 方式 | 说明 |
| --- | --- | --- |
| GPUI 无头交互 | `cargo test --offline --test ui_behavior --features ui-test -- --test-threads=1` | gpui `TestAppContext` 真派发键盘 / 鼠标 / 滚轮 / marked text；新增标签管理真实弹层、日期选择器 2 例 |
| GPUI 纯逻辑 / 流程 | `pure_logic`、`workflow` | 246 + 4 用例回归 |
| CMP 交互 / UI | `:composeApp:desktopTest --tests "cn.wait.orbit.cmp.*UiTest" --tests QuickAddFlowTest` | Skiko Compose UI 测试，真实点击 / 输入 / 按键 / 语义树；覆盖弹层 / 表单 / 键盘 / 日期 / 保存筛选器 / 密码弹层 |
| CMP 静态门禁 | `style-check` / `parity-check` / `ktlint-check` / `token-parity` / `parity-report` / `release-readiness` | 全量复跑；本轮 `parity-check` 新增第五十六轮 6 项锚点 |

本轮基线（改动前）：GPUI `ui_behavior` 37、`pure_logic` 246、`workflow` 4、`gpui-style-audit` 163/163；
CMP UI 套件 36 套 78 passed / 0 failed。

## 2. 发现与修正

### 2.1 CMP 第五十六轮：Esc 双归属导致一次按键连关两层弹层（中高）

- **成因**（`desktopApp/.../DesktopMain.kt`）：窗口 `onPreviewKeyEvent` 对 Esc 既发射全局 `BACK` 又不消费，
  焦点内的命令面板 `onPreviewKeyEvent` 同时消费 Esc 关闭顶层；同一按键触发两次 `overlay.dismiss()`，
  帮助浮层 + 命令面板被一起关掉。
- **修正**：Esc 不再在预览阶段派发；非 Esc 快捷键仍在预览阶段消费，Esc 改由 `onKeyEvent` 冒泡阶段兜底，
  焦点内弹层 / 输入法可先消费自己那一层，只有无人处理时才转成全局返回。
- **用例**：`Round56OverlayEscapeUiTest`：命令面板 → 快捷键帮助 → 第一次 Esc 只关帮助、第二次再关面板。

### 2.2 CMP 第五十六轮：保存筛选器绝对日期把日号当 epoch day 写库（高）

- **成因**（`ui/screens/SavedFiltersScreen.kt`）：`OrbitMonthGrid` 回调传出「月内日号」，原代码直接
  `epochDayStartMillis(day)`，任何日期都落成 1970 年；且忽略翻页后的 `pickerYear/pickerMonth`，选中高亮
  只比日号，并会误清相对截止天数。
- **修正**：用 `kotlinx.datetime.LocalDate(pickerYear, pickerMonth, day).epochDay()` 计算目标日；选中高亮仅在
  年月匹配时生效；仅 `DUE_FROM / DUE_UNTIL` 清 `dueWithinDays`，创建/完成日期不再误清。
- **用例**：`Round56SavedFilterDateUiTest`：真实打开筛选器编辑器，填相对天数 14 + 创建晚于 2027-01-15，
  断言落库毫秒值与相对窗口保留。

### 2.3 CMP 第五十六轮：快速添加「更多操作 → 设置」残留快加面板（中高）

- **成因**（`ui/sheets/QuickAddSheet.kt`）：层栈为 `[快速添加, 更多操作]`，原代码只 `dismiss()` 一次，
  快加面板退场后重新浮到「编辑操作」页上并抢回焦点。
- **修正**：进入设置前连续 `dismiss()` 两层（与模板/全屏分支同口径）。
- **用例**：`Round56QuickAddSettingsUiTest`：FAB → 更多操作 → 设置，断言编辑操作页可见且快加「创建任务」不残留。

### 2.4 CMP 第五十六轮：通用表单弹层退场窗内重复提交（高）

- **成因**（`ui/sheets/OrbitSheets.kt` / `RepeatEditorSheet.kt` / `SettingsScreens.kt` / `SavedFiltersScreen.kt`）：
  `showTextInputSheet`、密码弹层、模板、重复规则、筛选器保存均无提交闸，退场动画期间仍可被
  `Ctrl+Enter` / 连点保存再次触发回调和 `overlay.dismiss()`。
- **修正**：统一引入 `submitted` 局部闸：校验通过先置位再关闭/回调；按钮可用态与提交闸同源；
  已提交后的取消/重复点击不再二次 `dismiss` 误关下层。
- **用例**：`Round56SheetSubmitUiTest`：任务动作 → 添加评论 → 同帧两次 `Ctrl+Enter` 只追加一条评论。

### 2.5 CMP 第五十六轮：自定义时刻展开即覆盖已有预设时间（中）

- **成因**（`ui/components/OrbitMonthGrid.kt`）：`TimePresetRow` 点「自定义」时对预设值或空值一律
  `onSelect(9 * 60)`，已有 18:00 被悄悄改成 09:00。
- **修正**：仅 `selectedMinutes == null` 时落默认 09:00；已有预设值只展开滚轮不写值。
- **用例**：`Round56TimePresetUiTest`：选中 18:00 → 点自定义 → 断言仍为 1080。

### 2.6 CMP 第五十六轮：主密码弹层校验错误不随输入清除（中）

- **成因**（`ui/screens/SettingsScreens.kt`）：三个密码框只赋值清空，`error` 仅在下次提交时更新，
  「两次输入不一致」红字修改后仍滞留。
- **修正**：三个 `onValueChange` 均同步 `error = null`。
- **用例**：`Round56PasswordErrorUiTest`：开启本机加密 → 两次不一致触发红字 → 修正确认密码后红字消失。

### 2.7 GPUI R86：标签管理弹层表单 / 键盘 / 可访问性闭环（中）

- **成因**（`views/label_manager.rs`）：名称框回车不提交、校验红条输入不清、提交先清空输入/编辑态且无
  在途守卫（失败丢草稿，连击重复建标签）、新建与行内色板只有裸 `div.on_click` 不可 Tab/键盘激活。
- **修正**：订阅名称 `InputEvent`（Change 清错误、Enter 提交）；`busy` 在途锁 + `button_busy`；成功后才清空
  输入/编辑态，失败保留标题与编辑态；两处色板套 `widgets::keyboard_focus`（Tab 可达 + Enter/Space + 焦点环）。
- **用例**：`label_manager_enter_submits_once_without_duplicates`：真实弹层点击输入框、空回车不落库、
  输入 work 后连按两次回车只创建一条标签（`ui_behavior` 新增真实 SQLite + 弹层交互夹具）。

### 2.8 GPUI R86：日期选择器切月/切年后确认回写旧日期（高）

- **成因**（`views/date_picker.rs`）：显示月 `month` 与提交日 `day` 分离；年面板/年滚轮/月面板/月滚轮只改
  `month`，`confirm()` 始终用旧 `day`，且日历无选中格。
- **修正**：新增 `reanchor_day_in_month`：保留日号并夹到目标月月末（1/31→2/28/29）；四个切月/切年入口
  统一调用 `reanchor_day_to_view`，高亮与提交保持一致。
- **用例**：`date_picker_year_panel_confirm_reanchors_selected_day`（选 2025 直接确定返回 2025-03-15）与
  `date_picker_month_scroll_clamps_selected_day_to_month_end`（1/31 切 2 月确定返回 2/28）。

### 2.9 GPUI R86：模态退场窗仍接受业务动作（高）

- **成因**（`app/overlays.rs` / `app/writes.rs` / `views/plan_day.rs` / `views/weekly_review.rs` / `views/review.rs`）：
  确认弹层、评论/项目编辑、规划今天、周回顾、回顾中心在 100ms 退场窗内仍保留可点击/可回车处理器，
  取消后快速 Enter/点击会执行删除、重复评论、应用排程或进入下一步；规划今天 apply 无 in-flight 守卫且成功后
  未 `motion.settle()`；回顾中心行按钮无在途锁可连点重复写库。
- **修正**：`run_confirm` 在 `confirm_leaving` 时返回；评论/项目保存加退场守卫，评论按钮在退场期维持忙态；
  `PlanDayDialog::apply` 加 `applying || is_leaving` 并成功收口；周回顾 4 个动作加 `is_leaving`；
  回顾中心三个动作加 `is_leaving || busy` 并在完成分支复位 busy。
- **守卫**：`gpui-style-audit` 新增 R86 退场窗动作守卫锚点（全量 169/169）。

### 2.10 GPUI R86：全局搜索改词/点历史未复位结果滚动（中低）

- **成因**（`views/search.rs`）：`schedule_search` 与 `apply_history_term` 只复位 `selected = 0`，不把
  `ScrollHandle` 滚回顶部，改词后视口停在旧位置，Enter 激活离屏首条。
- **修正**：两处补 `self.scroll.scroll_to_item(0)`，与 `set_filter` 同口径。

### 2.11 GPUI R86：保存筛选器弹层回车不提交、失败丢草稿（中）

- **成因**（`views/saved_filter.rs`）：名称框无订阅；`submit` 在异步前清空名称与 `renaming`，失败后重试
  退化为新建且名称丢失；无在途守卫。
- **修正**：名称输入订阅 Change 清错误、Enter 提交；`busy` 在途锁 + `button_busy`；改在成功分支
  `update_in` 清空名称/编辑态并刷新，失败保留草稿与改名目标。

## 3. 动效参考（stringers.io/motion）取舍

本轮修复均为状态机 / 表单 / 键盘 / 数据正确性，不新增装饰性动效。继续沿用既有动效口径：短时长、低位移、
只动绘制层、尊重减弱动效（CMP `orbitTransition` / `LocalOrbitReduceMotion`、GPUI `ModalMotion` 100ms 退场窗与
`spring_animation` / `switch_reveal` 原语）。退场窗内交互立即失效、按钮使用既有 `button_busy`（GPUI）与
CMP `OrbitPrimaryButton` 可用态 / 本地 `submitted` 闸反馈，不引入 Shader / 3D / 粒子等重特效，不新增外链资源或运行期依赖。

## 4. 提交链（均 `--no-ff` 合入 `main`）

| 步骤 | 分支 | 修复提交 | 合并提交 |
| --- | --- | --- | --- |
| 一 CMP Esc 单一归属 | `cmp/r56-overlay-escape` | `a88f187` | `3f23250` |
| 二 CMP 保存筛选器日期 | `cmp/r56-savedfilter-date` | `7c4aee8` | `1249538` |
| 三 CMP 快速添加设置层级 | `cmp/r56-quickadd-settings-layer` | `50497c9` | `86a2def` |
| 四 CMP 通用弹层提交闸 | `cmp/r56-sheet-submit-guards` | `281c737` | `d025208` |
| 五 CMP 自定义时刻保留 | `cmp/r56-time-preset` | `8d387aa` | `681ab25` |
| 六 CMP 主密码错误清除 | `cmp/r56-password-error-clear` | `33a33a7` | `9767cc0` |
| 七 GPUI 标签管理弹层表单 | `gpui/r86-label-manager-form` | `bcf162c` | `5524ca5` |
| 八 GPUI 日期选择器重锚 | `gpui/r86-date-picker-reanchor` | `8fb110b` | `5d90be7` |
| 九 GPUI 模态退场窗守卫 | `gpui/r86-modal-leave-guards` | `7751eb5` | `9549a51` |
| 十 GPUI 全局搜索滚动复位 | `gpui/r86-search-scroll-reset` | `1e943b3` | `f7c09db` |
| 十一 GPUI 保存筛选器表单闭环 | `gpui/r86-saved-filter-form` | `357a43e` | `e00c393` |
| 收口 | `docs/r86-c56-closeout` | 本文档 / CHANGELOG / 索引 / 账本 | 见终验 |

## 5. 验证结果

| 检查 | 结果 |
| --- | --- |
| GPUI `ui_behavior --features ui-test` | **40 passed / 0 failed ×2**（新增标签管理弹层 1 例 + 日期选择器 2 例） |
| GPUI `pure_logic` / `workflow` | **246 passed** / **4 passed** ×2 |
| GPUI `cargo fmt -- --check` / `clippy --offline --lib -- -D warnings` | 0 / 0 |
| GPUI `gpui-style-audit` | **169/169** |
| GPUI `gpui-gate` / `gpui-parity` / `ui-entry-parity` / `parity-report` / `audit-unbounded` | 14 项 / 138 项（+15）→ OK / OK / 14/14 / 0 命中 |
| CMP 全量 UI / 交互套件（`*UiTest` + `QuickAddFlowTest`） | **41 套 82 passed / 0 failed / 0 skipped**（BUILD SUCCESSFUL，7m28s） |
| CMP 定向二遍（Round56 ×6 + Round54Palette + Round55QuickAdd ×2 + QuickAddFlow） | **10 套 11 passed / 0 failed / 0 skipped** |
| CMP `style-check` / `parity-check` / `ktlint-check` / `token-parity` / `parity-report` / `release-readiness --self-test` | 通过 / `PARITY_OK` / `KTLINT_OK` / 85/85 / 14/14 OK / 12 项→13 检出 OK |

## 6. 遗留与边界（如实登记）

- 本轮 GPUI 退场窗守卫（确认 / 规划今天 / 周回顾 / 回顾中心）与保存筛选器表单由静态门禁锚点 + 编译 +
  全量 `ui_behavior` 覆盖，但 `ui_behavior` 目前没有直接实例化 `OrbitApp` 的全应用夹具，未对确认弹层做
  Esc→Enter 端到端键盘用例；后续可扩一个无头 App 夹具统一覆盖。
- CMP 以桌面 JVM Skiko Compose UI 测试实测；未在 Android / iOS 真机或模拟器验收，未做真机 GPU 帧采样；
  未跑完整 500+ 纯逻辑 `desktopTest` 套件（本轮以全部 UI 交互套件 + 静态门禁为准）。
- GPUI 未重跑真窗几何探针 / 截图 / release 构建 / 安装包 / 20k 探针；本轮未改布局几何与运行时性能路径，
  未在 macOS / Linux 验收。
- 清理本机测试产生的旧 `/tmp/wait-home-runtime-snapshot-50k*.json.rustdb` 临时快照目录以释放磁盘空间（仅测试临时产物，
  未触及任何正式数据目录）。
- `stringers.io/motion` 仅作动效取舍参考，未引入任何外链资源 / 运行期依赖。

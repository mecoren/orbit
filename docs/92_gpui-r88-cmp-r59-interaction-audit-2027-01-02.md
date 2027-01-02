# 92 GPUI R88 / CMP 第五十九轮：表单与键盘交互闭环（2027-01-02）

> 目标：继续对 GPUI 与 CMP 做交互复测（表单输入与提交、键盘快捷键、加载/在途态、退场窗防重复提交、
> 标签与规划弹层等），每项修复独立提交，可在测试环境中逐项回滚。

## 1. GPUI R88

### 1.1 详情新建标签：同名复用 + 在途守卫 + 失败保留草稿

- **问题**：`views/detail.rs::create_label_and_attach` 提交前即清空输入、无在途锁、未判重；连按回车会创建
  同名重复标签，写库失败草稿丢失且重试退化为新建。
- **修复**：新增 `new_label_busy` 在途锁；标题 trim 后忽略大小写匹配现有标签，已存在则直接挂接（已挂不重复
  写库）；仅成功时清空输入（在途期间改过名称则保留新草稿），失败写「新建标签失败」并保留草稿；输入变更清除
  过期错误提示，渲染尾部提示在途显示「添加中…」。

### 1.2 提醒编辑：改选时刻清除过期校验提示

- **问题**：`save_reminder_edit` 缺少时间时写「请选择提醒时间」，随后通过日期选择器或快捷档改选时间不清除
  错误条；取消编辑也残留提示。
- **修复**：抽出 `set_reminder_edit_time`（设置时刻 + 清错 + `notify`），日期选择器 `ReminderEdit` 分支与
  两处快捷档菜单统一走它；进入/取消编辑同步清错。

### 1.3 重复规则数字框：回车应用 + 输入清错误

- **问题**：`views/repeat_editor.rs` 的间隔/次数输入框没有 `InputEvent` 订阅，改值后回车不应用，输入变更不
  收起「请选择结束日期」过期提示。
- **修复**：`RepeatEditor` 持有两个输入订阅：`Change` 清错误并重绘；`PressEnter` 在非 IME 组合态直接
  `apply`。次数输入框加 `debug_selector` 供无头交互定位。
- **用例**：`ui_behavior::repeat_editor_enter_applies_latest_interval_value`（次数框回车以当前值应用；
  退格改值后再回车提交最新值）。

## 2. CMP 第五十九轮

- 关联筛选：改词即清空旧候选与 searched 态、打开即聚焦、`Ctrl/Cmd+Enter` 提交、结果行 `submitted`
  单次提交闸（退场窗内连点不覆写 toast）。
- 通用单行输入弹层：`showTextInputSheet` 单行分支补齐 `Ctrl/Cmd+Enter` 提交（与多行/快速添加同策略）。
- 标签就地新建：`showLabelPicker` 复用同名标签（trim + 忽略大小写，已挂不反向取消），新标签建后即选，
  输入框支持 `Ctrl/Cmd+Enter`。
- 规划今天：应用成功后锁存为「已应用」并禁用按钮，防连点重复写库/覆盖撤销快照；改选任一槽位解锁。
- 新增 `Round59RelationPickerUiTest`、`Round59SheetShortcutUiTest`，`PlanDaySheetTest` 追加断言。

## 3. 动效与性能口径

- 本轮均为表单状态机/键盘/防重入修复，不新增装饰性动效；沿用既有 `orbitTransition` / 减弱动效直落终态
  与 GPUI 原语，不引入外链资源、Shader 或新依赖。
- 性能门禁：`gpui-scorecard --gate` 与 `cmp-scorecard --gate` 维持既有基线（本轮未触及热路径/索引/缓存）。
- 详见 `apps/mobile-cmp/docs/PLAN-2027-01-02-round59.md`。

## 4. 验证结果（2027-01-02）

| 检查 | 结果 |
| --- | --- |
| GPUI `cargo fmt -- --check` | 0 |
| GPUI `cargo check --offline --lib` | 通过（仅历史 linker PDB 告警） |
| GPUI `cargo clippy --offline --lib -- -D warnings` | 通过（0 告警） |
| GPUI `ui_behavior --features ui-test` | **41 passed / 0 failed**（含新增重复规则回车用例） |
| GPUI `pure_logic` / `workflow` | **247 passed** / **4 passed** |
| GPUI `gpui-style-audit` / `gpui-scorecard --gate` | **174/174** / `GPUI_SCORECARD_OK` |
| CMP 定向 `desktopTest`（Round59 ×2 + PlanDaySheetTest） | `BUILD SUCCESSFUL` ×2（4 tests / 0 failed） |
| CMP 回归子集（Round54HoverFocus / Round56SheetSubmit / Round57InteractionFix / QuickAddFlow / Round59 ×2 / PlanDaySheet / CmpScorecard） | `BUILD SUCCESSFUL`（8 套 10 tests / 0 failed） |
| CMP `cmp-scorecard --gate` | `SCORECARD_OK`（1000 / 20000 / 100000 三档） |
| CMP 静态/发版门禁 | `PARITY_OK`、`style-check` 通过、`KTLINT_OK`、`TOKEN_PARITY_OK`、`PARITY_REPORT OK`、`RELEASE_READINESS_OK`、`RELEASE_LOG_OK`、`DEPS_LATEST_OK` |

## 5. 边界（如实登记）

- GPUI 为 Windows 11 下 `cargo check` / `clippy --lib` / `ui_behavior` / `pure_logic` / `workflow` 实测（使用固定 MSVC / Windows SDK 环境与 `RC_PATH`）；未重跑 release 构建、安装包、真窗几何/截图/逐帧录屏。
- CMP 为桌面 JVM Skiko Compose UI 测试实测；未在 Android / iOS 真机验收，未跑完整 500+ `desktopTest` 套件；本轮按定向与回归子集验证。
- 清理本机测试产生的 `round59-*.log` 与 `target/tmp/ui-*-r88.log` 等临时日志（均位于 gitignore 产物，未触及源码或正式数据目录）。

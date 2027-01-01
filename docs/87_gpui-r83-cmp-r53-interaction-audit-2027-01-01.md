# 87 GPUI R83 / CMP 第五十三轮：交互全量验证与修复（2027-01-01）

> 目标：按「点击 / 悬停 / 滚动 / 切换 / 表单输入与提交 / 加载状态 / 弹窗 / 响应式 / 过渡动画」逐类在测试环境
> 实际运行 GPUI 与 CMP 的交互测试，并补真实桌面窗口探针；修复验证中发现的交互缺陷（IME 组合态回车误触发、
> 快速添加缺少桌面键盘提交），每项修复独立提交并 `--no-ff` 合入 `main`。本轮不改动性能记分板指标。

## 1. 测试环境与方法

| 端 | 方式 | 说明 |
| --- | --- | --- |
| GPUI 无头交互 | `cargo test --offline --test ui_behavior --features ui-test -- --test-threads=1` | gpui `TestAppContext` 真派发键盘/鼠标/滚轮/指针事件到生产原语与视图（菜单、选择器、日期选择、命令面板、看板、分割条、Toast） |
| GPUI 纯逻辑/流程 | `pure_logic`、`workflow` | 246 + 4 用例回归 |
| GPUI 真窗 | debug 可执行 `target/debug/orbit-gpui.exe`（86,427,648 B）+ `node scripts/check-geometry.mjs` 与自写 900×600 探针 | 真实创建窗口并渲染首帧，读取 `ORBIT_GEOMETRY_PROBE` 首帧几何；数据目录为 `target/tmp` 测试副本 |
| CMP 交互/UI | `:composeApp:desktopTest`（Skiko Compose UI 测试，真实点击/文本输入/按键/滚动/语义树） | 16 套 40 例：冒烟导航、a11y、快速添加、命令面板、弹层退场、动效减弱、动效/交互回归等 |
| CMP 静态门禁 | `style-check` / `parity-check` / `token-parity` / `ktlint-check` | 四门禁复跑 |

## 2. 交互覆盖矩阵（实测）

| 类别 | GPUI 实测 | CMP 实测 |
| --- | --- | --- |
| 点击 | 聚焦按钮 Enter/Space 与鼠标同路径触发；菜单/子菜单键盘激活；命令面板键盘 Enter 执行（新增用例） | 新建按钮打开快速添加、底部导航全模块点击、清单/日历/设置切换、勾选完成与星标、遮罩点击关闭面板、48dp 触控目标 |
| 悬停 | 菜单悬停切换新行子菜单、子菜单内移动保持展开 | 移动端交互不依赖悬停；桌面 JVM 悬停仅静态样式门禁（边界登记） |
| 滚动 | 选择器长列表滚轮；看板列纵滚 / Shift 横滚；日期选择月/年/时/分滚轮联动与越界钳制；弹层打开时背景列表滚轮隔离（日期/命令面板/菜单） | 清单滚动定位、大列表分页加载、议程定位到今天、月历/周/议程/时间档切换滚动 |
| 切换 | 视图/页面/密度档切换与转场回归（pure_logic + 既有守卫）；命令面板执行后关闭并归还事件 | 全部模块遍历切换、宽屏导航轨切换、设置搜索过滤并跳转子页、命令面板打开与选中 |
| 表单输入与提交 | 命令面板键入「review center」过滤 → Enter 执行 → 重开键入「view」+↓+Enter 执行第二条 → Esc 关闭不执行（新增）；快速添加解析/预算提交回归（pure_logic） | 快速添加「输入 + 工具栏设提醒 + 发送」主链路；新增桌面宽度 Ctrl+Enter 提交并关闭面板、只创建一条；空白标题点击发送（禁用态）与 Ctrl+Enter 均不落库 |
| 加载状态 | 既有异步按钮在途态/重入守卫静态门禁保持通过（本轮未新增专项用例，边界登记） | 同步设置页/备份/导出在途态静态门禁通过；Round38 减弱动效骨架语义 |
| 弹窗 | 根级确认框/二级模态延迟退场幂等重入；日期选择器退场窗与重开；命令面板退场窗非阻塞且可重入；遮罩拦截点击与滚轮穿透 | 快速添加/居中弹层退场动画完成前保留层、连续收层顺序、程序化 dismiss；项目编辑弹层 4 预览卡与页头菜单；任务展开返回后恢复 |
| 响应式 | 真窗 1280×832 几何基线逐项通过；真窗 900×600 下列表 / 日历月 / 四象限首帧均成功（518 / 520 / 509ms，退出码 0）；分数 DPI 原语绘制用例 | 手机 412×915 全模块导航；宽屏 1200×800 常驻导航轨；新增 1200×800 桌面宽度快速添加快捷键用例 |
| 过渡动画 | 单次弹簧时钟/错峰揭示/浮层入场姿态/日历密度档轻过渡（pure_logic）；Toast 精确退场与非阻塞残影；减少动效直落 | 减弱动效开关与计数直落；sheet/overlay 退场门控；命令面板选中颜色过渡；月历选中/矩阵行颜色过渡 |

## 3. 发现的问题与修复

### 3.1 GPUI R83：命令面板/全局搜索 IME 组合态回车误触发选中项（中）

- **成因**：命令面板与全局搜索均通过 `cx.intercept_keystrokes` 拦截原始按键处理 `up/down/enter/esc`，但
  `handle_key("enter")` 未检查输入法组合态；中文输入法候选确认的回车会直接执行当前高亮命令（或打开当前搜索结果）。
  其它视图（快速添加、详情、每日容量、新建抽屉、`SearchOverlay` 的 `InputEvent::PressEnter`）均已有
  `is_composing()` 守卫，口令不一致。
- **修复**（`src/views/command_palette.rs`、`src/views/search.rs`）：`handle_key` 的 `enter` 分支与搜索拦截器
  `Ctrl/Cmd+Enter`（查看全部）在 `input.read(cx).is_composing()` 时返回未处理，回车交回输入法提交候选。
- **用例与守卫**：`tests/ui_behavior.rs` 新增 `command_palette_keyboard_filters_navigates_executes_and_escape_closes`
  （真实键入、过滤、↓、Enter、Esc 全链路，34 passed）；`gpui-style-audit` 由 156 增至 **157/157**（锁定两处
  `is_composing()` 与键盘主路径用例）。

### 3.2 CMP 第五十三轮：快速添加缺少桌面键盘提交（中）

- **成因**：快速添加输入框为多行字段（1–4 行），桌面端只能点击圆形发送钮提交；同仓 `showTextInputSheet`
  已有 `TextInputPolicy.isSubmitShortcut`（Ctrl/Cmd+Enter）口径，快速添加未接入。
- **修复**（`ui/sheets/QuickAddSheet.kt`）：输入框 `onPreviewKeyEvent` 接入同一 `TextInputPolicy` 策略，
  Ctrl/Cmd+Enter 调用既有 `submit()`（空标题提示不落库）；普通 Enter 保留多行换行/输入法候选语义。
- **用例**（新增 `Round53InteractionUiTest.kt` 2 例）：1200×800 桌面宽度输入标题后 Ctrl+Enter 提交并关闭面板、
  只创建一条任务；412×915 空白标题点击禁用发送与 Ctrl+Enter 均不落库。`ktlint` 基线随行号位移重建。

## 4. 提交链（均合入 `main` 并推送）

| 步骤 | 分支 | 功能提交 | 合并提交 |
| --- | --- | --- | --- |
| 一 GPUI R83 交互修复 | `gpui/r83-interaction` | `1da5dc2` | `e3c0c48` |
| 二 CMP 第五十三轮交互修复 | `cmp/r53-interaction` | `cc2e29a` | `2bb60b2` |
| 三 收口 | `docs/r83-c53-closeout` | 本文档 / CHANGELOG / 索引 / 账本 | 见终验合并提交 |

## 5. 验证结果

| 检查 | 结果 |
| --- | --- |
| GPUI `ui_behavior --features ui-test` | **34 passed / 0 failed**（基线 33 + 新增命令面板键盘主路径） |
| GPUI `pure_logic` / `workflow` | **246 passed** / **4 passed** |
| GPUI `cargo fmt -- --check` / `clippy --lib -D warnings` | 0 / 0 |
| GPUI `gpui-style-audit` | **157/157** |
| GPUI debug 真窗几何探针（1280×832） | `[geometry] OK … titlebar=48 tabs=44 nav=248 details=348 row=32 group_header=30 table_header=30` |
| GPUI 真窗响应式探针（900×600） | 列表/日历月/四象限首帧均成功（518/520/509ms，exit=0） |
| CMP 交互 UI 测试（16 套 40 例） | **40 passed / 0 failed**（BUILD SUCCESSFUL） |
| CMP `style-check` / `parity-check` / `token-parity` / `ktlint-check` | 通过 / `PARITY_OK` / 85/85 / `KTLINT_OK` |

## 6. 环境边界（如实登记）

- GPUI 真窗验证通过 `ORBIT_GEOMETRY_PROBE` 首帧几何与启动退出码完成；仓库 `scripts/capture-screens.ps1`
  因本会话 PowerShell 执行策略限制（未签名脚本，且不允许从 Bash 调 PowerShell）未运行，未采集本轮截图。
- GPUI 未重跑 `gpui-gate` / release 构建 / 安装包 / 20k 探针；未在 macOS / Linux 验收。
- CMP 以桌面 JVM Compose UI 测试（Skiko）实测点击/输入/按键/滚动/弹层/动效；未在 Android / iOS 真机或模拟器
  验收；CMP 桌面 JVM 悬停效果未做逐像素单测（移动端不依赖 hover）；加载态本轮未新增专项用例，沿用既有在途态
  守卫与静态门禁。
- IME 组合态回车修复由代码路径、其它视图同款守卫与静态门禁锁定，无头测试环境未模拟 marked text 组合输入。

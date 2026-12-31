# AGENTS.md

> 本文件是本项目 AI 编码工具的**单一真相源**。其它工具入口若存在，只应引用本文件，不要重复维护规则。

Orbit（循迹）是本地优先的跨平台任务管理应用：待办（项目/任务/子任务/标签/提醒/评论）+ 云同步 + 全量备份。业务逻辑全量下沉 Rust 核心（`crates/orbit-core`），桌面 Tauri 壳与移动 Flutter 参考壳只保留薄 UI 与桥接。无账号、无遥测、端到端加密。当前活跃移动壳为 `apps/mobile-cmp`（Compose Multiplatform + Miuix）；`apps/mobile-flutter`（原 `apps/mobile`）自 2026-12-21 起仅作只读参考。

## Tauri 参考项目定位（2026-12-19 起）

- 原 `apps/desktop` 已更名为 `apps/desktop-tauri`，作为功能面/布局/交互/命令面的**只读参考实现（reference project）**。
- **自 2026-12-19 起不再维护**：不新增功能、不修复缺陷、不跟进发布；仅在其他壳需要对照时查阅代码、文档与历史截图。
- 当前活跃桌面壳：`apps/desktop-gpui`、`apps/desktop-rune`、`apps/desktop-nsh`；当前活跃移动壳为 `apps/mobile-cmp`（Flutter 移动壳转只读参考，见下节）。

## Flutter 移动端参考项目定位（2026-12-21 起）

- 原 `apps/mobile` 已更名为 `apps/mobile-flutter`，作为移动端功能面/页面布局/交互与桥接面的**只读参考实现（reference project）**。
- **自 2026-12-21 起不再维护**：不新增 Flutter 功能、不修复 Flutter 缺陷、不跟进 Flutter 发布；仅在其他壳需要对照时查阅代码、文档与历史截图。
- 当前活跃移动壳：`apps/mobile-cmp`（Compose Multiplatform + Miuix，Android / 桌面 JVM / iOS 目标）。移动端新功能、修复与发布一律落 `apps/mobile-cmp`。
- 共享脚本仍可读取 `apps/mobile-flutter` 源码作为 parity/Token 基准（`apps/mobile-cmp/scripts/token-parity.mjs`、`parity-check.mjs`、`perf-metrics/oss-parity.mjs` 等）；仅允许为参照/门禁做路径维护，不代表恢复 Flutter 功能维护。
- 版本真值仍通过 `pnpm bump` 同步 `apps/mobile-flutter/pubspec.yaml`（仅随发版流程同步），不代表恢复 Flutter 功能维护。
- 版本真值仍保留在 `apps/desktop-tauri/package.json`（`pnpm bump` 单一来源），仅随发版流程同步，不代表恢复 Tauri 功能维护。

## 快速原则

- **中文工作**：对话、commit message、文档、CHANGELOG 全部中文。commit 格式 `type(scope): 中文描述`（Conventional Commits + 中文正文要点列表），如 `feat(stats): 完成热力图重构对齐 wait-home——按年视图+年份切换`。
- **只做待办域，不做生活记录域**：功能面锁死在「项目/任务/子任务/标签/提醒/评论 + 日历 + 统计 + 云同步/备份」（首段与下方[架构边界](#架构边界)的「明确不做」清单是同一口径的两处落点）。蓝本 wait-home 里的非待办业务模块一律**不复刻、也不新造**。判据一句话：**挂不上「任务」或「任务的日期」就是生活记录域**——日历视图的农历/节气/节假日底座**不算**（它是任务日期的语义，不是用户另记的一本账）。**蓝本里有 ≠ 本仓要做**；查蓝本是否存在某功能必须**中文模块名与英文符号并用**（wait-home 的倒数日叫「重要日期 / important_date / important_events」，只 grep `Countdown|倒数|纪念` 会误判成「蓝本零覆盖」——2026-10-05 倒数日被误建、误写「本仓自订规格」的根因）。要加这类模块先在 `docs/07` 立项对照本条；已撤回项见 `docs/07` 的 ⛔ 行。
- **单一功能单一 commit**：一批工作内每个功能独立成 commit；动 git 前先 `git status --short` 核对全清单，**逐文件 add**（目录通配会混入并发会话 WIP），add 后必查 `git diff --cached --name-only` 再 commit；commit 后核对 `git log` 归属防重复提交。
- **业务全部下沉 Rust 核心**：新功能逻辑写在 `orbit-core` 的 `api/*_api.rs`，桌面 Tauri command（`apps/desktop-tauri/src-tauri/src/commands/`）与移动 FRB 桥（`crates/orbit-flutter/src/api/`）都是薄壳转发，不写业务。命令在 `src-tauri/src/lib.rs` 的 `invoke_handler` 集中注册。
- **只读聚合不进同步白名单**：统计类新表/新读路径不改 `sync_registry.rs`；新增可同步表必须同步更新 SYNCABLE_TABLES + modules.rs 计数断言。
- **软删语义**：业务表全带 `uuid`（同步主键，UNIQUE 索引防僵尸行复活）/`is_deleted`/`version`/毫秒时间戳三件套；删除一律软删墓碑进回收站，物理 DELETE 只存在于回收站 purge 路径（ADR 0005 延迟提交边界）。
- **日期分桶按本地时区日界**：毫秒时间戳在 Rust 侧用 chrono::Local 换算本地日期后再分桶（`local_day_index`），前端 Date/Dart 本地语义对齐；不要在 SQL 里按 UTC 天分组。
- **迁移文件增量策略**：DDL 只在 `orbit-core/src/db/migrations/`，`0001_init.sql` 为冻结基线永不改；新增结构默认追加 `NNNN_xxx.sql`（sqlx 按文件名顺序执行，老库只跑新增文件，不删库）。加列必须带 `DEFAULT`，加表/加索引用 `IF NOT EXISTS`，破坏性变更走重建表；未发布的多文件可合并为一个，已发布文件永不改/删。新字段补行尾中文注释（DDL 注释随 sqlite_master 落库，GUI 可见），存量库升级靠增量迁移原地完成（仅大版本基线重建才走删库+云同步/`.orsync`恢复）。
- **双强调色体系勿混用**：待办模块色 `TODO_ACCENT = #3B82F6`（checkbox/选中态/图表）与全局主题色 `themeAccent = #4E8CFF`（OrbitFab/Spinner，shadcn `primary` 角色）两个 Context 并存（docs/05 §2.1）。
- **悬浮提示统一主题色底白字**：桌面所有 tooltip 对齐 `ui/tooltip.tsx` 原语口径 `bg-primary text-primary-foreground`（手搓 Portal 提示也不得用 `bg-popover` 灰白弹层色——2026-09-10 热力图曾踩坑）；移动端原生 `Tooltip` 由 `app_theme.dart` 全局 `tooltipTheme` 统一（强调色底白字），不逐处覆写。
- **轻提示卡面：动作按钮恒贴卡片最右**（2026-11-06 真机反馈「撤销」跑到中间，不能有）：正文列必须 `Expanded`（tight）撑满剩余宽度，**禁止**用 `Flexible` 的 loose 自适应——它会按文案内容取宽，短文案时按钮停在卡片中间；正文 `maxLines: 2` + 省略号，按钮与正文互不挤压。移动端轻提示统一贴顶部（状态栏下沿 +8），不压底部玻璃底栏/FAB（`orbit_toast.dart` 的 `OrbitToastHost`）。
- **滚动条全项目标准**：桌面全局 `index.css` 定义 `::-webkit-scrollbar` 10px 透明轨道主题色圆角滑块，原生 `overflow-auto` 容器自动继承——**禁设 `scrollbar-width` 非 auto 值**（会禁用 webkit 自定义退化为系统原生条）；需隐藏的用三件套 `scrollbar-width:none + -ms-overflow-style:none + ::-webkit-scrollbar display:none`。移动端全局 `ScrollbarThemeData`（app_theme.dart）只对显式 Scrollbar 生效，`SingleChildScrollView` 惯例不挂。
- **UI 一律走组件库/原语层，缺件自造同风格原语**：桌面先取 `components/ui/` 原语（shadcn 体系）；移动先取 flutter_miuix（`Miuix*`，2026-11-01 起为组件主体，经 `shared/widgets/shadcn/orbit_*.dart` 原语层使用）；库内无等价物就**自绘一个与既有设计语言一致的组件并沉淀进原语层**（桌面 `components/ui/`、移动 `shared/widgets/shadcn/orbit_*.dart`），吃主题 token、不写裸魔法值。业务/页面层禁止裸用系统原生控件外观（`<input type="number">` 原生 spinner、`<select>` 原生下拉、`<input type="date">` 原生日期面板等）与手搓灰白弹层——2026-10-22 每日容量数字输入用原生 number spinner、与主题完全不搭，改 `NumberInput` 原语收口。
- **设置/配置页的档位选择统一参考移动端「外观」页**（2026-11-04 起，细则见「移动端约定（Flutter）」）：判据是「点开前就得看见当前档」——一律走 `shared/widgets/shadcn/orbit_dropdown_preference.dart` 的 `OrbitDropdownPreference<T>`（行内当前值 + 上下双箭头 + 就地展开下拉，当前档蓝字打勾），**不要**手搓灰底胶囊浮动标签行 + 右箭头，也**不要**对这类行调 `showSelectBottomSheet`；下拉展开时的按压灰底（"阴影"）必须横贯整卡撑满，不能让卡片内边距把它缩成一小块。
- **所有弹出选择/菜单统一「今天」页头样式**（2026-11-05 起）：卡面与条目行一律与任务列表页头 ⋮ 菜单（`OrbitGlassMenu`）同源——`MiuixGlassPanel` 玻璃卡（24 圆角、`floating` 阴影、`puredThinGlass` + blur 32；无采样器时库内退实色白卡）+ `MiuixGlassPopupItem` 行（44 最小行高、24 图标位、选中转强调色并在行尾打勾、组间 0.5 分隔线 indent 20）。设置项走 `OrbitDropdownPreference`、通用选择走 `showOrbitSelectPopup`、**锚在任意触发钮上且需 Overlay 直挂（输入框焦点/键盘全程不落）+ 多选常驻连选的菜单走 `shared/widgets/shadcn/orbit_menu_popup.dart` 的 `showOrbitMenuPopup`**（承载**与底栏「更多」同款**：传 `transformAnchor` + `anchorContent` 时走 `MiuixGlassTransformPopup`，卡片从按钮轮廓连续形变长出，关闭同样播逆形变，**但卡面贴合触发件（约 320ms）即交还锚点并撤层**、不等库内逆形变的弹簧尾巴——那条尾巴按 0.0015 容差要跑到 ~690ms，多出的 ~370ms 画面已收好只剩一块玻璃壳空挂，观感就是「回收到最后一步卡一下」（2026-11-06 云同步「引擎」行反馈）；宿主销毁/路由开始退出时用会话 `dispose()` 立即清理，不在失效锚点上续播；只给矩形 `anchor` 时退 `MiuixGlassDropdownPopup`。卡面/行与上述同源；快速添加的日期 / 提醒 / 优先级 / 标签 / 项目 / 更多六处已接入（其中传了 `restoreFocus` 的调用点把整棵弹层子树包 `Focus(descendantsAreFocusable: false)` 做**焦点护航**——库内 presenter 自带 `FocusScope(autofocus: true)`，一旦可获焦就会抢走输入框焦点、输入法先收再弹，2026-11-07 修复）；底部表单与排程作息 6 处走 `showOrbitSelectMenu` Overlay 版，宿主补 `PopScope` 兜底返回键）、下拉面板走 `OrbitDropdownPanelView`（多选传 `closeOnTap: false`）、底部动作菜单 `showMoreActionsSheet` 亦同套行渲染；**不要**再直用库内 `MiuixWindowDropdownPreference` / `MiuixWindowListPopup`（白卡小圆角 + `MiuixDropdownImpl` 行），不要自绘实时模糊卡面（无采样器时会糊成灰白半透明），也不要另手搓条目行。
- **锚定弹层卡面走 `OrbitPopupGlassMotion` 闸门，别在形变期采样背景**（2026-11-07 起，细则见 `docs/16` §5.3.1）：库内玻璃纹理的缓存键含面板 `origin/size`，形变期间逐帧变 → 每帧 3 次 `toImageSync` 全量重跑；而弹簧按 `.0015` 容差要跑到 ~690ms。凡 `MiuixGlassTransformPopup` / `MiuixGlassDropdownPopup` / `MiuixGlassSecondaryPopup` 的宿主，一律用 `shared/widgets/shadcn/orbit_popup_glass.dart` 包一层并传 `open`（+ 二级展开时 `motionToken`），卡面材质/背景采样/冻结由它统一决定——**不要**再各写一份 `MiuixGlassPopupVisuals(material: …)`，也不要给形变期传入真 backdrop。背景快照的录制倍率固定取 `orbitBackdropPixelRatio`（半个 DPR，取样端只要 `dpr/4`）。**2026-11-09 起形变窗还必须冻结整页背景捕获**：页头实时 `BackdropFilter` 位于捕获树内，弹层动画与落定后的玻璃快照通知会带它逐帧重绘、整页 `toImageSync` 跟着逐帧重录（与弹层宿主在页面树还是根 Overlay 无关）；`OrbitPopupGlassMotion` 已通过 `orbitCapturePauses` 统一暂停 `OrbitScrollAwareBackdropCapture`（690ms 弹簧尾巴窗，落定/收场/销毁放行并补录一次），不要在调用点另写暂停逻辑。**捕获树内的常驻逐帧动画（骨架呼吸、`OrbitSpinner`、下拉刷新绕行点）同样每帧重录整页快照，滚动/键盘/弹层三档窗口都拦不住**：一律用 `shared/widgets/shadcn/orbit_capture_pause.dart` 的 `OrbitCapturePause` 在挂载/活动期持有同一计数，不要在页面里另写暂停逻辑；`AnimatedSwitcher`/页面转场/进度线/删除线等短动画未逐项探针化，收紧前先真机 profile。捕获树内的页面树宿主优先改走 `showOrbitMenuPopup` Overlay 直挂，兼得 320ms 退场截断。
- **所有底部弹层一律浮起圆角卡片 + 间距统一口径**（2026-11-04 起，数值与例外见「移动端约定（Flutter）」）：不再有贴边顶圆角抽屉——承载底色透明、遮罩 0.32，卡片由 `OrbitFloatingSheetCard` / `OrbitGlassSheet` / `OrbitSheetScaffold` 自绘（左/右/下各 16 留白、四角 `AppShapes.xl`=28）；形状/动效走 `bottomSheetTopShape`/`bottomSheetMotion`，内容内边距与字段间距一律取 `AppDimens`，离散色板走 `OrbitColorSwatches`；页面不自写 padding、不写裸间距数字、不逐弹层另设档。
- **无 prettier 约定**：仓库不配 prettier，`npx prettier` 现跑会重排整文件产生巨型噪音 diff；已跑坏的用 `git checkout HEAD --` 恢复后手工重放。
- **文档同步链**：完成 07 竞品报告任一编号 backlog 项时——07 文档对应行划线补 `✅ 已完成（日期+一句话要点）`、CHANGELOG Unreleased 补条目、文档内过时描述随代码一并修正（07 是 backlog 唯一状态源）。
- **版本发版走流程而非改数字**：版本真值只在 `apps/desktop-tauri/package.json`，同步走 `pnpm bump`；「改版本号」请求按下方[版本发布与更新流程](#版本发布与更新流程改版本号时自动执行)全流程执行（脚本 + 两份更新日志 + 守护测试绿），详见 `docs/08_发布与更新流程.md`。
- **尊重并发会话**：同一仓库常有并行会话 WIP；暂存区改动可能被并发 commit 带走或清空，收尾必须核对 HEAD 归属；不回滚非本批改动。**同一文件混有双方改动时按「本批功能可编译的最小完整集」逐文件提交**——交织到同一 hunk、无法拆分的 WIP 一并带入并在回复说明，纯并发 WIP 文件留在工作区不纳入；提交后说明 HEAD 与工作区可能存在的视觉差异（2026-11-04 确认弹层提交踩坑）。
- **启动与写数据默认用测试环境**：用户未特别说明（如「发布版 / 安装包 / release」）时，GPUI、NSH、Rune、Tauri、移动端等任何壳或应用一律走测试态（桌面 GPUI / Rune 跑 debug 构建（`cargo run`）、NSH 跑 `nsh run apps/desktop-nsh --target windows`、Tauri 跑 `pnpm dev`、移动端 CMP 跑 debug 构建（`./gradlew :androidApp:assembleDebug` / `:desktopApp:run`），Flutter 参考壳只读不改），不要直接启动 release 产物或打包好的 exe；启动/测试过程产生的数据也只写入测试环境数据目录（debug 的 `cn.wait.orbit.dev` 或 `ORBIT_DATA_DIR` 指向的临时/测试目录），严禁写入正式数据目录 `cn.wait.orbit`。
- **返回一律回上一个操作页面，仅无上一页才退系统桌面**（2026-11-09 移动端盘查整改，范围只限 `apps/mobile-flutter`）：`StatefulShellRoute.indexedStack` 八个分支各自持栈，`goBranch` / `context.go(模块根)` **不入任何 Navigator 栈**——曾在页签根按返回直接退应用，且经「更多」面板进的模块返回入口不一致。统一口径落在 `core/routing/orbit_nav_history.dart`（纯 Dart 不可变 LIFO、相邻去重、栈深上限）与 `orbit_back_dispatch.dart`（`goToModule` 写历史 / `goBack` 幂等回退 / `orbitNavHistoryProvider`）：换模块一律经 `goToModule`，**禁止**裸 `context.go(模块根)`，也**禁止**用 `pushReplacement` 抹掉上一页（复制任务已改 `push`）；根级与分支内 `push` 页交给 go_router 原生栈，不重复记账。`HomeShell` 是唯一**页级** `PopScope` 决策点：`canPop = !hasPrevious`，有历史时 `doNotPop` → `goBack()`，无历史时放行交框架 `SystemNavigator.pop()` 退系统桌面（**不手搓** `SystemNavigator`）；模块停用兜底切分支后要校验前驱仍在 `enabled`，否则重置基线。分支根页由 `tabRoot` 包 `OrbitBranchRoot`；**底栏模块首页（视图/清单/日历/统计/搜索/四象限/设置）不摆返回箭头**（`tabRoot(..., showBackOnHistory: false)`，页头左槽只留各页自己的 `leading` 与标题）——返回能力不依赖页头按钮，全交系统返回键/手势由 `HomeShell` 的 `PopScope` → `goBack()` 承担；回收站等「更多」面板里的非常驻模块仍按 `hasPrevious` 长出箭头（开启时自定义 `leading` 与箭头并排，不能挤进 44dp 方形槽）。**弹层/菜单是页内瞬态，不算页面**：所有路由页由 `tabRoot` / `pageSlideFromRight` 统一挂 `OrbitTransientPopGuard`，Overlay 菜单（「更多」面板、今天 ▾ 视图菜单、`showOrbitMenuPopup`）必须登记 `orbitTransientPopProvider`，返回先关最上层瞬态、不改页栈——**不要**把兜底只挂在壳层：玻璃形变菜单的 `LocalHistoryEntry` 注册在壳层根路由，分支有子页时 go_router 先 pop 子页，菜单反而留在屏上。外部直达（通知 / 小组件 / 快捷方式）走根级 `push` 保留启动首页基线；**禁止拿 `router.push` 的 Future 当防重入门闸**（它要等目标页 pop 才完成，会把后续点击永久吞掉），用帧级去重 + `mounted` 守卫。测试口径：`test/back_navigation_test.dart` 走 `tester.binding.handlePopRoute()` 真链路、`test/boot_gate_external_nav_test.dart` 用含 `BootGate` 的生产装配；新增页级守卫后测试壳须带 `ProviderScope`（`router_transition_test.dart` 曾因此假红），`dispose` 期**不可读 `ref`**（Riverpod 抛 StateError / UnmountedRefException），控制器在 `initState` 缓存。

- **测试截图与本地私有数据不入库**：验收/对比截图统一输出到 `docs/screenshots/`（已 gitignore，仅本机留存；文档里的截图路径只是本机证据引用，不要 `git add -f`）；E2E 配置快照（服务器地址/凭据片段/salt/设备串号）、本地数据库与同步/备份产物（`*.db` / `*.orfullsync` / `*.waitfullsync` / `*.orsync`）以及真实凭据一律不得提交，需要留证的脱敏后写成文字进 `docs/` 或 `CHANGELOG`；误带进过 commit 的先脱敏并从索引移除，历史提交仍含数据时单独评估是否重写历史。

## 技术栈

| 维度 | 选型 |
| --- | --- |
| 桌面 | Tauri 2（Windows / macOS / Linux），嵌套独立 Cargo workspace `apps/desktop-tauri/src-tauri` |
| 前端 | React 19 + TypeScript（strict）+ Vite |
| UI | shadcn/ui 风格（Radix 原语）+ Tailwind CSS v4（CSS-first，无 tailwind.config） |
| 状态 | React Query（queryKey 约定见下）+ 局部 zustand；localStorage 持久化视图态 |
| 移动（活跃） | Compose Multiplatform 1.13.0 + Kotlin 2.5.0 + Miuix 0.9.5-rc06 全家桶（`apps/mobile-cmp`） |
| 移动（只读参考） | Flutter（stable，CI 锁 3.44.2）+ flutter_rust_bridge 2.12（codegen 锁 2.12.0）（`apps/mobile-flutter`） |
| 状态(移动参考) | Riverpod；Flutter 参考 UI 组件体系 = **flutter_miuix 1.3.0（精确锁版，HyperOS/OS4 玻璃，组件主体）** + shadcn_flutter 0.0.53（精确锁版，**仅 LucideIcons 图标字体源**）+ table_calendar；活跃 CMP 壳走 Miuix-only（见 `apps/mobile-cmp/docs/PARITY.md`） |
| 核心 | Rust edition 工具链锁 `rust-toolchain.toml` 1.96，clippy + rustfmt |
| 加密 | SQLCipher 本地库 + AES-256-GCM 云同步 E2E（PBKDF2 600k 单调不降级） |
| 质量 | tsc / vitest 4 / Playwright 冒烟 / cargo test / flutter analyze+test；内存门禁（`perf-metrics/`）；CI 六 job（web/rust-core/desktop-shell 壳层编译/gpui-shell 编译+纯逻辑/flutter-mobile 含 FRB codegen 一致性门禁/perf-gate） |

## 架构边界

**明确不做（生活记录域，2026-10-05 复核）**

下列蓝本模块**不复刻**，也不以「竞品有所以我们也要」的名义新造：重要日期/倒数日（`important_events`；蓝本侧含农历、多档重复、多档提醒、卡片墙四段分组、沉浸式详情页、日历联动、桌面提醒钩子，移动端 15 个文件）、会员卡·礼品卡、经期·孕期、习惯打卡、番茄钟、记账·工资、收藏（书/影/游/卡）、家庭成员·公司设备、速记·抽奖、出行行程。新增模块前先对 `docs/02 §四` 裁剪清单与本清单；确有必要的诉求走 `docs/07` 立项，判据仍是上方「挂得上任务或任务的日期」。

**必须在 orbit-core（Rust）**

- 全部业务逻辑：CRUD、重复规则引擎、提醒到期处置、回收站 TTL、统计聚合、CSV 导入导出、明文导出、附件内容寻址、节假日。
- 云同步三协议（WebDAV / S3 / 阿里云 OSS）+ 双层密钥体系 + 全量备份。
- 事件总线（`eventbus/`）：db-change 单播给双端壳（移动端经 FRB event stream；桌面 Tauri event emit）。

**壳层只做**

- 桌面 `apps/desktop-tauri`：React UI + `src/lib/tauri.ts` 包装 invoke（不要裸 `@tauri-apps/api` invoke）+ `src-tauri/src/commands/` 薄命令。
- 移动活跃 `apps/mobile-cmp`：Compose Multiplatform + Miuix UI（Kotlin 本地仓库 / `orbit-cmp-ffi` 桥）；移动参考 `apps/mobile-flutter`（只读参考）：Flutter UI + `lib/data/api/` 桥接层（`OrbitBridge` 抽象接口 → `RustOrbitBridge` FRB 实现 / `MockOrbitBridge` 内存实现供测试）。
- FRB 桥 DTO 镜像模式：`crates/orbit-flutter/src/api/` 本地 DTO 显式镜像 core Serialize 结构，不直接暴露 core 类型——保持两端壳独立演进自由度；`PlatformInt64` 在 Web 语义下是 BigInt，转 `List<int>` 逐个 `.toInt()`。

**跨端契约**

- 桥接签名双端一一对应：Tauri command 与 FRB 函数同名同参（如 `stats_aggregate`）；mock 桥（`mock_orbit_bridge.dart` / `src/test/ipc-mock.ts`）同口径实现，口径漂移会在测试暴露。
- 前端 queryKey 约定（docs/02 §五，2026-11-25 按代码校正）：`["todo_tasks", keyword, page, pageSize]`、侧栏计数 `["todo_tasks", "sidebar-counts", todayZero]`、统计 `["stats", "aggregate", …]`、同步配置 `["sync-config"]`；同域数据必须复用同域既有前缀（`["count", …]` / `["nav-data"]` 已无查询方，不要再按旧文档新增）。变更后刷新沿命令式 `refetch()` 模式（复刻优先不做激进重构）。
- 同步白名单集中在 `orbit-core/src/db/sync_registry.rs` 单文件。
- 双壳 UI 偏好共享（2026-12-13）：Tauri localStorage ↔ GPUI `settings.json` 走数据目录 `ui_preferences.json`（core `api/ui_preferences_api.rs`：键值合并写、`None` 删除、未知键保留、`updated_at` 防倒流、损坏 `.corrupt-*` 隔离、原子写）。Tauri 在 React/主题初始化前 hydrate 并镜像 20 个白名单键；GPUI `settings::load/save` 按 settings 文件 mtime 与共享 `updated_at` 对账。首次迁移防覆盖：Tauri 无 `synced_at` 先导出不导入，GPUI 空主题/空 accent 不导出。新增共享键必须同步 `UI_PREFERENCE_KEYS`（Tauri）与 `SHARED_KEYS`（GPUI），`perf-metrics/ui-entry-parity.mjs` 会校验两侧同集。

## 目录约定

```text
crates/orbit-core/     # 业务核心（零 FFI）：api/（按域 *_api.rs）、db/migrations/、sync/ + sync_adapters/、eventbus/、crypto/、models/
crates/orbit-flutter/  # FRB 薄壳：api/ 按域分文件，codegen 产物入库
apps/desktop-tauri/src/      # React：features/todo/{desktop,shared}+store.ts、components/{layout,ui,business}、lib/tauri.ts（唯一 IPC 入口）、test/ipc-mock.ts
apps/desktop-tauri/src-tauri/src/commands/  # Tauri 薄命令，lib.rs 的 invoke_handler 注册；e2e/ 在仓库根（Playwright）
apps/mobile-cmp/         # 活跃移动壳：Compose Multiplatform + Miuix（Android/桌面 JVM/iOS）
apps/mobile-flutter/lib/       # Flutter 只读参考：core/{theme,routing}、data/api/（桥 + 手写 DTO 镜像）、modules/todo/{providers,logic}、shared/widgets/shadcn/（orbit_*.dart 原语层）
apps/mobile-flutter/test/      # flutter test（只读参考基线），与 lib 镜像
docs/NN_*.md           # 编号文档（01 需求 → 07 backlog 唯一状态源 ｜ 08 发布 ｜ 09 内存 ｜ … ｜ 17 同步 E2E 手册）
docs/adr/              # 架构决策记录（0001-0007、0010-0013；0008/0009 为历史预留号）
```
更细的目录树与资产处置见 `docs/02` §三。

## 常用命令

```bash
# 仓库根
pnpm install
pnpm typecheck            # tsc --noEmit（-r 全 workspace）
pnpm test                 # vitest run（桌面）
pnpm e2e                  # Playwright 冒烟（自动起 5273 端口 dev server）
pnpm test:rust            # cargo test --workspace（crates/*；不含 desktop 壳）
cargo test --workspace    # 同上（云同步用例走 tests/common 的零依赖假服务，干净机器必须全绿；
                          # 需要真 WebDAV/MinIO 的活体方言用例带 #[ignore]，手工 --ignored 跑）
cargo test -p orbit-core --test sync_fault_matrix   # CI 同名步骤（零外部依赖，本机约 4.5 分钟）
# 注：本机若常驻 HTTP_PROXY/HTTPS_PROXY，reqwest 会按代理约定发 absolute-form 请求行；夹具已按
# RFC 7230 §5.3.2 归一为路径。日后若再见到「服务端对象键/请求行里出现完整 URL」的断言失败，
# 先查代理环境变量，不要改断言、也不要给生产 HttpClient 加 no_proxy（会剥夺用户的公司代理能力）。
# 注：若大批用例同时死在 `tempfile`/`write_atomic`/`backup_*` 且报
# PermissionDenied（形如 %TEMP%\.tmpXXXX 拒绝访问），是本机 %TEMP% 对测试子进程
# 拒写（PowerShell 自己能写、cargo 子进程不能），不是代码回归：把 TEMP/TMP 指到
# 仓库内目录复跑即可（`$env:TEMP="$PWD\target\tmp"; $env:TMP=$env:TEMP`）。
cd apps/desktop-tauri/src-tauri && cargo check   # 桌面壳单独检查（嵌套 workspace）
# 桌面壳**不是 rustfmt-clean**（HEAD 即有数个文件不合规）：在该目录跑裸
# `cargo fmt` 会顺手重排 9+ 个他人文件产生噪音 diff；只格式化自己改的那个文件用
# `rustfmt --edition 2021 src/commands/xxx.rs`（根 workspace 的 `cargo fmt --all`
# 是 FRB codegen 的既定步骤，两者不要混用）
flutter_rust_bridge_codegen generate \
  --config-file crates/orbit-flutter/flutter_rust_bridge.yaml   # FRB codegen 后须 cargo fmt --all
pnpm frb                  # 上面两步 + 仅格式化生成物 + git 差异自检（等价 CI 门禁，改了桥层就跑这个；
                          # 漏跑 fmt 时 CI 必红的差异永远只是那两行 use 排序，见 scripts/frb-codegen.mjs）

# 移动端 Flutter 只读参考（apps/mobile-flutter）；活跃移动壳为 apps/mobile-cmp
flutter analyze
flutter test
flutter test test/xxx_test.dart          # 定向用例
# vitest 必须在 apps/desktop-tauri 内跑（根目录跑会因路径解析假红）

# 内存门禁（详见 docs/09_内存与性能治理专项-2026-09-18.md）
node perf-metrics/audit-unbounded.mjs --gate   # 无界累加容器审计（零依赖，秒级）
node perf-metrics/growth-curve.mjs --gate      # 1k/5k/10k 增长曲线与泄漏判据（先 `VITE_E2E_MOCK=1 pnpm build`；普通 build 无 mock 桩会直接 FAIL）
node perf-metrics/growth-curve.mjs --record    # 采纳新基线：只回写 baselines.json 的 measured
node perf-metrics/operation-probe.mjs --gate   # 操作级四场景（备份导出/导入、CSV 导入、附件写入）；首次会构建 release example
node perf-metrics/operation-probe.mjs --record # 只回写 operation-baselines.json 的 measured/datasets，不动 thresholds
node perf-metrics/memory3.mjs --gate           # 真机 Tauri exe 口径（Windows 本地，不入 CI；缺 exe/dist 时 exit 2）
node perf-metrics/memory3.mjs --record         # 回写 baselines.json#desktopExe.measured

# 双端一致性门禁（入 CI perf-gate job；零依赖，秒级）
node perf-metrics/mobile-bridge-audit.mjs      # 禁止新增「整文件 List<int> 跨桥」的桥接口
node perf-metrics/bridge-parity.mjs            # 桌面 Tauri 命令 vs 移动 FRB 函数：禁止单端能力未登记
node perf-metrics/gpui-parity.mjs              # Tauri 桌面壳 vs GPUI 桌面壳的 core API 差集：禁止单壳能力未登记
node perf-metrics/rune-parity.mjs              # Tauri vs Rune：core API 差集 + 发版链路（版本清单/三平台作业/安装包/文档）齐备
node perf-metrics/oss-parity.mjs --gate        # 开源组件清单 vs 真实直接依赖：新增依赖忘登记即拦停

# 发版（详见 docs/08_发布与更新流程.md）
pnpm bump 0.2.0           # 升版：写源 + 同步七处清单 + 四个 Cargo.lock（含 Rune 壳）
pnpm bump:check           # 只校验一致性（零写入，CI/本地通用）
```

- CI（`.github/workflows/ci.yml`）六 job：web（typecheck+vitest+build+e2e）/ rust-core（`cargo check --workspace --all-targets` + `cargo clippy --workspace --all-targets -- -D warnings` + `cargo test --workspace --tests`）/ desktop-shell（嵌套 workspace 的 `cargo check --all-targets`，不含 fmt/clippy）/ gpui-shell（Windows：`cargo check --all-targets` + fmt + `clippy --lib -- -D warnings` + `test --test pure_logic`）/ flutter-mobile（FRB codegen 一致性 + analyze + test）/ perf-gate（无界审计 + 内存增长曲线 + 桥接口整包审计 + 双端桥一致性 + 跨壳一致性 Tauri↔GPUI/Rune + 开源组件清单 + 有设备时的帧耗时）。提交前本地跑通同等检查：`pnpm lint:rust` 对齐 rust-core 口径（只含 clippy，**不含 fmt**），`pnpm lint:rust:all` 才是「两 workspace fmt+clippy」全量口径（桌面壳既有 rustfmt/clippy 漂移，见下；GPUI 独立 workspace 走 `apps/desktop-gpui/build_gpui.bat`）。
- rust-core 用 `--tests` 而非 `--lib` 的原因：`--lib` 口径下整份 `tests/` 都不执行，12 个集成测试文件（迁移链、备份流式、GC、取消、拼音索引台账守卫 `search_index_guard` 等）长期不在 CI，守卫翻红无人发现。`--tests` 同时覆盖库内单测与全部集成用例；`sync_fault_matrix` 自带零依赖假服务（`tests/common`，std `TcpListener` 内存假 WebDAV/S3），干净机器必全绿，是 F22 条件头上线、F23 分片协议的**唯一网络级证据**，已包含在该步骤内（含 9MiB 分片用例约 4.5 分钟），不再单独点名重复执行。「要真 WebDAV 的 m4_sync_e2e」带 `#[ignore]` 自动跳过，仍是本机口径的已知非回归失败；桌面壳（嵌套 workspace）不属根 workspace 且 clippy 有 21 处既有 `doc_lazy_continuation`，暂不入 CI。夹具的请求行解析必须容忍 origin-form 与 absolute-form 两种形态（本机常驻 `HTTP_PROXY` 时 reqwest 发后者）。
- e2e/Playwright 专用端口 **5273**（非 vite 默认 5173，防撞其他项目 dev server）；strictPort 双保险。内存门禁端口 **5275**（`growth-curve` 自起 dist 静态服务）。

## GPUI 桌面壳（apps/desktop-gpui）

- **独立 Cargo workspace**（包名 `orbit-gpui`，不进根 workspace；CI 走独立 `gpui-shell` job）：gpui-kit `=1.2.0` + 官方 `gpui 0.3.0`（1.x 起默认后端；vendor `gpui-pre 0.3.15` Argus 补丁集已退出构建链，仅留回溯）+ 目录级 Rust 1.100。
- 构建/验收：`cd apps/desktop-gpui` 后 `build_gpui.bat check|build|build --release|test --test pure_logic`；截图 `scripts/capture-screens.ps1`、几何 `node scripts/check-geometry.mjs`、性能 `scripts/perf-probe.ps1`；安装包 `powershell -File scripts/build-installer.ps1`（`-Replace` 为覆盖 Tauri 主程序模式）。
- **口径**：信息架构与功能面取 Tauri 桌面版；共享组件几何/材质/动效/性能架构取本地 Argus 源码；壳层冲突项按 `docs/18o` §2.3 裁决。
- 当前状态源：`docs/18v-gpui-productionization.md`（CI/安装包/独立更新链）与 `docs/18w-gpui-residual-close.md`（P2 残余清零）；`docs/18x-gpui-final-audit-close.md`（终局审计）与 `docs/18y-gpui-complete-parity.md`（第 20 轮审计、P2 长尾与终验）；`docs/18z-gpui-memory-and-final-close.md`（第 21 轮审计、20k/50k 内存归因与终态收口）、`docs/18aa-gpui-residual-close.md`（第 22 轮 R1–R3 残余清零与终验复采）、`docs/18ab-gpui-total-replacement-audit.md`（8 条全面替代判据逐条落地：100k/隐藏/UIA/IME/A-B/宿主边界）、`docs/18ac-gpui-parity-cycle-report.md`（第 28 轮：P0/P1 清零 + 对齐度自动校验）、`docs/18ad-gpui-parity-round29.md`（第 29 轮：标题栏置顶钮、分段 tooltip/epoch、原语几何与 Tauri 差距复核）、`docs/18ae-gpui-round30.md`（第 30 轮：日历滚轮口径、回顾每天档、明文 HTTP 警告、状态栏字号、节假日清单/进度）、`docs/18af-gpui-round31.md`（第 31 轮：云端附件多选、选择浮层离场姿态、表级焦点、退出遮罩、托盘快加、侧栏滚动条）与 `docs/18ag-gpui-round32.md`（第 32 轮：共享遮罩双向淡变、子菜单滚动跟随、选择浮层焦点、标题栏搜索/拖动、折叠栏/版本徽标、提醒 chip、快捷日期语义、Tauri 功能长尾）、`docs/18ah-gpui-round33.md`（第 33 轮：对话框出入场姿态续播、锁定态清除同步密码缓存、页签动作组间距）、`docs/18ai-gpui-round34.md`（第 34 轮：确认弹层 Enter 焦点安全、过期清理守卫、批量完成派生/移动/改期/容错、页面入场重锚、时间轴块对比度、下拉卡高/子菜单侧别/弹层滚动条）与 `docs/18aj-gpui-round35.md`（第 35 轮：gpui-kit 1.0.0 + 官方 gpui 0.3.0 升级收口——应用层恢复滚轮滑行/整页滚轮/滚动条翻页缓动、页面入场 paint 首帧重锚、Mica 遮罩淡变、对话框阴影，cargo audit serde_json 升级与对齐门禁补强）为本轮动态；`docs/24_gpui-round36-gap-closure.md`（第 36 轮：滚动条 Argus 贴框/轨道内缩/RTL 几何补齐 + 设置项级搜索/结果页/深链定位高亮 + parity-report 11 项原语锚点）、`docs/25_gpui-round37-workflow-and-residuals.md`（第 37 轮：主路径工作流回归 `tests/workflow.rs` 接入 CI 与 parity-report 12 项 + 周回顾桶/详情菜单/筛选条件三处 P2 性能长尾）与 `docs/27_gpui-round38-calendar-parity.md`（第 38 轮：日历五档 1:1 对齐——外层工具栏/月周头部动作/右栏 50:50 与 `CalendarTaskRow` 行版式/年视图 `YearOverviewPanel`/议程日头与自动定位今天/时间轴跨度入工具栏）与 `docs/28_gpui-round38-interaction-defect-fixes.md`（第 38 轮交互缺陷审计修复：命令面板焦点/模态事件/快加容错/贪睡锚点/弹层焦点/虚拟行高/选择筛选/顺延容错）及 `docs/29_gpui-round39-audit-fixes.md`（第 39 轮端到端审计修复：设置全窗模态与 Esc 拦截、设置数据正确性/5s 冷静期、详情写后刷新、日历开始日期拖拽、列表排序口径、表格跨时刷新/派生缓存释放/滑行表有界/统计切年/项目编辑 O(P)，146 纯逻辑与 release 20k 探针）为最新增量；上游升级与行为边界见 `docs/20_gpui上游维护与升级策略.md`；历史批次见 `docs/18`–`18t`。 `docs/42_gpui-full-score-2026-12-23.md`（G55 满分冲刺：高 DPI 62 场景矩阵 / 字体家族 / 99 项设计系统审计 / E2E 21 步 / 视觉基线 / 0.1.5 36.15MiB exe + 9.83MiB NSIS；复评 90.10 → 93.00）与 `docs/45_gpui-r58-e2e-delivery-2026-12-24.md`（R58 端到端交付：功能对齐/UI 缺陷/present 探针与 14 项性能门禁、style audit 100/100、exe 36.19MiB + NSIS 9.84MiB）以及 `docs/46_gpui-r59-e2e-delivery-2026-12-24.md`（R59 端到端交付：两步测试数据确认/活动历史/提醒默认间隔/开始日期；勾选止冒泡/搜索点击/命令面板与弹层焦点闭环/根 Esc/详情选择器根 overlay/rail 统一 switch_page；quick_counts 与 stats 单遍、contains_ci、设置与字体缓存；162/3/6 ×2、e2e 21/21、20k 553–585ms/91–92MB、exe 36.21MiB + NSIS 9.85MiB；F6 长尾登记）以及 `docs/48_gpui-r60-e2e-2026-12-24.md`（R60 端到端交付：DatePicker 年月/滚轮/纯日期模式、提醒日历与时分选择器、重复规则结束日+下次预览、新建描述 Markdown 双态+5000、筛选器日期选择器、新建提醒结束时预设；UI 提示/限高/无障碍；Markdown 解析缓存与月历 42 格预计算；166/3/6 ×2、e2e 21/21 ×2、20k 526–532ms/92–92.4MB/render p95 0.35–0.44ms、exe 36.30MiB + NSIS 9.86MiB；遗留详情悬浮预览等登记）以及 `docs/49_gpui-r61-performance-ui-2026-12-24.md`（R61 综合冲刺：详情描述悬浮预览对齐 Tauri、拖拽落点外残留清理、详情头部/复选框/标题无障碍键盘焦点；7 日分桶本地日界预计算消除首帧长帧——debug 首帧 35.9–44.2→11.7ms、release `render max` 22.4/24.0→2.7/9.3ms（约 3.9×）；`contains_ci` 零分配快路径（debug 搜索投影约 2.2×）、`load_snapshot` 查询并发 + 8 个 startup_trace 分点、帧级时钟、详情描述去每帧克隆；171/3/6 ×2、e2e 21/21 ×2、geometry/visual/全门禁绿；exe 36.32MiB + NSIS 9.87MiB）以及 `docs/50_gpui-r62-snapshot-fast-path.md`（R62 切片 1 首屏快照高速只读通道：`lock_handle()` 原始 sqlite3 句柄 + 定长列序解码，`boot_dir` 413.8→88.9ms、release 快照查询 308→52–65ms，失败回落通用通道；999/171/3/6 测试与全门禁绿）以及 `docs/51_gpui-r62-date-display-parity.md`（R62 切片 2 日期/时间展示口径对齐 Tauri 规格：表格相对日期+悬浮完整时间、详情/新建 `yyyy-MM-dd HH:mm`/`yyyy-MM-dd`、评论相对时间/历史绝对时间、看板截止 tooltip；pure_logic 172 与 geometry/visual/e2e/静态门禁全绿）以及 `docs/52_gpui-r62-search-highlight.md`（R62 切片 3 全局搜索关键词高亮与选中指示条：`logic::highlight_ranges` + StyledText 命中高亮 + 左缘强调指示条；pure_logic 173 与 debug 实机/geometry/visual/e2e/静态门禁全绿）以及 `docs/53_gpui-r62-a11y-sidebar-rows.md`（R62 切片 4 侧栏项目行/折叠/待回顾/列表与表格行尾动作无障碍与悬浮提示；KimiCU UIA 树核对、pure_logic 173 与 geometry/visual/e2e/静态门禁全绿）以及 `docs/54_gpui-r62-list-filter-highlight.md`（R62 切片 5 页头列表过滤关键词高亮：高亮文本上收 `widgets::highlighted_text` 原语、搜索浮层与列表行共用；KimiCU 实机目检与 geometry/visual/e2e/静态门禁全绿）以及 `docs/55_gpui-r62-command-palette-highlight.md`（R62 切片 6 命令面板关键词高亮与选中指示条；KimiCU 实机目检与 geometry/visual/e2e/静态门禁全绿）以及 `docs/56_gpui-r62-release-closeout.md`（R62 收口：六切片提交链、release exe 38,177,280B + NSIS 10,360,899B 重打、20k perf-probe 558/591ms·96.8/97.0MB·render max 2.16/4.15ms、release 启动 trace/e2e/geometry/visual 全绿）以及 `docs/57_gpui-r63-hover-affordance.md`（R63 切片 1：`motion::card_shadow` 看板卡片两级阴影 + 日历翻页/翻年按钮 aria_label 与悬浮提示）以及 `docs/58_gpui-r63-detail-a11y.md`（R63 切片 2：详情抽屉行内删除/复制描述/附件/子任务图标动作 aria_label 补齐；e2e/geometry/静态门禁全绿）以及 `docs/59_gpui-r63-snapshot-decode-micro.md`（R63 切片 3：快照快通道非空列直读微优化；3 单测等价通过与 check/clippy 0）以及 `docs/60_gpui-r64-three-line-upgrade.md`（R64 三线跃升：无窗口性能记分板与 ≥1000× 写路径门禁、本地增量补丁与启动预取、减弱动效设置/骨架/动效原语、Logbook 2.0 与无障碍残项）、`docs/61_gpui-r65-e2e-three-phase.md`（R65 端到端三阶段）、`docs/63_gpui-r66-1000x-upgrade.md`（R66：O(1) 本地删除与截止索引、core/GPUI 写后统计增量聚合与缓存续期、三档界面密度/自动 FLIP/视图切换揭示、批量标签/复制与搜索行内完成删除；记分板新增 localDelete/statsAfterToggle/summaryAfterWrite ≥1000× 硬门禁）与 `docs/64_gpui-r67-1000x-upgrade-2.md`（R67：视图零拷贝派生与 `viewBindSpeedup` ≥1000×、懒构建关键词倒排索引与 `searchIndexSpeedup` ≥1000×、阻尼弹簧/方向感转场与完成反馈、命令面板 2.0 模糊匹配/跨会话记忆/35 命令与设置分区直达）以及 `docs/65_gpui-r68-e2e-delivery.md`（R68 三阶段端到端：今日条提示语义与 88 条文案差集复核 / 月历溢出自适应·侧栏分诊悬浮·进度线提示·窄窗详情覆盖抽屉 / 搜索索引 u32 槽位压缩 100k 内存 19.39→10.48MB·构建 196→101ms·查询 19,345×，pure_logic 193 / geometry / visual 6·6 / e2e 21·21）为最新增量；`docs/69_gpui-r69-e2e-2026-12-27.md`（R69 三阶段端到端：Arke 双色板/布局收口与视图选项键盘闭环、120ms 退场/2px 焦点环/窄窗视图切换收起、ListRow 装箱 100k 投影分配 −55.2% / GramHasher 索引查询 −34.8% / 20k 探针 674ms·96.7MB·idle 0.62%·render p95 0.437ms，pure_logic 199 / visual 6/6 / e2e 21/21）以及 `docs/70_gpui-r70-three-line-upgrade-2026-12-27.md`（R70 三线再升级：全局搜索 2.0 分类过滤/跨会话最近搜索/列表查看全部 → 搜索/命令浮层投影·骨架·空态·分类滑块 → 标签反查索引 `labelFilterSpeedup` 20k 47,190× / 100k 309,966×、100k 投影 3,232×；pure_logic 203 / style 122/122 / geometry OK ×2 / e2e 21/21）与 `docs/73_gpui-r71-three-line-upgrade-2026-12-29.md`（R71：`gpui-kit 1.2.0` + `gpui 0.3.0` 最新锁版；功能对齐审计与标题栏 `WindowControlArea` 命中/列表隐藏快捷钮 Tab 焦点修复；列表元信息收缩/表格默认列宽/详情标题三行/Logbook 标签自适应/行焦点环 UI 优化；渲染热路径 `SharedString` 共享映射与只取前 2 标签；pure_logic 221 / workflow 4 / ui_behavior 11 / style 126/126 / geometry OK ×2）以及 `docs/75_gpui-r72-three-line-upgrade-2026-12-30.md`（R72 三线 1000×：项目/未分组反查索引与投影热路径去 chrono——projectFilter 20k 16,320× / 100k 87,308×、100k 项目投影 6,284×、标签投影 8,870× → 列表关键词拼音全拼/首字母与勾选框 Shift 区间多选 → 跨视图完成反馈与详情/设置切换轻过渡；pure_logic 235 / workflow 4 / ui_behavior 29 / style 128/128 / scorecard+gpui-gate 全绿）以及 `docs/77_gpui-r73-e2e-2026-12-31.md`（R73 端到端全流程：gpui 0.3.0 / gpui-kit 1.2.0 线上最新核验；功能对齐每日摘要时刻双下拉/附件提示/托盘菜单；表格最小宽 860 横向滚动修叠字、页头溢出保护、分隔条/归档行/link_button 键盘可达、motion::BASE 180ms；高亮 ASCII 快路径与去逐字符 Vec、标签两槽零分配、多选按选中数收敛、now_ms SystemTime 快路径、行缓存单趟；pure_logic 237 / workflow 4 / ui_behavior 29 ×2 / style 129/129 ×2 / scorecard 新门禁 14.7–23.5× / release exe 39,233,536 B / geometry OK ×2）以及 `docs/78_gpui-r74-motion-audit-2026-12-31.md`（R74 核心交互走查与动效体系修正：弹簧单次取用 `motion::spring_animation`、错峰揭示线性时钟 + 单项 `reveal_ease`、菜单 140ms/提示 110ms/对话框 250·167ms/Toast 260ms 弹簧入场姿态、日历密度档切换 160ms 轻过渡；style 133/133；debug 走查与 900×600 响应式实测）以及 `docs/79_gpui-r75-motion-exit-audit-2026-12-31.md`（R75 浮层非阻塞退场与 Toast 平滑重排深化：三浮层 120ms 纯静态残影 `overlay_exit_pose`/`render_exit_ghost` 与交互立即释放、`leave_seq` 重入守卫、Toast 精确移除与负下边距槽收起、减少动效零残影；pure_logic 240 / workflow 4 / ui_behavior 31 全绿、style 137/137；PrintWindow 逐帧 onset 实测与工具链焦点/遮挡根因修正）以及 `docs/80_gpui-r76-secondary-modal-motion-2026-12-31.md`（R76 二级模态弹层统一进出场：`ui::modal` 原语接入日期选择器/六辅助模态/设置两浮层，`ModalMotion` 代次状态机 + 100ms 退场窗延迟收口 + 250ms 入场姿态 + 167/100ms 遮罩淡变，关于标签/日期面板 160ms `switch_reveal`；pure_logic 241 / ui_behavior 33 / workflow 4、style 142/142；R75 基线逐帧对照）为最新一轮动态；以及 `docs/81_gpui-r77-interaction-responsive-polish-2026-12-31.md`（R77 交互走查与响应式/在途态/悬停/退场收口：日历月/年视图矮窗紧凑档与年网格滚动、`button_busy` 同步/备份在途态与重入守卫、7 类可点控件悬停反馈、撤销条 120ms 退场窗与 Toast 栈 180ms 连续让位；pure_logic 242 / workflow 4 / ui_behavior 33、style 142→146/146、gpui-gate 14 项 / parity / entry / parity-report / audit-unbounded 全绿）为最新一轮动态。
- 改 UI 后必须跑 check/clippy/fmt + `pure_logic` + geometry；视觉变更用截图脚本留证，不手改单张基线图。

## Rune 桌面壳（apps/desktop-rune）

- **独立 Cargo workspace**（包名 `orbit-rune`，不进根 workspace）：`rune` + `rune-kit` 固定同 git rev（见 `Cargo.toml`/docs/19 §5），目录级 Rust 1.99.1；本机离线可 `--config .cargo/local.toml` 指到 `.refs/rune`。
- 构建/验收：`cd apps/desktop-rune` 后 `cargo check/clippy --all-targets`、`cargo test --lib`、`cargo build --release --features tooling`；截图/性能用 `--snap/--script` 与 `examples/seed_demo`；本机构建注意（TEMP/OpenSSL）见 `README.md`。
- **口径**：信息架构与功能面取 Tauri 桌面版；组件几何/材质/动效/性能以 GPUI 壳（Argus 基线）为 1:1 参照；业务直连 `orbit-core`，不做 Tauri command 兼容层。
- 当前状态源与逐项差距：`docs/19_rune-desktop-plan.md`（R2/R3/R4 交付记录与 §14.3 未做登记）；改 UI 后必须跑 check/clippy/fmt + 无头用例，视觉变更用 `--snap` 留证（`docs/screenshots/rune/` 本机留存、gitignore）。

## NSH 桌面壳（apps/desktop-nsh）

- **独立 nsh 应用目录**（不是 Cargo workspace）：Native Shell `nsh` **nightly 2026-12-26（`64ccb79`，0.11.1，始终追逐最新 nightly，允许测试版）** + **纯 nsh / nsh-base**
  （`app/kit.tsx` 组件层，零 `nsh-miuix` / 第三方 UI 库），TSX 应用 + `ext/orbit-native`（nshm，`nsh-core = "=0.11.1"`）；
  壳层只做 JSON 路由转发，业务全部在 `orbit-core`。
- 构建/验收：`cd apps/desktop-nsh && nsh check . --format json`（**必须在应用目录执行**命中目录级 Rust 1.99.1；最新 nightly 的 `nsh-core` 要求 rustc ≥1.97，仓库根 1.96 会失败）、`node apps/desktop-nsh/scripts/test.mjs`（临时库无头）、
  `nsh run apps/desktop-nsh --target windows`、`nsh package apps/desktop-nsh --target windows`；
  打包版 `node apps/desktop-nsh/scripts/smoke-packaged.mjs`（boot 真落库冒烟）与
  `node apps/desktop-nsh/scripts/perf-probe.mjs`（启动耗时 + 内存/CPU 采样）。
  宿主程序 `nsh-windows-host.exe` / `nsh-windows-app.exe` 随官方 nightly zip 的 `nsh/runtime/windows/` 分发，与 `nsh.exe` 同目录；本机用官方 `install.ps1`（`NSH_VERSION=nightly`）或 `nsh upgrade nightly` 保持最新，CI/release 同口径用官方脚本拉最新 nightly。
- **口径**：信息架构与功能面取 Tauri 桌面版（含日历五档/分诊/周回顾/项目回顾/全局搜索/命令面板/批量/右键菜单/NLP v2）；布局几何与视觉表面取 Apple-inspired 设计体系（同心圆角/字阶/墨色玻璃胶囊，GPUI/Argus 几何基线）；组件层只用 nsh 原生 View/Text/Scroll/Canvas 与 `nsh/base`（零第三方 UI 库，2026-12-15 已移除 `nsh-miuix`，见 `docs/21` §13）；系统集成走 nsh 0.11 原生 API（`singleInstance`、`GlobalShortcut`、`Application.launchAtLogin`、`Tray`、`updater`）；`window.backdrop = "window"` 走 DWM Mica、`titleBar.controls = "app"` + `windowControl` 自绘 46×32 窗口钮、字号走 `setFontScale`、长列表走 `List` 虚拟化；数据目录/主密码/设备标识与其它壳共用。
- 当前状态源：`docs/21_nsh-desktop-plan.md`（§8 验证记录、§9 功能/流程对标与缺口、§13 去 miuix 记录、§14–§35 历轮记录）、`docs/47_nsh-r77-e2e-2026-12-24.md`（第 77 轮）、`docs/62_nsh-r78-e2e-2026-12-25.md`（第 78 轮）、`docs/66_nsh-r79-e2e-2026-12-26.md`（第 79 轮）与 `docs/67_nsh-r80-e2e-2026-12-26.md`（第 80 轮三阶段交付）。
  版本真值仍只取 `apps/desktop-tauri/package.json`，用 `node apps/desktop-nsh/scripts/sync-version.mjs` 同步。

## 版本发布与更新流程（改版本号时自动执行）

用户说「改版本号 / 升版本 / bump 到 X.Y.Z / 发版」时，按下列顺序**完整执行**，不是只改数字。流程权威文档 `docs/08_发布与更新流程.md`（优化蓝本 = qraft 的发布流程），签名矩阵见 `docs/adr/0004-release-engineering.md`。

- **版本单一来源**：只在 `apps/desktop-tauri/package.json#version` 维护真值，其余五处 + 三个 `Cargo.lock` 一律由 `scripts/bump-version.mjs` 写入，**不要手改**；前端版本靠 `vite.config.ts` 构建期注入的 `__APP_VERSION__`（关于页等不得硬编码版本号）。
- **发版六步**：
  1. `pnpm bump X.Y.Z`（同步 `tauri.conf.json` / 桌面壳 `Cargo.toml [package]` / GPUI 壳 `Cargo.toml [package]` / 根 `Cargo.toml [workspace.package]` / `pubspec.yaml`（`+build` 自增）/ 三个 lock），确认输出 `VERSION_SYNC_OK`；
  2. 提炼变更：`git log v<上一 tag>..HEAD --oneline`，按功能合并同类提交，忽略 docs/chore/style 噪声；
  3. **两份更新日志同一次提交写完**：`CHANGELOG.md`（`[Unreleased]` 段改为 `## [X.Y.Z] - YYYY-MM-DD`）+ `crates/orbit-core/src/models/changelog/data.rs`（`ALL_VERSIONS` 头部插入同版本条目，桌面/移动关于页自动同源；壳层不再维护日志常量）。只写一处 → 应用内关于页永久缺版本（qraft 0.2.7 的历史事故）；
  4. 本地跑通 CI 等价检查：`pnpm typecheck` / `pnpm test` / `pnpm e2e` / `pnpm lint:rust` / 内存门禁（`perf-metrics/audit-unbounded.mjs --gate` + `growth-curve.mjs --gate`）（`src/test/release-consistency.test.ts` 会把「版本与日志漂移」直接判红）；
  5. **不主动提交**：保持工作区交用户确认；提交用 `chore(release): 版本 X.Y.Z`；
  6. 打 tag `vX.Y.Z` 并推送（`git push origin main --tags`）—— **tag 名必须等于清单版本**（`release.yml` 的 audit job 强校验），推送即公开 Release。
  - **tag 漂移重定（白名单外动作，谨慎）**：若远端已存在同名 `vX.Y.Z` 却指向别的提交（常见根因：并行会话版本漂移，旧会话已先推过 tag），`git push --tags` 会被远端拒收。正确顺序：① `git push origin :refs/tags/vX.Y.Z` 删远端旧 tag → ② `git tag -f vX.Y.Z <commit>` 移动本地 tag 到正确提交 → ③ `git push origin refs/tags/vX.Y.Z` 重推。删/移远端 tag 属公开动作，先确认无下游依赖（如已发布的 GitHub Release）再执行。
- **发布流水线口径**（`.github/workflows/release.yml`）：tag 触发全链路；`workflow_dispatch` 的 `dry_run` 默认 true（只构建不发布，发版前先预演一次）。`latest.json` 由 `publish-updater-manifest` **单点合成**（矩阵并发读改写会撞 PATCH 竞态，故 `includeUpdaterJson` 恒 false）；`createUpdaterArtifacts: true` 下缺 `Secrets.TAURI_SIGNING_PRIVATE_KEY` 会直接失败（刻意保护），audit job 会提前给出配置指引。
- **应用内更新**：手动检查（设置 → 关于与更新），**不做自动轮询**（本地优先，更新时机归用户）；endpoint 取 GitHub Releases 的 `latest.json`。改动更新链路（endpoint / pubkey / 清单平台键 / 安装方式）必须同步本文件与 `docs/08`。
- **密钥轮换**：换 updater 密钥会让**已安装旧版本拒绝升级**（`pubkey` 变更），须先发一版带新公钥的常规更新再轮换；私钥丢失等价于全部用户重装。
- **已发布日志条目纠偏（用户显式要求，非发版动作）**：用户点名「按当前代码重写 X.Y.Z 更新日志」时，只改 `data.rs` 该版本的 `summary` / `changes`，`version` / `date` 与 `CHANGELOG.md` 归档段都不动，纠偏说明及发版后逐批明细留 `[Unreleased]`；**不算版本漂移、不走上面六步**，细则见 `docs/08` §3.2。**例外之上**：用户点名「发布日期就是今天」时，改期优先于上述「date 不动」——`data.rs` 的 `date`、`CHANGELOG.md` 的 `## [X.Y.Z] - YYYY-MM-DD` 标题、两份壳层 mock 占位日期与移动端日志页断言一并改，`[Unreleased]` 清空并把内容并入该版本归档段，版本号仍不动（2026-11-15 的 0.1.0 即按此执行）。

## Rust 约定（orbit-core / orbit-flutter）

- API 按域分文件 `api/<domain>_api.rs`，文件头 `//!` 模块文档写口径（日界/软删/同步白名单等约束）；公开函数带 `///` 文档注释说明隐藏约束。
- 只读聚合（统计、备份探针）不 emit 事件、不进同步白名单；写路径完成必须 emit db-change（前端缓存失效链依赖它）。
- streak/分档/色阶类可纯函数化的逻辑抽纯函数 + `#[cfg(test)]` 单测注入固定输入（如 `compute_streak`）。
- 错误走 `CoreResult<T>` / `String`（桥层 map_err 透传给前端可读形式）；测试内 unwrap 放宽。
- 时间运算在本地时区整数域做（day index = `num_days_from_ce() - 719_163`）；**不要**用 ordinal0+year*366 拼接（跨年边界不单调，曾致 366 格错位）。
- 单元测试写对应 crate 内 `#[cfg(test)] mod tests` + 纯函数独立 `mod xxx_fn_tests`；内存库 `sqlite::memory:` + `migrate!` 建 fixture。
- FRB：改桥接 API 后必须跑 codegen + `cargo fmt --all` 再提交（CI 门禁校验生成物一致性；直接 `pnpm frb` 一次跑完 codegen + 生成物格式化 + 差异自检）；codegen 会顺带同步 rust 源注释到 dart 产物。
- FRB 生成物不只看 `pub` 函数面：`api/<domain>.rs` 里**增删/改名任何函数（含私有 fn）**都会改写 dart 产物首行那句「ignored because they are not marked as `pub`」注释清单，漏重生成即门禁红（F24 删桥层私有 `now_ms` 未重生成踩坑）。判据：跑完 codegen 后 `git diff apps/mobile-flutter/lib/src/rust crates/orbit-flutter/src/frb_generated.rs` 必须为空；收尾**只 add 生成物路径**——`cargo fmt --all` 会顺带重排 orbit-core 若干既有非 rustfmt-clean 文件（噪音 diff，不属于本批改动）。

## 桌面前端约定

**React 与组件**

- React 19 函数组件 + hooks；import 类型用 inline `type` 修饰符；路径别名 `@/*`。
- 非显然设计决策写中文块注释在文件/函数头部（仓库既有惯例）；不写历史残留注释、不引用 TODO 阶段号。
- 视觉复刻蓝本是 wait-home（docs/04 像素级规格）：布局尺寸/间距/字阶/色值/交互时序原样保留，不做"顺手优化"；仅 docs/04 §7 列出的不一致点允许偏离。新视图组件先读对应 04/05 章节。

**状态与数据**

- 服务端状态一律 React Query；queryKey 见架构边界节；`staleTime` 2min + `placeholderData: (prev) => prev` 防切 key 闪骨架。
- 桌面写路径可先 patch 缓存提前 paint（`lib/query-patch.ts`，**只改已存在行字段，不增删不重排**），但 db-change 失效链仍是真值收敛者，不得以 `setQueryData`/`select` 替代；重复任务完成等**派生新行**的场景禁止在 TS 复刻引擎规则（沿革：桌面 `db-change` 转发器每次改主密码多一条，`spawn` 出的常驻任务须由进程级 `AtomicBool`/`Once` once-guard 保护，审计脚本看不见任务泄漏）。
- localStorage 键全集（04 §七）：`todo_view_mode`、`todo_sidebar_ungrouped_after`、`color_palette`、`custom_palette_accent`、`theme_mode`、`font_family/font_size_level/font_weight_level`；新键遵循同风格命名。

**样式与 UI**

- Tailwind v4 CSS-first：语义 token 全在 `src/index.css`（OKLCH 主题变量），className 合并用 `cn()`；图标 lucide-react。
- **先取 `components/ui/` 原语，缺件自造并沉淀**：新增 UI 一律先找现有 shadcn 原语（`Button`/`Input`/`Select`/`Popover`/`NumberInput`…），**没有等价物的自绘一个与 shadcn New York 语言一致的组件放进 `components/ui/`**——吃 `index.css` 语义 token（`border-input`/`ring-ring`/`bg-accent`…）、`cn()` 合并、`data-slot` 标记，可纯函数化的逻辑抽出来 + 同目录 `.test.ts`；业务/页面层禁止裸写一次性样式或系统原生控件外观（原生 number spinner、原生 `select`/`date` 面板、手搓 `bg-popover` 灰白弹层——2026-10-22 每日容量踩坑）。
- 双强调色：`TODO_ACCENT` 等常量上收 `features/todo/shared/constants.ts`（硬编码不走 cfg 动态读取——04 §5.1 决策）；优先级六档色 `PRIORITY_COLOR`、状态色 `STATUS_COLOR` 同文件单口径。
- 共享纯函数（排序/分档/日期/位置）放 `features/todo/shared/` + 同目录 `.test.ts` 共置。
- 满高预览区不嵌 Radix ScrollArea（viewport 的 table 包裹打断高度链——qraft 同款坑），用 `div.min-h-0 flex-1 overflow-auto`。
- PopoverContent 内禁嵌自带 Popover 控件（Radix 焦点陷阱），两段式避嵌套。
- **右键菜单里的操作确认一律「菜单内联」，不得先收菜单再弹外部小窗**：项目右键的「归档项目 / 删除项目」点击后菜单保持展开（`DropdownMenuItem.onSelect` 里 `event.preventDefault()`，用 `ContextMenuBase.onOpenChange` 复位内联态），在原菜单位置展开确认区（说明 + 取消/确认）。两条硬理由：①先收菜单再弹小窗，视觉上菜单「缩回去一下」再冒出第二个弹层，锚点漂移；②Radix 菜单 `modal` 关闭会把焦点还给右键哨兵，同一次交互里新开的 Popover 会被判 focusOutside 立即自关（现象＝「点了没反应」，2026-10-29 归档踩坑）。语气口径：归档/恢复用主题色（可逆操作），删除用红色；项目下有未完成任务时删除确认区只告知「无法删除」不给确认钮。行内图标直接触发的确认（筛选器删除、已归档行恢复）仍走 `ConfirmPopover` 原语。

**测试**

- Vitest（jsdom）：纯函数测试为主，UI 状态逻辑抽 hook/纯函数测；测试与源文件共置 `*.test.ts`。
- 浏览器目检：`pnpm dev`（或 vite --port 5273）+ `window.__orbitMock` 直改内存库 + `emitDbChange()` 触发刷新（绕 IPC 链）；几何断言用 `page.evaluate` 读 getBoundingClientRect 对齐（IAB 里 Playwright click 常超时，改 evaluate 直点；hover 需 cua.move 真实移动触发合成事件）。
- e2e 冒烟（根 `e2e/smoke.spec.ts`）跑 mock IPC 纯浏览器环境；改 IPC 契约必须同步 `src/test/ipc-mock.ts`。

## 移动端参考约定（Flutter，只读参考）

> 自 2026-12-21 起 `apps/mobile-flutter` 仅作只读参考（不新增功能、不修复缺陷、不跟进发布）；当前活跃移动壳为 `apps/mobile-cmp`。以下条款仅用于查阅/对照，新增移动端实现以 `apps/mobile-cmp` 口径为准。

- 路由 `core/routing/app_router.dart`（栈式导航）；页面结构 = OrbitPageHeader（Stack 顶部，**OS4 液态玻璃页头**，`shared/widgets/shadcn/orbit_page_header.dart`）+ 整页 ListView 滚动（**必须整页滚动，不要 Column+Expanded 固定高度**——曾致内容溢出）。页头几何（56dp 单行 + 状态栏避让 + `titleWidget` 槽 + 进度线）**逐像素保留**，只换表面材质（见下条 OS4 玻璃）。
- Riverpod：Provider 按 `modules/todo/providers/`；`FutureProvider.family` 家族化参数缓存（如 statsProvider(year)）；db-change 后 `invalidateBusinessCaches` 统一失效。
- 主题 token 全在 `core/theme/`：`AppColors.ofContext(context)` 取语义色（分层表面 `background`/`surface`/`surfaceSecondary`/`surfaceElevated` + `outline` 描边 + 三级文字）、`AppDimens` 间距（刻度 `spaceN` + 语义 `pageInline`/`cardPadding`/`cardGap`/`sectionGap`/`rowInline`/`rowVertical`）、`AppShapes` 圆角（`xs`/`small`/`medium`/`large`/`xl`＝6/10/14/20/28，特殊值 `AppShapes.of(n)`）、`AppElevation` 阴影（`e1`~`e4`）、`OrbitAccents.todoAccent/themeAccent` 双强调色——**不写裸魔法值**。
- **设计系统 v3（2026-09-21）视觉语言 + 双主题装配（2026-11-01 收口）**：对比靠 **1px 描边 + 表面分层**，阴影只留给浮层；玻璃三件套已删（`AppDimens` 的 4 个模糊 token 一并移除），OS4 玻璃由 flutter_miuix 提供。`MaterialApp.router` + builder 内 **Material 主题（`app_theme.dart`，服务 Scaffold/弹层/输入基建）+ Miuix 主题（`miuix_theme.dart` 的 `OrbitMiuixTheme`）** 双主题并存，两者从同一份 `core/theme` token 派生；`ShadcnLayer` / `core/theme/shadcn_theme.dart` 已随组件面全量 Miuix 化删除，**不要再引入 shadcn 组件**（`shadcn_flutter` 仅剩 LucideIcons 图标常量，见 `icon_map.dart`）。保留 v2 的分层白卡思想与 8pt 网格。
- **新组件优先 flutter_miuix，缺了自绘同风格件沉淀原语层**：新增 UI 一律先取 flutter_miuix 的 HyperOS 组件（`Miuix*`，squircle/弹簧/OS4 玻璃）并优先经原语层暴露；shadcn_flutter 已退为图标字体源，**禁止新增 `sh.*` 组件用法**；库内没有等价物的（看板、热力图、带农历/休班语义的月历等），**自绘一个与既有语言一致的组件，并沉淀进 `lib/shared/widgets/shadcn/`**——文件名 `orbit_*.dart`、吃 `core/theme` token、不写裸魔法值；页面只允许依赖该原语层与 miuix 基础组件，禁止在页面里裸写一次性样式。迁移时高频符号保留原名（`WaitToast`/`SectionCard`/`SelectItem` 等，避免数百处无谓 diff），新组件一律 `Orbit*` 命名。
- **原语层的承载 = flutter_miuix（2026-10-31 起）**：卡片 `OrbitCard`→`MiuixCard`（squircle 超椭圆）、勾选框 `OrbitCheckbox`→`MiuixCheckbox`（圆形描画对勾，**完成态仍取弱化灰**、优先级圆环本层自绘）、加载态 `OrbitSpinner`→`MiuixInfiniteProgressIndicator`；按钮/图标钮/开关/进度条/筛选标签/分割线一律走 `OrbitButton`/`OrbitIconButton`/`OrbitSwitch`/`OrbitProgressBar`/`OrbitFilterChip`/`OrbitDivider`（**页面层禁止再裸用 Material `FilledButton`/`IconButton`/`Switch`/`LinearProgressIndicator`/`Divider`/`ChoiceChip`**，`flutter analyze` 不拦但口径已定）。`OrbitIconButton` 保留 `tooltip`/`visualDensity`/`constraints`/`padding`/`iconSize` 兼容参数——`tooltip` 内部仍是 Material `Tooltip`（64 条 `find.byTooltip` 断言依赖），不要换成 `MiuixTooltip`。
- **OS4 玻璃（`MiuixGlass*`）接线约束**：①玻璃消费方（页头/底栏/浮层）**必须**在 `MiuixLayerBackdropCapture` 捕获树**之外**且为兄弟节点，否则自采样（栏体把自己拍进背景、越糊越实）；壳的接线见 `home_shell.dart`（捕获树只包页面内容，`OrbitGlassScope` 向下暴露同一 backdrop）。②没有采样器时页头自动回落实时 `BackdropFilter`，底栏回落实色，**不会黑屏**。③`MiuixGlassNavigationBar` 自身**不吃** `viewPadding.bottom`，底栏必须自己补手势区让位（`orbit_bottom_nav.dart`）。④OS4 shader 在 `packages/flutter_miuix/shaders/`，构建后会进 APK；`MiuixGlassRendering.loadError` 可查降级原因。组件映射与取舍全表见 `docs/16`。**悬浮主钮 `OrbitFab` 也走玻璃档**（2026-11-05）：壳层全局 FAB 传 `glass: true` + `backdrop: OrbitGlassScope.maybeOf(fabContext)`，材质与悬浮底栏同档（`MiuixGlassMaterials.puredThinGlass` + 999 圆角＝正圆、`shading: false`），图标转主题色（玻璃卡面上白字会糊掉）；无采样器时**回落实心强调色底白字**（不是黑屏也不是灰白板）。FAB 是 `Scaffold` 的兄弟层、在捕获树之外，可直接消费壳层同一 backdrop；点击/长按由外层 `MiuixPressable` + `GestureDetector(onLongPress)` 承担（玻璃面板本身不吃手势）。
- **根级推入页玻璃壳**（2026-11-05）：`app_router.dart` 的 `pageSlideFromRight` 默认用 `OrbitGlassPage` 包住页面，自建 `MiuixLayerBackdropCapture` 并向下暴露 `OrbitGlassScope`——通知历史/备份/诊断等 `/settings/*` 与任务详情这类根级路由与 HomeShell 是兄弟，不包会取不到采样器、锚定弹层只能退实色白卡。页签栈内的入栈页已在 HomeShell 捕获树里，显式传 `glassPage: false`，避免嵌套采样；页面若自己已包 `OrbitGlassPage`（外观页）也传 false。
- **动效口径参考微软 To-Do 移动端**（勾选确认、完成划线、行入场、拖拽抬起、抽屉轻快入场、触感反馈）；动效参数统一收口 `core/theme/app_motion.dart`（时长/曲线/缩放档；视图内禁裸 `Duration(...)` 与裸 `Curves.*`），清单与有意边界见 docs/05 §九。视觉蓝本仍是 wait-home——该章只加"动作过程"，不改任何像素规格。
- **拖拽浮层（`proxyDecorator`）统一口径**：`Transform.scale(1 + (dragLiftScale-1) * elevated)` + `Material(elevation: 6 * elevated, medium 圆角, Clip.antiAlias, color: lerp(transparent → surface, elevated))` + 起止 `HapticFeedback.selectionClick()`。底面必须随抬起渐变为实色 surface——扁平行本身透明，常驻透明会透出页面底色变成灰块（2026-09-26 清单项目行与功能模块行两次实测）；`elevated` 取 `AppMotion.standard.transform(Tween(0→1).evaluate(animation))`。
- 日历今天/选中强调色统一取 `OrbitAccents.themeAccent`（#4E8CFF，与桌面端日历 `--primary`＝themeAccent 体系同源）：`modules/todo/calendar_screen.dart`（月历今日实心块与选中描边、右栏选中日高亮底、今日文字与「今天」徽标）和 `year_overview_page.dart`（迷你历今日实心格/周末数字/当前月标题）。主题由 token 派生（`miuix_theme.dart` 的 `primary`/`secondary` 分别取 themeAccent/todoAccent），组件仍建议显式取 `OrbitAccents.themeAccent` 以绑定语义。
- 图表：统计页条形/环形占比由页面用 Row/Card 自绘（`pubspec.yaml` 无 `fl_chart` 依赖，不引图表库）；热力图由 `shared/widgets/shadcn/orbit_heatmap.dart` 用 token 色阶自组 7 行 × 53 列年历网格——色阶取 `OrbitAccents.todoAccent` 的 22/45/68/90% 四档。
- 布局对齐坑：行标签/占位格与实际格必须同 padding 规则（末行不加尾距，否则固定高 Column 溢出 3px）；`Text.rich` 在 widget 测试 `find.text` 不可见——标题行用 Row + 独立 Text。
- 测试：`MockOrbitBridge` 注入 `orbitBridgeProvider.overrideWithValue` 冒烟渲染；纯 Dart test 直接调 bridge 排除 UI 层（widget 卡死超时先分离归因）。
- toast 用 `WaitToast`（`shared/widgets/shadcn/orbit_toast.dart`，底层 = miuix `MiuixSnackbarHost` 队列 + squircle 毛玻璃卡面，支持 action 钮与横滑关闭；宿主 `OrbitToastHost` 挂在根装配 `app.dart` 的 Stack 里）；空态用 `EmptyState`（`shared/widgets/shadcn/orbit_empty_state.dart`，让出页头后剩余视口垂直居中）。**测试壳必须与生产根装配同构**——统一用 `test/support/orbit_test_app.dart` 的 `orbitTestApp` / `orbitTestAppRouter`（含 `OrbitToastHost`；toast 相关用例收尾用 `drainToastTimers`）；miuix 队列按宿主挂载实例隔离，不要在用例间共享。
- **弹层体系现状（2026-11-01 复核）**：底部抽屉一律 `showModalBottomSheet(useRootNavigator: true)` + `OrbitSheetScaffold`（2026-09-21 从 shadcn `SheetConfiguration` 回退，见 `orbit_sheets.dart` 头注释）；抽屉在根 Navigator Overlay 之内，内容里的 Material `Tooltip` / `showModalBottomSheet` / `showDialog` 均正常可用。旧「shadcn 弹层三坑」（`DrawerOverlay` / `showOverlay` / `sh.closeOverlay`）已随 shadcn 弹层退场作废，**不要再按旧文档挂 `DrawerOverlay`**。
- **测试收尾推掉 toast 计时器**：`WaitToast` 的停留时长交给 shadcn 库内 `Timer`（`showDuration` 非空，底层 `ToastEntry.showDuration = null` 的「常驻」公开入口传不进去，故「不自动收」用 `WaitToast.holdForever` 代理），该 Timer 在条目 dispose 时不取消——用例若在它触发前结束会命中 flutter_test 的「A Timer is still pending」，收尾调 `drainToastTimers(tester)`（`test/support/orbit_test_app.dart`，常驻档传 `holdForever: true`）。
- **品牌图与启动屏同源**：移动端启动器图标（`mipmap-*/ic_launcher.png`）、原生启动屏图（`mipmap-xxxhdpi/launch_image.png`）、Flutter 等待画面资产（`assets/app_icon.png`）三处均出自 `scripts/generate_icons.py`，与桌面端**同一枚图标**——换版一次产出全平台，不手改单端位图；启动屏与 `BootGate` booting 态同口径：白底 + 居中品牌图（`AppDimens.splashLogoSize`），亮暗主题共用白底（`launch_bg` 双 values 同值）；API 31+ 还须在 `values-v31`/`values-night-v31` 显式 `windowSplashScreenBackground` 锁白（night 限定符优先于 version，两份缺一即深色下变黑），并显式 `windowSplashScreenAnimatedIcon`＝自适应前景层 + `windowSplashScreenIconBackgroundColor`＝`@color/ic_launcher_background`；启动器图标**必须走自适应分层图标**（`mipmap-anydpi-v26`，背景层 `@color/ic_launcher_background` **白色底板** + `ic_launcher_foreground` 前景层，Manifest 带 `roundIcon`，脚本产出）——**背景层必须不透明**（`#FFFFFFFF`，亮暗双 values 同值）：透明底会被部分 ROM 的系统页与启动器合成到黑底（2026-11-16「图标背景是黑的」），代价是白圆角方块——用户口径「宁要白底不要黑底」；桌面图标、启动屏图、`assets/app_icon.png` 仍透明底，三者不要混为一谈；图标像素一律按 **2x 规格**给（如 48dp 图标给 96px、108dp 画布给 216px）——Android 按目录 bucket 换算 dp 后自行缩放，给足像素只赚清晰度，而启动器与系统/OEM 启动画面都会放大绘制，1x 像素会被放糊。
- **单选类交互统一用页头菜单同源玻璃浮层**（2026-11-03 起，取代旧「一律底部抽屉」口径）：单选「从一组值里挑一个」一律走 `shared/widgets/shadcn/orbit_select_popup.dart` 的 `showOrbitSelectPopup`（兼容名 `showSelectBottomSheet` 保留并直接转发，21 处存量调用点零改动；底部表单/弹层 6 处已迁 `showOrbitSelectMenu`，宿主补 `PopScope` 兜底返回键）——行渲染复用页头 ⋮ 菜单的 `MiuixGlassPopupItem`（24 图标位 / 44 最小行高 / 选中转强调色并在行尾打勾），卡面走库内 `MiuixGlassPanel`（`puredThinGlass` + blur 32，与 ⋮ 菜单同档；无采样器退实色白卡，不叠实时模糊）；**贴触发行下沿弹出**（承载 = 库内 `MiuixGlassDropdownPopup`，落位/翻转/进场形变都由库内 dropdown motion 承担；点选先播逆形变、完成后再消费库内的 `LocalHistoryEntry` 并 pop；回调里 push 新页时只摘弹层路由），不铺遮罩、点面板外即关、不画标题行（`title` 仅读屏语义），**不再从底部升起玻璃抽屉**；选项带色点/图标/副标题时走同一 API（`SelectItem` 的 `colorDot`/`icon`/`hint`）。**不用** `PopupMenuButton` / `DropdownButton` / `AlertDialog` 列表做选择（`AlertDialog` 已清零，见下条）。**需要 Overlay 直挂（底部输入面板的工具栏按钮，键盘/焦点全程不落）或连选常驻时走 `orbit_menu_popup.dart` 的 `showOrbitMenuPopup`**（2026-11-05：传触发按钮的 `MiuixGlassPopupAnchor` + `anchorContent` 即**与底栏「更多」完全同款**的 `MiuixGlassTransformPopup` 形变；只给矩形则退 dropdown 形变。不新建路由、不抢焦点；`closeOnTap: false` 连选、`groupsBuilder` 每次重建重取勾选态；快速添加五档已接入）；两个入口共用 `OrbitMenuPopupBody`（卡面/行/方向判定/动效单点）。多选（标签 / 云端文件）与色板仍走底部抽屉——勾选清单不是下拉选择，不与单选混用。页面内的二级面板仍可用 Material `showModalBottomSheet`，但其形状/动效常量必须从 `shared/widgets/shadcn/orbit_actions_sheet.dart` 取（`bottomSheetTopShape` / `bottomSheetMotion`），保证与共享弹层族同口径。**例外（2026-09-23）：页头的「当前列表操作」入口走顶部下拉面板**——`shared/widgets/shadcn/orbit_dropdown_panel.dart` 的 `OrbitDropdownPanelView`（只出行；卡面/动效由 `orbit_menu_popup.dart` 的 `OrbitMenuPopupBody` 或 `OrbitGlassMenu` 承担，原手搓 `OrbitFloatCard` / `orbitFloatCardLayout` / `OrbitOverlayCard` 已于 2026-11-05 删除）：锚在触发钮下方、条目成组带分隔线、**带子项的条目就地展开**（展开期间其余条目置灰且不可选，点它们只收起子菜单）、点面板外关闭（不铺遮罩，列表照旧可读）。它承载「对这个列表做什么」（编辑项目 / 视图 / 隐藏已完成 / 筛选 / 排序 / 批量选择），**单选集（视图档 / 排序档 / 看板分组）在面板内就地展开、不再二次弹层**；只有表单类入口（筛选）仍开底部抽屉。理由：免遮罩可见上下文，且「就地展开子项」的层级感是抽屉表达不出来的（参考竞品列表页版式）。
- **档位选择例外（2026-11-04，细化上条「单选类交互」口径）**：上条 `showOrbitSelectPopup` 只管「点开临时挑一个」；**设置/配置页里当前值要常驻行内的档位选择**一律走 `shared/widgets/shadcn/orbit_dropdown_preference.dart` 的 `OrbitDropdownPreference<T>`（与移动端「外观」页 `/settings/appearance` 四行逐像素同款：标题在左 + 尾随当前值 + `MiuixDropdownArrowEndAction` 上下双箭头，点行就地展开玻璃卡并播逆形变、当前档转主题色并打勾）。判据一句话：**点开前就得看见当前档 → 下拉偏好行；只为临时挑一个 → 锚定玻璃浮层**。**承载 = `showOrbitMenuPopup` 的 `transformAnchor` + `anchorContentBuilder`**（`MiuixGlassTransformPopup` 形变：卡片从本行轮廓长出、关闭播逆形变、退场完成才移除条目；材质继承锚点表面）。**整行宽触发件不要传 `simplified: true`**（展开期只剩空白玻璃条收缩，观感断裂；页头「今天 ▾」触发件窄才传 true），副本必须复用同一个 `MiuixBasicComponent`（否则形变期文字跳位）。**不要**退回 `MiuixGlassDropdownPopup`（实色白卡观感 + 退场整卡模糊）。参考的是 Flutter 移动端 `appearance_page.dart`，不是 Tauri 桌面设置。约束：`current` 必须命中 `items`（存量非档位值补一项「当前」，否则尾随值与对勾双双落空）、禁用态走 `enabled: false`；**按压灰底撑满整卡**（2026-11-04）：外层 `OrbitCard` 传 `padding: EdgeInsets.only(bottom: 16)`（零水平内边距）、行自带 16 水平 `insideMargin`、其余表单字段分组补回 16，行外总开关要作为 `startAction` 并入同一偏好行（否则灰底只盖开关右侧那段），表单列 `crossAxisAlignment: stretch` 保证行拿到整卡宽；几何回归见 `test/sync_settings_page_test.dart`。与旧 `OrbitDropdownTile`（自绘玻璃锚定下拉行）分工明确，设置项不要用它。已接入外观页四行、设置/备份/诊断/模板/通知历史/筛选等设置项；新增设置项直接复用该组件。回归用 `test/support/orbit_test_app.dart` 的 `dropdownPreferencePopupRows()` / `selectedDropdownPreferenceLabels()`（选中态读 `MiuixGlassPopupItem.selected`，不按图标数断言）。**表单里的所有条件行统一同款行样式**：不得混排「下拉偏好行」与手搓的「`标签：值` + `chevronRight`」值行（同屏两套行语言观感割裂）。**取值是三档离散（不限/仅有/仅无）→ 直接用 `OrbitDropdownPreference<T>`**（它就是单选，点行就地展开玻璃菜单，无需另开抽屉）；**取值是多选集合（项目/标签这类勾选多个再确认）→ 只复用行外观、交互仍归多选抽屉**：用 `MiuixBasicComponent` + `MiuixDropdownArrowEndAction`（双箭头）+ 尾随 `MiuixText` 自绘一行（筛选器页的 `_FilterMultiRow`），**不要**把多选硬套进单选原语（会退化成单选、功能倒退）。判据一句话：**同一表单里每一行的「标题 + 尾随值 + 上下双箭头」必须一致**，只有「点开后是单选玻璃菜单还是多选抽屉」按数据形态区分。**行尾动作规则（2026-11-05）**：无值 → 上下双箭头；**有值且该维度可清除（日期/多选这类）→ X 顶替箭头位置，不并排、不占两格**——用户改完立刻能在原位清空，不必再瞄一个额外的叉号（筛选器日期行曾把 X 与 `chevronRight` 并排，被反馈「X 应该把右向图标覆盖」）。实现上统一走筛选器页的 `_FilterConditionRow`（`MiuixBasicComponent` + 可选 `onClear`：非空出 X、为空出双箭头），日期行与项目/标签行都复用它。回归见 `test/saved_filters_screen_test.dart` 的「五行统一为下拉偏好行样式」（断言 `MiuixDropdownArrowEndAction` 数量 = 行数，防止残留右箭头）。
- **确认类交互（尤其删除）统一走 `showConfirmBottomSheet`（兼容名，浮起卡片形态见下条）**：删除 / 清空 / 恢复 / 覆盖导入 / 断开云同步 / 关闭加密等一切「二次确认」一律走 `showConfirmBottomSheet`（`shared/widgets/shadcn/orbit_confirm_sheet.dart`，返回 `Future<bool>`）——`title` + `message`（长预览体走 `content`）+ `confirmLabel`，破坏性操作 `destructive: true`（**浅灰实心底 + 红字，不铺红底**，2026-11-06 收口：红底白字比左侧「取消」还抢眼、被读成默认推荐；底色与取消同档 `surfaceSecondary`，危险语义只走字色），返回 `bool`（确认 `true`；取消 / 点遮罩 / 下滑一律 `false`），纯告知场景传 `cancelLabel: null` 只留一个按钮；按钮行 = 取消 `OrbitButton.outline` + 确认 `OrbitButton.primary`（原语层，圆角取默认的项目统一档 `AppShapes.medium`＝14，不为弹层单设档）。**确认不再用 `AlertDialog`**（2026-09-20 全量迁移：回收站彻底删除/清空、任务单条与批量删除、项目删除与删除保护提示、筛选器/模板/标签删除、子任务/评论/附件删除、冲突恢复/清空、备份恢复/版本不一致/删除、通知历史清空、关闭加密与清除主密码、明文导出与 CSV 导入确认、断开云同步与清同步密码缓存）——`AlertDialog` 已清零（2026-09-24：最后 6 处密码输入迁入 `orbit_password_sheet.dart` 共享抽屉；普通文本输入如新建项目/新建编辑标签/模板/筛选器走输入型底部抽屉，骨架见 `orbit_sheet_scaffold.dart`）；仅剩附件图片预览用透明 `Dialog`（非选择/确认/输入，不算违规）；理由与选择类同源：抽屉落在拇指区、破坏性按钮有整行触控面积、点遮罩或下滑等同「取消」，不会误触发删除。
- **确认弹层形态（2026-11-04 对齐 miuix 对话框参考，取代上方「弹层体系现状」里的一律贴边抽屉口径）**：`showConfirmBottomSheet` 不再是贴边全宽、带拖拽手柄/左对齐标题的抽屉，而是底部锚定的**浮起圆角卡片**——左/右/下各 16 留白（底边不贴屏幕、四角圆角完整可见）、四角 `AppShapes.xl`＝28、标题与 `message` 居中、无手柄、遮罩 0.32；`content` 与按钮行水平内边距 24，按钮圆角一律走 `OrbitButton` 默认的 `AppShapes.medium`（14，与卡片/输入框同档，docs/05 口径），**不要新增圆角覆写参数、不要传 `pill` 做胶囊**。承载仍是 `showModalBottomSheet(useRootNavigator: true)`（下滑关闭与 `Future<bool>` 语义、25 处调用点不变），但 `backgroundColor` 必须透明、卡片形状由 `Container` 自绘（`confirmDialogCardKey`），并补就近 `Material(type: transparency)` 兜底 `ListTile`/`InkWell` 水波纹。**2026-11-04 起该浮起卡片形态推广到全部底部弹层**（输入型、选择型、玻璃弹层、任务主表单），不再是确认弹层专属；差异只剩确认弹层的内容/按钮行水平内边距 24。形态/圆角/底部留白回归见 `test/orbit_sheets_test.dart`、`test/sheet_spacing_test.dart`。
- **输入型底部弹层间距与承载（2026-11-04 全量收口）**：所有含文本输入 / 表单字段的底部抽屉（密码、新建编辑标签、模板、项目、筛选器、任务表单、描述编辑、重复规则、每日容量、自定义取色/时长、详情标签编辑等）一律遵守：① 承载 `showModalBottomSheet(useRootNavigator: true, isScrollControlled: true)` + `backgroundColor: Colors.transparent` + `shape: bottomSheetTopShape` + `sheetAnimationStyle: bottomSheetMotion`（形状/动效常量的唯一来源是 `orbit_sheets.dart`，页面级调用点不得漏传动效；遮罩 0.32 与承载底色由 `app_theme.dart` 的 `bottomSheetTheme` 统一，`clipBehavior` 必须 `Clip.none`，否则卡片顶角被裁）——**卡片由骨架自绘浮起圆角卡片**：左/右/下各 `space16` 留白、四角 `AppShapes.xl`=28、`popup` 底色、`Material(type: transparency)` 兜水波纹，不用骨架的自绘面板一律显式套 `OrbitFloatingSheetCard`，玻璃弹层套 `OrbitGlassSheet` 并给内部骨架传 `floatingCard: false` 防双层卡面；② 内容用 `OrbitSheetScaffold`，内边距统一交骨架 `contentPadding: EdgeInsets.fromLTRB(AppDimens.space16, 0, AppDimens.space16, AppDimens.space16)`，页面不再自写 `Padding` / `ListView.padding`；③ 骨架几何：标题 `16/16/16/8`（16sp/w600）、手柄 40×4 上距 8、按钮行 `16/16/16/20` + 双钮间隙 12、按钮高 `AppDimens.touchTarget`=48 / 圆角 `AppShapes.medium`=14；④ **字段 / 选择行 / 分区之间的纵向间距一律 `AppDimens.space12`**，`space16` 只用于分区之间，禁写 8/20/24 等其它值与裸数字（`SizedBox(height: ...)`）；⑤ 离散色板一律走 `shared/widgets/shadcn/orbit_color_swatches.dart` 的 `OrbitColorSwatches`（36 色点 / `space6` 补到 48 热区 / `space12` 间距），页面不手写 `Wrap` + 圆形 `Container`。
  - **例外（不适用上条）**：确认弹层 `showConfirmBottomSheet` 的外层自绘卡片保留（内容与按钮行水平内边距 24、无手柄、标题居中），内部骨架传 `floatingCard: false` 防双层；单选玻璃浮层 `showOrbitSelectPopup` 与页头下拉面板不走底部抽屉；即点即关的选择型抽屉无尾栏；选择 / 清单 / 向导型弹层（周回顾、规划今天预览、日期选择器、多选清单）无文本输入，保留既有自绘骨架与紧凑节奏；chip / 星期 / 色点等**控件内部紧凑网格**的 8/4 间距由原语自管，不算字段间距；任务主表单的玻璃 snap 面板保留其复刻几何（docs/05 §4.4）。`space16` 作为分区间距、`space8` 作为说明文字与标题下方的既有节奏不在此条约束内。
  - **回归**：`test/sheet_spacing_test.dart`（字段间距 + 色板几何）、`test/orbit_sheets_test.dart`（确认弹层形态）、`test/a11y_test.dart`（热区 48）；改 UI 后按通用规范实机目检。数值出处 `docs/05` §十一。

## 内存口径与有界容器（门禁：`perf-metrics/audit-unbounded.mjs --gate`）

口径决策见 `docs/adr/0007-memory-measurement-gate.md`（为什么必须强制 GC、为什么阈值只准收紧），
专项进度与归因见 `docs/09_内存与性能治理专项-2026-09-18.md`。

- **累加容器必须有界**：进程生命周期内可达的累加容器——Rust `static`/`Lazy`/`thread_local` 内集合、
  `Mutex`/`RwLock` 包裹且跨调用存活的集合（含 `Arc` 共享的 struct 字段如 `dir_cache`）、跨 hook 存活的
  模块级 `Map`/`Set`——声明行 ±3 行内必须带三选一标记：
  `// bounded: <上界+淘汰策略>` ｜ `// bounded-by-lifecycle: <何时整体清空>` ｜ `// bounded-by-data: <来源天然有界>`。
  缺标记即拦停。例外只能写进 `perf-metrics/baselines.json` 的 `knownUnbounded`（按 文件+规则 计数，
  **只许降不许升**）；`sql-fetch-all`（无 `LIMIT` 的 `fetch_all`）当前提示级，A6 落地后翻正。
- **内存结论必须可复算**：任何「省了多少 MB」的说法要能用 `growth-curve.mjs` 复现。三条口径红线：
  采样前必须 `window.gc()`（否则量到的是分配量不是驻留，09-12 报告的 169/257MB 就栽在这里）；
  峰值指标不 GC、泄漏指标必 GC，两者配对才分得清「重」与「漏」；进程 RSS 按 pid 子树收敛不按进程名全局求和。
- **渲染必须过虚拟窗**：整列表渲染一律走 `useVirtualizer`，**包括分组置顶段**（逾期/今天/收藏头等）。
  `domNodesSlope_per_1k` 阈值 30 是这条规则的哨兵——任何新增的裸 `.map()` 整列表渲染都会把斜率抬到数百而被拦下。
- **改缓存策略要连测两份**：`placeholderData` / `gcTime` 的收益只在**换 queryKey** 路径上出现，只点勾选的
  churn 测不到（`growth-curve` 的 `switchChurn` 与 `extraCopyCostMB` 就是为补这个盲区加的）。
- **阈值与目标分开存**：`baselines.json` 的 `thresholds` 是防回归判据（今天必须过），`targets` 是期望值
  （可以不过）。`--record` 只回写 `measured`，改阈值须连同理由写进 `$rationale` 并在 docs/09 留痕。

## 通用代码规范

- 非显然函数/方法上方写中文文档注释（TS 多行注释块 / Rust `///`）；显然一行包装可省。
- 优先早返回；hooks/声明/副作用/return 前空行分组；函数体内少注释，只解释隐藏约束或规避原因。
- 不做超出当前需求的抽象、兼容垫片或提前优化；复刻优先（复刻蓝本行为，不激进重构）。
- 改 UI 后必须实机/浏览器操作验证主路径与边界，不只靠类型检查；几何类改动补 evaluate 断言（中心坐标逐像素对齐）。
- 测试假红归因三板斧：先跑定向单用例分离环境因素（WebDAV/日期敏感/并发 WIP）→ 纯调用排除 UI 层 → `_boot` 探针归因冷启动。
- **测试清理命令只许删明确的测试目录**：清理测试产物一律 `rm -rf` 写死的测试路径（如 `target/tmp`、临时 `ORBIT_DATA_DIR`），命令中**不得**出现生产数据目录（`cn.wait.orbit`）、源码/资产路径或 `*` 通配符；**禁止**用 `2>/dev/null` / `2>$null` / `-ErrorAction SilentlyContinue` 静默吞错（失败必须可见）；删除前先做路径断言——变量非空、`realpath`/`Resolve-Path` 结果落在预期前缀下，任一不满足立即中止，防止变量为空或拼错时误删别处。
- 新增数据库字段：新增 `NNNN_xxx.sql`（加列带 `DEFAULT`、行尾中文注释）+ 内存库 `executescript` 验证 + 双端 DTO 镜像链全改（core Serialize → FRB 桥 → dto.dart → mock）。

## 外部文档

- 项目内权威文档：`docs/README.md`（索引 + ADR 全表）、`docs/01-17`、`docs/adr/`；外部框架文档链接见该索引末尾。

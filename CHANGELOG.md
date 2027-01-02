# Changelog

本文件记录 Orbit 的所有显著变更。

格式基于 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，
版本遵循[语义化版本](https://semver.org/lang/zh-CN/)。

> **0.1.0 条目口径**：0.1.0 是项目整体首个版本，本条目由 2026-08-23 初始提交至
> 2026-11-15 的**全部工作**归并总结——全量 1155 次提交（437 feat / 305 fix /
> 176 docs / 67 perf / 50 refactor / 46 chore / 36 test / 22 style / 6 build /
> 4 ci / 4 other / 1 revert / 1 wip；计数口径为提交主题前缀，`git log --pretty=%s`
> 逐行正则统计，PowerShell 原生管道会吞掉含中文主题的行故不用它计数）；按模块归并
> ——合并同源提交、剔除过程性改动，不逐条罗列中间过程；逐条明细以 git 历史与
> `docs/07` backlog 为准。
>
> **分段口径**：2026-09-20 起按日/按批次立小节（小节标题带日期，便于对 `git log`
> 逐日核对）；2026-08-23 至 2026-09-19 的早期工作在文末「产品与平台 / 任务核心 /
> 视图与交互 / … / 破坏性口径与明确不做」16 个模块归并段里承载，**不再按日重复立节**
> （同一批改动只出现一次，避免逐日小节与模块段双重计数）。
>
> **发布日期口径**：0.1.0 发布日期为 **2026-11-15**（首发日，按用户要求定），`v0.1.0`
> tag 指向当日发版提交。`v0.1.1` 曾是 2026-09-26 的历史开发里程碑（`62d3cf7`），其内容
> 已于 2026-10-27 由 `chore(release)` 全部撤并回 0.1.0 条目；2026-11-16 正式发布 0.1.1
> 时删除该旧 tag 并重打到本次发版提交，历史工作仍以 0.1.0 条目为准，不重复计数。

## [Unreleased]

### GPUI R92 / CMP 第六十三轮：可访问性 / 悬停反馈 / 窄屏布局收口（2027-01-02）

- **GPUI R92 键盘可达**：保存筛选器条件表的档位行（`cycle_row`/`condition_menu_row`）接入 `widgets::keyboard_focus` + `Role::Button` + 中文 `aria_label`，项目/标签多选 chips 补 `aria_label`/`aria_toggled` 与 `focus_visible` 描边；搜索浮层的「清空最近搜索」/「在列表中查看全部」/ 分类筛选标签接入 Tab 链与焦点环（保留 `Ctrl+1–5` / `Ctrl+Enter` 快捷路径）。
- **CMP 第六十三轮**：`QuickActionsScreen` 编辑操作预览行在 320dp 极窄屏启用全部 8 档时改为与快速添加工具栏同口径横向滚动，不再越出卡片（新增 `Round63QuickActionsPreviewUiTest`）；快速添加工具栏工具档/更多/创建按钮、关于页更新日志/开源组件/许可分段列表行、看板/表格加载更多、表格排序表头、统计热力图年份档、四象限任务行与星标、搜索最近历史/结果行、回收站恢复/删除、保存筛选器命中预览行、设置色板与标签改色圆钮统一接 `orbitPressHighlight` + `orbitHoverFocusRing` + `orbitClickable`（新增 `Round63QuickAddHoverUiTest` / `Round63ScreenHoverUiTest` / `Round63SearchHoverUiTest`）。
- **验证**：GPUI `ui_behavior` **41** / `pure_logic` **249** / `workflow` **4** ×2、`fmt`/`check`/`clippy --lib -D warnings` 0、`gpui-style-audit` **191/191** ×2、`gpui-scorecard --gate` OK ×2、`audit-unbounded --gate` 0 ×2；CMP 定向回归 **24 套 32 passed ×2**、全量 `desktopTest --rerun-tasks` **190 suites / 591 passed**、`cmp-scorecard --gate` `SCORECARD_OK`、静态/发版门禁 ×2 全绿。详见 `docs/96_gpui-r92-cmp-r63-interaction-audit-2027-01-02.md` 与 `apps/mobile-cmp/docs/PLAN-2027-01-02-round63.md`。

### GPUI R91 / CMP 第六十二轮：交互全量复测与状态机 / 可访问性 / 反馈收口（2027-01-02）

- **GPUI R91 键盘可达与表单**：设置分区导航/搜索命中/节假日年份/同步账本与历史折叠行、关于页标签导航/源码与许可链接/更新日志/许可清单/开源组件行统一补 `widgets::keyboard_focus` + `Role::Button` + 中文 `aria_label`；布局选项箭头与 `<1000px` 窄窗视图切换按钮补 `Role::Button` + `keyboard_focus`；保存筛选器「改名」与「编辑」统一经 `load_filter_into_form` 回填目标筛选器名称与条件（条件 JSON 损坏仍 `conditions_broken` 禁止保存），修复改名用旧/空表单条件不可逆覆盖原筛选器。
- **GPUI R91 同步/反馈/响应式/滚动**：同步配置保存、同步密码解锁/设置、修改同步密码新增 `sync_saving`/`sync_unlocking`/`sync_changing` 在途守卫与 `button_busy`（保存中…/解锁中…/修改中…）；规划今天/分诊提示 `message_error` 分流成功 `p.ok` 与错误 `p.danger`，保存作息成功提示不再被 `refresh` 同帧清空，推进下一张卡清旧提示；项目回顾周期 6 档位改为独立 `flex_wrap` 行不再溢出 560px 卡片；`ListQuerySig` 变化同步复位看板板面/各列、四象限四列表与表格纵/横向（`TableView::reset_scroll`）。GPUI `ui_behavior` **41** / `pure_logic` **249** / `workflow` **4** ×2、`fmt`/`check`/`clippy --lib -D warnings` 0、`gpui-style-audit` **189/189**、`gpui-scorecard --gate` OK、`audit-unbounded --gate` 0。
- **CMP 第六十二轮**：详情内联子任务/评论接 `TextInputPolicy.limit`（5000 字）与 `Ctrl/Cmd+Enter` 提交；日期/自定义颜色/预计时长/排程作息保存/新建编辑标签/备份恢复预览确认钮统一 `submitted` 退场窗提交闸（至多一次回调、不摘下层）；图片附件全屏预览改经根 `overlay.show` 入栈，Esc/系统返回先关预览不退出详情；「更多」导航菜单上收 `OrbitAppState.moreMenuExpanded`，菜单打开时全局快捷键让位且返回先关菜单；大任务集（≥2000）统计/列表异步投影新增投影键与在途骨架/「正在筛选…」占位，不混用旧年份/旧筛选数据；节假日缓存清空后移除提前 return，保留「立即更新/按年份范围获取」入口并让过玻璃页头；`OrbitToastHost` 动作钮 400ms 防抖 + 退场旧层不响应。新增 `Round62DetailFormUiTest` / `Round62SheetGateUiTest`（3 例）/ `Round62PreviewBackUiTest` / `Round62MoreMenuShortcutUiTest` / `Round62HolidayEmptyUiTest` / `Round62ToastActionGuardUiTest`；定向回归 **15 套 20 passed ×2**、全量 `desktopTest` **186 套 587 passed** 与静态/发版门禁全通过。详见 `docs/95_gpui-r91-cmp-r62-interaction-audit-2027-01-02.md` 与 `apps/mobile-cmp/docs/PLAN-2027-01-02-round62.md`。

### GPUI R90 / CMP 第六十一轮：交互全量复测与缺陷修复（2027-01-02）

- **GPUI R90 详情表单与弹层**：`reload_detail` 成功分支不再清空写失败 `error`（附件三路径成功时显式清错，失败提示不再被立即抹掉）；关联选择器补齐键盘闭环（↑↓ 高亮 `next_cursor_index` + Enter 添加 + Esc 只收浮层，拦截器在按键分派前接管、输入法组合态让位，高亮行 `accent_soft` 底色，`logic::keep_index_visible` 滚动跟随并按内容总高夹取，搜索失败改独立 `relation_error` 行内提示）；详情内联评论/子任务提交加 `subtask_busy` / `comment_sending` 在途锁、成功才清草稿/收起评论并归还焦点、失败保留草稿与父级/撰写区、空评论提示「请输入评论内容」、输入变更清过期错误、评论按钮 `button_busy`「提交中…」。
- **GPUI R90 列表与键盘可达**：新增 `ListQuerySig` 查询签名（快捷视图/项目/保存筛选器/状态·优先级·标签筛选/Logbook 范围与项目/排序键与方向/隐藏已完成/视图档/关键词），`sync_views` 发现签名变化即把主列表滚回顶部（数据刷新不打断当前滚动，关键词防抖与 Esc 清空同步走 `sync_views`）；日历开始/截止口径、时间轴跨度、五档视图 pill，统计年份步进钮/年份下拉与表格可排序列头（含固定首列）统一套 `keyboard_focus` + `Role::Button` + 中文 `aria_label`。GPUI `ui_behavior` **41** / `pure_logic` **249** / `workflow` **4** / `fmt`/`clippy --lib -D warnings` 0 / `gpui-style-audit` **181/181** / `gpui-scorecard --gate` OK ×2。
- **CMP 第六十一轮**：命令面板「切换隐藏已完成」改为切换已完成折叠卡 `doneSectionOpen` 并同步 `hideCompleted` 偏好，列表折叠卡直接读本机设置（与 ⋮ 菜单共用 `setDoneExpanded`）即时生效；弹层打开时全局快捷键让位（仅放行 Esc/BACK 逐层关闭，不再叠层或切走底层模块），列表键盘 `handleListKey` 与 `ListKeyboardGuard` 在弹层打开时返回未处理；`orbitHoverFocusRing` 增 `Shape` 重载（outline 轮廓内缩描边）+ `OrbitCardSegment.segmentShape`，侧栏五类行、看板卡片、表格行、搜索/回收站结果行、命令面板行统一接入 `orbitPressHighlight` + `orbitHoverFocusRing`。新增 `Round61FeatureUiTest` / `Round61OverlayShortcutUiTest` / `Round61HoverFocusUiTest`；CMP 全量 UI/交互套件 **53 套 104 passed** + 定向回归 ×2 + 静态/发版门禁全通过。详见 `docs/94_gpui-r90-cmp-r61-interaction-audit-2027-01-02.md` 与 `apps/mobile-cmp/docs/PLAN-2027-01-02-round61.md`。

### GPUI R89 / CMP 第六十轮：Logbook 过滤与规划今天 1000× 缓存、快捷视图命令与任务行/徽标动效（2027-01-02）

- **GPUI R89 运行时**：新增 `logic::LogbookFilterCache` 单槽缓存（键 = 快照代次/本地今日零点/范围/项目，命中复用 `Rc<Vec<usize>>` O(1)），`visible_rows` 把 Logbook 过滤下标作为候选集交给 indexed 投影，关键词/折叠/工具栏筛选变化不再重扫全表；`review_due_projects` 缓存键改为今日零点并前置命中判断（命中路径零 chrono 日序号换算）。记分板新增 `logbookFilterScanMs` / `logbookFilterCachedMs` 与 ≥1000× 门禁（20k **141,846×** / 100k **992,521×**），源码守卫锁定缓存接入与缓存优先顺序；`pure_logic` 新增对拍用例（248 passed）。
- **GPUI R89 功能与 UI**：命令面板新增 8 条快捷视图直达（我的一天/今天/本周/计划内/全部任务/未完成/已完成/收藏，`ALL` 41→49），抽出 `OrbitApp::select_quick_view` 供命令与侧栏共用；侧栏快捷视图/项目行计数徽标数值变化 160ms 淡入（减弱动效落 0）；`gpui-style-audit` **176/176**。
- **CMP 第六十轮运行时**：`OrbitRepository.dayPlanPreview` 按 `(tasksRevision, 作息偏好, 基准日, 当分钟)` 单槽 `@Volatile` memo 命中（拆出 `dayPlanPreviewComputed` 未缓存基线，`restore` 清槽）；记分板新增 `planDayScanMs` / `planDayCachedMs` / `planDaySpeedup` 与 ≥1000× 门禁（20k **57,702×** / 100k **36,524×**），自检 35→37 项 + 源码守卫；新增 `Round60RuntimeTest` 逐项对拍。
- **CMP 第六十轮功能与 UI**：`CommandId` 36→46 新增 9 档快捷视图直达与「切换隐藏已完成」，`OrbitAppState.openQuickView` / `toggleHideCompleted` 供侧栏与命令共用；`OrbitTaskRow` 截止/提醒颜色接入 `animateColorAsState` + `orbitTransition`、提醒排序比较器上收 `REMINDER_ORDER`；`OrbitCardSegment` 改 `drawWithCache` 缓存圆角路径；新增 `Round60FeatureTest`、`parity-check` 增第六十轮锚点、`ktlint` 基线重建。
- **验证**：GPUI `pure_logic` **248** / `workflow` **4** / `fmt`/`check`/`clippy --lib -D warnings` 0 / `gpui-style-audit` **176/176** / `gpui-scorecard --gate` OK；CMP 定向 `desktopTest`（Round60Runtime + Round60Feature + Round58Runtime + Round58Feature + CmpScorecard）×2 通过、UI 回归子集通过、`cmp-scorecard --gate` `SCORECARD_OK`、静态/发版门禁全通过。详见 `docs/93_gpui-r89-cmp-r60-three-line-upgrade-2027-01-02.md` 与 `apps/mobile-cmp/docs/PLAN-2027-01-02-round60.md`。

### GPUI R88 / CMP 第五十九轮：表单与键盘交互闭环（2027-01-02）

- **GPUI R88 详情表单**：详情内「新建标签」同名标签 trim + 忽略大小写直接复用挂接（已挂不重复写库），新增在途锁 `new_label_busy` 防连按回车重复建行，写库成功才清空输入、失败保留草稿并保留错误条，输入变更清除过期提示；提醒编辑改选时刻（日期选择器与两处快捷档）统一经 `set_reminder_edit_time` 清除「请选择提醒时间」过期提示，进入/取消编辑同步清错。
- **GPUI R88 重复规则**：`RepeatEditor` 间隔/次数输入框订阅 `InputEvent`：输入变更清除「请选择结束日期」过期提示，非 IME 组合态回车直接应用当前值；`ui_behavior` 新增 `repeat_editor_enter_applies_latest_interval_value`（41 例）。
- **CMP 第五十九轮**：关联筛选改词即清旧候选、打开聚焦搜索框、`Ctrl/Cmd+Enter` 提交、结果行 `submitted` 闸防退场窗重复提交；`showTextInputSheet` 单行分支补齐 `Ctrl/Cmd+Enter` 提交；标签弹层复用同名标签（trim + 忽略大小写，已挂不反向取消）并支持 `Ctrl/Cmd+Enter` 就地新建；规划今天应用后锁存「已应用」防连点重复写库/覆盖撤销快照，改选解锁。新增 `Round59RelationPickerUiTest` / `Round59SheetShortcutUiTest`，`PlanDaySheetTest` 追加断言；`parity-check` 增第五十九轮锚点。
- **验证**：GPUI `ui_behavior` **41** / `pure_logic` **247** / `workflow` **4** / `clippy --lib -D warnings` 0 / `gpui-style-audit` **174/174** / `gpui-scorecard --gate` OK；CMP 定向 `desktopTest` ×2（4 tests）+ 回归子集 8 套 10 tests 全绿，`cmp-scorecard --gate` `SCORECARD_OK`，静态/发版门禁全通过。详见 `docs/92_gpui-r88-cmp-r59-interaction-audit-2027-01-02.md` 与 `apps/mobile-cmp/docs/PLAN-2027-01-02-round59.md`。

### CMP 第五十八轮：周回顾归集单槽 memo 1000×、周回顾命令与进度条颜色过渡（2027-01-02）

- **CMP 第五十八轮运行时**：`OrbitRepository.weeklyReview` 按 `(tasksRevision, projectsRevision, today, projectId)` 单槽 `@Volatile` memo 命中（拆出 `weeklyReviewComputed` 未缓存基线，`restore` 清槽）；记分板新增 `weeklyReviewScanMs` / `weeklyReviewCachedMs` / `weeklyReviewSpeedup` 与门禁（20k **18,701×** / 100k **58,715×**，≥1000×），`cmp-scorecard` 自检 33→35 项 + 源码守卫；新增 `Round58RuntimeTest` 逐项对拍。
- **CMP 第五十八轮功能与 UI**：命令面板新增「周回顾」（`WEEKLY_REVIEW`，动作组，执行即打开 `WeeklyReviewSheet` 三步向导）；周回顾进度段底色与行内操作片文字/底色接入 `animateColorAsState` + `orbitTransition`（减弱动效直落终态）；新增 `Round58FeatureTest` 2 例；`parity-check` 增第五十八轮锚点。
- **验证**：定向 `desktopTest`（Round58RuntimeTest + Round58FeatureTest + CmpScorecardTest）`BUILD SUCCESSFUL`；`cmp-scorecard --gate` → `SCORECARD_OK`、`--self-test` → `SELF_TEST_OK`；`parity-check` → `PARITY_OK`、`style-check` 通过、`ktlint-check` → `KTLINT_OK`、`token-parity` 85/85、`parity-report` 14/14、`release-readiness` 通过；详见 `apps/mobile-cmp/docs/PLAN-2027-01-02-round58.md`。

### CMP 第五十七轮：端到端可发布交付（依赖最新线、云同步一致性对齐与发版预演，2027-01-02）

- **依赖最新线**：Miuix 全家桶 7 模块 `0.9.5-rc07 → 0.9.5-rc08`（Maven Central 当前最新；`deps-check --check` 13/13 `DEPS_LATEST_OK`）；`AboutContent` 开源组件清单、README/RELEASE/PARITY 矩阵与 `parity-check` 锚点同步；发布 `verify-version` 新增 `deps-check --check` 门禁，依赖过期在 tag 发布同样 fail-closed。唯一 UI 栈保持 Compose Multiplatform + Miuix（`style-check` `material=0/nativeUi=0/basicText=0`）。
- **云同步一致性对齐（Flutter `43f2441`）**：冲突记录「清空」按全表总数（含已处置）计数与启用，待处理为空仍可清空；`SyncConfig.effectiveIntervalMinutes` 把旧版存量 `intervalMinutes<=0` 回退默认 60（设置页 / 同步状态面板 / 自动调度统一，间隔下拉对预设档去重）；同步会话解锁态改 Compose 状态，侧栏云图标/同步设置/备份页即时刷新；`CloudSyncService` 进程级 `runGate` 串行化自动调度、设置页与同步面板；改密重传前备份云端旧密文，失败/取消时恢复本机旧密钥并把旧密文写回（无旧对象清理残留，回滚用 `NonCancellable`）；改密前显式校验新密码 ≥6 位；推送/拉取失败统一写 `lastError`、成功清除；`S3SyncClient.delete()`。新增 `Round57CloudSyncTest` 6 例、`Round57SyncHardeningUiTest` 2 例与 `SyncSettingsTest`/`SyncCryptoTest` 各 +1。
- **数据层审计修复**：增量日志字段差分改用带默认值/显式 null 编码，批量清空截止/项目/我的一天、取消收藏、恢复待办等重置字段在日志回放/重做后不再复活旧值；云同步远端项目两遍映射改写 `Project.parentId`（项目树不再被拍平/误挂）；保存筛选器「今天」落 1 天半开窗口 `[today, today+1)`（原 0 天恒无命中）并同步摘要「截止今天」与回显；批量复制任务先分配子任务 id 再映射 `parentId` 保留嵌套层级。新增 `Round57DataFixTest` 4 例 + `Round57DataFixUiTest` 1 例。
- **交互审计修复**：`OrbitConfirmSheet` 增退场窗 `submitted` 闸（连点/回车只执行一次回调且不二次摘掉下层弹层）；桌面（`showsSystemNotifications=false`）启动不再静默标记关闭期间到期提醒，启动即按前台送达路径弹窗/轻提示 + 通知历史 + 标记已通知后再进入 30s 轮询。新增 `Round57InteractionFixUiTest` 2 例。
- **端到端验证与产物**：全量 `desktopTest --rerun-tasks` 569/569（173 suites，0 fail / 0 skip，13m41s）；14 项静态/发版门禁 ×2 全绿；`cmp-scorecard --run --gate` `SCORECARD_OK`（20k pinyinHitSpeedup 272.1× / 824.8×）；构建产物 Debug APK 20,968,092 B / Release unsigned 4,246,460 B / AAB 9,230,448 B / desktop app 137,530,585 B（246 文件） / MSI 73,613,740 B，Release APK `aapt2` 复核 `cn.wait.orbit.cmp` / 0.1.5 / versionCode 11 / minSdk 26 / targetSdk 36；`parity-report` 14/14 → `apps/mobile-cmp/docs/对齐报告-CMP-2027-01-02.md`；详见 `apps/mobile-cmp/docs/PLAN-2027-01-02-round57.md`。

### GPUI R87：单字符关键词一元组倒排 1000×、命令面板补全与侧栏项目行选中淡入（2027-01-02）

- **GPUI R87 运行时**：`TaskSearchIndex` 新增单字符一元组 posting（`UNIGRAM_TAG | char`，标题/描述/拼音全拼与首字母统一建元组），`app/queries.rs` 关键词非空即走倒排索引——旧实现单字符回落全表扫描、ASCII 单字还会逐任务重算 `pinyin_index_text`（10 万条实测 242ms 卡顿）；记分板新增 `searchUnigramScanMs` / `searchUnigramQueryMs` 与 `searchUnigramSpeedup` 门禁（20k **95,966×** / 100k **416,701×**，≥1000×），`searchIndexBytes` 100k 35.84MB（+64%，低于 64MB 阈值）；`pure_logic` 新增单字符索引与全量扫描对拍 + 本地写增量维护用例（247）。
- **GPUI R87 功能与 UI**：命令面板新增「快捷键面板」（`ToggleHelp`，与 `?` 同源开关）、「任务模板设置」（`SettingsTemplates`）、「同步冲突记录」（`SettingsSyncConflicts`），ALL 38 → **41**；`app.rs` 抽出共享 `open_help`；侧栏项目行选中底色 120ms 淡入（与 nav_row / 日历选中日同源，终帧像素不变，减弱动效直接落位）；`gpui-style-audit` 169 → **171/171**。
- **验证**：GPUI `pure_logic` **247 passed**、`workflow` **4 passed**、`cargo fmt --check` 0、`cargo check --lib --bins --examples` 0、`clippy --lib -D warnings` 0、`gpui-scorecard --gate` → `GPUI_SCORECARD_OK`（`--self-test` 绿）；详见 `docs/91_gpui-r87-three-line-upgrade-2027-01-02.md`。

### GPUI R86 / CMP 第五十六轮：交互缺陷审计与状态机收口（2027-01-01）

- **CMP 第五十六轮**：桌面窗口 Esc 改为冒泡阶段兜底，修复预览阶段全局 BACK 与命令面板本地消费重叠导致一次 Esc 连关帮助 + 命令面板（`Round56OverlayEscapeUiTest`）；保存筛选器绝对日期按 `LocalDate(year, month, day).epochDay()` 落库、只对截止字段清相对窗口（`Round56SavedFilterDateUiTest`）；快速添加「更多操作 → 设置」连关两层避免快加面板残留（`Round56QuickAddSettingsUiTest`）；输入/评论、密码、模板、重复规则、筛选器弹层统一 `submitted` 提交闸，退场窗内重复 Ctrl+Enter/连点不再重复写入或误关下层（`Round56SheetSubmitUiTest`）；自定义时刻仅无时刻时落默认 09:00，已有预设值不被覆盖（`Round56TimePresetUiTest`）；主密码弹层校验错误随输入清除（`Round56PasswordErrorUiTest`）。
- **GPUI R86**：标签管理弹层回车提交、输入即清错误、`busy` 在途守卫且失败保留草稿，新建/行内色板进入键盘焦点链；日期选择器切月/切年/选面板后 `reanchor_day_in_month` 重锚选中日（月末夹紧），确认不再回写旧日期；确认弹层、评论/项目编辑、规划今天、周回顾、回顾中心在退场窗内拒绝业务动作（回顾中心加行级 `busy`，规划今天成功收口 `motion.settle`）；全局搜索改词/点历史复位结果滚动；保存筛选器弹层回车提交、在途守卫与失败保留草稿；`gpui-style-audit` 163→**169/169**。
- **交互验证**：GPUI `ui_behavior` **40 passed / 0 failed ×2**、`pure_logic` 246 ×2、`workflow` 4 ×2、`cargo fmt --check` 0、`clippy --lib -D warnings` 0、`gpui-gate` 14 项 / `gpui-parity` / `ui-entry-parity` / `parity-report` 14/14 / `audit-unbounded` 0 命中；CMP 全量 UI/交互 **41 套 82 passed / 0 failed / 0 skipped**（7m28s）+ 定向二遍 **10 套 11 passed**，`style-check` / `parity-check` / `ktlint-check` / `token-parity` 85/85 / `parity-report` 14/14 / `release-readiness` 通过；详见 `docs/90_gpui-r86-cmp-r56-interaction-audit-2027-01-01.md`。

### GPUI R85 / CMP 第五十五轮：交互复测与表单 / 键盘 / 可访问性收口（2027-01-01）

- **CMP 第五十五轮**：云同步「请求超时」改为本地草稿 + 合法范围（5–600）才回写，修复逐字输入 `120` 被钳成 `5→52→520`（`Round55FormInputUiTest`）；新增 `TextInputFocusGuard`，桌面端文本编辑期间 Ctrl/Cmd+Z、Ctrl/Cmd+Shift+Z、Ctrl+Y 让位给输入框自身撤销栈（`Round55TextUndoGuardUiTest` 2 例）；快速添加提交闸防退场窗内重复 `Ctrl+Enter`/连点重复建任务（`Round55QuickAddSubmitUiTest`）；`OrbitOverlayState.activeDepth` 忽略退场旧层，修复命令面板接力打开的快速添加在选择器关闭后失焦（`Round55QuickAddFocusUiTest`）；月历日格改走 `orbitCombinedClickable` + `orbitHoverFocusRing`，键盘/读屏可点击并保留长按新建（`Round55MonthGridA11yUiTest`）；日期选择器年视图步进同步 `decadeStart`、进入年代视图按当前年份重锚（`Round55DatePickerDecadeUiTest`）。
- **GPUI R85**：侧栏新建项目增加 `new_project_inflight`，Enter+Blur 同帧只建一次；项目编辑名称输入即清校验红条、`EditProjectState.busy` + `button_busy` 保存在途态与重入守卫；评论弹层空内容内联提示「请输入评论内容」、输入即清除、`comment_saving` 防重复提交并显示保存中；`SettingsPage::has_text_focus` + 根层纳入设置页与关于页开源组件筛选框，文本编辑时 Ctrl+Z / `?` 不再误触全局撤销或帮助（`ui_behavior` 新增设置文本焦点识别 / 释放用例，37 passed）；`gpui-style-audit` 159→**163/163**。
- **交互验证**：GPUI `ui_behavior` **37 passed**、`pure_logic` 246、`workflow` 4、`cargo fmt --check` 0、`clippy --lib -D warnings` 0、`gpui-gate` 14 项 / `gpui-parity` / `ui-entry-parity` / `parity-report` 14/14 / `audit-unbounded` 0 命中；CMP 36 套 UI/交互测试 **78 passed / 0 failed / 0 skipped**（含 6 套 7 例新增回归），`desktopApp:compileKotlin` 0、`style-check` / `parity-check` / `ktlint-check` / `token-parity` 85/85 / `parity-report` 14/14 / `release-readiness` 通过；详见 `docs/89_gpui-r85-cmp-r55-interaction-audit-2027-01-01.md`。

### GPUI R84 / CMP 第五十四轮：交互全量复测与 IME / 悬停 / 过渡收口（2027-01-01）

- **GPUI R84（IME 组合态全输入面守卫）**：新增 `ui::field::cancel_input_composition` / `cancel_textarea_composition` 原语；命令面板 / 全局搜索组合期间 Esc 只取消候选（unmark）不关闭浮层、↑↓ 不移动高亮；新建抽屉 / 设置搜索 / 设置恢复模态 / 详情抽屉 / 标签管理 / 保存筛选器 / 规划今天 / 根级输入（快速添加、列表关键词、评论、编辑项目、新建项目、内联标题与描述等）全部接入同一守卫；`ui_behavior` 新增命令面板与全局搜索 2 例真实 marked text 组合回归（36 passed）；新建抽屉校验错误红条随输入清除；`gpui-style-audit` 157→**159/159**。
- **CMP 第五十四轮**：共享控件（主/次/文字按钮、操作行、信息行、筛选标签、设置行、色板）统一接入 `orbitHoverFocusRing`（桌面悬停弱强调描边 + 键盘焦点 2dp 主题色描边，与任务行/图标钮同源），新增 `Round54HoverFocusUiTest` 像素捕获回归；新增 `Round54PaletteKeyboardUiTest` 2 例覆盖命令面板 ↑↓ 高亮 / 滚动跟随 / 筛选复位 / Enter 执行；新增 `Modifier.orbitSwitchReveal`（160ms 淡入 + 4dp 上浮，减弱动态直落）接入宽屏 /「更多」模块切换；`parity-check` 增第五十四轮 3 项锚点。
- **交互验证**：GPUI `ui_behavior` **36 passed**、`pure_logic` 246、`workflow` 4、`clippy --lib -D warnings` 0、`cargo fmt --check` 0、`gpui-gate` 14 项 / `gpui-parity` / `ui-entry-parity` / `parity-report` 14/14 / `audit-unbounded` 0 命中；CMP 20 套 Compose UI 交互测试 **48 passed / 0 failed / 0 skipped**，`style-check` / `parity-check` / `ktlint-check` / `token-parity` 85/85 / `parity-report` 14/14 / `release-readiness` 通过；详见 `docs/88_gpui-r84-cmp-r54-interaction-polish-2027-01-01.md`。

### GPUI R83 / CMP 第五十三轮：交互全量验证与两类表单/输入法交互修复（2027-01-01）

- **GPUI R83**：命令面板与全局搜索的按键拦截在 `input.is_composing()` 为真时忽略 Enter（含搜索 `Ctrl/Cmd+Enter`「查看全部」），输入法候选确认回车不再误执行高亮命令或打开选中结果；新增 `ui_behavior` 用例 `command_palette_keyboard_filters_navigates_executes_and_escape_closes`（真实键入过滤 → Enter 执行并关闭 → ↓ 选中第二条执行 → Esc 关闭不执行）；`gpui-style-audit` 157/157。
- **CMP 第五十三轮**：快速添加表单接入 `TextInputPolicy.isSubmitShortcut`，桌面端 Ctrl/Cmd+Enter 提交（普通 Enter 保留多行换行）；新增 `Round53InteractionUiTest` 2 例（1200×800 桌面宽度 Ctrl+Enter 提交并关闭面板且只创建一条；412×915 空白标题点击禁用发送与 Ctrl+Enter 均不落库）。
- **交互验证**：GPUI `ui_behavior` **34 passed**、`pure_logic` 246、`workflow` 4、`clippy --lib -D warnings` 0、`cargo fmt --check` 0；debug 真窗几何探针 1280×832 通过，真窗 900×600 列表/日历月/四象限首帧均成功（518/520/509ms）；CMP 16 套 Compose UI 交互测试 **40 passed**，`style-check` / `parity-check` / `token-parity` 85/85 / `ktlint-check` 通过；详见 `docs/87_gpui-r83-cmp-r53-interaction-audit-2027-01-01.md`。

### GPUI R82：项目按 id 查找 O(1)、打开回顾中心命令与日历选中日柔光淡入（2027-01-01）

- **运行时性能**：`Snapshot` 新增活跃项目下标表 `project_by_id`（`ProjectIdMap`，与任务同款 `GramHasher` 轻量哈希）与 `project(id)` / `project_index(id)`，装载时一次建好、本地新建项目尾插追加、替换/归档重排后重建；应用层 9 处项目/标签线性 id 查找收口为 O(1)（选中项目标题/颜色、`validate_selection`、快速添加 chips、日历时间轴拖拽色、Logbook 项目过滤、标签筛选名、项目编辑父级排除、归档移除定位，标签走 `label_map_shared`）；记分板新增 `projectLookupScanMs` / `projectLookupIndexedMs`，20k **540.3×**（门禁 ≥400×，dev 校准）/ 100k **3,082.7×**（门禁 ≥1000×）；`gpui-scorecard` 源码守卫禁止应用层项目/标签线性 id 扫描。
- **功能覆盖**：命令面板新增 `Command::ReviewCenter`「打开回顾中心」（38 条，动作组），分派到壳层既有 `open_review` 回顾中心弹层。
- **UI 表现力**：日历月/周视图选中日（非今天）格新增 `accent_soft` 柔光底色层，绝对定位不参与布局，120ms 淡入（与命令面板 R79 / 搜索 R80 / 侧栏 R81 选中过渡同源，减弱动效直落终位），描边保持即时强调色、今天格不变。
- **验证**：`pure_logic` **246 passed / 0 failed**（新增 `snapshot_project_lookup_matches_linear_scan_across_local_writes` 与命令检索断言）；`workflow` 4 passed；`clippy --lib -D warnings` 0；`cargo check --lib --bins --examples` 与 `cargo fmt -- --check` 通过；`gpui-style-audit` **156/156**；`gpui-scorecard --gate` / `--self-test` 全绿；详见 `docs/86_gpui-r82-three-line-upgrade-2027-01-01.md`。

### GPUI R81：逾期边界推进 O(log N)、完成历史命令与侧栏选中行淡入（2027-01-01）

- **运行时性能**：`Snapshot::next_overdue_boundary_after` 走 `due_counts` `BTreeMap` range O(log N)，`visible_rows` 跨逾期边界重算不再全表扫描；记分板新增 `overdueBoundaryScanMs` / `overdueBoundaryIndexedMs`，20k **1,493.6×** / 100k **8,633.1×**（≥1000× 硬门禁），源码守卫锁定 `due_counts` 接线。
- **功能覆盖**：命令面板新增 `Command::ViewLogbook`「完成历史」（37 条，视图组），切到待办页已完成快捷视图并清空筛选。
- **UI 表现力**：侧栏导航选中行底色 120ms 淡入（覆盖层 1→0 淡出，终帧静态像素与旧版一致，减弱动效直落终位）。
- **验证**：`pure_logic` **245 passed / 0 failed**（新增逾期边界对拍与命令检索断言）；`workflow` 4 passed；`clippy --lib -D warnings` 0；`cargo check --bins --examples` 与 `cargo fmt -- --check` 通过；`gpui-style-audit` **154/154**；`gpui-scorecard --gate` / `--self-test` 全绿；详见 `docs/85_gpui-r81-three-line-upgrade-2027-01-01.md`。

### CMP 第五十二轮：四象限分桶 O(1) 缓存、规划今天命令与矩阵行颜色过渡（2027-01-01）

- **运行时性能 6.2**：`OrbitRepository.eisenhowerBuckets(today)` 单槽 memo（键 `tasksRevision/projectsRevision/today`，`restore` 同步清理）复用 `groupEisenhower(derived().activeTasks, today)`；`groupEisenhower` 支持注入 `today`；`MatrixScreen` 接入仓库 O(1) 缓存，任务列表矩阵视图沿用筛选后本地 `remember` 分组传入同一板面，不再在组合期全表分组排序。
- **记分板门禁**：新增 `matrixScanMs` / `matrixCachedMs` / `matrixSpeedup`，20k **19,767×** / 100k **61,563×**（≥1000× 硬门禁），`matrixCachedMs ≤ 0.05ms`；`cmp-scorecard` 自检 31→33 项、源码守卫锁定缓存接线；基线 `requiredMetrics` 120→123、`gates` 180→184。
- **功能与 UI**：命令面板新增 `PLAN_DAY`「规划今天」（打开 `PlanDaySheet` 排程预览）；矩阵行截止日期色/星标色改 `animateColorAsState` + `orbitTransition`（减弱动效直落终态）。
- **验证**：新增 `Round52RuntimeTest`、`Round52FeatureTest` 2 例；定向 desktopTest 通过；`parity-check` / `style-check` / `token-parity` 85/85 / `parity-report` 14/14 / `cmp-scorecard --gate` / `--self-test` 通过；详见 `apps/mobile-cmp/docs/PLAN-2027-01-01-round52.md`。

### CMP 第五十一轮：设置页小组件刷新 / 每日摘要预览 O(1)、每日摘要命令与月历选中过渡（2027-01-01）

- **运行时性能 6.1**：`OrbitRepository.digestBody(today)` 复用 `homeSummary` 直方图；`widgetSnapshot(today, now)` 复用 `insights` 增量缓存（摘要 + Top-7，仅刷新 `updatedAt`）；`SettingsScreens` 三处热路径（摘要口径提示、通知预览、刷新小组件按钮）改走上述 O(1) 入口，不再在界面层全表扫描 `DigestLogic.body` / `WidgetSnapshotBuilder.build`。
- **记分板门禁**：新增 `widgetRefreshScanMs/CachedMs/Speedup` 与 `settingsDigestScanMs/O1Ms/Speedup`；20k **15,480×** / 100k **51,002×**（小组件刷新），20k **56,424×** / 100k **29,908×**（每日摘要预览，均 ≥1000× 硬门禁）；`cmp-scorecard` 自检 31→33 项、源码守卫锁定 O(1) 入口且设置页不得回退全表；基线 requiredMetrics 114→120、gates 172→180。
- **功能与 UI**：命令面板新增 `TOGGLE_DIGEST`「切换每日摘要提醒」命令（动作组，切换 `AppSettings.digestEnabled`）；月历网格选中日/今日切换底色、描边与日号色改 `animateColorAsState` + `orbitTransition(fast, standard)`（减弱动效直落终态，静态几何不变）。
- **验证**：新增 `Round51RuntimeTest` 2 例、`Round51FeatureTest` 2 例；定向 `Round51FeatureTest` / `Round51RuntimeTest` / `Round39CommandPaletteUiTest` / `OrbitUiSmokeTest` 通过；`parity-check` / `style-check` / `ktlint-check` / `token-parity` 85/85 / `parity-report` 14/14 / `release-readiness` 通过；详见 `apps/mobile-cmp/docs/PLAN-2027-01-01-round51.md`。

### GPUI R80：任务按 id 查找 O(1)、清除列表筛选命令与搜索选中行淡入（2027-01-01）

- **运行时性能**：`Snapshot` 新增 `task(id)` 走 `task_by_id` 下标表 O(1)，替换 `app/writes` / `app/menus` / `app/calendar_view` / `app.rs` 七处 `tasks.iter().find` 全表线性扫描；`task_by_id` 改用共享轻量 `GramHasher`（补 `write_i64` 快路径，`TaskIdMap` + `with_capacity_and_hasher`）；记分板新增 `taskLookupScanMs` / `taskLookupIndexedMs`，20k **536.5×**（门禁 ≥400×，dev profile 校准）/ 100k **4,332.5×**（门禁 ≥1000×）；`gpui-scorecard` 源码守卫禁止 `app/` 残留线性任务扫描。
- **功能覆盖**：命令面板新增 `Command::ClearFilters`「清除列表筛选」（36 条，设置与导航组），重置已应用筛选器、状态/优先级/标签工具栏筛选与 Logbook 过滤并提示（幂等）。
- **UI 表现力**：全局搜索选中行改为强调底色 + 左侧强调条 120ms 淡入（与命令面板 R79 同源，减弱动效直落）。
- **验证**：`pure_logic` **244 passed / 0 failed**（新增 `snapshot_task_lookup_matches_linear_scan_across_local_writes` 与命令检索断言）；`workflow` 4 passed；`clippy --lib -D warnings` 0；`cargo check --lib / --bins --examples` 与 `cargo fmt -- --check` 通过；`gpui-style-audit` **152/152**；`gpui-scorecard --gate` / `--self-test` 全绿；详见 `docs/84_gpui-r80-three-line-upgrade-2027-01-01.md`。

### CMP 第五十轮：insights 小组件 Top-7 增量缓存、触感反馈命令与命令面板选中过渡（2027-01-01）

- **运行时性能 6.0**：`OrbitRepository.insights` 改读 `StatsAccumulator.homeSummary(today)`（O(1) 直方图摘要）+ 派生快照内按日 `WidgetTopCache`；派生增量路径 `advanceWidgetTop` 只对变更任务 O(k) 维护（Top-7 成员退出或排序键变化时回退重算），与 `AppInsightsCalc.compute` 逐项一致；`AppInsights.kt` 抽出共享 `compareWidgetOrder` / `offerWidgetTop` / `computeWidgetTop`。
- **记分板门禁**：新增 `insightsScanMs` / `insightsIndexedMs` / `insightsSpeedup` / `insightsAfterEditMs`；20k **3,363×** / 100k **9,047×**（≥1000× 硬门禁），编辑非 Top-7 后读取 0.232 / 0.621ms；`cmp-scorecard` 自检 29→31 项、源码守卫锁定 insights 不得回退全表扫描；基线 requiredMetrics 110→114、gates 166→172。
- **功能与 UI**：命令面板新增 `TOGGLE_HAPTIC`「切换触感反馈」命令（动作组，切换本机 `AppSettings.hapticFeedback`）；命令面板选中行底色/图标/标题改 `animateColorAsState` + `orbitTransition(fast, standard)`，减弱动效直落终位。
- **验证**：新增 `Round50RuntimeTest` 2 例、`Round50FeatureTest` 2 例，定向 `Round50RuntimeTest` / `Round50FeatureTest` / `Round39CommandPaletteUiTest` **7/7**、相关回归子集 **17/17**；`parity-check` / `style-check` / `ktlint-check` / `parity-report` 14/14 通过；详见 `apps/mobile-cmp/docs/PLAN-2027-01-01-round50.md`。

### GPUI R79：侧栏快捷计数 O(1)、减弱动态效果命令与命令面板选中行淡入（2027-01-01）

- **运行时性能**：`Snapshot` 新增 `my_day` / `my_day_zero` / `planned` 增量字段（装载单遍聚合、`recompute_counts` 兜底、`adjust_counts_for_task` 差量维护，跨日置 `MY_DAY_UNKNOWN` 哨兵）；`quick_view_special_counts(today_zero)` 同日 O(1) 读取、跨日回落扫描，`quick_counts` 改走该入口；记分板新增 `quickCountsScanMs` / `quickCountsO1Ms` 与 `quickCountsSpeedup ≥1000×` 门禁（20k **38,857×** / 100k **150,433×**）。
- **功能覆盖**：命令面板新增 `Command::ToggleReduceMotion`「切换减弱动态效果」（35 条，设置与导航组），写 `settings.reduce_motion`、同步 `cx.set_reduce_motion` 并 Toast 提示。
- **UI 表现力**：命令面板选中行底色与左侧强调条改 120ms 淡入（`Animation::new(motion::duration(120ms))`，key 含 cursor，减弱动效直接落位）。
- **验证**：`pure_logic` **243 passed / 0 failed**、`workflow` **4 passed**（新增快捷计数对拍与命令检索断言）；`gpui-style-audit` **150/150**；`gpui-scorecard --gate` / `--self-test` 全绿；`cargo build --lib` / `cargo check --bins --examples` 与 `cargo fmt -- --check` 通过；详见 `docs/83_gpui-r79-three-line-upgrade-2027-01-01.md`。

### CMP 第四十九轮：弹层与居中浮层退场动效统一（2026-12-31）

- **弹层程序化关闭退场**：`OrbitOverlayState` 为每层下发 `OrbitOverlayLayer`，`OrbitSheet` 登记 `show=false` 动画关闭入口；按钮/选择行/确认回调调用 `overlay.dismiss()` 不再瞬时摘层，先播 Miuix 退场动画，结束后按层 id 收口（不误摘退场窗内新压入的顶层）；新增 `closingLayers` 保持同步栈口径，连续 `dismiss()` 一次推进一层（快速添加「更多 → 全屏」连续关两层）。
- **居中浮层进出场**：新增 `OrbitModalPresence`（220ms decelerate 淡入 / 150ms accelerate 退场，`graphicsLayer` 绘制阶段读进度不逐帧重组）与 `Modifier.orbitModalCard`（96%→100% 缩放 + 12dp 上浮）；命令面板与快捷键帮助接入，减弱动效直落终态。
- **回归用例**：新增 `Round49InteractionUiTest` 4 例（弹层退场保留层、新层保留、居中浮层退场、连续 dismiss 两层）；定向回归 `Round27ListUiTest`（快速添加全屏链路）、`Round39CommandPaletteUiTest`、`CsvImportSheetTest`、`PlanDaySheetTest`、`Round28InteractionUiTest`、`Round38MotionUiTest`、`OrbitUiSmokeTest` 全绿。
- **验证**：`style-check` / `ktlint-check` / `parity-check` / `token-parity` 85/85 / `release-readiness` / `parity-report` 14/14 通过；全量 `desktopTest --rerun-tasks` **520/520**（0 fail / 0 skip，145 suites）；`:androidApp:assembleDebug` 成功（APK 21,445,507 B）；详见 `apps/mobile-cmp/docs/PLAN-2026-12-31-round49.md`。

### GPUI R78：剩余异步操作在途态与悬停反馈补齐（2026-12-31）

- **在途态与重入守卫**：设置数据区「明文导出 JSON / CSV」「ICS 导出」「未引用附件扫描 / 清理选中 / 全部清理」接入 `button_busy`（转圈 + 忙文案 + aria 同步）与入口重入守卫，新增 `plaintext_exporting` / `ics_exporting` / `unused_scanning` / `unused_cleaning` 状态并在异步回调收口清标记（共享导出守卫让未选中的导出档在途也不可重入）。
- **悬停反馈补齐**：看板多选勾选框、表格多选/单选勾选框、四象限勾选框悬停描边转强调色；详情标题悬停浅底（负水平外边距抵消内边距，文字左沿不动）；详情父任务清除 chip 悬停浅底。不改静态布局与默认像素。
- **验证**：`fmt --check` / `clippy --lib -D warnings` / `check --bins --examples` 全 0；`pure_logic` 242 / `workflow` 4 / `ui_behavior` 33（PowerShell + Windows TEMP 直跑全绿）；`gpui-style-audit` 146 → **148/148**（+2 项 R78 守卫）；`gpui-gate` 14 项 / `gpui-parity` / `ui-entry-parity` / `parity-report` 14/14 / `audit-unbounded` 全绿；debug 构建真窗冒烟通过，详见 `docs/82_gpui-r78-interaction-polish-2026-12-31.md`。

### GPUI R77：交互走查与响应式 / 在途态 / 悬停 / 退场收口（2026-12-31）

- **响应式（日历矮窗）**：`logic` 新增月度日格高度/紧凑档与年视图可滚动纯函数；月视图在 900×600 与字号档 4 下按格高逐级收起农历副行/圆点行（默认 900×600 保留任务圆点、只收起农历；字号 4 仅留日号），不再被行高裁成半行；年视图月块低于 132px 时改为最小可读高度 + 纵向滚动（滚轮滚年网格、不切年，翻年重置滚动），12 个月日号不再叠压；1280×832 常规窗月/年视图逐像素不变（采样差 0）。
- **在途态（设置页同步/备份）**：新增 `ui::widgets::button_busy`（同按钮外观，忙时转圈 + 忙文案 + aria 同步）；「测试连接 / 立即同步 / 导出本地 / 导出并上传云端」接入忙态，新增 `sync_testing` / `backup_exporting` 状态并在异步回调收口；`test_sync_connection` / `run_sync_now` / `export_backup` 入口加在途重入守卫。
- **悬停反馈补齐**：快速添加可取消 chip、新建抽屉标签 chip、保存筛选器项目/标签 chip、统计页年份下拉、时间轴任务块（项目色 16%→26%）、设置页同步账本/同步历史/节假日年份折叠行补悬停底（选中态强调色 18–20% / 未选中 `palette.hover`），不改静态布局与默认像素。
- **撤销条退场与 Toast 让位**：撤销条收起改走 `retire_undo` 120ms 退场窗（复用 `toast_exit_pose` 右滑 24px + 淡出，纯静态无 hitbox 残影；减少动效当帧清空），三处 arm 写入 / 四处清空收口到 `show_undo` / `retire_undo` 与 `UndoExit` 代次令牌；撤销条在场/退场期间 Toast 栈底距经 180ms `ease_move` 连续让位，不再瞬跳 58px。
- **验证**：`cargo fmt --check` / `clippy --lib -D warnings` / `check --bins --examples` 全 0；`pure_logic` **242**（+日历矮窗自适应用例）、`workflow` **4**、`ui_behavior` **33** 全绿；`gpui-style-audit` 142 → **146/146**（+4 R77 守卫）；`gpui-gate` 14 项 / `gpui-parity` / `ui-entry-parity` / `parity-report` 14/14 / `audit-unbounded` 全绿；真窗复核见 `docs/81_gpui-r77-interaction-responsive-polish-2026-12-31.md`。

### GPUI R76：二级模态弹层统一进出场与切换轻过渡（2026-12-31）

- **二级模态统一进出场**：日期选择器、标签管理、保存筛选器、规划今天、项目回顾、周回顾、分诊七个全窗模态与设置页「同步恢复 / CSV 导入预览」两浮层原先打开/关闭单帧硬切、遮罩 `bg(p.scrim)` 满格瞬切（R75 基线实测日期选择器开/关与标签管理关各 1 帧，相邻差 37.4 / 54.96）；新增 `ui::modal` 原语——`ModalMotion`（`presence` + `leaving` + `seq` 代次令牌）、`ModalClose` 统一关闭流程（100ms 退场窗 `LEAVE_MS = presence::EXIT_FADE_MS` 到期且代次未变才调用 `finish_modal_close` 释放数据/发 Closed/归焦点，重复关闭幂等，退场窗内重开作废旧定时器）、`after_leave` 定时器、`animated_card`（沿用 `presence::pose` 250ms settle 淡入 + 8px→0 上浮，动画 id 带代次）、`scrim_alpha`/`scrim_bg`（167ms 线性淡入与 `ui::scrim::FADE_MS` 同源 / 100ms 线性淡出，入场未满即关从当前值续收）。减少动效 `leave_wait_ms(true)==0` 当帧收口零残影。六个列表/桶型模态采用与根级对话框一致的延迟收口模型；日期选择器保持逻辑立即关（`is_open()` 当帧 false、`Picked/Closed` 立即发）+ 视觉退场窗，未打开 `cancel()` 为 no-op、退场窗内连按 Esc 不重复发事件；分诊退场窗内整体屏蔽业务快捷键（防连按 D/Delete 误删）；设置页恢复/CSV 两浮层全部状态赋值收口到 `show_recovery`/`begin_close_*`/`finish_close_*` 唯一入口。
- **切换轻过渡补齐**：关于页 4 标签与日期选择器面板（月历/月/年）切换接入 160ms `switch_reveal`（与设置分区/详情换任务同档）；日期滚轮扫月保持即时不闪白。
- **验证**：`cargo fmt --check` / `clippy --lib -D warnings` / `check --bins --examples` 全 0；`pure_logic` **241**（+`r76_modal_motion_scrim_and_reentry_contract`）、`ui_behavior` **33**（+二级模态延后收口/幂等/重入 + 日期选择器退场窗两条）、`workflow` **4** 全绿；`gpui-style-audit` 137 → **142/142**（+5 R76 守卫）；`gpui-gate` 14 项 / `gpui-parity` / `ui-entry-parity` / `parity-report` 14/14 / `audit-unbounded` 全绿。PrintWindow 逐帧对照 R75 基线：日期选择器开 1 步→**4 步**（61→240ms）、关 1 步→**3 步**（27.6→158.2ms，残余差 0.0）、标签管理关 1 步（差 54.96）→**3 步**（29→133ms，残余差 0.0）、关于标签 1 步→**5 步**（50.6→231.3ms）；详见 `docs/80_gpui-r76-secondary-modal-motion-2026-12-31.md`。

### GPUI R75：浮层非阻塞退场与 Toast 平滑重排深化（2026-12-31）

- **三主浮层非阻塞退场**：命令面板 / 全局搜索 / 新建抽屉原先关闭当帧直接摘除（1 帧瞬切，与入场不对称）；新增 `motion::overlay_exit_pose`（120ms，opacity/scrim 线性淡出 + Center 上收 4px / Drawer 右收 12px，`ExitKind` 曲线统一）。关闭时交互立即生效（当帧 `is_open=false`、释放 `intercept_keystrokes`、清草稿并发 `Closed` 或 `restore_root_focus`、业务命令立即执行），视觉残影由纯静态快照 `render_exit_ghost` 承担（零 id/role/occlude/监听器/hover/focus_trap/track_scroll/输入实体，点击与滚轮穿透底层，仅残影在场时 `request_animation_frame` 标脏本浮层 Entity）。
- **重入竞态守卫**：三浮层引入 `leave_seq` 代次令牌（`open`/`close` 递增，`open` 清旧残影；后台关闭定时器仅当 `leave_seq` 未变且仍在退场时才摘层），修复 120ms 窗口内重开或交叉打开被旧定时器误拆。
- **Toast 精确退场与连续槽位收起**：`LEAVE_DURATION_MS` 对齐 `motion::EXIT`（120ms，替换 167ms 硬编码）；`dismiss`/溢出/停留到期统一走 `begin_leave_by_id` + 精确 120ms 移除定时器，`advance_dwell_reporting` 只扣非退场未悬停卡，退场卡去 `occlude`/hover/click 与旧 `toast-out` 双动画；实测高度驱动退场槽 `h(h0*slot)` + 负下边距抵消 8px 间距连续收起，内层右滑 24px 淡出，消除「淡出后空盒停留再瞬跳」。
- **减少动效零残影**：开启减少动效时不设 `leaving_at`（浮层当帧消失）、Toast 当场移除；测试同步 `cx.set_reduce_motion` 修复 `with_animation` 时长归零触发 GPUI NaN 断言的问题。菜单与 Tooltip 关闭仍保持即时，静态终态像素与布局几何不变。
- **验证**：`cargo fmt --check`、`cargo check --bins --examples` 与 `clippy --lib -D warnings` 全 0（新增测试行段 clippy 告警亦 0）；`pure_logic` **240/240**、`workflow` **4/4**、`ui_behavior` **31/31**（推翻 R74「SQLite 新建库必失败」结论：PowerShell 直跑 + 预建工作区 `TEMP` 即可全过）；`gpui-style-audit` **137/137**，`gpui-gate` 14 项 / `gpui-parity` / `ui-entry-parity` / `parity-report` 14/14 全绿。PrintWindow 逐帧 + onset 锚定实测：面板/搜索/抽屉关闭 4–5 个可视步、跨度 102.5–133.8ms、收敛后相邻差 0.0（减少动效 1 步 0.0ms 零残影）；残影期穿透点击切页、50ms 重开跨旧定时器、脏草稿确认/放弃、Toast 2→1 精确少一条且下方卡不跳位、悬停暂停 5.2s 后移开自动消失、勾选撤销、真实右键菜单/Tooltip/快捷键均实测通过；900×600 与字号 4 横向溢出全 0。工具链真相修正（键盘可正常 SendInput，先前失败为控制台抢前台/置顶遮罩/未建内部焦点/密集 UIA 轮询所致）与边界详见 `docs/79_gpui-r75-motion-exit-audit-2026-12-31.md`。

### GPUI R74：核心交互走查与动效体系修正（2026-12-31）

- **走查（测试环境实测）**：debug 构建 + 真实鼠标注入（Python ctypes 探针，PrintWindow 截图）在 1280×832 与 900×600 最小窗下走查点击（行选中/详情/勾选完成/视图切换/新建抽屉/⋯ 菜单/四页导航）、悬停（行快捷动作/图标微动效/提示浮层）、滚动、切换（五档视图/页面/日历密度档/详情换任务）、表单、弹层（命令面板/确认框/视图选项）与减弱动效闸门；键盘 `SendInput` 在本会话不能送达 GPUI 窗口，键盘路径由 `ui_behavior` 无头测试覆盖（如实登记）。
- **系统性缺陷一：弹簧二次套用**——9 处 `Animation::with_easing(spring_ease())` + 闭包内再调 `spring_progress(delta)` 把 280ms 弹簧压到约 150ms 撞终值（0.2 处已 1.04）后空转 ~130ms；新增 `motion::spring_animation(ms)` 线性时钟，9 处（视图切换/日历翻页/批量条/三处完成闪底/勾选弹跳/搜索/命令面板）统一改单次取用；完成闪底改一次 `ease_out`，透明度不随弹簧过冲。
- **系统性缺陷二：错峰揭示二次缓动**——统计卡/分布条/详情揭示把 `ease_out` 挂在总体时钟上，全部条目 ~40% 时长内播完；改为线性总体时钟 + 单项 `reveal_ease`（`reveal_opacity`/`reveal_offset` 内置 ease-out，分布条用 `reveal_ease(local)`）。
- **浮层入场姿态**：菜单 80ms 纯淡入 → 140ms 淡入 + 4px 上浮（`menu_enter_offset`，落定帧与原基线逐像素一致）；提示浮层 500ms 延迟后瞬显 → 110ms 淡入 + 2px 上浮（`tooltip_enter`，按 `seq` 重播、消失仍即时）；对话框卡原 83ms 淡到满且动画窗短于姿态窗 → 时长对齐 `presence`（入场 250ms / 退场 167ms）+ `pose.scale` 映射 8px→0 上浮（`dialog_rise`），保留入场未播完即关的续收语义；Toast 入场改 260ms 弹簧单次上浮（`toast_enter`，不透明度不随过冲）。
- **日历密度档切换轻过渡**：月/周/时间轴/年/议程切换原先完全硬切；新增 `calendar_mode_seq`，仅档位真正变化时在内容区播 160ms `switch_reveal`（滚轮翻页/回到今天保持即时）。
- **验证**：fmt / check（bins+examples）/ clippy `-D warnings` 0；`pure_logic` **237 passed**（新增 `r74_overlay_enter_poses_and_single_spring_clock`；`master_password_*` 1 条为本机 SQLite 新建库环境项，改动前基线同失败）；`ui_behavior` **29 passed**（菜单上浮首版误覆盖绝对落位被两条 hover 用例抓住后修正）；`workflow` 4 条同因环境项失败（0/4，非本轮引入）；`gpui-style-audit` **129 → 133/133**；`gpui-gate` 14 项 / `gpui-parity` / `ui-entry-parity` / `parity-report` 14/14 全绿；debug exe 89,188,352 B；真实窗口复验与 900×600 响应式复验见 `docs/78`。

### GPUI R73：最新技术栈核验 / 功能对齐 / UI 优化 / 性能优化（2026-12-31）

- **技术栈**：`gpui` `0.3.0` / `gpui-kit` `1.2.0` 为 2026-12-31 线上最新发布（crates.io 与 GitHub tag/main 版本一致，无更新预发布线），保持精确锁版与全链登记一致。
- **功能对齐（Tauri 基准）**：每日摘要时刻由手输 `HH:mm` 改为时/分结构化下拉（点选即存，对齐 TimeHMSelect）；附件区补点击/拖放/Ctrl+V 与「单任务 20 个 / 单文件 50MB」可发现性提示；托盘菜单对齐为 显示循迹 / 快速新建任务 / 隐藏主窗口 / 退出；快速添加与新建描述 placeholder 对齐 Tauri 的 NLP/描述提示；清理已接线详情方法的过期 `dead_code` 注记。
- **UI 优化**：表格内容最小宽 860 + 横向滚动（对齐 Tauri `min-w-[860px]`），打开详情栏/窄窗时列不再叠字；页头标题组可收缩截断、尾部动作组固定不被挤出；详情/侧栏分隔条与已归档项目行键盘可达（Tab/Enter/Space + 2px 焦点环 + Splitter/Button 语义），`link_button` 与清除筛选 chip 可键盘操作；项目折叠钮/待回顾点热区扩大；`motion::BASE` 修正为 180ms、toast 退场改用 `motion::EXIT`。
- **性能**：关键词高亮 ASCII 字节快路径 + 非 ASCII 去逐字符 `Vec<char>` 分配（新增记分板 `highlightSpeedup` ≥5× / `highlightAllocRatio` ≥20× 门禁，实测 14.7–23.5× / 43.9×）；`task_labels_shared` 改固定两槽零堆分配；多选收敛按选中数分配 HashSet；`OrbitApp::now_ms` 与表格渲染时钟走 `date_utils::now_ms` SystemTime 快路径；`visible_rows` 计数/尺寸/总高合并单趟。既有 ≥1000× 比值门禁全部保持。
- **验证**：check/clippy/fmt 0；`pure_logic` 237 / `workflow` 4 / `ui_behavior` 29 ×2；`gpui-style-audit` 129/129 ×2；`gpui-parity` / `ui-entry-parity` / `parity-report` 14/14 / `gpui-scorecard` / `gpui-gate` / `audit-unbounded` 全绿；release exe 39,233,536 B 与到屏几何 OK ×2（详见 `docs/77`）。

### 云同步一致性、容错与代次命名空间 rekey（2026-12-30）

- **水位线与账本纪律**：Pull 失败跳过的表在 Push 侧同样阻断 `last_pushed_clock_ms` 推进，防止行数不变的本轮编辑被误判干净而永久漏传；冲突恢复（`restore_conflict`）仅允许 `unresolved` 状态，杜绝已处置冲突二次覆盖当前行；`sync_configs` 保存/更新激活互斥与软删除清理凭据/会话令牌收口到同一事务语义。
- **密钥与加密配置**：v1 改密后通过 `cloud_sync_api::upload_crypto_bundle` 上传新 `crypto/config`；本地仅升级 KDF 迭代（如 200k → 600k、Data Key 未变）而云端 bundle 陈旧时，识别同一 Data Key 并用本地新 meta 自愈云端，绕开 F33 非降级守卫死锁；v2 bundle 导入补确定性派生一致性校验，损坏 `sync_crypto_meta.json` 复制留证而非挪走原文件，避免误判未设置密码后重新 init。
- **rekey 代次命名空间原子化**：`Manifest` 新增 `generation`（缺省 0 沿用 `tables/`、`tombstones/` 遗留路径；非 0 代次使用 `gen/{generation}/tables|tombstones/...`）。rekey（force）把全部数据桶与墓碑写入全新随机代次，全部表成功后才 CAS 切换清单 `generation`，再按切换前路径快照尽力清理旧代次与遗留对象——移除「覆盖前把旧密文常驻内存备份 + 失败尽力回滚上传」的旧方案，持续断网时旧清单与旧代次天然原样可用；同时修复 force 轮误按旧水位线裁掉刚写入新代次墓碑桶的问题。Pull、空桶核对、孤儿桶 GC、墓碑回收与云端附件引用扫描全部按清单代次寻址。
- **传输协议与备份容错**：GET 请求纳入响应头总超时且响应体读取失败标可重试；S3 CompleteMultipartUpload HTTP 200 但响应体含 `<Error>` 时判失败并 Abort，HEAD 错误头分类时钟偏差/限流、分片 `assets_parts` 的 `head.json` 不计入密文体积也不误标 Both；WebDAV PROPFIND 409 归一为不存在/空目录，消除 href 二次解码破坏字面 `%20` 并归一 `list_assets` 的整条 `display_name`；`backup_prefs` 在加密文件缺失或仅 CEK 不可用时才回退明文，非 CEK IO 错误上抛并原子写明文；v2 备份恢复（`import_full_sync_backup` 的 v2 分支）补齐失效本地同步账本，并移除 `write_records` 误拒超大单条记录的校验（`read_records` 本就以换行符聚合跨帧行，超大记录可跨有界帧安全往返；帧明文上限读侧硬顶与截断帧序号校验保留）。
- **回归用例**：补齐 S3 Complete 200 `<Error>` + Abort、WebDAV 409 / 二次解码 / `list_assets` display_name 归一、GET 响应头超时、v1 包装上传云端路径与可解性、200k 陈旧云端配置自愈、代次 rekey 失败保旧内容且重试原子切换、rekey 墓碑保留、`Pull` 新代次寻址、`restore_conflict` 已处置守卫、偏好明文降级边界与 `sync_configs` 全字段 SQL 往返用例；此前已补 `skipped_table_does_not_advance_push_watermark`、失败表水位线不推进与 Pull 失败不推进 `last_pulled_at` 用例。

### Rune / NSH 全量复刻 GPUI：W0 基线、追新与对照门禁（2026-12-30）

- **上游追新**：Rune / Rune Kit dev `4cade417` → **`6346b81f`**（`Cargo.toml` 五处 rev、关于/OSS 版本串、`.cargo/local.toml` 本地补丁；`cargo check --all-targets --features tooling` 0，`cargo test --lib` **295 passed / 0 failed**）；NSH `5bed94a` → **`0.11.1 (152dd30 nightly 2026-12-29)`**（`nsh upgrade nightly`；`nsh check` 0 error，`node scripts/test.mjs` **165/165**）。
- **对照契约与门禁**：新增 `docs/76_three-shell-gpui-parity-plan.md`（W0–W7 计划 + 逐项台账）与 `perf-metrics/three-shell-baseline.json`（GPUI `127a20cf` 与 11 个参考源文件 Git blob 哈希、两壳上游/工具链、设置 13 分区与关于 4 标签、场景矩阵）；新增 `perf-metrics/three-shell-parity.mjs`（25 项基线校验 + 6 项自检）。按 GPUI 源码校准为 **13 设置分区 + 独立关于页 4 标签**（纠正旧记录 14 分区）。
- **三壳视觉基线**：新增 `perf-metrics/three-shell-scenes.json`（8 基础场景）与三个采集脚本（GPUI `capture-parity-scenes.ps1` / Rune `capture-screens.ps1` 走 `--snap --tree --script` + 每场景独立数据目录 / NSH `capture-screens.ps1` 走 UIA + 前台屏幕拷贝）；`three-shell-visual-parity.mjs` 校验 Rune 布局树壳层锚点（标题栏 48 / 搜索 384×32 / 侧栏 248×784 / 置顶 32×32）与三壳产物，**21 项通过 + 自检 4/4**；GPUI 同场景重拍像素差 0。产物在 gitignore 的 `docs/screenshots/parity/`。
- **W1 壳层收口（NSH）+ W2 首片**：默认视图改「全部任务」（Rune 同步）；标题栏 4 钮含置顶（`Window.set level` + `orbit_window_pinned` 持久化）、真实品牌图、Monitor/Sun/Moon 主题图标、刷新钮、搜索 `Ctrl+F` 键帽；侧栏折叠移到「视图」分组头、快捷视图顺序/标签/回顾入口对齐、筛选器分组常驻、项目 folder 图标与中性选中行；外观页补字体家族/界面密度/减弱动态效果（字体族容器继承与密度驱动列表行高 44/56/64，`spanStyle.fontFamily` 运行测试）；关于页改 208 左导航 + 4 标签；表格行高改密度档 24/32/40（默认 32，表头 30）。`App.test.tsx` 新增字体/密度测试，最终 **165/165**；`nsh check` 0 error；Rune `cargo test --lib` **295 passed**。
- **W2 片二 今日条/页工具行/Lobook 对齐 GPUI**：Rune 今日条改 Callout 并移入列表卡首项；`selection_heading` 改 18px 视图图标 + 15 semibold + 条件已完成/筛选胶囊；Logbook 过滤条固定 40 高、列头 任务/标签 164/优先级 92/项目 118/完成 64/行尾 48、34 高日头、行内 34 元信息槽/独立标签列（tag_bg/tag_fg）/完成时刻列/恢复+更多（`open_task_menu_keyed`）。NSH `ViewHeader` 收编排序/过滤/批量控件与进度线，`TaskList` 去重复 40px 卡头与 26 圆角内卡、`TodayStrip` 移入卡内并重排；空态改 GPUI 口径（默认给新建按钮）、分组头/逾期头/行选中与标签混色/元信息图标对齐。验证：Rune **297 passed**、clippy/fmt 0、style audit 142/142；NSH `nsh check` 0 error、定向 8/8、style audit 78/78；三壳门禁全绿。
- **W2 片三 NSH Logbook + Rune 列表行细节**：NSH 新增 Logbook 专属 `LogbookFilterBar`（范围分段/项目筛选/重置/摘要）、`LogbookColumnHeader`、34 高 `LogbookDayHeader`、`LogbookRow`（元信息槽/独立标签列/完成时刻/恢复+更多），store 新增 `logbookRange`/`logbookProject`/`logbookSummary` 并接入 `visibleTasks` 过滤；空态按筛选/未筛选分支。Rune 普通列表 20px 勾选、多选左缘优先级条、完成闪底 0.20、GPUI 同源元信息图标与标签混色、行尾 SUNRISE/专用激活色/动态无障碍名、空态分 GPUI 文案与操作。验证：Rune 297 tests / clippy / fmt 0、style 142/142；NSH 全量 **165/165**、check 0 error、style 79/79；三壳门禁全绿。
- **W2 片四 NSH 未分组视图 + Rune 字体族下拉**：NSH 新增 `ungrouped` 视图键（`visibleTasks` 按无项目过滤）、侧栏「未分组」入口（Inbox 图标 + 未分组计数）与持久化恢复、补 `Inbox` 图标与新用例；Rune 外观页字体族改 `font-family-select` 下拉（系统默认 + 常见系统字体 + 当前自定义值，选中即应用/落盘/镜像共享键）。验证：Rune 297 tests / clippy / fmt 0、style 143/143；NSH check 0 error、定向 1/1、style 80/80；三壳门禁全绿。
- **W5 片一 NSH 设置跨分区搜索 + Rune 关于页左导航**：NSH 新增 `settings_catalog.ts`（13 分区 120+ 项/关键词）与内容区顶部设置搜索框、分组结果、点击跳转与空结果态，新增无头用例；Rune 关于页改 208 左导航 + max1000 内容列 + H1 24 置顶，撤分段页签、补三枚 about 图标并修 900×600 变更行换行溢出。验证：Rune 297 tests / clippy / fmt 0、style 144/144；NSH check + 定向 1/1、style 81/81；三壳门禁全绿。
- **W5 片二 NSH 关于页内容对齐**：应用信息改 GPUI 品牌头（64 图标/循迹/定位/版本/链接）+ 6 行信息卡 + 更新与运行时 + 产品能力；更新日志全版本分类计数与每条分类胶囊；开源许可改 10 项可点清单（主页链接 + 许可 pill）；开源组件补筛选/排序/展开详情（打开主页/复制链接）；`nsh.json` 开 `openUrl` 能力。验证：Rune 297 tests / clippy / fmt 0、style 144/144；NSH check + 关于两项通过、style 82/82；三壳门禁全绿。
- **W4 片一 NSH 菜单几何 + Rune 搜索/命令面板动效**：NSH 下拉菜单/子菜单/右键菜单统一 8 圆角（min-w160/max-w420）、行 30 高 r4 px8 14px，Dialog 12 圆角，右键菜单补「快捷优先级」「快捷日期」分组与 28×28 快捷钮；Rune 搜索/命令面板入口加 scrim 淡入与卡片 200ms 淡入 8px 上移。验证：Rune 297 tests / clippy / fmt 0、style 145/145；NSH check + 右键 2/2、style 83/83；三壳门禁全绿。
- **W3 片一 看板/四象限对齐**：Rune 看板列宽 288→248、列改透明列（7px 点 + 12 semibold 标题 + 11 faint 计数）、卡片 10 内距/6 间距/12 标题；四象限去外层卡头（页工具行已承载标题）、象限格改 8 圆角 1px 描边 card 底 + 顶缘 3px 带 + 18 徽标（18% 象限色底）+ 14 semibold ink 标题 + 12 semibold 计数，两行等高自适应铺满。NSH 看板列 260→248 去圆角灰底、卡 18→8 圆角/6 间距/12 标题、拖拽预览 8 圆角；四象限格改 8 圆角去阴影 + 顶带 3px + 18 罗马徽标 + 14 semibold 标题。验证：Rune 看板 5 / 矩阵 4 定向测试通过、style 146/146；NSH check 0 error、看板 7 项通过、style 84/84。
- **W5 片三 设置/关于内容细节**：NSH 外观页主题模式改行式「主题模式」标题 + 卡片尾「设置文件：…/ui_preferences.json」脚注；数据分区去重复 H1（`DataSection` 在前、`通用` 改分组小标题，仍保开机自启/单实例/全局热键）。Rune 关于应用信息补品牌头（64 徽标/循迹/定位/版本/MIT/源码仓库/开源许可链接）与「应用名称/界面框架/数据策略」信息行，链接行可换行防大字号溢出。验证：Rune 297 tests / clippy / fmt 0、style 147/147；NSH check + 外观/系统集成 2 项通过、style 85/85；三壳门禁全绿。
- **W2 片五 详情单行头与分区顺序**：NSH 详情去掉 44px「任务详情」栏，勾选/任务标题输入/收藏·我的一天·复制·删除/1px 分隔/关闭合并为 GPUI 单行头（保留 `detail-title` 与无障碍名，`detail` 9 项用例全过）。Rune 详情头间距改 px16 pt16 pb12 gap12、我的一天改 SUNRISE 图标与动态文案、动作组与关闭间补 1×14 分隔；分区顺序重排为 属性→描述→子任务→标签→附件→提醒→关联→评论→活动。验证：Rune 297 tests / clippy / fmt 0、style 148/148；NSH check + detail 9/9、style 86/86。
- **W3 片二 统计页对齐 GPUI**：Rune 统计页改 5 张 128 高 vitals 卡（今日/全部任务/完成率/逾期/收藏，色点+28px 数值+副文+七柱迷你柱）+ 连续完成/近 30 天完成分隔条，删独立近 7 天柱卡；热力格 11px/间距 2/圆角 2、行标改周一/周三/周五，星期分布改 96 高竖柱，分布卡补计数胶囊并统一项目→优先级→星期顺序。NSH 统计页重写为固定页头（统计/完成趋势与分布）+ 1000 宽内容区 + 同款 VitalCard/热力格/项目·优先级·星期分布（双段条、年份下拉+前后年、空态占位）。验证：Rune 统计定向 3/3 + style 149/149；NSH check 0 error + style 87/87。
- **W4 片二 NSH 搜索 2.0/命令面板 2.0 顶置浮层**：搜索与命令面板由居中 Dialog 改为 560 宽顶置浮层（全窗 scrim、top 84/96、8 圆角、44 高无边框输入行 + Esc 键帽、底部提示行）；搜索补最近搜索（8 条持久化/清空/重搜）、分类滑块（全部/任务/项目/评论/标签 + Ctrl+1–5）、关键词高亮、标签结果、「在列表中查看全部」；命令面板补 GPUI 分组命令表、子序列模糊匹配 + 命中高亮、最近任务 5 条、最近命令跨会话记忆（`orbit_recent_commands`）、36 高结果行与选中左缘指示条。验证：NSH check 0 error、搜索/命令面板/键盘导航 3 用例通过、style 88/88。
- **W5 片四 快捷键列序与测试数据冷静期**：Rune 快捷键卡键帽左列 128 + 动作右列（保留 `setting-*` 定位）；NSH 快捷键键帽按 `+` 拆片（22 高/4 圆角/底边 2px）、Dialog 支持 `confirmDisabled`，测试数据第 2 步确认加 3 秒倒计时冷静期并清理定时器。验证：Rune 快捷键定向通过 + style 150/150；NSH check 0 error + 测试数据/快捷键用例通过 + style 89/89。
- **W6 片一 NSH 应用内减少动效覆写**：kit 原语（按钮/图标钮/开关轨道与拇指/菜单弹层/色点/对话框/Spinner）改读 `appReduceMotion()` 合成偏好，开启时置 `transition-none`、对话框动画 `none`、Spinner 冻首帧。验证：NSH check 0 error + style 90/90。
- **W7 片一 终验收口**：Rune 关键词卡紧凑档/桌面档键帽列 `clip_x` 修大字号横向逃逸、`StatsWeekCache` 别名过 clippy；NSH 全量套件两处列表虚拟窗顺序依赖改搜索定位 + 快速添加「未分组」选择器消歧。终验：Rune 297 tests / clippy / fmt 0、style 150/150；NSH 167/167 tests、check 0 error、style 90/90；几何/入口/跨壳/无界门禁绿；`three-shell-parity` 24/25（并发 GPUI 提交漂移，如实登记）。
- **已知缺口入账**：NSH 侧栏「未分组」虚拟项、减少动效全局 CSS 覆写、设置跨分区搜索、标签管理独立弹层、逐页内部结构、统一弹簧/时间线与性能终验仍待 W2–W7；均记入 `docs/76` 台账，不写成平台边界。
- **W2 片一 回收站双壳对齐 GPUI**：Rune `views/trash.rs` 重写为页头 40 + 批量条 + 固定 44 行（24 勾选槽/标题/150 宽保留期/28 高按钮）+ 空态；状态层补 `trash_selected`/`trash_anchor`、Shift 区间、批量恢复/彻底删除（3s 冷静期 + 5s 撤销窗）、刷新与无过期项只提示；`logic::trash_expires_label`、`widgets::ActionKind/action_button_sized`、GPUI 口径 `empty_state` 与 `icons::TRASH` 同步落地。NSH `views.tsx` 同结构重排、`store.ts` 补 `refreshTrash`/`restoreTasks`/`purgeTasks`、`kit.tsx` 增 `danger-ghost`/`row`/Icon `xl`、`trash.ts` 补保留期摘要并统一缺失时间 `—`。验证：Rune `cargo test --lib` **297 passed**（+2 回收站用例）、clippy/fmt 0、style audit 141/141；NSH `nsh check` 0 error、`nsh test --filter trash` **3/3**、style audit 77/77；三壳门禁全绿。

### CMP 第四十八轮端到端交付：依赖最新线 / 参考交互 2 / 运行时性能 5.0（2026-12-30）

- **依赖最新线**：Miuix 全家桶 `0.9.5-rc06 → 0.9.5-rc07`（Maven Central 2026-12-29，7 模块同版本），其余依赖线上核验均最新稳定线；新增 `scripts/deps-check.mjs` 依赖新鲜度巡检（SemVer 预发布排序/稳定与预发布通道规则/7 模块版本交集/fail-closed，18 项正负向自检），`--check` 实跑 13 项 `DEPS_LATEST_OK`；`parity-report` 13→**14 项**门禁、`mobile-cmp-nightly.yml` 每日实跑 `deps-check --check`、`release-readiness --self-test` 11→**12 项**。
- **参考项目交互 2**：外观页「触感反馈」总开关（`AppSettings.hapticFeedback = true`，本机偏好/导入保留/旧数据默认）经 `gateHapticFeedback` + `LocalHapticFeedback` 全链路门控（含 `scrollEndHaptic`）；页头双击回顶（`OrbitTopBarScrollBus`/`OrbitTopBarScrollEffect`，任务列表/侧栏/设置/搜索四主滚动页）；Miuix `scrollEndHaptic()` 滚动尽头触感；`Round48FeatureTest` 3 例 + `Round48FeatureUiTest` 2 例。
- **运行时性能 5.0**：根装配摘要 `HomeSummary` 直读 `StatsAccumulator` 直方图 O(1)（底栏/导航栏今日角标、启动器角标、每日摘要），20k **14,125×** / 100k **18,275×**、编辑后 0.11/0.35ms；`SearchPinyinCache` 增标题+评论字符/二元组 posting（`IntArray` 源下标 4B/项）与 `candidates()`，20k **386×** / 100k **972×**（多次实测 972–1,058×；1.86ms → 0.0019ms）、索引 13.15MB/构建 385ms；记分板扩至 **166 条 gate** / `requiredMetrics` 110 / 自检 **27/27**，`Round48RuntimeTest` 3 例。
- **验证**：`desktopTest --rerun-tasks` **509/509 ×2**（143 suites，0 fail / 0 skip，11m51s / 11m32s）；14 项静态/发版门禁 ×2 全绿；`deps-check --check` `DEPS_LATEST_OK`；`parity-report` 14/14 → `docs/对齐报告-CMP-2026-12-30.md`；构建冒烟 Debug APK **24,963,129 B** / Release unsigned **4,230,076 B** / desktop app **137,413,866 B（246 文件）**；满分验收矩阵 40/40 → `docs/满分验收矩阵-CMP-2026-12-30-round48.md`；详见 `docs/PLAN-2026-12-30-round48.md`。

### GPUI R72 三线 1000× 升级：收口（2026-12-30）

- **三线交付**：步骤一运行时性能（项目/未分组反查索引 + 投影热路径去 chrono，`projectFilterSpeedup` 20k **16,320×** / 100k **87,308×**、`projectProjectionSpeedup` 100k **6,284×**、`labelProjectionSpeedup` 100k **8,870×**）→ 步骤二功能覆盖（列表关键词拼音全拼/首字母 + 勾选框 Shift 区间多选）→ 步骤三 UI 表现力（跨视图完成反馈 + 详情/设置切换轻过渡）；每步独立分支提交并 `--no-ff` 合入 `main` 推送（`c3f952a` / `e4682f3` / `e437a38`）。
- **验证**：`pure_logic` **235 passed**、`workflow` **4 passed**、`ui_behavior` **29 passed**、`fmt -- --check` 0、`clippy --lib -- -D warnings` 0、`gpui-style-audit` **128/128**、`gpui-scorecard --gate` / `--self-test` 绿、`gpui-gate` 14 项、`gpui-parity` 137/24/15、`parity-report` 14/14、`audit-unbounded` 0 违规；详见 `docs/75_gpui-r72-three-line-upgrade-2026-12-30.md`。

### GPUI R72 步骤三：UI 表现力——跨视图完成反馈与详情/设置切换轻过渡（2026-12-30）

- **跨视图完成反馈**：新增 `OrbitApp::completion_flash_seq` 统一判据，看板卡片与四象限行接入 220ms 强调浅底淡出（与列表行同口径），并修正列表行 `completion-flash` 原先取反的 `done` 条件。
- **切换轻过渡**：`ui/motion.rs` 新增 `SWITCH_MS=160` 与纯函数 `switch_reveal`（0.60→1.0 不透明度 + 4px 上移、越界夹紧）；详情面板换任务按 `task_id` 键、设置换分区按分区键挂同档过渡（减弱动效跳过）。
- **验证**：`pure_logic` 新增 `switch_reveal_light_transition_primitive`（**235 passed**）；`ui_behavior` **29 passed**；`gpui-style-audit` **128/128**；fmt/clippy 0。

### GPUI R72 步骤二：功能覆盖——列表关键词拼音全拼/首字母 + 勾选框 Shift 区间多选（2026-12-30）

- **拼音检索通道**：`TaskSearchIndex` 为标题追加拼音二元组（全拼 + 首字母，与字符二元组共用 posting 表、键空间天然不重叠）；新增 `logic::{title_pinyin_matches, keyword_matches}` 作为索引校验与全量扫描可见性的单一判定（标题/描述子串 + 纯 ASCII 字母查询的标题拼音）；`searchIndexSpeedup` 保持 **4,826× / 33,547×**，100k 索引常驻 21.86MB / 构建 129.85ms 在阈值内。
- **勾选框 Shift 区间多选**：列表/表格/看板/四象限勾选框 Shift+点击统一走 `select_range`（新增 `select_range_public`），与快捷键手册口径一致。
- **验证**：`pure_logic` 新增 `search_index_pinyin_full_and_initials_match_list_scan`（**234 passed**）；`gpui-style-audit` **127/127**；fmt/clippy 0。

### GPUI R72 步骤一：运行时性能——项目/未分组反查索引与投影热路径去 chrono（2026-12-30）

- **项目反查索引**：`Snapshot` 新增 `project_task_index` / `ungrouped_task_index`（装载同批构建，本地插入/`swap_remove` 删除/更换项目按差量维护），项目/未分组视图投影改走候选集（含后代项目作用域合并升序 + `snapshot_rev` 缓存），不再全表逐任务判 `project_id`。
- **投影热路径去 chrono**：`date_utils::now_ms` 直读 `SystemTime`、`local_today_zero` 250ms 线程本地缓存（当日最后 500ms 失效保跨午夜精确）、`QuickViewBounds` 线程本地缓存；候选投影单次 ~3.3µs → ~0.16µs。
- **记分板与门禁**：新增 `projectFilterSpeedup`（20k/100k）与 `projectProjectionSpeedup`（100k）≥1000× 硬门禁及源码守卫；`pure_logic` 新增投影对拍（**233 passed**）、`workflow` 扩展项目索引不变量与项目迁移对拍（**4 passed**）。

### Rune 三线 1000× 升级：步骤四 功能覆盖——视图选项浮层与键盘闭环（2026-12-29）

- **视图选项浮层**：`State::{open_view_options, move_view_options, activate_view_option}`（布局 5 / 密度 3 / 隐藏已完成 / 显示详情共 10 槽位）；`on_key` 键盘闭环 Esc/Enter/↑↓/Home/End；页头「更多」新增「视图选项…」入口、全局快捷键 `Ctrl+Shift+V`、快捷键手册补录。
- **浮层 UI**：`app.rs::view_options_modal` 接入 `modal_root` 居中卡片（分段标题 + 当前档主题色勾选 + 键盘选中行 `accent_soft` 底 + accent 描边），鼠标/键盘同一状态路径；密度/隐藏/详情保持展开，布局档选后收起并走方向揭示。
- **验证**：新增 `view_options_keyboard_closed_loop_primitives`（`cargo test --lib` **293 passed**）；`rune-style-audit` 137→**141/141**；clippy `-D warnings` / rustfmt 0。

### Rune 三线 1000× 升级：步骤三 UI 表现力——弹簧/方向转场与完成反馈（2026-12-29）

- **动效原语**：`theme.rs` 新增 `MotionDirection`、`spring_progress`（ζ=0.72/ω=8）、`spring_slide_offset`/`slide_only_offset`、`pop_scale`、`flash_opacity`、`reveal_progress`/`reveal_running` 与 `REVEAL_SECS/CALENDAR_REVEAL_SECS/COMPLETION_FLASH_SECS` 常量（对齐 GPUI R67/R68）。
- **方向感知揭示**：`State::set_view_mode` 统一分段/命令/`Ctrl+Tab` 入口并记录方向；`todo_page` 280ms 弹簧横移 12px；`State::calendar_nav` 统一日历前后翻页/滚轮并驱动 `calendar-card` 180ms 方向揭示；`poll` 在动效窗口内续帧。
- **完成反馈**：`toggle_complete` 记录 `recent_completion`，列表行 220ms 浅底淡出 + 勾选框中心弹跳缩放，取消完成/减弱动效不播。
- **验证**：新增 2 项动效纯函数/状态用例（`cargo test --lib` **292 passed**）；`rune-style-audit` 129→**137/137**（8 项新守卫）；clippy `-D warnings` / rustfmt 0。

### Rune 三线 1000× 升级：步骤二 关键词倒排索引与统计写后增量（2026-12-29）

- **关键词倒排索引**：新增 `apps/desktop-rune/src/search_index.rs`（字符二元组 `u64` 键 → `u32` 槽位 posting、`GramHasher`、槽位双向映射与空闲复用、候选后用 `logic::contains_ci` 精确校验）；`Snapshot` 懒构建（首次 ≥2 字符搜索才付费）、`apply_detail_row` 增量替换、`remove_tasks_tracked` 按 swap_remove 语义同步槽位、首位插入/retain 路径丢弃懒重建；`State::rebuild_rows` 关键词 ≥2 字符直接走索引候选（1 字符回落全量扫描）。
- **统计写后增量**：`service::stats_aggregate_with_index` + `State.stats_index` + `Msg::Stats` 携带 `(StatsAggregate, StatsIndex)`；所有本地任务写路径采集前后 `StatsTaskFact` 生成 `StatsTaskChange` 调 `StatsIndex::apply_task_change` 增量维护 `stats_data`（分配 0B），不支持时显式失效并在统计页自动重拉；项目域 patch/整快照替换同步失效。
- **实测（1000/20000/100000 夹具）**：`searchIndexSpeedup` 4,224.6× / 37,958.7×；`searchIndexBuildMs` 35.23 / 191.81ms；`searchIndexBytes` 2.08 / 10.48MB；查询分配 40B；`statsAfterToggleSpeedup` 1,544.5× / 22,204.7×；`statsAfterToggleAllocRatio` 2,083,858× / 7,989,866×；`RUNE_SCORECARD_OK` + `--self-test` 全过；`cargo test --lib` **290 passed / 0 failed**（新增 4 例）；clippy `-D warnings` / rustfmt 0。

### Rune 三线 1000× 升级：步骤一 运行时写路径 O(1) 化与记分板门禁（2026-12-29）

- **增量计数/今日条原语**：`apps/desktop-rune/src/logic.rs` 新增 `TaskCountFact` / `TaskCountDelta` / `task_count_delta`（零堆分配，覆盖全部侧栏计数、项目未完成计数与今日条）与 `refresh_task_ref`（单行刷新 `TaskRef`，未变文本复用 `Arc`、零分配）；`now_ms` 改直读 `SystemTime`，`local_today_zero` 加 250ms 线程本地缓存并在当日最后 500ms 主动失效（跨午夜精确重算）。
- **Snapshot/State 写路径**：`patch_from_detail` / 批量 patch / upsert / remove 全部改用增量计数，不再写后全表 `recompute_counts`；`remove_tasks` 改 `remove_tasks_tracked`（`swap_remove` + 搬移行下标修正 + 增量计数，返回摘除下标序列）；`State::rebuild_rows` 对单任务 patch 用 `refresh_task_ref` 原地刷新基线行、删除按同序 `swap_remove` 同步 `base_refs`、乐观 `task_mut` 写入前记录计数事实并在重建入口统一结算；项目域 patch 不再重扫任务表；`today_load_cache` 直取增量维护的 `Snapshot.today_load`。
- **记分板与门禁**：新增 `examples/scorecard.rs`（无窗口 `GlobalAlloc` + `dev_seed_api` 夹具 + 均摊计时）、`perf-metrics/rune-scorecard.mjs`（`--gate/--self-test/--check/--record` + 源码守卫）、`perf-metrics/rune-scorecard-baselines.json`；`Cargo.toml` 新增 `[profile.scorecard]`；CI `perf-gate` 增挂 Rune 记分板门禁与自检。
- **实测（Windows 11，1000/20000/100000 夹具）**：100k `localPatchSpeedup` **1,710.8×**、`localDeleteSpeedup` **5,637.3×**；`summaryAfterWriteSpeedup` 42,228×（20k）/ 275,376×（100k）；`taskRefRefreshSpeedup` 2,619,155× / 11,479,562×；`taskRefRefreshAllocRatio` 7,359,492× / 36,621,228×；`RUNE_SCORECARD_OK` + `--self-test` 全过。测试 `286 passed / 0 failed`（新增 5 例）；`rustfmt --check` / clippy `-D warnings` 0。

### 加载指示器修复与 HyperOS 口径四壳统一（2026-12-29）

- **P0 修复（分诊巨型加载动画）**：`apps/desktop-gpui/src/ui/spinner.rs` 旧实现拼 SVG 弧时 `arc_to` 终点漏加圆心，lyon 按 SVG 规范在「端点距离 > 2r」时把半径放大到半弦长——14px 转圈被放大成覆盖窗口的巨型蓝盘（分诊/筛选器/标签/设置/退出同步遮罩等所有 `spinner` 调用点均会触发，分诊打开最显眼）。重写为 canvas 内四段三次贝塞尔闭合圆（径向误差 < 0.03% 半径），全部坐标由 `bounds` 显式推导，严格收敛在 `size × size` 占位内；不再使用 `arc_to`。
- **HyperOS（澎湃 OS）口径统一**：转圈改为 `MiuixInfiniteProgressIndicator` 同款「静止细环 + 环内绕行实心点」（不画进度弧）：描边 = 边长 8%、环半径 = (边长 − 描边) / 2、点半径 = 边长 10%、点心轨道 = 环半径 − 2 × 点半径、环与点同色实心、点自 3 点方向顺时针 800ms 线性一圈、多实例共享全局相位；减少动效只画静止首帧。GPUI 新增 `spinner_colored(color, size)` 供主色按钮/深底显式传前景色。
- **GPUI 全壳盘查收敛**：项目回顾「正在检查待回顾项目…」、统计「刷新中…」、详情关联任务「搜索中…」、设置页冲突记录/模板列表/通知历史/诊断快照/云端孤儿扫描/同步账本/云端备份/检查更新/下载更新/CSV 解析等纯文字载入态统一为「HyperOS 转圈 + 文案」（新增 `loading_empty_row`）；新建任务提交按钮不再用 gpui-component 内置 Loader 图标缓动旋转，改本仓转圈（`on_accent`）+「创建中…」；启动检查数据库卡片补 18px 转圈。确定进度条（`widgets::progress`）与内容占位骨架（`skeleton::pulse`）按语义保留。
- **其余桌面壳同步（用户确认全部桌面壳）**：
  - Tauri：`components/ui/spinner.tsx` 几何与周期改 HyperOS 口径（轨道 1.92 / 环半径 11.04 / 点半径 2.4 / 轨道半径 6.24、环改实心同色、`motion-reduce:animate-none`），`index.css` `--animate-orbit-spin` 1.2s → 0.8s，单测同步；全壳既有 `<Spinner>` 调用点随原语生效。
  - Rune：`ui/widgets.rs::ring_spinner` 由「36 淡点轨道 + 12 点 90° 弧」改为静止细环（圆角边框）+ 环内绕行实心点（800ms 相位不变）；云备份列表/CSV 预览/规划今天加载行、启动检查页、搜索等待态补转圈。
  - NSH：`app/kit.tsx` 新增原生 Canvas `Spinner`（signal + rAF 推进相位、800ms、`reduceMotion()` 时静止首帧、减少动效/卸载自动停帧）；启动/退出同步遮罩/详情/统计/全局搜索/CSV 导入/节假日进度/开源清单/更新日志等加载态替换原线性 `ProgressIndicator variant="infinite"`（`ProgressIndicator` 的 infinite/circular 分支也统一委托 `Spinner`，确定进度 linear 不变）。
- **文档**：新增 [`prd/gpui-hyperos-spinner/`](prd/gpui-hyperos-spinner/)（需求 + 设计 + 全壳盘查清单）；`docs/05` 的 `OrbitSpinner` 口径同步为 HyperOS / miuix 800ms 实心细环 + 点。
- **验证**：GPUI `cargo fmt --check` 0 / `clippy --lib -D warnings` 0 / `pure_logic` **231 passed**（含新增 3 项几何用例：比例、轨道、四方位偏移、极小尺寸下限）；实机目检示例截图确认分诊样卡内 14px 细环 + 点正常、无溢出图形，相隔 350ms 两帧像素差 450px（圆点绕行）；Tauri `typecheck` + `pnpm test` 78 文件 / 840 用例全过；NSH `nsh check` 0/0（`nsh test .` 164 项中 2 项与本批无关的既有用例失败如实登记）；Rune `cargo check --all-targets` 0（`cargo test --lib` 282 passed，1 项与本批无关的 service 同步解锁用例失败如实登记）；`gpui-style-audit` 126/126 / `rune-style-audit` 129/129 / `nsh-style-audit` 76/76 / `cross-shell-geometry` / `ui-entry-parity` / `audit-unbounded --gate` 全绿。

### GPUI R71：gpui-kit 1.2.0 追新 / 功能对齐审计 / UI 优化 / 渲染热路径（2026-12-29）

- **技术栈追新**：`gpui-kit 1.1.0 → 1.2.0`（crates.io 最新；`gpui 0.3.0` 维持最新官方后端），同步 `gpui-base`/`gpui-component`/`gpui-kit-assets` 1.2.0 与传递 `gpui-fast 0.1.25`（官方后端不编译）；关于页 / core OSS / docs/20 / `parity-report` 引擎项全链同步并逐条核对 1.2 行为变更（无 API 删除、无需迁移调用点）。修复主线撤除状态栏后 `gpui-style-audit` 仍校验 `STATUS_HEIGHT` 的陈旧红（124/125→124/124）。
- **功能对齐（Tauri 基准）**：复核顶层/设置 14 分区/详情 9 区块/视图/快加 NLP/模板/筛选/回顾/分诊/同步备份/诊断更新/托盘自启热键——无遗漏功能点；核心 API 对齐 138/23/15。修复缓存标题栏/页面动作行丢原生 `WindowControlArea` 命中（`ViewElement::cached` 复用帧不重放 `window_control_hitboxes`；标题栏与动作行改回根视图每帧绘制并恢复 `window_control_chrome_is_not_cached` 回归测试）；列表隐藏态行尾「我的一天/收藏」改 `tab_stop(false)`，不再落隐形 Tab 焦点。按 Arke 现有 UI 保留（不恢复已撤的预设/自定义强调色 UI）。
- **UI 优化**：列表行元信息标签/项目名优先收缩（min 36/48）保留右侧提醒/截止；表格默认列宽 项目 120 / 标签 140 / 开始 120 / 截止 120 / 时长 52 完整显示中文项目与相对日期；详情 348 窄面板标题 `line_clamp(3)` 完整展示常见标题；Logbook 标签列按枚数自适应 156/78/56；行键盘焦点补 2px 内描边环。debug 实机隔离数据 10 场景截图目检通过（本机 `docs/screenshots/gpui/2026-12-29-r71/`，不入库）；`check-geometry` OK ×2。
- **性能优化（渲染热路径）**：项目/标签共享映射值改 `SharedString`（行渲染按 id 取用只增引用计数）；新增 `task_labels_shared` 单趟只收集前 2 枚标签并返回总数，列表/表格/Logbook/日历/矩阵 5 处热路径复用；`gpui-style-audit` 新增共享文本守卫（126/126）。
- **验证**：`cargo fmt --check` / `check --bins --examples` / `clippy --lib -D warnings` 0；`pure_logic` **221** / `workflow` **4** / `ui_behavior` **11**；`gpui-style-audit` **126/126**；`gpui-parity` 138/23/15；`parity-report` **14/14**；`gpui-scorecard --self-test` / `--gate` 全绿；`gpui-gate --gate` 14 项；`audit-unbounded --gate` 0 违规；release `orbit-gpui.exe` **39,112,704 B（37.30 MiB）** + `check-geometry` OK ×2 + 20k `perf-probe` 首帧中位 376ms / WS 85.7MB（sanity，不改基线）；UIA `e2e-smoke` 因当前会话 `SendKeys` 拒绝访问（环境边界）未取得 21/21，如实登记；详细交付记录见 [`docs/73`](docs/73_gpui-r71-three-line-upgrade-2026-12-29.md)。

### Rune / NSH 对齐 GPUI 视觉真值 + 两壳追新（2026-12-29）

- **口径**：`apps/desktop-gpui` 源码（`skin.rs` / `theme.rs` / `ui/tokens.rs` / `ui/settings.rs` / `ui/segmented.rs` / `views/table.rs`）成为唯一视觉真值，Rune 与 NSH 逐项复刻；详细记录见 [`docs/72`](docs/72_rune-nsh-gpui-parity-2026-12-29.md)。
- **令牌/色板**：Rune `theme.rs` / `ui/tokens.rs` 与 NSH `themes/orbit.json` + `app/theme.ts` 全量换为 Arke（浅色 Feishu `#f5f6f7/#1f2329/#646a73/#8f959e/#dee0e3/#3482ff/#d93025`、深色 Linear `#0e0e10/#161618/#1d1d20/#ededef/#a0a0a8/#277af7/#5daaff/#f2784b` + 扩展色逐项对齐）；形状 4/8/12/999、字阶 11/12/14/15/20/24、控件 32/26/30/24、行高 32、表头 30、Logbook 日头 34、设置行 68；字号档 Arke 五档 `12/13…16/13`；旧主题预设/自定义强调色入口保留兼容但不再生效（`with_preset`/`with_accent` no-op、NSH `themeTokens` 恒空、外观页撤预设/自定义主题 UI）；Rune 补 `paper_gap`/`paper_radius`/`list_inset`/详情与侧栏宽度解析/覆盖抽屉判定等 Arke 几何函数，NSH `layout.ts` 同步补齐。
- **Rune 壳层与页面**：标题栏 48 + 居中搜索 30% 视口 clamp 280–480（control 面 + 1px 描边、聚焦/填充强调色、`Ctrl+F` 键帽）+ caption 32×32 圆角 8 间距 2 贴右 8（关闭钮走主题 danger）；平面侧栏 248/52 内缩 8、行 32 圆角 8 中性选中 + 描边、底部 32×32 页脚图标钮；纸面右/下留 4 圆角 8 stroke+layer+轻投影；**撤底部状态栏与顶部页签**；设置页重排为 GPUI 外壳（左导航 208 / 内容列 max 1000 / px24 / 搜索入内容顶部 / 分区名 24·600 页标题）+ 新增第 14 分区「测试数据」（dev seed 从诊断迁入）；**表格视图重写为 GPUI 结构**（标题弹性列 + 5 可选列 项目/标签/开始/截止/时长 + 尾部 160 排序/列显隐菜单 + 右缘列宽热区 + 表头 34 无分隔线，列宽偏好 5 列）；列表/矩阵极端窄窗 `clip_x` 收口；todo 表格铺满纸面；分段控件选中 ink + 选块抬起；原语（按钮/图标钮/侧栏行/计数胶囊/柔和胶囊）逐项对齐。
- **NSH 壳层与页面**：主区纸面卡片（`mr/mb 4` 圆角 8）+ `bg-background`；**撤 StatusBar 与 BottomNav**；侧栏常驻（<1200 自动 rail，不在窄窗隐藏）；标题栏品牌 248「循迹」+ 搜索 30% + 窗控 32×32 圆角 8 间距 2 贴右 8；设置导航 208 / 内容 1000 / px24；kit 字阶·按钮（8 圆角主蓝主操作）·图标钮（透明底圆角 8）·输入框·SearchBar 改 Arke；设置补第 14 分区「测试数据」与标签新建入口；quick add 提交失焦（GPUI/Rune 同口径）；无头用例同步新选择器/几何。
- **门禁校准**：`cross-shell-geometry.mjs` 重写为「GPUI 源码 → Rune + NSH」38 项几何/控件/字阶/圆角 + 亮暗色板 48 项逐字段；`rune-style-audit.mjs` 重写为 Arke 对照审计 129/129；`nsh-style-audit.mjs` 76/76；`gpui-style-audit.mjs` 121→125（并入 R71）；`ui-entry-parity.mjs` 三壳 14 分区（14/14/14）；`nsh-parity.mjs` 白名单与锚点校准。
- **上游追新**：Rune / Rune Kit dev `ea6b329c` → **`3a1c368d`**（2026-12-29 01:57 +1100，Cargo.toml 五处 rev + Cargo.lock + 关于页 OSS 版本）；NSH 维持最新 nightly `0.11.1 (5bed94a 2026-12-28)`。
- **验证**：Rune `fmt -p orbit-rune` 0 / clippy `-D warnings` 0 / `cargo test --lib` **281 passed ×2**；NSH `nsh check` ok（0/0）/ 无头用例 **164/164**；静态门禁全套两遍全绿；分支 `rune/gpui-visual-parity` rebase 到 main（含 CMP R47 / GPUI R71）无冲突后合入 main 推送。

### Rune / NSH 续：列表双行 56 / 设置分组 / 上游 4cade4172（2026-12-29）

- **上游追新**：Rune / Rune Kit dev `3a1c368d` → **`4cade4172`**（2026-12-29 01:35 UTC 最新 dev；Cargo.toml 五处 rev 同步，关于/诊断 OSS 版本串 `dev 4cade417`）；NSH 为最新 nightly `0.11.1 (5bed94a 2026-12-28)`，`nsh check` ok（0/0）。
- **Rune 列表/页面**：普通列表改 GPUI R71 双行留白行（高 44/56/64，标题 15 MEDIUM + 元信息 12 muted 顺序：逾期→标签≤2→描述/重复/关联→项目→提醒→截止→完成度→时长；左 32 勾选槽（优先级色描边）、右 56 槽位我的一天/收藏悬停显现）；普通列表撤嵌套卡片与列头，Logbook 保留列式账本 + 列头（行高 24/32/40）；表格/回收站/日历改用 `row_height`（日历任务行 44）；表格默认列宽对齐 GPUI R71 120/140/120/120/52（窄窗 clip_x 收口）；看板列宽 288；字体回退链对齐 GPUI；主按钮/ghost/空态 CTA 改 Arke 8 圆角实心强调色；页工具行视图分段改 Arke 32 轨道 / 28 选项 / 6 圆角选中片 + 阴影。
- **Rune 设置页**：去卡内 15px 标题，改 GPUI `section_card`（卡外 13 muted 说明）+ `group_header` / `group_box`；外观页项与文案对齐 GPUI（主题模式 / 字体族 / 字号 / 字重 / 界面密度 / 减弱动态效果 + 设置文件脚注），数据目录 / 开机自启迁入数据分区；搜索目录同步；设置行分组 key 带行数修复筛选后旧行占位。
- **NSH**：设置分区页标题改 GPUI 24/600/行高 38/下距 8；TaskList 行改 GPUI 双行 56 高（标题 15 + 元信息 12，左 32 勾选槽 / 右 56 我的一天·收藏槽位，悬停显现；撤列表列头；虚拟估高与滚动计算 30→56）；补 `Sun` 图标。
- **门禁与验证**：`rune-style-audit` 129/129（密度双行/表格双断言）、`nsh-style-audit` 76/76（双行 56 与设置标题 24 断言）、`cross-shell-geometry` / `ui-entry-parity` / `rune-parity` / `nsh-parity` 全绿；Rune fmt/check/clippy 0、`cargo test --lib` **281 passed**；NSH `nsh check` ok（0/0）、无头用例 **164/164**（视图高度 832→1400 适配 56 高双行列表挂载窗口，拖拽排序落点改行高 70% 下半区）；详细记录见 [`docs/72`](docs/72_rune-nsh-gpui-parity-2026-12-29.md) §八。

### CMP 第四十七轮：参考项目交互升级 / 常态化自动对标 / 纯 Miuix 纯度（2026-12-29）

- **参考项目交互升级**：外观页新增「底栏样式」三档偏好（`BottomBarStyle`：OS4 玻璃 `GlassNavigationBar` / 悬浮 `FloatingNavigationBar` / 经典 `NavigationBar`，均 Miuix 原语，未知值回落 OS4、本机偏好导入保留）；新增 Miuix 纵向滚动条原语 `Modifier.orbitVerticalScrollBar`（封装 `verticalScrollBar`）并接入任务列表/侧栏/设置主页/搜索四页；任务列表常驻激活筛选摘要条（`ListFilterSummary` 纯函数 + 单维清除 chip + 清除全部）。
- **常态化自动对标与发版门禁**：新增 `.github/workflows/mobile-cmp-nightly.yml`（每日 UTC 18:30 定时 + 手动：全量静态门禁 + 13 项对标报告 + `cmp-scorecard --run --gate`，始终上传报告 artifact 与 Job Summary）；`parity-report.mjs` 扩至 **13 门禁**（新增 versionCode 单调自检、性能探针自检、记分板自检）；`release-readiness.mjs` 增夜间工作流/第 47 轮计划断言与负向自检（10→**11 项**）。
- **纯 Miuix 纯度门禁**：删除 `OrbitComponents.kt` 未使用的 `BasicTextField` 导入；`style-check.mjs` 新增零基线规则禁止 `BasicTextField` 与平台原生对话框/Toast 回流（`basicText=0` / `nativeUi=0`）；依赖 2026-12-29 复核仍为当前最新稳定线（Miuix 0.9.5-rc06 / CMP 1.13.0 / Kotlin 2.5.0 / AGP 9.5.3 / Gradle 9.9.4）。
- **验证**：新增 `Round47FeatureTest` 3 例与 `Round47FeatureUiTest` 4 例；定向 24 例全绿；全量 `desktopTest --rerun-tasks` **501/501 ×2**（140 suites，0 fail / 0 skip，16m05s / 10m33s）；`parity-report` **13/13 ×2**；`release-readiness --self-test` 11 项全检出；`cmp-scorecard --run --gate --record` `SCORECARD_OK`（154 条 gate，recordedAt 2026-12-28T21:51:11.832Z，20k/100k 搜索命中 2,422×/11,910×）；Debug APK **20,509,566 B** / Release unsigned **4,230,301 B** / desktop app **136,580,555 B（247 文件）**；满分验收矩阵 40/40；详细验收见 `docs/PLAN-2026-12-29-round47.md`。

### CMP 第四十六轮：运行时性能 1000× 4.0 / 功能覆盖 3.0 / UI 表现力 4.0（2026-12-28）

- **运行时性能 1000×（4.0）**：`TaskFilterIndex` 扩 status/favorite/myDay/openSubtask/startDay/updatedDay posting 与 `listCandidates`/`conditionsCandidates`/`calendarDay`/`dueBetween`/`stalledOpenCandidates`/`combineAnd`/`intersect`；`OrbitRepository` 新增 `tasksDueOn/tasksDueBetween/tasksForCalendarDay/logbookTasks/savedFilterTasks/savedFilterCount/weeklyReview/pendingReminders/dueReminders` 与 `RelationIndex`（`relationsOf/relationCount` O(1)），`search` 的 `Ids` 分支只校验候选 id、`taskList` 结构化/列表候选剪枝与小候选任务集路径，单任务写统一 `updateTaskInData` 定位表替换、批量/重排/计划应用走 `replaceTasksById`；`CalendarScreen`/`LogbookScreen`/`SavedFiltersScreen`/`WeeklyReviewSheet`/`App.kt` 接入索引路径。记分板 27 新指标 + 30 条 gate（共 **154 条**）`SCORECARD_OK`、自检 **23/23**：搜索命中 20k **1,432×**/100k **10,197×**（门禁 20k ≥500 / 100k ≥1000）、列表结构化未命中 **712×**/**4,215×**、保存筛选器未命中 **12,880×**/**22,078×**、日历空区间 **445×**/**2,389×**（命中 0.61/3.28ms）、Logbook 未命中 **7,973×**/**15,248×**（命中 0.23/0.96ms）、提醒未命中 **20,594×**/**21,826×**、关联查找 **12,469×**/**50,326×**；评论写 0.087/0.111ms（P95 0.135/0.136ms）、单勾选 0.232/1.029ms（P95 0.665/2.387ms）、写放大 10,652×/53,761×；过滤倒排 12.8/34.8ms 常驻 1.02/5.08MB、搜索倒排 33.2/124.9ms 常驻 1.58/8.19MB、heap 28/77MB。
- **功能覆盖 3.0**：拼音/首字母全局搜索（`gen-pinyin.mjs` 生成 `PinyinData.kt`：BMP U+3400..U+9FFF 27648 码位/410 音节；`Pinyin` 纯函数 + `SearchIndex` 按需 `SearchPinyinCache` 与项目拼音缓存 + bigram 负向剪枝；`search` 精确优先去重追加任务/项目/评论拼音命中、上限 20、标题更新重算；搜索空态说明）；桌面列表键盘工作流（`ListKeyboard` 纯函数 + `TaskListScreen` 光标/Shift 范围扩选/x/Enter/Space/Esc/? 接线与滚入高亮 + `ListKeyboardGuard` 焦点感知 Esc 预拦截 + Alt+Shift+O 应用内快速捕捉）；桌面表格七列与排序（`PRIORITY`/`START` 列 + 640dp 横向滚动）；交互长尾（批量动作条「我的一天/收藏」补 `dismiss`、文本输入 5000 字上限与 Ctrl/Cmd+Enter 提交、保存筛选器删除撤销与空态预览）。
- **UI 表现力 4.0**：`orbitTransition<T>` 与减弱动态合规（划线/星标开关/Chip/页头进度/已完成折叠卡/Toast/底栏 pager/日历议程与翻年），拖拽抬起统一 `OrbitMotion.dragLiftScale`；无障碍语义补齐（Chip `selected`+Role、ActionRow 合并按钮语义、月历日格日期描述/`selected`、命令面板行 `selected`+自动滚入+遮罩改兄弟层去语义、Toast `LiveRegionMode.Polite` 与 48dp 动作钮、FAB Role、滑动行隐藏动作层清语义）；`OrbitEmptyState` compact 统一矩阵/看板/表格空态；表格/矩阵星标我的一天与拖拽/侧栏/FAB/OrbitPressable 全部走 `performOrbitHaptic`（`HapticPolicy` 增 `LONG_PRESS`/`PRESS`）；`style-check` 新增裸触感零基线规则（`haptic=0`）。
- **验证**：新增 `Round46RuntimeTest` 4、`Round46FeatureTest` 4、`Round46FeatureUiTest` 3、`Round46ExpressionTest` 1、`Round46ExpressionUiTest` 3 例；全量 `desktopTest --rerun-tasks` **494/494 ×2**（138 suites，0 fail/0 skip）、10 项静态/发版门禁 ×2 全绿、记分板 **154 条 gate** `SCORECARD_OK` 与自检 23/23、Debug APK **20,547,066 B** / Release unsigned **4,197,533 B** / desktop app **136,557,095 B（247 文件）**，详见 `docs/满分验收矩阵-CMP-2026-12-28-round46.md`（外部宿主边界如实登记）；同步修正 `release-readiness --self-test` 陈旧基线变异定位（原首个 `versionName` 命中 `$ab` 区块）为精确改 `measured.environment.versionName`。

### Rune R58 端到端三阶段交付（2026-12-28）

- **上游追新**：Rune / Rune Kit `f4b57769` → 互联网最新 dev `ea6b329c`（2026-12-28 15:22:31 +1100，+1012 提交：`rune-layout`、直接 GPU 后端、文本/渲染/a11y 与滚动/协议修复等）；关于页/诊断/OSS 版本串 `dev ea6b329c`；三阶段计划落 `docs/71`。
- **功能对齐（GPUI 基准）**：待办页底部悬浮快速添加 + 标题组并入页工具行；全局搜索 2.0（分类过滤/最近搜索/关键词高亮/标签组/列表查看全部/行内完成删除）；命令面板 2.0（47 条 CommandSpec、子序列模糊匹配+高亮、跨会话最近命令、设置分区直达）；详情与批量复制任务；界面密度三档 + 应用内减少动效三态 + 连续完成提示；Logbook 2.0（7/30/90 天范围、项目筛选、缓存摘要、行尾恢复/删除）。
- **UI 优化**：悬浮快加弹簧宽度/透明度过渡与减弱动效落位；搜索防抖等待态加载骨架；列表标题关键词高亮；窄窗详情覆盖（可用宽不足 600pt 不挤压列表）；`rune-style-audit` 61→**68/68**。
- **性能优化**：标签反查索引候选 O(K) 裁剪、快速添加解析单条 Rc 缓存；格式/check/clippy 0；`cargo test --lib` **281 passed ×2**；`perf_interact` 20k update p95 idle 0.124 / tapBoard 5.576 / tapList 3.911 / openTask 3.345 / scroll 3.436ms（已回写基线，阈值未放宽）；生产 release `orbit-rune.exe` **56,662,528 B**（sha256 `89afc1d4…`）+ NSIS **18,606,069 B**（sha256 `045d3b38…`）；受限会话 `present_probe` 保留原基线并登记边界。
- 详细验收证据见 [`docs/71`](docs/71_rune-r58-e2e-2026-12-28.md)。

### CMP 第四十五轮：运行时性能 1000× 3.0 / 功能覆盖 2.0 / UI 表现力 3.0（2026-12-28）

- **运行时性能 1000×（3.0）**：新增 `TaskFilterIndex.kt`（项目/标签/完成态/优先级/截止日/提醒附件子任务/完成日 posting + 128 变更 overlay 折叠、`NO_PROJECT∩OPEN` 分诊候选），`OrbitRepository.searchQuery` 与 `taskList(keyword)` 接入候选剪枝（结构化未命中 20k **13,441×** / 100k **76,396×**、关键词过滤未命中 **5,576×** / **14,494×**）；`StatsAccumulator` 扩 `doneByYear`/`openDueByDay`/`openNoDue`/`openWithDue`/`openFavorite`/`openMyDayByDay`/`dueLoadByDay` 直方图与 `todaySummary`/`quickViewCounts`/`doneCountInYear`/`ungroupedOpenCount`，`TodayStrip`/`TaskListScreen`/`SidebarScreen`/`CalendarScreen`/`TriageScreen` 改读 O(1) 摘要（摘要加速比 20k **4,001×** / 100k **18,422×**）；`DerivedIndexes` 懒定位表 + `updateTask`/`toggleDone` 单次数组拷贝 + `SearchIndex.withChanges(changedActiveIndex)` 桶定位提示，100k 单任务勾选 **8.5→1.47ms**；记分板扩 19 条 gate（共 124 条）与第四十五轮源码守卫，`--self-test` 14/14。
- **功能覆盖 2.0**：搜索 2.0（`AppSettings.recentSearches` 跨重启最近搜索、上限 8/去重/清洗、空查询最近搜索列表与单删/清空、7 个快捷筛选 chips、结果计数汇总）；矩阵视图长按多选/点选/勾选与批量条统一（并修复看板/表格/矩阵早退导致批量工具条不可达）；列表筛选弹层新增关键词输入接线 `TaskListOptions.keyword`，即时过滤走倒排候选并可一键清除。
- **UI 表现力 3.0**：新增 `LazyItemScope.orbitItemMotion` 统一列表项淡入/退场/位置弹簧（覆盖主列表/看板/表格/搜索/Logbook/回收站/矩阵 + `contentType`，减弱动态直落）；抽取 `rememberCompletionFlash` 并扩展到看板/表格/搜索/矩阵行；四类行接入 `orbitPressHighlight` 与共享交互源；新增 `HapticPolicy` 纯函数策略（12 动作映射 TOGGLE_ON/TOGGLE_OFF/CONFIRM）接入任务行开关/勾选/看板拖拽/滑动行/日历拖拽。
- **验证**：新增 `Round45RuntimeTest` 3、`Round45FeatureTest` 3、`Round45FeatureUiTest` 3、`Round45ExpressionTest` 1、`Round45ExpressionUiTest` 2 例；全量 `desktopTest --rerun-tasks` **479/479 ×2**（133 suites，0 fail / 0 skip，17m32s / 15m28s）；10 项静态/发版门禁 ×2 全绿；`cmp-scorecard --run --gate` `SCORECARD_OK`、`--self-test` 14/14；Debug APK **20,542,470 B** / Release unsigned **4,148,381 B** / desktop app **136,381,775 B（247 文件）**；`parity-report` 10/10 → `docs/对齐报告-CMP-2026-12-28.md`；满分验收矩阵 **40/40** 见 `docs/满分验收矩阵-CMP-2026-12-28.md`（外部宿主边界如实登记）。

### GPUI 新建抽屉让位标题栏并改为 Arke 浮卡（2026-12-27）

- 新建任务抽屉的遮罩与面板从 48px 标题栏下沿开始（`top(TOOLBAR_HEIGHT)`），不再压住搜索框、窗口置顶与最小化/最大化/关闭按钮及拖动区，补齐与 Tauri Sheet 蓝本 DL-08「抽屉让位标题栏」的偏差。
- 面板改为与纸面/右侧详情栏同源的 Arke 浮卡：右/下留 `paper_gap()`、四角 `paper_radius()`、1px `stroke` 描边、`p.layer` 底、`paper_shadow`、`overflow_hidden`；新增 180ms 右滑 12px + 淡入入场（减弱动效直落，`ui::motion::drawer_slide_x`）。
- 验证：`cargo check --bins --examples`、`clippy --lib -- -D warnings`、`pure_logic` 211（新增 `drawer_slide_in_offset_respects_reduced_motion`）、`check-geometry` 通过；隔离数据目录实机截图（本机留存 `docs/screenshots/gpui/2026-12-27-drawer-fix/`）确认标题栏保持明亮可点、面板圆角与右/下留白对齐纸面。

### GPUI 内容区顶部线条对齐 Arke（2026-12-27）

- 移除待办页工具行（`page_bar`）与任务卡头（`card_header`）的底部分隔线，并撤掉卡头 2px 主题色完成进度线：Arke 纸面只在列头保留一条发丝线；「已完成 N」文本的悬停提示仍给出「已完成 X / Y」。
- 保留列头底线与右侧预览栏左竖线（与 Arke 列头/预览栏一致）；验证 `cargo check --bins`、`clippy --lib -- -D warnings`、`pure_logic` 209、`check-geometry` 通过，隔离数据目录实机截图确认表格/看板视图中页栏与卡头无多余横线。

### GPUI 侧栏页脚对齐 Arke 图标行（2026-12-27）

- 侧栏左下页脚由竖排带分隔线的导航列表改为 Arke `sidebar/foot.rs` 同款横向 32×32 纯图标钮行：左组依次为设置、关于、统计，右端对齐回收站；新增 `ui::shell::nav_foot_button`（圆角 8、悬停洗底、按压态、当前页中性填充 + 1px 描边 + 轻阴影、键盘焦点环），每枚按钮经 `ui::tooltip::trigger` 挂悬停提示，原页头导航行与命令入口不变。
- 验证：`cargo check`、`clippy --lib -- -D warnings`、`pure_logic` 209 通过；隔离测试数据目录实机截图确认四枚按钮悬停提示（设置/关于/统计/回收站）、点击切换与当前页高亮，浅/深色版式正常；`check-geometry` 输出不变。

### GPUI 撤除底部状态栏（2026-12-27）

- 移除右侧内容区底部的 24px 状态栏：任务/未完成/已完成/今日计数与左侧栏完全重复，深浅色在标题栏有切换钮，版本与更新日志从左下「关于」进入，数据库加密状态在「设置 → 安全」查看。列表与卡片直接铺满纸面底部，右下撤销提示条同步贴底对齐普通 Toast（距底 40px），几何探针脚本同步去掉 `status` 项。

### GPUI 已完成视图（Logbook）切换与滚动性能优化（2026-12-27）

- **滚动隔离**：新增 `ChromeKind::ListBody` 独立 `.cached()` 子视图承载虚拟列表、自绘滚动条与 `wheel_glide`（`window.current_view()`），滚轮输入与滑行期逐帧 `cx.notify` 只失效 `ListBody` 子树；原实现把 `OrbitApp` 根 `EntityId` 传给 `wheel_glide`，导致每次滚轮与每帧滑行都重建根视图并连带侧栏、Toolbar、PageBar、StatusBar、Logbook 筛选条整页重渲。
- **勾选动画收口**：任务行 checkbox 的 220ms `task-check-pop` 弹跳从「所有已完成行常驻挂载」改为只命中 `recent_completion` 窗口内的那一条刚完成任务（key 用递增 `seq`），消除滚入视野的历史完成行批量挂载动画并驱动逐帧整页重绘的反馈回路；无标签行不再每帧借 `label_map_shared()`。
- **投影与摘要开销**：`QuickView::Done` 跳过结果必被丢弃的前置 `prefs.sort_key` 排序（避免 Title 档 2 万+ 标题白做拼音转写）；`build_logbook_rows` 由 `BTreeMap` 按天分桶 + 逐组排序改为一趟排序键预计算 + 单次扁平 `sort_unstable_by_key` + 线性扫描分组，并回写 `indices` 与行模型任务顺序一致（完成日倒序 → `done_at` 倒序 → `id` 倒序，`done_at=None` 归「更早」沉底）；摘要改为 `Vec` 排序去重并随 `RowsCache` 只算一次（单次 21,254 条 debug 摘要约 26–28ms，原实现每次整页重渲都重算一遍），项目筛选菜单项改为点开按钮时才构建，不再每帧构建并 clone。
- **业务口径与回归**：Logbook 分组顺序、完成时刻/标签文案、时间范围与项目筛选、行内按钮语义与平滑滚动滑行均保持不变；`pure_logic` 新增 `logbook_projection_order_ignores_prefs_sort_and_unsorted_input`（5 种排序档 × 3 档方向下 `rows`/`indices` 顺序一致）与 `logbook_summary_skips_undone_and_out_of_range_indices`（越界/未完成跳过与空输入）。
- **验证**：隔离干净 worktree 实测 `cargo fmt -p orbit-gpui -- --check`、`cargo check`、`cargo clippy --lib -- -D warnings` 全通过；`pure_logic` 204 通过 / 0 失败（`master_password_setup_unlock_and_clear_roundtrip` 在本机沙箱下触发 SQLite `SQLITE_IOERR_DELETE` / 目录删除 `PermissionDenied`，与本次改动无关，单独跳过登记；`cargo check --all-targets` 的 `orbit-gpui` `cfg(test)` 单 crate 类型检查超 15 分钟未完成，非代码报错，如实登记）。

### GPUI 已完成（Logbook）表格账本型布局重构（2026-12-27）

- **表头与行对齐**：表头与任务行统一 `theme::list_inset()` 水平内缩，勾选/截止/优先级/项目/尾槽共用 `logic::ROW_*` 列宽常量；行尾固定 48px 两枚按钮（普通列表为「我的一天 + 收藏」，已完成页改为常驻「恢复 + 更多」，完整动作与右键菜单同源、删除入口收进更多菜单），彻底修掉已完成行尾 96px 对比表头 48px 造成表头右偏 42px 的错位；行尾动作槽不用 hover 隐藏透明度方案，保持键盘 Tab 与读屏可达。
- **Logbook 列结构（方案 A）**：标签从标题尾随 chips 拆为固定 164px 独立彩色胶囊列（最多 2 枚 + `+N`，无标签占位 `—`）；标题列左侧固定 34px 元信息图标槽（最多 2 枚图标，提醒时刻/重复/关联/描述摘要/完成度/预计时长汇总进主题色提示）；原「截止」列改为「完成」时刻 `HH:mm` 列（完整完成时刻与原截止日期放悬停提示）。
- **筛选条与计数去重**：时间范围改 `ui::segmented::segments` 分段滑块；项目下拉补文件夹图标与下箭头、当前值胶囊态，激活时提供独立 `×` 清除与「重置」；右侧摘要收敛为「活跃 X 天 · 最近完成 Y」，移除名不副实的「累计完成」（筛选后实为可见数）与重复的「共 N 条」，未筛选只留页头 count pill，筛选后才弱提示「筛选自 X 条」（取快照完成总数）。
- **快速添加折叠与吸顶日头**：已完成页快速添加默认收起为「快速添加」按钮（释放约 400px 横向空间），点击或全局/页内快捷键原地展开并聚焦，`Esc` 重置并收起，其它视图行为不变；日头改实色 `p.card()` 背景，并在 `ListBody` 缓存子视图内按滚动偏移绘制吸顶覆盖条（纯函数 `logic::logbook_sticky_header` 计算当前组与被下一组日头推近的 `translate_y`），滚动只刷新 `ListBody` 不连带外层卡片头/筛选条。
- **验证**：`cargo clippy --lib -- -D warnings` 0；`pure_logic` 208 通过（新增 4 例覆盖共享列宽、`HH:mm` 与 `done_at=0` 边界、吸顶临界推移与回弹、计数提示去重，另按本机惯例跳过 1 例主密码钥匙串用例）；`gpui-style-audit` 122/122、`parity-report` 14/14；独立测试数据目录实机截图目检通过（浅/深色列对齐、快加展开聚焦与 Esc 收起、滚轮吸顶与跨日切换、项目筛选 `728 / 筛选自 5601` 与清除/重置，存于 gitignored `docs/screenshots/gpui/logbook-a/`）。

### GPUI R70：UI 表现力 / 功能覆盖 / 运行时性能三线再升级（2026-12-27）

- **阶段一 功能覆盖 · 全局搜索 2.0**：收口遗留 WIP（修 `FontWeight::SEMIBOLD` 语法错误/未用参数并 rustfmt）；结果分类过滤（全部/任务/项目/评论/标签，Ctrl+1–5 或点击、`aria-selected`、底部 N/M 计数）；跨会话最近搜索（`settings.json#recent_searches` 上限 8、清洗去重、空输入历史列表 + 清空、点击/Enter 重搜、旧文件缺字段兼容）；「在列表中查看全部」（`Ctrl+Enter`/底部入口，`SearchEvent::ShowAll` 写回列表关键词并切待办-全部-列表）；`pure_logic` 201 / `workflow` 4 / `ui_behavior` 6；合并提交 `648a5ae`。
- **阶段二 UI 表现力 · 浮层表现力 2.0**：搜索卡片与命令面板补 `popover_shadow` 浮起投影；搜索加载改骨架（分组头 + 三行图标块/标题条、`skeleton::pulse`、读屏「加载中」）；搜索无历史/无结果/分类无结果/失败与命令面板无匹配统一 `widgets::empty_state` 空态；分类标签选中底改绝对定位滑块（`filter_pill_rect` 纯函数 + 180ms 宽度/位置双 keyed transition，减弱动效归零）；`gpui-style-audit` 121→**122/122**、`pure_logic` 202；合并提交 `b14c396`。
- **阶段三 运行时性能 · 标签反查索引**：`Snapshot` 新增 `label_task_index`（标签 id → 升序快照下标，与 `task_label_index` 同批装载，本地插入/删除 `swap_remove` 搬移/挂卸标签/删除标签撤销窗掩码按差量维护）与 `label_task_indices`；`build_list_projection_indexed` 增 `extra_candidates`（关键词倒排与标签候选取较短一路裁剪，保持升序与稳定排序等价）；查询侧标签筛选改走候选集；记分板新增 5 项读数与 `labelFilterSpeedup` ≥1000×（20k **47,190×** / 100k **309,966×**，查找 0 分配）及 `labelProjectionSpeedup` 100k **3,232×** 硬门禁，源码守卫锁定；`pure_logic` 203 / `workflow` 4；合并提交 `9b0193e`。
- **验证**：fmt/check/clippy 0；release 记分板 1000/20000/100000 实测并 `--record` 回写（全部既有 ≥1000× 门禁保持通过，`localDeleteMs` 100k 0.006ms / 103,900×；100k 快照驻留 +0.65MB 如实登记）；`gpui-scorecard --self-test/--gate`、`gpui-style-audit` 122/122、`gpui-parity` 138/23/15、`parity-report` 14/14、`gpui-gate --gate` 14 项、`audit-unbounded --gate` 0 违规；release exe **38,423,040 B**；`check-geometry` OK ×2、`e2e-smoke` **21/21**、命令面板截图目检；`visual-baseline` 在本机 100% DPI 宿主与 150% DPI 基线尺寸不匹配（6/6 环境性失败，未重录，如实登记）；详见 `docs/70_gpui-r70-three-line-upgrade-2026-12-27.md`。

### CMP 第四十四轮：运行时性能 1000× / 功能覆盖 / UI 表现力三线跃升（2026-12-27）

- **运行时性能 1000×**：`SearchIndex.kt` 新增小写二元组倒排 `SearchGramIndex`（原始 long posting）+ `LongHashSet` + `SearchCandidates` 候选剪枝（≥2 字符取最稀有 bigram posting；任一 bigram 缺失时 `None` O(查询长度) 提前返回；文本未变如勾选/改截止跳过 overlay 与倒排追加；评论命中改缓存小写校验）；`withChanges` 结构变更日期桶增量维护 `incrementalBuckets`（单元素插入/摘除 O(n) 平移 + 有序插入/移除，复杂变更回落 `buildBuckets`）；`OrbitRepository` 的 `taskList`/`stats`/`insights` 增加 `@Volatile` 单槽快路径，`BoundedProjectionCache.get` 首项命中零分配；`CmpScorecardTest` 新增 `searchScanMs`/`searchMissMs`/`searchMissSpeedup`/`searchIndexBuildMs`/`searchIndexBytes`/`searchGramEntries`/`filterWarmAvgMs`/`filterWarmSpeedup` 与结构变更 JIT 预热，`cmp-scorecard.mjs` 新增正/负向自检（9/9）与源码守卫，基线扩 10 条 gate 并回写 measured。实测（JDK 25 / Windows 11，`--run --gate` → `SCORECARD_OK`）：20k `searchMissSpeedup` **5,309×** / `filterWarmSpeedup` **5,995×**、100k **21,381×** / **22,554×**；倒排构建 46.7ms / 155.2ms、常驻估算 1.58MB / 8.19MB；100k 结构变更新建 **8.2ms** / 软删 **37.5ms** / 恢复 **41.8ms**；写放大保持 ≥1000×（100k 单编辑 53,761×、2k 批量 6,867×）。
- **功能覆盖**：`OrbitRepository.duplicateTasks(ids)` 单次 mutation 批量复制（标题加「（副本）」、待办态重置、提醒/评论清空、子任务 id 重排且恢复未完成、置顶 position 递减），单条 `duplicateTask` 委托同一实现，批量工具条/批量操作菜单新增「复制」可撤销；全局搜索结果行左侧 `OrbitCheckbox` 直接完成/恢复、右侧删除按钮（进回收站 + 撤销）、长按打开任务动作菜单，操作后结果自动刷新；命令面板 22 → **31** 条（新增分诊、回顾中心、标签管理、功能模块、编辑操作、通知历史、节假日管理、存储清理、关于直达），最近命令持久化到 `AppSettings.recentCommands`（上限 6、未知 id 清洗、重启后由 `OrbitAppState` 恢复）。
- **UI 表现力**：新增 `MotionDirection`（枚举序/位移符号/符号值）与 `CompletionFeedback`（`flashAlpha` 二次缓出、`popScale` 单峰弹跳）纯函数与 `OrbitMotion.completionFlash=340` token；`Modifier.orbitDirectionalReveal` 方向感知揭示原语（前进自右/后退自左/原地淡入，首帧与减弱动态直落终态，仅绘制层）；列表视图档切换按枚举方向揭示，日历翻月/翻周/翻时间轴按位移符号、档位切换按枚举序揭示、今天/选中日原地淡入；`OrbitTaskRow` 完成行强调浅底闪退（drawBehind + Animatable 只重绘），`OrbitCheckbox` 完成弹跳接 `popScale`。
- **修复**：跨端契约夹具 `fixtures/cross-shell/task_cmp_expected_v1.json` 的 `updatedAt` 对齐第四十三轮毫秒语义（20455 → 1767312000000），消除全量回归中 `TaskBridgeMapperTest` 的旧日戳断言漂移。
- **用例与门禁**：新增 `Round44RuntimeTest` 4 例、`Round44FeatureTest` 3 例、`Round44ExpressionTest` 2 例、`Round44FeatureUiTest` 3 例、`Round44ExpressionUiTest` 2 例；`parity-check` 增补第四十四轮 3 组锚点；全量 `desktopTest --rerun-tasks` **467/467 ×2**（128 suites，0 fail / 0 skip）；10 项静态/发版门禁 ×2 全绿；`parity-report` 10/10 → `docs/对齐报告-CMP-2026-12-27.md`；详见 `docs/PLAN-2026-12-27-round44.md`。

### GPUI R69：Arke 双色板/布局收口 + 功能对齐 / UI 优化 / 性能优化（2026-12-27）

- **工具链与基线**：复查 crates.io：`gpui 0.3.0` / `gpui-kit 1.1.0` 为当前最新发布版（锁定不变，无更新预发布）；`git fetch` 合入并发 `origin/main`（NSH 第 81 轮基线与 docs/68），GPUI 文档顺延 `docs/69_gpui-r69-e2e-2026-12-27.md`。
- **阶段一 功能对齐**：接管并发 WIP（浅色飞书 / 深色 Linear 内部双色板 + Arke 固定形状/字阶/几何、纸面容器、侧栏/工具行/状态行、菜单/详情/视图选项浮层、外观设置精简）；视图选项浮层 10 槽位键盘焦点闭环（Tab/方向键/Home/End/Enter/Space/Esc + aria + 焦点归还 + 键盘焦点视觉）；详情预览栏默认内容宽 22% clamp 280–380、`resolve_details_width` 未持久化走默认、双击复位；门禁/探针同步新规格（style-audit 108→120、geometry/DPI 矩阵/capture-screens 去停用预设钩子）；Tauri↔GPUI 功能面复核无未处置缺口；`pure_logic` 197 / `workflow` 4 / `ui_behavior` 6。
- **阶段二 UI 优化**：视图选项浮层 120ms 退场淡出（进入 180ms ease-out + 4px NUDGE）；键盘焦点环改 2px 内描边（`ui::motion::focus_ring` + `widgets::keyboard_focus` 统一继承）；窄窗 <1000px 视图切换收起为当前视图 + 下箭头单按钮；详情头部动作钮收敛 26px 无边框安静图标钮；空态对齐 Arke 32/15/12；Toast 补 `elev_float` 阴影；style-audit 121/121；visual-baseline 按新 UI 重录复验 6/6 全 0、geometry OK ×2、e2e 21/21、14 场景截图目检；`pure_logic` 198。
- **阶段三 性能优化**：`ListRow` 段头装箱（枚举 16B 级）100k `listProjectionAllocBytes` 6,088,848→2,728,720（−55.2%）、20k −59.0%、1k −57.3%；搜索索引 `GramMap` + `GramHasher`（u64 二元组键折叠高低 32 位 + Fx rotate-multiply）100k `searchIndexBuildMs` 101.441→92.851（−8.5%）、`searchIndexQueryMs` −34.8%、索引字节不变；后台请求轮询迁独立 OS 线程 + `Palette::of` Cell 缓存；`pure_logic` 199。
- **验证**：fmt/check/clippy 0；`gpui-scorecard --check/--record/--gate` 回写 1000/20000/100000 基线；20k 真机探针（`IdleSettleMs 30000`）674ms / 96.7MB / idle 0.62% / render p95 0.437ms 回写 `baselines.json#gpui`（阈值未放宽）；release exe 38,515,200 B + NSIS 10,474,293 B；`gpui-gate --gate` 14 项、`parity-report` 14/14、`audit-unbounded --gate` 0 违规；详见 `docs/69_gpui-r69-e2e-2026-12-27.md`。

### NSH 第 80 轮：功能对齐 / UI 优化 / 性能优化（2026-12-27）

- **工具链**：升级至互联网最新 nsh nightly **`0.11.1 (64ccb79 nightly 2026-12-26)`**（官方 tag/SHA256 一致），`nsh-core = "=0.11.1"`（lock 同步 `nsh-macros 0.11.1` / `read-fonts 0.47.0` / `skrifa 0.50.0`）；`nsh-kit` 无独立包，随行 `nsh/base`。
- **功能对齐（F1–F3）**：保存筛选器完整工作流——工具栏/页头「保存当前筛选…」预填（状态单档/优先级/收藏视图）、共享 `SavedFilterDialog`（新建/编辑/损坏条件禁写/日期校验）、侧栏筛选行 hover/焦点编辑与删除确认、设置筛选器区复用同一弹层、删除当前激活筛选器回落无筛选；描述悬停预览延迟档——`desc_preview.ts` 五档（0.3/0.5/0.8/1.5/3 秒）与容错归一化，`descPreviewDelayMs` 落盘并镜像/采纳共享偏好 `desc_preview_delay`，待办设置延迟下拉（关闭预览显禁用态说明），列表描述 tooltip 接 `Tooltip delay`；诊断/关于运行时——`app.info` 补 `encrypted/platform/arch`，关于页展示 Shell 0.11.1、SQLCipher/明文、平台/架构、技术栈与 MIT 许可，诊断页新增运行时卡（数据目录/日志文件路径复制、按需 `perfStats` FPS/掉帧/内存采样，明确不伪造 DOM/JS 堆）。
- **UI 优化（U1–U3）**：表格/四象限补 36 高工具行、批量入口与可见计数（批量态隐藏入口由操作条接管）；批量操作条新增「当前可见 N 项 · 另有 K 项不在可见集」提示（`hiddenSelectionCount` 纯函数 + 懒建 `visibleTaskIdSet`）；筛选行 `focus-within` 显形与激活态；关于/诊断信息分组小标题、许可证行、复制路径无障碍标签；900×600×175% 最大字号全 13 分区零越界。
- **性能优化（P1–P3）**：节假日共享 O(1) Map 索引（`holiday_index.ts`，重复日期首条语义，日历与 `holidayOn` 共用 `holidayByDate` computed，移除本地重复 map）；任务搜索小写索引按快照引用缓存（`search_cache.ts`，连续击键不再全库 `toLowerCase`，非搜索路径零构建）；启动偏好 19 键 `Promise.all` 并行读取（顺序与容错不变）。
- **验证**：`nsh check` ok（0/0）、`tsc` 0；无头 **160/160 ×2**（1m51s / 1m44s；首轮 158/160 两例为共享测试库「今天」视图窗口受新增用例影响，已将批量用例改在收件箱创建，不改产品断言）；`nsh-style-audit` **76/76**（67→76）、`nsh-parity`/`ui-entry-parity`/`cross-shell-geometry`/`audit-unbounded` 0/`oss-parity`/`VERSION_SYNC_OK 0.1.5` 两轮全绿；重打包 `Orbit.exe` **58,121,728 B** + zip **34,476,777 B** + 安装器 **24,483,479 B**，`ORBIT_NSH_SMOKE_OK pid=27792`；20k 探针两跑 `interactiveMs` **513/508**、稳态 WS **147.0/150.6MB**（+5.6–7.0MB 如实登记未归因）、`scrollUpdateP95Ms` 0.04/0.04；详见 `docs/67_nsh-r80-e2e-2026-12-26.md`。

### CMP 第四十二轮：端到端可发布交付——交互升级、功能复核、性能 A/B 与发版彩排（2026-12-26）

- **第四十一轮收尾**：`feat/cmp-r41-capture` 快进合入 `main`；清理 `QuickParse` / `QuickAddSheet` 两条编译警告；文档链补齐（`PLAN-2026-12-25-round41`、PARITY 一之三十二、README、CHANGELOG、`parity-check` 4 项断言）。
- **参考开源交互升级**：共享元素展开来源键与行底色容器（c001apk `FeedExpansion`：`orbitExpansionSourceKey`、`OrbitTaskRow` 补 `sourceKey` / `containerColor`）；按压高光（Melox `InteractiveHighlight`：`PressHighlight` 纯函数 + `Modifier.orbitPressHighlight` 径向渐变、弹簧扩散/收回、减弱动态直落，`OrbitChip` / `OrbitIconButton` 接入）；设置项搜索（`SettingsSearch` 17 条入口全词匹配 + 设置主页搜索框/结果卡直达，无匹配可操作提示）；`Round42InteractionTest` 3 例 + `Round42InteractionUiTest` 2 例。
- **功能复核**：以 `apps/mobile-flutter` 35 条 GoRoute / 35 个页面文件 / 6 弹层 / 4 个列表视图逐项对照 CMP（42 个 Screen），**0 未登记缺口**（边界维持 PARITY §二）；`parity-check` / `parity-report` 全绿。
- **依赖复核**：Maven Central / Google Maven 复查最新稳定版，kotlinx-datetime **0.9.0 → 0.9.1**（Android `TimeZone.toString` R8 警告/隐藏 API bug-fix）升级并回归；其余锁版均为最新稳定（coroutines 1.11.0 / serialization 1.13.0 / cryptography 0.6.0 / Ktor 3.6.3 / Miuix 0.9.5-rc06 / CMP 1.13.0 / Kotlin 2.5.0 / AGP 9.5.3 / Gradle 9.9.4 / activity 1.13.1 / fragment 1.9.2 / biometric 1.4.0）。
- **性能 A/B 与记分板**：同模拟器（`sdk_gphone16k_x86_64` API 37 / 16KB / SwiftShader）同脚本两轮实测：首轮 `Pixel_10_Pro_XL` 冷启 p50 618ms / p95 974ms、热启 p50 290ms / p95 591ms、PSS 42.2MB，Flutter 原锁版 39,884,904 B 启动 `libflutter.so` SIGSEGV；补测 `Pixel_9_Pro_XL` 空库 CMP 冷启 p50 **546ms** / p95 **917ms**、热启 p50 **235ms** / p95 **882ms**、PSS 中位 **34.4MB**，Flutter 经 `flutter pub get` 解析后重建 x86_64 split（39,968,863 B，`pubspec.lock` 已还原）成功启动：冷启 p50 **1369ms** / p95 **1777ms**、热启 p50 **502ms** / p95 **2213ms**、PSS 中位 **89.9MB**——CMP 冷启 p50 快 60.1%、PSS 低 61.7%；jank 两端 software-gpu `null` SKIP（不伪造帧数据）；`cmp-mobile --gate --allow-jank-skip --record` 回写基线并记录 `$ab.sameDeviceAB`；`cmp-scorecard --run --gate` `SCORECARD_OK`（20k 单编辑 361B / **34,308.09×**、100k **172,014.18×**、2k 批量 2,881B / 4,298.93× 与 21,554.02×、结构变更 ≥30,505×；20k 搜索编辑后 3.107ms、统计 0.597ms；100k 堆 90MB）。
- **发版彩排与终验**：`desktopTest --rerun-tasks` **447/447 ×2**（122 suites，0 fail / 0 skip，7m40s / 7m39s）；Debug APK **20,296,515 B** / Release unsigned **4,131,997 B** / AAB **8,944,155 B** / desktop app **136,263,082 B（247 文件）**；`aapt2` 确认 `cn.wait.orbit.cmp` / 0.1.5 / 11 / targetSdk 36；10 项静态/发版门禁 ×2 全绿、`parity-report` 10/10 → `docs/对齐报告-CMP-2026-12-26.md`；PLAN/PARITY/README/RELEASE/账本回填。
- **Rust 核心桥（C-P1-1 阶段一）**：`orbit-cmp-ffi` 扩充 saved_filter（list/create/update/delete）、template（list/create/update/delete）、trash（retention 读写/meta/list/restore/purge/purge_all/purge_expired）共 16 op，**48 → 64 op**；Kotlin `OrbitCoreBridge` 补对应薄封装；Rust 单测新增 2 个 CRUD 往返用例 **9/9 通过**；Kotlin `OrbitRepository` 仍为主路径（未切主，回退开关保留）。
- **快照省默认值压缩（C-P2-1）**：`IncrementalJournal.storageJson`（与 `CmpScorecardTest` 同口径）改 `encodeDefaults = false`，`SnapshotV2.format` 去掉默认值确保始终写出供 `isSnapshotV2` 判别；100k 快照 **62,097,079 → 19,037,742 B（−69.3%）**、decode **404.739 → 95.336ms（−76.4%）**、冷加载 **408.738 → 106.299ms（−74.0%）**、堆 **91 → 73MB（−19.8%）**；20k 冷加载 63.314 → 25.312ms；全量 `desktopTest --rerun-tasks` **447/447 ×2 复核通过**（0 fail/0 skip，8m59s）；`cmp-scorecard --gate` `SCORECARD_OK` 并回写 measured（写放大分母随快照缩小：20k 单编辑 10,444.83×、100k 52,736.13×，仍 ≥1000× 门禁）。

### NSH 第 79 轮：功能对齐 / UI 优化 / 性能优化（2026-12-26）

- **功能对齐（F1–F8）**：回收站保留期文案对齐（`N 天后自动清除` / 永久档删除日期）、清理过期如实汇报 guarded 未同步墓碑、彻底删除/清空 5 秒撤销窗口与恢复/彻底删除/清空/清理过期确认（清空与清理两段确认、永久档禁用清理）；本地任意 `.orfullsync` 导入与富预览（设备/版本/表计数/样例/schema 勾选）；云端 schema 不一致必须勾选强制恢复并传 `ignore_schema_mismatch`；保存同步配置明文 HTTP 警示、忘记本机同步密码缓存（`sync.crypto.forget`）、同步历史类型/状态点/耗时/冲突计数中文化；明文导出确认与墓碑开关；批量删除确认与进行中/待办/取消收藏/移出我的一天；详情标签就地新建并挂载、评论多行发送与删除确认、子任务删除确认、描述 5000 字计数与 Ctrl+Enter；到期提醒有界队列（当前 toast 关闭后继续、窗口隐藏不积压）；主密码/项目/标签/评论错误反馈、triage 在途防连发与失败不推进、详情仅刷新当前任务、提醒编辑先建后删、批量撤销清理重复下一期、看板归档项目回落未分组、窄窗切视图收起详情、规划今天 48 档时间/粒度 5–60/兜底 120/超载警告/起止时段。
- **UI 优化（U1–U4）**：看板批量模式改选择框并禁拖拽、短窗列高收缩不裁切、空看板提示 + 新建任务（保留列头）、卡片进度/时长徽标；月历 `+N` 打开当日全量任务弹层、日格 role/aria/焦点环、迷你月历热区 28；列表逾期徽标/子任务进度/预计时长与表格日期列加宽 + 完整时间 tooltip；`muted-foreground` 亮 `#64646c` / 暗 `#a1a1aa`（≥4.5:1）并同步主题生成物；标题栏主题循环按钮、Esc 关闭项目右键菜单、模态快捷键互斥。
- **性能优化（P1–P3）**：`refresh` 单飞 + 尾随合并；附件加载请求序号、详情仅换任务加载、`AttachmentThumb` 按 hash 重置、LRU 24 条 / 4MiB 文本预算；详情关联搜索改 computed、任务行项目标题映射 O(1)、设置 loader 去重、review 去重、容量输入落盘 300ms 防抖。
- **工具链/验证**：最新 `nsh 0.11.0 (d5c9c3c nightly 2026-12-24)`（`nsh-kit` 无独立包，随行 `nsh/base`；需应用目录 Rust 1.99.1）；`nsh check` ok、`tsc` 0、无头 **153/153 ×2**、`nsh-style-audit` **67/67**、`nsh-parity`/`ui-entry-parity`/`cross-shell-geometry`/`audit-unbounded`/`oss-parity`/`VERSION_SYNC_OK 0.1.5` 全绿；详见 `docs/66_nsh-r79-e2e-2026-12-26.md`。

### R68：GPUI 端到端三阶段——功能对齐 / UI 优化 / 性能优化（2026-12-26）

- **功能对齐**：今日条容量提示 `logic::capacity_tooltip` 三段文案与 Tauri `today-strip.tsx` 逐字同文，今日已达成挂提示与成功色、预算输入补 `aria_label`；Tauri↔GPUI 待办用户可见中文文案差集 88 条逐条归因（无整块功能域缺失，设置 14 分区/详情 8 区块/日历五档/看板五档/批量条/回收站/同步备份更新复核齐备）。
- **UI 优化**：月历日格圆点/溢出自适应（`calendar_day_dots_plan`：≤4 全点、5–99 两点、100–999 一点、≥1000 仅 `+N`，修复高密度日裁切叠压）；侧栏未分组行分诊钮改绝对定位悬停显形 + Tauri 同款提示，计数不再挤压标题；卡头隐藏「已完成 0」噪声、完成进度线悬停提示「已完成 X / Y」并带 aria；窄窗（内容区 <620）详情栏改右缘覆盖抽屉（900 最小窗不再列重叠），视觉基线按脚本重录。
- **性能优化**：`TaskSearchIndex` posting `Vec<i64>` → `Vec<u32>` 槽位（`slot_for_index` / `index_for_slot` / `free_slots` 双向映射，`swap_remove` 只改映射不重写 posting，`matching_indices` 直接映射快照下标并升序返回，`approx_bytes` 同步口径，构建期复用 grams 缓冲）；100k `searchIndexBytes` 19,389,688 → **10,484,692**（−45.9%）、`searchIndexBuildMs` 196.2 → **101.4ms**（−48.3%），`searchIndexSpeedup` 20k **3,053×** / 100k **19,345×**；记分板 `--record` 回写并新增槽位化源码守卫。
- **验证**：`pure_logic` 193、`workflow` 4、`ui_behavior` 6；`gpui-scorecard --self-test/--gate`、`gpui-gate --gate`（14 项）、`gpui-style-audit` 108/108、`gpui-parity` 138·23·15、`ui-entry-parity`、`parity-report` 14/14、`audit-unbounded` 0 违规；release 重打后 `check-geometry` OK、`visual-baseline` 6/6、`e2e-smoke` 21/21。依赖复查 crates.io 最新为 `gpui 0.3.0` / `gpui-kit 1.1.0`（无更新预发布）。
- **文档**：`docs/65_gpui-r68-e2e-delivery.md`。

### CMP 第四十一轮：运行时引擎 3.0 / 撤销重做中心 / UI 表现力 2.0 / 快速捕获 2.0（2026-12-25～26）

- **运行时引擎 3.0**：新建/重复派生/软删/恢复/物理删除走增量派生（`SearchIndex.withChanges(structural = …)`），搜索文档按 id 存储、跨日仅搬移桶内索引，创建/派生位置取派生索引缓存（移除整表扫描）；记分板新增结构变更组与写放大 ≥1000× 硬门禁；`Round41RuntimeTest` 对拍全量重建。
- **多步撤销重做中心**：会话内 20 步 `EditHistory`（`OrbitDelta` 优先、快照回退）；`OrbitAppState.undoable/recordUndoable` 统一入口，轻提示重做、列表菜单、命令面板与 `Ctrl/Cmd+Z`/`Ctrl/Cmd+Shift+Z`/`Ctrl+Y` 串联；修复轻提示动作后置 dismiss 吞新提示；`Round41UndoHistoryTest` 3 例 + `Round41UndoHistoryUiTest`。
- **UI 表现力 2.0**：`SwipePhysics` 横滑越界阻尼/阈值速度提交 + 任务行触感/图标缩放/减弱动态回弹；勾选脉冲、拖拽抬升阴影与触感、日历时刻浮标与 15 分钟吸附；热力图长按擦洗 + `HeatmapGeometry`；`AppSettings.oledBlack`/`highContrast` 与 OLED 近黑/高对比派生；`Round41ExpressionTest` 3 例 + `Round41ExpressionUiTest`。
- **快速捕获 2.0**：`QuickParse` 增 `QuickField` 字段锁定、时间段→起始+时长、提前提醒（需同时有日期与时刻）、重复增强（每 N 天/周/月、每周一三五、每月最后一个/第 N 个周 X、每月 N 号）、相对日期（N 天后/下月 N 号/月末）、12 小时制（3pm/11am/时段前缀）；`QuickAddSheet` 实时解析预览 chips + 清除解析、工具栏手动选择优先、预览/提交共用生效值、完整表单预览同步；`Round41QuickParseTest` 5 例 + `Round41QuickCaptureUiTest` 2 例（7/7 复验通过）。

### R67：GPUI UI 表现力 / 功能覆盖 / 运行时性能再升级（2026-12-25）

- **运行时 A · 视图零拷贝**：移除可见任务整表 clone（`visible_tasks_shared` / `tasks_owned`），矩阵/看板/日历五档/议程/右栏/表格/拖拽统一只共享 `Rc<Vec<usize>>` 下标并按快照借任务；`views/table.rs` 新增 `set_data_from_indices`；`gpui-scorecard` 新增 `viewBindSpeedup` / `viewBindAllocRatio` ≥1000× 硬门禁（20k/100k：972,900×/8,008,833× 与 4,828,930×/35,596,578×）与源码守卫；pure_logic 187、workflow 4、ui_behavior 6。
- **运行时 B · 关键词倒排索引**：新增懒构建 `TaskSearchIndex`（title+description 字符二元组 posting，最稀有候选 + `contains_ci` 精确校验）；`build_list_projection_indexed` 接入列表关键词过滤，本地增删改增量维护；scorecard 新增 `searchIndexSpeedup` ≥1000× 硬门禁（20k 3,322× / 100k 24,262×）、构建 36.9/196.2ms 与内存 3.83/19.39MB 上限；pure_logic 188、workflow 4。
- **UI 表现力 · 弹簧/方向转场与完成反馈**：`ui/motion.rs` 新增阻尼弹簧 `spring_progress`（过冲有界 3.7%）、`MotionDirection`、`spring_slide_offset`、`pop_scale`、`flash_opacity`；视图切换按 ViewMode 序号方向滑入、日历五档前后期间方向滑入、命令面板/全局搜索/批量条弹簧入场；单条完成行 220ms 闪底 + 勾选弹跳；`gpui-style-audit` 102→107/107，pure_logic 189、workflow 4、ui_behavior 6。
- **功能覆盖 · 命令面板 2.0**：子序列模糊匹配（评分 + 标签命中区间，新增 `widgets::highlighted_ranges` 原语）替代子串过滤；`settings.json#recent_commands` 跨会话记忆（清洗/去重/上限 5）；命令 23→35 条（新建项目/窗口置顶/立即同步 + 9 个设置分区直达，`SettingsPage::open_section`）；`gpui-style-audit` 108/108，pure_logic 190、workflow 4、ui_behavior 6。
- **验证**：release exe 38,467,072B、release `gpui-scorecard --check --gate`/`--gate`/`--self-test` 全过（viewBind/searchIndex 与既有写路径 8 项 ≥1000×）、几何 OK、视觉基线 6/6、到屏 e2e 21/21；静态门禁 style 108/108 / parity 138·23·15 / ui-entry / cross-shell-geometry / audit-unbounded / parity-report 14/14 全绿；详见 `docs/64_gpui-r67-1000x-upgrade-2.md`。

### R66：GPUI UI 表现力 / 功能覆盖 / 运行时性能三线升级（2026-12-25）

- **运行时性能**：`Snapshot` 增加截止时刻计数索引并将本地删除改 `swap_remove`（100k `localDeleteMs` 3.1851ms → 0.0032ms，69,178× 整快照基线；批量字段写逐行差量不再全表重扫）；`orbit-core` `stats_api` 新增 `StatsIndex`/`aggregate_with_index` 增量聚合，GPUI 摘要/快捷计数/统计页缓存按本地变更差量续期（20k/100k 统计写后刷新 1,524×/31,737×、摘要 15,970×/292,052×，增量聚合分配 0B）；`gpui-scorecard` 新增对应 ≥1000× 硬门禁与源码守卫。
- **UI 表现力**：新增紧凑/标准/宽松三档界面密度（本机设置、外观页分段行、命令面板「切换界面密度」、`ORBIT_START_DENSITY` 验收钩子；标准档保持既有几何常量）；列表排序/筛选/关键词变化 ≤2000 行自动 FLIP；视图模式切换内容区淡入+落位揭示，全部走减弱动效闸门；`gpui-style-audit` 102/102。
- **功能覆盖**：批量操作条新增标签菜单（全选/部分/未选，统一挂上或卸下，成功本地投影更新 + 5 秒撤销）与批量复制；全局搜索结果任务行新增行内完成/取消完成与删除动作（浮层保持打开并自动刷新命中）。
- **验证**：`pure_logic` 186、`workflow` 4、`ui_behavior` 6、`orbit-core --lib` 1002、release `gpui-scorecard --gate` 与 `--self-test`、`gpui-style-audit` 102/102、`gpui-parity` 138/23/15、`ui-entry-parity`、`cross-shell-geometry`、`audit-unbounded`、`parity-report` 全绿；release 几何/视觉基线/到屏 e2e 21/21 与 `perf-probe` 读数见 `docs/63_gpui-r66-1000x-upgrade.md`。
- **文档**：`docs/63_gpui-r66-1000x-upgrade.md`。

### R65（收口）：GPUI 端到端三阶段——功能对齐 / UI 优化 / 性能优化（2026-12-25）

- **功能对齐**：回收站保留期文案（删除于/N 天后自动清除/即将自动清除）与彻底删除「5 秒内可撤销」语义对齐 Tauri；统计页连续完成卡补「今天已完成 ✅ / 今天还没完成任何任务」；逐视图审计收口 10 项边界缺口——快速添加连按 Enter 重复建任务在途锁、多层子任务 DFS 树与深度缩进（含断链/自引用/成环回落）、日历行与时间轴块键盘可达、列表/表格/看板行 `x` 多选与 `Esc` 退出、无障碍名带完成态、快速添加 chips 键盘取消、评论撰写态 `Esc`/取消不关详情、命令面板英文别名、分诊写路径在途串行化、新建标题 200 / 项目名 50 字符上限。
- **UI 优化**：15 处自定义可点击控件补 `focus_visible`（全仓 `tab_index(0)` 缺焦点环扫描归零）；列表计划内/默认、看板、矩阵、规划今天、统计空态对齐 Tauri 引导；时间轴无时段任务显示空态而非 24h 空网格。
- **性能优化**：重复任务完成（单条/批量）利用 `CompletedTaskLocal` 本地补丁（完成行/提醒投影转移/派生下一期一次收敛，不再整快照 `reload`）；复制任务、项目归档/编辑、列表拖拽重排本地收敛；`orbit-core` 统计聚合单遍预计算 + 本地偏移按日缓存 + 原始 sqlite 句柄四列直读 + 项目/优先级 Rust 同遍分桶（100k 同夹具 debug 探针 969–1466ms → 238–268ms，约 4.7×；release scorecard `statsAggregateMs` 512.7ms，R64 记录 1.28–1.45s）；GPUI `StatsPage` 按 `(snapshot_rev, year)` 缓存聚合结果（有界 8 档，代次变化清空）。
- **门禁**：`gpui-scorecard` 源码守卫新增 6 个写路径；`workflow` 本地补丁↔整快照逐字段对拍扩展至重复完成/复制/项目归档编辑恢复/拖拽重排；`pure_logic` 182、`workflow` 4、`ui_behavior` 6、`orbit-core --lib` 1000、debug/release `e2e-smoke` 21/21、`check-geometry` OK、`visual-baseline` 6/6、静态门禁全绿。
- **文档**：`docs/61_gpui-r65-e2e-three-phase.md`。

### CMP 第四十轮（终验）：全量回归、构建产物与发布彩排（2026-12-25）

- **全量回归**：`desktopTest --rerun-tasks` **423/423 通过**（113 suites，0 fail/0 error/0 skip，10m32s）；运行时记分板 `SCORECARD_OK`（20k 单编辑 361B / 34,307.98×，100k 172,014.07×；2k 批量 2,881B / 4,298.92× 与 21,554.00×；20k 搜索编辑后 4.777ms、统计 0.684ms）。
- **构建产物**：Debug APK **20,527,225 B** / Release unsigned **4,115,613 B** / AAB **8,893,930 B** / desktop app **136,182,494 B**；`aapt2` 校验 Release APK 包名 `cn.wait.orbit.cmp`、versionName 0.1.5、versionCode 11、targetSdk 36、compileSdk 37。
- **发布彩排**：10 项静态/发版门禁全绿（含 `release-readiness` 10 项、`release-rollback` 18 项、`beta-version` 14 项、`cmp-mobile` 14 项），`parity-report` **10/10** 生成 `docs/对齐报告-CMP-2026-12-25.md`；beta 回滚清单本地演练通过；MSI 本机受 zh-CN WiX 输出本地化限制（CI en-US 构建），无 adb 设备（性能采样显式 SKIP）。

### NSH 第 78 轮：功能对齐 / UI 优化 / 性能优化端到端交付（2026-12-25）

- **工具链**：nsh nightly `b57d470`（`nsh 0.11.0 nightly 2026-12-23`，`nsh upgrade nightly` 确认 latest；`nsh-kit`=随行 `nsh/base`）+ `nsh-core = "=0.11.0"`；main 同步（合入远端 GPUI R64/R65 与 CMP 第四十轮）。
- **功能对齐**：列表状态多选/优先级筛选 + 开始时间排序（空值恒沉底/默认方向/表格开始列）；看板按标签/截止日期分组 + 跨列换主标签/改期 + 列内完成与提醒徽标；同步冲突记录（待处理/全部、载荷解析与字段 diff、损坏禁用、恢复/清空二次确认、中文化）；同步生命周期（启动延迟强制同步、退出 flush 遮罩、标题栏状态钮、后台失败退避、KeyMismatch 自动引导与恢复区解锁/v2 升级/确认）；新建任务描述 Markdown 双态（5000 上限/Esc/Ctrl+Enter）与提醒快捷档/日期时间选择器；QuickAdd 内联截止/提醒/优先级/项目控件（NLP 显式优先）；附件未缓存「立即同步」、32px 缩略图有界缓存、全局 Ctrl+V、移除二次确认、未缓存预览守卫。
- **UI 优化**：新控件全部走 kit 原语/主题 token/焦点环/motion-reduce；冲突工具条独立换行适配窄窗；新建任务描述焦点与 Esc/Ctrl+Enter 收起闭环。
- **性能优化**：`visibleTasks` 单遍过滤（视图/状态/优先级/隐藏完成/保存筛选合并）、看板项目列序 computed 缓存、附件缩略图 ≤40 条 LRU、看板标签/截止单遍分桶、排序空值比较器去每比较读信号。
- **验证**：`nsh check` ok（0 errors/0 warnings）、`tsc --noEmit` 0、无头用例 **143/143 ×2**、`nsh-style-audit` **60/60**、`nsh-parity` / `ui-entry-parity` / `cross-shell-geometry` / `audit-unbounded` / `oss-parity` 全绿；20k 打包探针与产物指纹见 `docs/62_nsh-r78-e2e-2026-12-25.md`。

### CMP 第四十轮（阶段二）：灰度发布通道与回滚闭环（2026-12-25）

- **应用内双通道更新**：`AppSettings.updateChannel`（STABLE/BETA，本机偏好，导入不覆盖）+ 关于页「更新通道」下拉偏好行；`UpdateService` 支持稳定 `latest-cmp.json` 与预览 `latest-cmp-beta.json`（`tag=cmp-beta`、可选 `version_code`）；版本比较升级为 SemVer 2.0（预发布数字/字典序）并在同版本名时比较 `version_code`；旧稳定清单缺省字段向后兼容。
- **预览通道（beta canary）**：新增 `scripts/beta-version.mjs`（下一补丁 `X.Y.(Z+1)-beta.<run>` 计算、`--apply` 改写 BuildInfo/android versionName、`--write-manifest` 生成 beta 清单，14 项自检）；新增 `.github/workflows/mobile-cmp-beta.yml`：命中路径 main 推送/手动触发，先跑与正式发版同口径静态门禁，签名四件缺失显式 SKIP（绝不发未签名 beta），构建签名 Release APK 并验签/校验包名与 versionName，滚动覆盖 GitHub prerelease `cmp-beta`（APK + `SHA256SUMS.cmp-beta` + `latest-cmp-beta.json`）。
- **回滚工具扩展**：`release-rollback.mjs` 支持 `--tag cmp-beta` 预览通道回滚（保留 `tag`/`version_code`、校验上一预览版本严格低于当前、下载 `cmp-beta` 旧包复核 SHA-256 后覆盖清单，自检 13→18 项）；`release-readiness` 新增预览工作流/文档断言（8→10 项负向变异）；`parity-report` 纳入 beta 版本自检（10 门禁）；RELEASE §4.4 记录预览通道灰度/退出/回滚流程。
- **验证**：`UpdateServiceTest` +2 例（SemVer/versionCode、beta 清单与旧清单兼容）、`Round40UpdateChannelUiTest` 2 例（关于页通道切换持久化、导入保留本机通道）；`beta-version --self-test` 14 项、`release-rollback --self-test` 18 项、`release-readiness --self-test` 10 项、`parity-report` 10/10 全绿。

### CMP 第四十轮（阶段一）：Miuix 原生导航与转场（2026-12-25）

- **技术栈/依赖**：接入 Miuix 官方 `miuix-nav`（`0.9.5-rc06`，与全家桶同版本最新发布线）；其公开内联导航 API 以 JVM 21 字节码发布，`composeApp`/`desktopApp`/`androidApp` 的 JVM 目标统一升到 21（单测/桌面打包/CI 仍用 JDK 25），仍零非 Miuix UI 依赖。
- **导航与转场**：新增 `OrbitNavHost` 用 `miuix-nav` 的 `NavDisplay` 承载模块页面栈（`OrbitNavKey(screen, depth)` + 单向 `syncOrbitNavBackStack`）；全局转场取 Miuix 原生 `NavTransitions.MiuixDefault`，Android 13+ 真机 GPU 与桌面/iOS 启用 `NavTransitions.expansion`（任务卡经 `navTransitionSource` 展开为详情，无来源回落滑动），减弱动态直落终态；圆角/遮罩/背景走 `NavDisplayEffects`，非顶层条目屏蔽语义、遮挡层保留视差与状态；Expanded 分栏左主栏复用同一 NavDisplay（分栏切换主栏状态保持），右栏 `WideDetailPane` 保留轻滑淡入。
- **返回与展开**：`PlatformBackHandler` 仅兜底弹层、宽屏分栏与模块历史，页面栈返回交给 NavDisplay 的预测返回/边缘侧滑返回；Manifest 开启 `enableOnBackInvokedCallback`；任务行绑定展开来源键（深度 + 1 与 `openTask` 同口径）。
- **验证**：新增 `Round40NavStackTest` 4 例 + `Round40NavigationUiTest` 3 例；定向回归 `OrbitUiSmokeTest`/`NavigationIntentUiTest`/`Round39WideWorkspaceTest`/`OrbitA11yTest`/`OrbitGlassTest`/`Round39CommandPaletteUiTest`/`ViewModesParityTest` 全绿；`:androidApp:assembleDebug`（20,230,979 B）与 `assembleRelease`（未签名 R8 校验 4,099,229 B）成功；静态门禁全过（`PARITY_OK`/`TOKEN_PARITY_OK`/`KTLINT_OK`/`RELEASE_READINESS_OK`）。


### R64（收口）：GPUI 三线跃升整体验证与 release 复采（2026-12-25）

- **提交链**：记分板 `9e55d009` → 运行时 `9da8c05c` → 表现力 `74313d57` → 功能 `6f264d59` 四阶段均合入 `main`（`82be570b` / `81198866` / `5c506ce4` / `f1c5c0f3`）。
- **release 复采**：`orbit-gpui.exe` 38,313,472B（sha256 `fb73bf4b…`）；启动 trace 20k `prewarm_spawned=2ms → snapshot_ready=218ms → window_closure=670ms → phase_ready=701ms`（窗口后 29ms 数据就绪）；20k `first_frame` 606/589ms、`ws_late` 97.5/95.7MB、render p95 0.47/0.667ms；100k `ws_late` **142.4/145.2MB（中位 143.8MB，原 157.9MB，−8.9%）**、render p95 0.585ms，`baselines.json` 已回写 100k 读数，`gpui-gate` 14 项全过。
- **到屏/门禁**：release e2e 21/21、geometry OK、visual 6/6（maxDistance=6）、scorecard ratioGates+源码守卫 OK、style audit 100/100、parity/ui-entry/cross-shell/audit-unbounded/parity-report 全绿；pure_logic 178、workflow 4、ui_behavior 6。
- **文档**：`docs/60_gpui-r64-three-line-upgrade.md` 终验节、`docs/README.md` 索引、`AGENTS.md` GPUI 状态源已回填；NSIS 未重打（版本仍 0.1.5）。

### R64（阶段四）：GPUI 功能覆盖——Logbook 2.0 与无障碍残项（2026-12-25）

- **Logbook 2.0**：`logic` 新增 `LogbookRange`/`LogbookProject`/`filter_logbook`/`summarize_logbook`/`logbook_latest_label`；Done 视图新增「累计完成 · 活跃天数 · 最近完成」摘要与时间范围/项目筛选条（并入行缓存 prefilter 与缓存键）、筛选空态区分与清除入口。
- **行快捷动作**：Done 视图完成行新增「恢复为待办」（乐观补丁 + 撤销）与「删除（可撤销）」图标钮（aria_label + 悬浮提示）。
- **无障碍**：禁用开关补 `aria_value("不可用")`；项目编辑色板/回顾节奏选项补 Enter/Space 键盘激活与 `focus_visible`。
- **验证**：pure_logic **178**（新增 1 例）、workflow 4、check/clippy/fmt 0、geometry OK、debug e2e **21/21**、静态门禁全绿；docs/60 阶段四。

### R64（阶段三）：GPUI UI 表现力——减弱动效设置、骨架与动效原语（2026-12-25）

- **减弱动效设置**：`Settings.reduce_motion`（跟随系统/开启/关闭，本机设置）+ 外观页分段行 + `SettingsEvent::ReduceMotionChanged` 即时刷新；`theme::reduced_motion` 支持运行期覆盖。
- **原语**：`ui/motion.rs` 错峰揭示/数值滚动/骨架脉动纯函数；新增 `ui/skeleton.rs`（呼吸骨架 + 读屏「加载中」，减弱动效静态占位；style audit 原语 18 文件）。
- **五处接入**：统计页骨架加载 + 数字滚动 + 分布条增长 + 热力图/分布卡错峰揭示；日历切期揭示；详情骨架加载 + 任务切换揭示；列表完成态复选框一次反馈；全局搜索/命令面板 167ms 入场。
- **验证**：pure_logic **177**（新增 4 例）、check/clippy/fmt 0、geometry OK、debug e2e **21/21**、visual-baseline **6/6 maxDistance=1**、style audit 100/100、scorecard gate OK；docs/60 阶段三。

### R64（阶段二）：GPUI 运行时性能——写路径本地增量补丁、启动预取与视图物化收敛（2026-12-25）

- **写路径零整快照重载**：`Snapshot` 本地增量层（O(1) 计数、id 下标、标签/提醒/项目投影）+ 写路径切换（快速添加创建、单/批量删除、清除截止、设置提醒、标签挂卸、新建项目、无重复派生的批量完成）；`load_snapshot` 按存活任务裁剪投影；`create_task_full`/`create_project` 返回落库模型。
- **启动预取**：`main()` 在 `gpui_kit::init` 前启动 `CoreService::prewarm_boot()`（DB 打开 + 首屏快照并行于窗口初始化），`start_boot` 直接 await；debug 20k trace `prewarm_spawned=3ms → snapshot_ready=256ms → window_closure_enter=621ms → phase_ready=651ms`。
- **视图物化**：表格数据代次改用可见下标 `Rc<Vec<usize>>`，字段 patch 走行内 patch + 仅同步选中态，不再每次编辑整表克隆任务。
- **门禁与实测**：`gpui-scorecard` 新增本地补丁必需指标 + ratioGates（20k/100k 本地创建耗时/分配均 ≥1000×、删除分配 ≥1000×/耗时 ≥50×）+ 写路径源码守卫；20k/100k 本地创建 **2.5µs/5.1µs、80B**（对比冻结整快照刷新 16,620×/52,167×、159,238×/711,977×），本地删除 0.416ms/3.185ms、0B 分配。
- **验证**：workflow 4（新增本地补丁↔全新快照逐字段等价测试）、pure_logic 173、debug e2e 21/21、check/clippy/fmt 与静态门禁全绿；文档 `docs/60` 阶段二。
- **文档**：`docs/60_gpui-r64-three-line-upgrade.md` 续写阶段二。

### R64（阶段一）：GPUI 无窗口三线性能记分板与 fail-closed 门禁（2026-12-24）

- **性能基线**：新增 `apps/desktop-gpui/examples/scorecard.rs`（headless release，1k/20k/100k seed 夹具、自定义 `GlobalAlloc` 统计分配字节）+ `perf-metrics/gpui-scorecard.mjs`（`--gate` / `--check` / `--record` / `--self-test`）+ `perf-metrics/gpui-scorecard-baselines.json` 冻结基线；实测 20k 整快照刷新 41.55ms / 12.74MB、100k 266.05ms / 56.96MB，100k 视图物化 32.6ms / 35.6MB、统计聚合 1.45s。
- **门禁**：`perf-gate` 接入 `gpui-scorecard --gate` + `--self-test`；Windows `gpui-shell` 实跑 release 记分板 1k+20k 并 `--check`（不回写基线）。
- **文档**：新增 `docs/60_gpui-r64-three-line-upgrade.md`。
### CMP 第三十九轮（阶段一）：运行时引擎 2.0（2026-12-24）

- **性能**：新增增量搜索索引（小写文档 + `updatedAt` 降序桶，命中 20 条提前结束；同序更新 overlay）、增量统计累加器与有界摘要缓存；100k 搜索热命中 **2.4ms**、编辑后 **3.2ms**（基线约 56ms），统计热命中 **0.001ms**、编辑后 **0.86ms**（基线约 14.8ms），列表投影缓存命中 **0.002ms**。
- **持久化**：`IncrementalJournal` v2 新增批量差分帧（短 id 编码 + 共享字段列 + 活动追加 + 重复任务派生项全量携带），2k 批量完成只追加 **2,881B** 单帧（20k 写放大 **4,299×**、100k **21,554×**，零快照重写），并兼容旧 v1 明文/加密帧；同序派生索引取消 8 条更新上限，`TaskLookup` overlay 消除每次编辑复制 100k 映射；搜索索引跨日 `updatedAt` 变化仅重建原始 int 日期桶、不重建 10 万条文档。
- **内存/主线程**：`BoundedProjectionCache` 管理 32/16/4 项有界 LRU；底栏今日计数、每日摘要、启动器角标与桌面小组件统一由一次摘要扫描产出；搜索/统计/投影派生状态均不持久化、不进同步。
- **验证**：`CmpScorecardTest` 记分板 50 项门禁 + `--self-test` 5 项通过；新增 `Round39RuntimeLogicTest` 6 例、`Round39RepositoryTest` 3 例、`JournalPersistenceTest` +4 例；全量 `desktopTest` 与 Android Debug 构建见 `apps/mobile-cmp/docs/PLAN-2026-12-24-round39.md`。

### CMP 第三十九轮（阶段二）：宽屏自适应工作区与交互层（2026-12-24）

- **UI/布局**：窗口分级 Compact <840 / Medium 840–1199 / Expanded ≥1200；Expanded 下任务详情以 360–480dp 右栏嵌入，左侧保留今天/清单/日历/矩阵/搜索/完成历史/任务列表主栏与常驻导航轨，点另一任务原地替换详情、关闭/返回收栏；缩窄到 Medium/Compact 保留页面栈与滚动状态并退回全屏详情，再扩宽恢复分栏。
- **交互/无障碍**：任务行与自绘 48dp `OrbitIconButton` 接 hover/focus 环（2dp 主题色 focus），页头动作槽 48dp；详情栏轻滑淡入遵循减弱动态；`SaveableStateHolder` 保存主栏/详情滚动状态。
- **验证**：新增 `Round39WideWorkspaceTest` 3 例 + `Round39AdaptiveLogicTest` 2 例；`OrbitUiSmokeTest` 2 例、`OrbitA11yTest` 4 例、`OrbitGlassTest` 4 例、`NavigationIntentUiTest` 3 例通过；浅/深色 1200×800 与 900×800 截图本机留存并目检；全量测试与 Android 构建记录见 `apps/mobile-cmp/docs/PLAN-2026-12-24-round39.md`。

### CMP 第三十九轮（阶段三）：高阶检索与命令面板（2026-12-25）

- **功能覆盖/搜索**：搜索支持操作符 `project:` / `tag:` / `is:` / `due:` / `priority:` / `has:`、引号短语与 `-` 排除词；过滤条件显示可点删 chip 与清除筛选，未知项目/标签给出未命中提示；结构化结果只高亮自由词，无操作符查询保持旧三路搜索口径。
- **功能覆盖/命令面板**：新增全局命令面板（`Ctrl/Cmd+Shift+P`、搜索页与宽屏导航轨入口），支持模糊匹配与命中高亮、最近使用 6 项、命令/项目/最近任务/匹配任务分组、键盘与点击执行；内置「快捷键与查询语法」帮助层；面板只调用既有导航/仓储动作。
- **验证**：新增 `Round39SearchQueryTest` 7 例 + `Round39CommandPaletteUiTest` 3 例 + 仓库结构化查询/最近命令回归；`parity-check` 增补第三十九轮四项断言；全量测试与 Android 构建记录见 `apps/mobile-cmp/docs/PLAN-2026-12-24-round39.md`。

### R63（切片 3）：GPUI 快照快通道非空列直读微优化（2026-12-24）

- **性能**：`snapshot_fast` 对迁移 DDL 保证 NOT NULL 的列（id/title/priority/status/done/数值/时间戳）免去逐列 `sqlite3_column_type` 二次 FFI，可空列仍保留 NULL 判定；标签投影同步直读；删除 4 个不再使用的辅助函数。release 探针受宿主抖动影响（tasks 24–45ms、`load_snapshot` 33–35ms 与切片 1 同档），不宣称显著收益；等价性/连接复用/标签投影 3 单测全绿。
- **验证**：`orbit-core --lib snapshot_fast` 3 passed；GPUI check/clippy 0；纯逻辑 173 沿用；未重打 release/NSIS。
- **文档**：新增 `docs/59_gpui-r63-snapshot-decode-micro.md`，并说明新增可空列须同步移出直读名单。

### R63（切片 2）：GPUI 详情抽屉图标动作无障碍名补齐（2026-12-24）

- **无障碍**：详情抽屉行内删除按语义补 `aria_label`（删除子任务/评论/关联），描述复制（复制描述）、附件添加/删除、子任务提到顶层/添加子任务/升级为独立任务等剩余无文本图标钮全部补齐 UIA 可访问名。
- **验证**：check/clippy/fmt 0；`pure_logic` 173；debug exe `e2e-smoke` 21/21、`check-geometry` OK；`gpui-style-audit` 100/100、`gpui-parity` 138/23/14、`audit-unbounded` 0 命中。
- **文档**：新增 `docs/58_gpui-r63-detail-a11y.md`。

### R63（切片 1）：GPUI 看板卡片阴影层次与日历导航提示/无障碍（2026-12-24）

- **UI 表现力/无障碍**：新增 `motion::card_shadow(dark, hover)` 单点定义两级卡片阴影；看板卡片休息态 `shadow-sm`、悬停态 `hover:shadow-md`（对齐 Tauri 卡面层次，选中态强调描边优先）；日历上一页/下一页按钮补 `aria_label` 与 500ms 悬浮提示，年视图上一年/下一年按钮补可访问名。
- **验证**：check/clippy/fmt 0；`pure_logic` 173；debug exe `check-geometry` OK、`visual-baseline` 6/6（含 kanban-light）、`e2e-smoke` 21/21（重跑；首次受宿主焦点抖动失败 2 步）；`gpui-style-audit` 100/100、`audit-unbounded` 0 命中。
- **文档**：新增 `docs/57_gpui-r63-hover-affordance.md`。

### R62（收口）：六切片交付、release 重打与 20k 复采（2026-12-24）

- **交付链**：R62 六个独立提交（`120171b3` 快照快通道 → `a45a1ba5` 日期口径 → `632e0545` 搜索高亮 → `ecb8598f` 无障碍 → `9aa74b33` 列表过滤高亮 → `53c568f9` 命令面板高亮）合入 `main`。
- **release 复验**：重打 exe **38,177,280 B**（sha256 `78ed0df4…`）+ NSIS **10,360,899 B**（sha256 `89c19588…`，`INSTALLER_OK`）；release `e2e-smoke` 21/21、`check-geometry` OK、`visual-baseline` 6/6；20k `perf-probe` 两跑 `first_frame` **558/591ms**、`ws_late` **96.8/97.0MB**、`render p95` 0.541/1.371ms、`render max` **2.160/4.145ms**、idle CPU **0.016/0s**；release 启动 trace warm `snapshot_queries` **51–53ms** / `boot_enter→phase_ready` **63–65ms**（冷缓存 run0 179/197ms）、数据后首帧 render **1.9–2.6ms**。
- **验证**：`pure_logic` 173、`workflow` 3、`ui_behavior` 6、`orbit-core --lib` 999；静态门禁全绿。
- **文档**：新增 `docs/56_gpui-r62-release-closeout.md`（提交链、产物指纹、trace/perf 读数与遗留）。

### R62（切片 6）：GPUI 命令面板关键词高亮与选中指示条（2026-12-24）

- **UI 表现力**：命令面板（Ctrl+P）输入过滤后，命令/最近任务标题中的命中关键词复用 `widgets::highlighted_text` 原语高亮（强调色 + 16% 强调底 + 半粗体），未命中回落普通文本；选中行补 2px 左缘强调色指示条，与全局搜索/侧栏选中态同语言。
- **验证**：check/clippy/fmt 0；`pure_logic` 173、`workflow` 3、`ui_behavior` 6；debug exe KimiCU 实机 Ctrl+P 输入「视图」目检高亮与选中条；`check-geometry` OK、`visual-baseline` 6/6、`e2e-smoke` 21/21；`gpui-style-audit` 100/100、`audit-unbounded` 0 命中。
- **文档**：新增 `docs/55_gpui-r62-command-palette-highlight.md`。

### R62（切片 5）：GPUI 页头列表过滤关键词高亮（高亮文本上收原语层）（2026-12-24）

- **UI 表现力**：高亮文本上收为 `widgets::highlighted_text(text, keyword, color, accent, size, strikethrough)` 原语（搜索浮层与列表行共用），命中片段强调色 + 16% 强调底 + 半粗体，未命中回落普通文本零 styled runs；页头搜索过滤列表时任务标题命中关键词直接高亮，已完成标题保留划线语义；全局搜索改走同一原语。
- **验证**：check/clippy/fmt 0；`pure_logic` 173、`workflow` 3、`ui_behavior` 6；debug exe KimiCU 实机输入「读书」目检列表高亮与省略布局；`check-geometry` OK、`visual-baseline` 6/6、`e2e-smoke` 21/21；`gpui-parity` 138/23/14、`gpui-style-audit` 100/100、`audit-unbounded` 0 命中。
- **文档**：新增 `docs/54_gpui-r62-list-filter-highlight.md`。

### R62（切片 4）：GPUI 侧栏项目行与任务行动作无障碍 / 悬浮提示对齐（2026-12-24）

- **UI/无障碍**：侧栏项目行补 `Role::Button` + `aria_label("项目 {title}，{N} 项未完成")` + `aria_selected` + tab 焦点与 Enter/Space 选中；折叠箭头补角色/`aria_label`/`aria_expanded`/键盘切换；待回顾徽标补角色/可访问名/键盘入口；项目标题悬停显示「{title} · {N} 项未完成」并保持省略布局；侧栏头三个图标钮补 `aria_label`；列表/表格行尾「我的一天 / 收藏」补动态 `aria_label` 与悬浮提示（表格自绘钮补 `Role::Button`）。
- **验证**：check/clippy/fmt 0；`pure_logic` 173、`workflow` 3、`ui_behavior` 6；debug exe KimiCU 读取 UIA 树确认项目行/折叠/待回顾/行尾按钮名称全部可见；`check-geometry` OK、`visual-baseline` 6/6、`e2e-smoke` 21/21；`gpui-style-audit` 100/100、`audit-unbounded` 0 命中。
- **文档**：新增 `docs/53_gpui-r62-a11y-sidebar-rows.md`。

### R62（切片 3）：GPUI 全局搜索关键词高亮与选中指示条（2026-12-24）

- **UI 表现力**：新增 `logic::highlight_ranges`（大小写不敏感、非重叠、字符边界安全的命中区间，支持 Unicode 小写展开）；全局搜索标题/副标题命中片段以主题强调色 + 16% 强调底 + 半粗体高亮，未命中回落普通文本；键盘选中行补 2px 左缘强调色指示条（与导航选中同语言）。
- **验证**：`pure_logic` **173**（新增 `highlight_ranges_match_case_insensitively`）、`workflow` 3、`ui_behavior` 6；check/clippy/fmt 0；debug exe 实机 KimiCU 输入「示例」目检高亮与选中条、`check-geometry` OK、`visual-baseline` 6/6、`e2e-smoke` 21/21；`gpui-parity` 138/23/14、`gpui-style-audit` 100/100、`parity-report` 14/14、`gpui-gate` 14 项、`audit-unbounded` 0 命中。
- **文档**：新增 `docs/52_gpui-r62-search-highlight.md`（实现、实机证据与边界）。

### R62（切片 2）：GPUI 日期/时间展示口径对齐 Tauri 规格（2026-12-24）

- **功能/UI 对齐**：表格「开始/截止」改按 `dateTextOf` 口径（±15 天内相对时间，否则 `MM-DD`）并在渲染帧取时；`date_cell` 加溢出裁剪与完整日期悬浮提示（`截止 yyyy-MM-dd HH:mm` / `开始 yyyy-MM-dd`），默认列宽 Start/Due 78→96；详情与新建的开始日期改 `yyyy-MM-dd`、截止/提醒改 `yyyy-MM-dd HH:mm`（统一走 `date_utils::format_date_time/format_ymd`，删除本地重复格式化器）；详情评论相对时间改 `<7 天无空格` + `yyyy-MM-dd` 回落，活动历史时间改绝对 `yyyy-MM-dd HH:mm`；看板卡片截止胶囊补「已逾期 · 截止 M月d日 HH:mm」/「截止 M月d日 HH:mm」悬浮提示（docs/04 §3.4）。
- **验证**：`pure_logic` **172**（新增 `date_display_formats_match_tauri_spec`）、`workflow` 3、`ui_behavior` 6；check/clippy/fmt 0；debug exe `check-geometry` OK、`visual-baseline` 6/6（maxDistance=6）、`e2e-smoke` 21/21；`gpui-parity` 138/23/14、`gpui-style-audit` 100/100、`parity-report` 14/14、`gpui-gate` 14 项、`audit-unbounded` 0 命中；表格/详情/新建实机截图目检通过。
- **文档**：新增 `docs/51_gpui-r62-date-display-parity.md`；关闭 R61 遗留「日期紧凑展示格式」项；边界：表格窄窗相对文案截断（省略号+悬浮完整日期兜底）、release/NSIS 未重打。

### R62（切片 1）：GPUI 首屏快照高速只读通道——池连接原始句柄 + 定长列序解码（2026-12-24）

- **运行时性能**：新增 `orbit-core::db::snapshot_fast`——经 `SqliteConnection::lock_handle()` 借出连接池已认证连接的 `sqlite3*` 句柄，按 `LIST_COLUMNS_TASKS` 固定列序下标解码（`list_tasks_snapshot_default`）与标签投影 `read_task_labels_projection`；任何错误返回 `Err` 由调用方回落原 sqlx 通道。GPUI `service::load_snapshot` 任务主查询走 `business_api::list_todo_tasks_snapshot_fast`（独立 `tokio::spawn`，失败回落 `list_todo_tasks_with_description`）；`todo_api::task_labels_projection` 优先快通道、失败回落原实现。`gpui-parity` 白名单登记 `list_todo_tasks_snapshot_fast`（138/23/14）。
- **实测收益**：debug 分项探针 `boot_dir` **413.8ms→88.9ms（约 4.65×）**、任务查询 **149.6–169.2ms→26.3–27.1ms（约 5.6×）**、`load_snapshot` **259.9–287.8ms→61.7–65.3ms（约 4.2×）**；release 启动 trace `snapshot_queries_start→done` **308ms→52–65ms**、`boot_enter→phase_ready` **341ms→66–80ms**、数据到达后首帧 render **10,523µs→2,099–2,776µs**（3 跑）。
- **验证**：`orbit-core --lib` **999 passed**（含 3 个新等价/连接复用用例；本机 `TEMP` 指仓库 `target/tmp`）、GPUI `pure_logic` 171 / `workflow` 3 / `ui_behavior` 6、check/clippy/fmt 0、release `e2e-smoke` **21/21**、静态门禁全绿；新 release exe 38,113,792 B sha256 `93e8271a…`；NSIS 未重打。
- **文档**：新增 `docs/50_gpui-r62-snapshot-fast-path.md`（审计、实现、A/B 读数与遗留）。

### CMP 第三十八轮：三线优化交付（2026-12-24）

- **性能记分板（阶段一）**：新增 `CmpScorecardTest`（1k/20k/100k 任务过滤/统计/搜索/勾选/批量/编解码/冷加载/堆/落盘字节）与 `perf-metrics/cmp-scorecard.mjs` fail-closed 门禁，冻结基线读数；实测生产存储 `encodeDefaults=true` 下 20k 完整快照 12,385,096B，单任务编辑整库写盘 12,385,183B（写放大 1×），100k 冷加载 420ms、搜索 56.9ms，作为阶段二运行时引擎主攻依据。
- **运行时数据引擎（阶段二）**：单任务/≤8 条同序更新走增量派生索引（项目计数/未完成数增量维护，全量兜底）；≥2000 任务列表筛选与统计投影移到工作线程（保留上一结果防闪空）；桌面/Android/iOS 存储新增快照 + 增量日志：单任务编辑只追加一帧（20k 实测 **355B vs 12,385,183B，写放大 34,887×**；100k 174,921×），加密帧 AAD 绑定序号，坏尾/截断修复、压缩残留跳过、重排/恢复/导入整库兜底，并发写入基准硬门禁 `≥1000×`。
- **UI 表现力（阶段三）**：新增统一 `orbitTween`/`orbitSpring` 与「减弱动态效果」开关（外观页持久化、根装配注入）；新增按压弹簧/微光骨架/数值滚动/错峰入场原语；任务行、详情标题、统计数字与分布条/热力图、日历月网格、搜索骨架、同步阶段结果、FAB 按压接入；减弱动态时全部直接落终态并保留读屏语义。
- **功能覆盖（阶段四）**：新增 Logbook 完成历史页（「更多」菜单 + 已完成卡入口、项目/时间筛选、恢复/删除撤销、空态）；看板卡片拖拽把手跨列改归属（项目/状态/优先级/标签换主/截止桶五档纯函数落点 + 撤销 + 浮层高亮）；表格五列表头排序（升降序、空值沉底、排序键/方向持久化）。

### R61：GPUI 综合冲刺——UI 表现力、功能覆盖与运行时性能（2026-12-24）

- **功能覆盖**：详情描述悬浮预览对齐 Tauri `DescriptionPreviewHover`——设置开关/延迟热同步、仅描述溢出 256px 限高且非编辑态触发、根级左侧浮层（`desc_preview_layout` 左侧翻转/下缘上移/窄窗收缩）、60vh 封顶可滚动、167ms 淡入 + 4px 滑入、移开/切任务/进入编辑即收起；拖拽落点外松手后 `window.on_next_frame` 兜底清理 `drag_hover`/`project_drag_hover`/`ungrouped_drag_hover`/`timeline_preview`/`timeline_drag_origin` 残留（docs/46 F6 登记项，延后一帧规避与 `on_drop` 顺序冲突）。
- **UI 表现力/无障碍**：详情头部 5 枚 `icon_action`（收藏/我的一天/复制/删除/关闭）、完成复选框、标题入口补 `Role` + `aria_label` + `tab_index(0)` + `focus_visible`（Enter/Space 键盘激活）；预览浮层动效走 `motion::BASE/ease_out` 与减少动效闸门。
- **运行时性能**：`DailyActivityCounter` 7 日分桶改由 `date_utils::day_bounds_ending` 预计算 8 个本地日边界（含夏令时 23/25h 日，新增 `next_day_start`），`bucket` 仅边界比较——消除 20k 夹具近 7 日 14,166 条任务的 `start_of_day` 逐条换算（从 1.4 万次降到 8 次）及每次逾期边界 `stats` 重算的同量级开销；debug 首帧 render **35.9–44.2ms→11.65ms（约 3.1–3.8×）**，release 20k `render max` 同窗口 A/B **22.384/23.965ms→2.687/9.270ms（中位 23.17→5.98ms，约 3.9×，最优 8.3×）**。`contains_ci` 零分配快路径（ASCII 关键词字节忽略大小写比对 + 无大小写映射 Unicode 区间校验；拉丁扩展/希腊/西里尔/特殊展开回退原实现）→ debug 基准 `contains_ci` 58.4→28.5ms、中文投影 46.5→21.0ms、英文标记投影 46.4→20.6ms（约 2.1–2.2×）。`load_snapshot` 任务主查询并入 11 路辅助查询 `tokio::join!` 并发，补 8 个 `startup_trace` 分点（新 exe `boot_enter→phase_ready` 211–255ms）。列表/议程/日历右栏/四象限改帧级时钟（每帧 3 次时区换算替代每行 ~100+ 次）；详情描述展示态借用 `&str`、复制文本点击时取（去每帧整段 String clone）。
- **验证/门禁**：`pure_logic` **166→171 ×2**、`workflow` 3 ×2、`ui_behavior` 6 ×2；`check --bins --examples` / `clippy --lib -D warnings` / `fmt --check` 0；release `e2e-smoke` **21/21 ×2**、`check-geometry` OK ×2、`visual-baseline` **6/6**（maxDistance=6）×2；`gpui-parity` 138/23/13、`gpui-style-audit` 100/100、`parity-report` 14/14、`ui-entry-parity`/`cross-shell-geometry`/`gpui-gate --gate`（14 项）/`audit-unbounded --gate`（0）/`oss-parity --gate`/`VERSION_SYNC_OK 0.1.5`/`release-artifacts-audit --gate`（stale=0 missing=0）各两遍全绿；20k 同窗口 A/B `first_frame` 610→547ms（中位，噪声内偏优）、`render p95` 0.484→0.468ms（噪声内持平）、`render max` 23.17→5.98ms；debug 实机 hover 目检描述悬浮预览通过（截图 `docs/screenshots/gpui-r61-desc-preview.png` 本机留存）。
- **产物**：release `orbit-gpui.exe` **38,086,656 B（36.32MiB）** sha256 `e8c87ee73569d0c0d9f0a4ac09874a48658119b9f66a54909ef6e3611c6eb569`；NSIS `Orbit-GPUI_0.1.5_x64-setup.exe` **10,344,546 B（9.87MiB）** sha256 `ade25e45a4ef073edf3eb4942100b1b57c8789aeb84ebe93e79784ba240737fb`（`INSTALLER_OK`）。
- **文档/边界**：新增 `docs/49_gpui-r61-performance-ui-2026-12-24.md`（差距、实现、A/B 与 debug 基准、复跑命令）；遗留：详情/新建日期紧凑格式（`MM-DD` vs Tauri `yyyy-MM-dd`）、新浮层未单列 UIA 脚本、`present` 路径未重采沿用 R58 0.57ms/6.27ms、非 Windows/读屏/多屏与真机拖拽回归等既有边界。

### CMP 第三十七轮：桌面快捷键、搜索命中高亮与勾选触感（2026-12-24）

- **功能覆盖**：新增桌面全局快捷键 `AppShortcut` / `PendingShortcuts` 通道与 `DesktopMain` 键盘映射（`Ctrl/Cmd+N` 新建任务、`Ctrl/Cmd+F`/`K` 搜索、`Ctrl/Cmd+,` 设置、`Esc` 返回），`OrbitApp` 根装配消费（新建走快速添加、返回先关弹层再退栈）。
- **UI 表现力**：搜索命中片段高亮（`OrbitHighlightedText` + 纯函数 `highlightRanges`：大小写不敏感/不重叠/trim；任务标题与完成态划线叠加，项目/评论同步高亮）；`OrbitCheckbox` 勾选/取消补系统触感（`ToggleOn/ToggleOff`）。
- **验证**：`:desktopApp:classes` 编译通过；新增 `HighlightRangesTest` 4 例、快捷键通道用例与根装配 UI 链路用例；`style-check` / `parity-check` / `token-parity` 85/85 / `ktlint-check` 全绿；全量 `desktopTest` **362/362**（0 fail / 0 skip）见 `apps/mobile-cmp/docs/PLAN-2026-12-24-round37.md`。

### CMP 第三十六轮：动效体系、完成态划线动画与筛选热路径（2026-12-24）

- **UI 表现力**：新增 `core/theme/OrbitMotion.kt` 动效 Token（与 Flutter `AppMotion` 同源的时长/曲线/缩放档）；新增 `OrbitStrikethroughText` 完成态标题划线动画（真实 `Text` 节点 + 行度量绘制 1.5dp 删除线自左向右 260ms 绘入 + 文字色过渡，首帧即终态），接入任务行/详情标题与子任务/四象限/搜索行/看板卡/表格行 7 处；任务行收藏/我的一天切换加颜色过渡与 1.3× 弹跳，`OrbitChip` 颜色过渡，页头进度线平滑推进，FAB 按压缩放 + 长按触感，`OrbitAppState.navForward` 驱动入栈/出栈页轻滑入淡入转场。
- **运行时性能**：`TaskQuery.filter` 7 层 `Sequence` 链改单趟循环（谓词逐条等价，`matchesView` 单点），20k 任务过滤+排序桌面实测 7–13ms；`PerformanceProbeTest` 补 20k 任务 `toggleDone` 200 次写路径探针（1.5–4ms/op）。
- **验证**：全量 `desktopTest` **356/356**（0 fail / 0 skip，新增 2 例）；`style-check` / `parity-check` / `token-parity` 85/85 / `ktlint-check` / `sync-version` / `version-monotonic` / `release-log-check` / `release-readiness` / `release-rollback --self-test` 全绿；计划与边界见 `apps/mobile-cmp/docs/PLAN-2026-12-24-round36.md`。字面「1000 倍」不可验证，按可测最大幅度改进并登记剩余架构项（增量索引/分段持久化）。

### R60：GPUI 端到端全流程——F6 功能长尾收口、UI 细节与渲染热路径（2026-12-24）

- **核查**：`git pull --ff-only origin main` 至 `22871aab`；远端仅 `main` 无其它分支；crates.io 与 GitHub release 核对 `gpui = 0.3.0` / `gpui-kit = 1.1.0` 为当前最新（无预发布更新）且已精确锁版。
- **阶段一 · 功能对齐**：`DatePicker` 新增纯日期模式（开始日期/筛选器/重复结束日）、头部月/年面板（1900–2100 分页）与滚轮切月（`WheelPager` 24px/150ms）；详情提醒新增自定义与编辑统一走日历+时分选择器与相对/时间快捷档，移除自由文本输入；重复规则结束日期改纯日期选择器（落库 23:59:59）并新增 `logic::next_repeat_preview`（天/周/月/月第 N 个星期/年/按完成日）在详情与新建展示「下次 M月D日（周X）」；新建描述改 Markdown 展示/编辑双态（点击或 Enter/Space 进入、Ctrl+Enter/Esc 收起并归还焦点、实时 5000 上限，详情同步实时钳制）；保存筛选器四个绝对日期字段改纯日期选择器（无非法输入、即时回写并清相对窗口互斥、本地时区展示、根级 overlay + Esc 关闭）；新建提醒相对档复用 `logic::reminder_presets` 补齐「结束时」；`pure_logic` 162→165。
- **阶段二 · UI 优化**：重复规则「按完成日推进」补 tooltip；详情描述展示区限高 256px 可滚动（切任务复位偏移）+ 角色/可访问名/键盘进入编辑；提醒行编辑/持续徽标/删除与项目编辑色板/回顾节奏补 `role/aria_label/aria_toggled/tab_index`；禁用态 toggle 补 `aria_description("不可用")`；新建描述收起归还抽屉根焦点、重复结束日清除回写。
- **阶段三 · 性能优化**：`views/markdown.rs` 单条最近文本解析缓存（`Rc<Vec<Block>>` 借用渲染、>32 KiB 不缓存、bounded 标记）；`DatePicker` 42 格月历按显示月预计算本地日期/农历副标签/节假日并外提 `today`；`gpui-parity` 白名单登记 `todo_api::next_repeat_at_ex`（预览复用 core 完成引擎，138/23/13）；`pure_logic` 165→166。
- **验证/产物**：`pure_logic` **166 ×2**、`workflow` **3 ×2**、`ui_behavior` **6 ×2**；`fmt --check` / `check --bins --examples` / `check --lib --features present-probe` / `clippy --lib -D warnings` 0；release `e2e-smoke` **21/21 ×2**、`check-geometry` OK、`visual-baseline` **6/6**；`gpui-parity` 138/23/13、`gpui-gate --gate` 14 项、`gpui-style-audit` 100/100、`parity-report` 14/14、`ui-entry` / `cross-shell` / `audit-unbounded` 0 / `oss-parity` / `VERSION_SYNC_OK 0.1.5` / `RELEASE_ARTIFACTS_OK` 全绿；release exe **38,064,640 B（36.30MiB）** sha256 `af2e6d90…` + NSIS **10,339,613 B（9.86MiB）** sha256 `1fbbfe19…`；20k `perf-probe` 两跑 first_frame **532/526ms**、ws_late **92.4/92.1MB**、render p95 **0.440/0.349ms**、render max 20.16/20.40ms、idle 0.125/0.109s/5s；present 路径未改动沿用 R58 0.57ms/6.27ms 基线（未重采）。
- **文档/边界**：新增 `docs/48_gpui-r60-e2e-2026-12-24.md`（计划、提交链、验收读数与遗留）；`docs/README`、`AGENTS.md`、`baselines.json $r60Remarks` 与账本同步；遗留：详情描述悬浮预览、日期紧凑展示格式、新浮层未单列 UIA 脚本、非 Windows/读屏/多屏与拖拽落点外收尾等既有边界。

### R77（NSH）：第 77 轮端到端全流程——最新 nightly a6ab419、功能对齐、UI/性能优化与生产打包（2026-12-24）

- **工具链**：nsh 追新至最新 nightly **`a6ab419`（`nsh 0.11.0 nightly 2026-12-23`）**（zip SHA256 `7df3f8c0…d001` 与 GitHub API digest 一致）；`ext/orbit-native` `nsh-core = "=0.11.0"` 与锁文件同步；`nsh-kit` 为随行 `nsh/base`（无独立包）；`nsh-parity` 同线断言更新。
- **阶段一 · 功能对齐**：活动历史移植 Tauri `describeActivity` 全集（22 动作文案、label/target 拼接、changes/fields 回退、优先级/状态/重复规则/30 字截断）并接入详情；移植 `quickdates`（日期/时间快捷档、相对截止 09:00/前 1h·30m·15m、结束时 `reminderEndMs`、同刻去重、22:00 后隐藏今晚档）接线详情截止/提醒与任务右键截止/提醒面板；新建任务默认今天零点开始、开始日期选择器改纯日期语义；DEV 测试数据两步确认；保存筛选器严格日期解析/损坏条件禁写/名称必填/区间倒置提示/清除区间；任务字段编辑与单条完成撤销（含重复下一期软删、撤销后详情草稿回读）；新建草稿放弃确认；规划今天展示原因/未排项、午休起止与 apply 撤销；表格/看板/四象限共享批量操作条。
- **阶段二 · UI 优化**：活动历史行可换行；任务右键菜单按窗高约束 + ScrollArea；补齐 snackbar/日历格/看板列 `motion-reduce` 与任务行/表格行/排序头/看板卡/导航项/菜单焦点环与角色标签；QuickAdd NLP 预览改 computed 单次解析；多行占位符顶对齐。
- **阶段三 · 性能优化**：`snapshot` 路由支持 `compact:true`，`refresh` 走紧凑列式快照并去除 `loadDetail+refresh` 双拉；命令面板/最近任务改 computed + top-5 单遍插入、激活行 O(1)，全局搜索结果 computed + 请求序号防旧回包；可见任务复用 `reminderTaskIds` 缓存、项目 scope Set、过滤结果零二次拷贝、标题排序复用 `Intl.Collator`、`taskById` 索引、看板单遍分桶；周回顾批量顺延串行写完只刷新一次。
- **验证/产物**：`nsh check` ok（0 错误 0 警告）、`tsc` 0、无头 **131/131 ×2**（基线 124，+7 例）；`nsh-style-audit` 42→**51/51**、`nsh-parity` / `ui-entry-parity` / `cross-shell-geometry` / `audit-unbounded --gate` / `oss-parity --gate` / `VERSION_SYNC_OK` 全绿；重打 0.1.5/build 11：`Orbit.exe` **56,211,968 B**、zip **33,530,232 B**、`Orbit-setup.exe` **23,847,763 B（22.74MiB）**，`smoke-packaged` → `ORBIT_NSH_SMOKE_OK`；20k 夹具探针两跑 `interactiveMs` **463/481ms**（R76 中位 ~502，约 −30ms）、稳态 WS 144.9/145.2MB、idle CPU 0.094/0.219s/5s、`scrollUpdateP95Ms 0.04ms`；集成探针 tray/autostart/单实例通过，`quickAddHotkeyRegistered=false` 为同机常驻 `orbit.exe` 占键边界；锁屏 rAF 不可用、`NSH_UPDATER_SECRET` 未配置、真实 150/175% / UIA / IME / 非 Windows 真机沿用登记。
- **文档**：新增 `docs/47_nsh-r77-e2e-2026-12-24.md`（计划、提交链、验收读数、未关闭长尾与边界）；`docs/21` §32、`docs/README`、`AGENTS.md` 与账本同步。

### R59：GPUI 端到端交付——功能对齐、交互焦点闭环与热路径优化（2026-12-24）

- **核查**：`main` 与 `origin/main` 同步（起点 `f315eff6`，期间合入并发 NSH R76 `465da1f8`）；远端仅 `main` 无其它分支；crates.io 最新 `gpui = 0.3.0` / `gpui-kit = 1.1.0` 已精确锁版。
- **阶段一 · 功能对齐**：DEV 测试数据改两步确认 + 每步 3s 冷静期（Tauri `test-data-confirm` + `DangerousConfirmDialog` 同口径）并抽 `dev_seed_confirm_copy` / `format_count`；新建/详情持续提醒间隔读取 `settings.constant_interval_ms`（`TodoPrefsChanged` 同步已打开抽屉）；开始日期归一本地零点；详情提醒快捷档改走 `quick_datetime_options`（22:00/下周一）；活动历史移植 `describeActivity` 全集（动作/target/label/字段值/重复规则/30 字截断）；`pure_logic` 156→**162**。
- **阶段二 · UI 优化**：列表/看板勾选止冒泡；搜索卡片拦截 `mouse_down` 点击结果不关层；命令面板执行/打开最近任务走 `close` 归还根焦点；根层 Esc 先 `dismiss_page_overlay_on_escape` 关弹层再列表清选区；详情日期选择器提升根级 overlay（全窗遮罩、不被 348px 卡片裁切）；`keyboard_nav_ok` 纳入容量/详情内输入；rail 回收站/统计统一 `switch_page`；标签/筛选/规划/周回顾打开聚焦自身、各弹层 `Closed` 归还根焦点、评论/项目编辑关闭归还、两段确认保留首次 return focus；重复规则 chip/按钮与日期格补无障碍名。
- **阶段三 · 性能优化**：`quick_counts` 单遍 + `QuickViewBounds` 复用、`matches_quick_view` 惰性边界；`stats()` 三遍全表扫描→单遍（逾期边界 + `DailyActivityCounter` 并入主循环）且窗口外旧任务 2 天缓冲快筛；搜索 `contains_ci` 零分配快路径（Unicode 等价用例）；`resolve_data_dir`/`settings_path`/截图 env 钩子缓存；`theme::fonts` 按家族版本+字重线程本地缓存 `Font`；`format_due_label` 复用偏移（4→2 次 Local）。
- **复采/产物**：20k release `perf-probe` 两跑 first_frame **553/585ms**（中位 569 vs R58 594.5）、12s WS **91.0/92.2MB**、render p95 0.496/0.499ms、render max **26.9/23.9ms**（R58 136–168ms）、idle 0.094/0.156s/5s；release `orbit-gpui.exe` **37,969,920 B** sha256 `25833f6d…` + NSIS **10,323,287 B（9.85MiB）** sha256 `5b733cce…`；`INSTALLER_OK` / `RELEASE_ARTIFACTS_OK`。
- **验证/边界**：`pure_logic` **162 ×2**、`workflow` **3 ×2**、`ui_behavior` **6 ×2**；fmt/check bins+examples/present-probe/clippy -D warnings 0；release e2e **21/21**、`check-geometry` OK、`visual-baseline` **6/6**、parity 138/23/12、gate 14、style audit 100/100、parity-report 14/14、ui-entry/cross-shell/audit-unbounded/oss-parity/bump 全绿；新增 `docs/46_gpui-r59-e2e-delivery-2026-12-24.md`；F6 功能长尾（提醒编辑 DatePicker、重复规则结束日期/下次预览、日期选择器月年跳转/滚轮、新建 Markdown 双态、筛选器日期选择器）、拖拽落点外收尾与部分无障碍边界如实登记未关闭。

### R58：GPUI 端到端交付——present 探针门禁、交互缺陷修复与启动/渲染优化（2026-12-24）

- **核查**：`main` 与 `origin/main` 同步且无其它分支；`gpui = 0.3.0` / `gpui-kit = 1.1.0` 为 crates.io 与 GitHub 当前最新（无更新预发布），精确锁版未变；`pure_logic` 156、`ui_behavior` 6、`workflow` 3、到屏 E2E 21 步 ×2、几何/视觉/全部静态门禁通过。
- **阶段一 功能对齐**：关于页 `orbit-core` 版本改编译期壳版本（`v0.1.5`）并补断言；项目排序改走 `todo_api::update_todo_project_sort_order`（跨壳共享 138 / Tauri 独有 23 / GPUI 独有 12）；`apply_boot` 补 `task_by_id`/`next_overdue_ms`；修复 Ctrl+0 u8 下溢 panic、日期步进被确认读旧值覆盖、Ctrl+Z 未让位 new_label/重复编辑器/日期输入、新建抽屉残留文本与脏判定、命令面板 j/k 死键、标签管理取消编辑+单标签改色、保存筛选器 6 档截止窗口/区间互斥/倒置校验/清除区间、任务描述 5000 字符上限与计数。
- **阶段二 UI 优化**：列表/看板/矩阵/表格行 Enter/Space `stop_propagation`；表格空态图标对比度修正 + 新建任务入口；矩阵四象限改用 `Palette` 语义色（暗色可读）；修复侧栏拖拽松手弹回并统一鼠标松手收尾侧栏/表头列宽/详情拖拽；日期弹层 368 宽/44×48 日格/24px 步进钮/缩放字号；标签色板 aria/hover。
- **阶段三 性能/动效**：新增默认关闭的 `present-probe = ["gpui-kit/profiler"]` 特性（gpui foreground journal → `present_us`/`frame_us`），`perf-probe.ps1` 输出 `present_p95_ms`/`frame_p95_ms`，`gpui-gate` 增 `presentP95Ms`/`frameP95Ms`（≤16.7ms，14 项），`gpui-style-audit` **100/100**；20k present-probe 两跑 `present p95 0.556/0.589ms`、`dirty→present p95 6.103/6.441ms`；低风险优化：帧/启动/表格探针环境缓存、启动共享偏好同值不写盘+去重复 load、`load_snapshot` 单遍产出计数/id 索引/逾期边界、快捷视图边界外提、undo toast 借用、心跳/窗口存档/后台轮询节流；常规 release 复采 20k first_frame 640/549ms、WS 95.8/92.4MB、render p95 0.402/0.452ms；100k WS 126.5MB、render p95 0.465ms；exe **37,950,976 B（36.19MiB）** + NSIS **10,314,475 B（9.84MiB）**，`release-artifacts-audit` OK。
- **文档/边界**：新增 `docs/45_gpui-r58-e2e-delivery-2026-12-24.md`；如实登记当前宿主 `idle_cpu_s` 0.094–0.156s/5s（官方 gpui 0.3.0 Windows VSyncProvider 唤醒口径，未覆盖门禁 0% 基线）、启动复采高于 487ms 历史干净基线（阈值 750ms 内）、DEV 测试数据仍单次确认等边界。

### R58（NSH）：第 76 轮全流程——最新 nightly 58f2f64、新建任务/测试数据/短窗适配与首屏 479–510ms（2026-12-24）

- **工具链**：nsh nightly 升至最新 `58f2f64`（2026-12-23，zip SHA256 `7ac15bb6…`）；`nsh-kit` 即随行 `nsh/base`（无独立包）。
- **阶段一 · 功能对齐**：`NewTaskDialog` 补齐 Tauri `task-create-drawer` 深度——状态（新建即完成走完成引擎）、开始/截止 `DatePickerDialog`、自定义时长、完整重复规则（间隔/周几/按月第 N 个星期/结束条件/按完成日/预览）、子任务草稿、自定义提醒 + 持续间隔；`createTask` 透传 `status` 与 repeat 八字段；新增 DEV-only `dev.seed_demo`/`dev.clear_demo` 路由（debug 门禁）与设置诊断测试数据卡；新增 `maintenance.routine` 路由并在桌面启动 20s 后跑一次空闲轻维护；`nsh-parity` 138 共享 / Tauri 独有 23 / NSH 独有 8。
- **阶段二 · UI 优化**：`shortLayout(<420pt)` 折叠次要 chrome（TodayStrip/QuickAddBar/窄窗搜索收为页头搜索图标/列表表头/日历基准与节假日按钮），900×600×175%×最大字号下列表与月历恢复可视；菜单/新建弹层高度按窗高钳制（修 735px 越界）；修复「更多操作 → 项目回顾」死入口；行级 `transition-colors + motion-reduce + focus-visible ring` 统一；新增 2 例 900×600 几何/可视回归。
- **阶段三 · 性能优化**：首屏快照 tasks/aux/counts 三路并行（`snapshotRust totalMs` 194–217ms，`auxMs` 1–6ms）；紧凑快照 v2（可空列 0/`""` 哨兵 + status 数字编码，20k JSON 3.07→2.65MB，JS 解码迁纯函数 `snapshot_wire.ts`）；`primeReadyServices` 次级 RPC 延后 60ms 让首帧先出；探针兜底 80→20ms（≈一帧，锁屏 rAF 不触发）与夹具 5ms 轮询；干净 20k `interactiveMs` **479/494/510/558ms（中位 ~502，最优 479；空闲窗口早前 437/453/452）**，较 R57 552–624ms 实降，落 ≤550 档；重打 release：exe 55,932,416 B / zip 33,410,928 B / Inno Setup 6.7.3 安装器 23,775,478 B（22.67MiB），`artifact-manifest.json` 更新，`smoke-packaged` 通过。
- **验证/边界**：`nsh check` ok、`tsc` 0、无头 **124/124 ×2**；`nsh-style-audit` 36→**42/42**、`nsh-parity` 138/23/8、`ui-entry-parity`/`cross-shell-geometry`/`audit-unbounded --gate` 全绿；20k 稳态 WS 139.9–144.6MB（空库 79.9，较 R57 上浮未归因，P2 仍 ≤180 档）；集成探针 tray/单实例通过，`quickAddHotkeyRegistered=false` 因同机另一常驻 Orbit 实例占用 `Alt+Shift+O`；锁屏会话 rAF 间隔不可用，`scrollUpdateP95Ms 0.04–0.05ms` 有效。

### R57：三壳续轮——NSH 紧凑快照/静默换值、Rune Logbook 日头与探针、GPUI 列表投影零克隆（2026-12-23）

- **NSH 83.60 → 85.50**：`boot/unlock` 首屏快照改列式紧凑线格式（`COMPACT_TASK_COLUMNS` 17 列 + `taskColumns` 表头，7.7MB→3.2MB JSON 字符）；JS `decodeCompactTasks` 固定列序展开 + `largeArraySignal.setSilent` 首屏静默换值（`tasksSetMs` 60→0）→ 干净 20k `interactiveMs` 628→**552–624ms（中位 ~580，最优 537）**，维持 P1 8（距 ≤550 一档 ~30ms）；core 快照查询试探顺序扫描+固定列序下标解码（Python 155→103ms，Rust tasksMs 仍 188–215ms）；滚动探针新增 `scrollUpdateP95Ms≈0.02ms`（rAF p95 11–19ms、dropped 0）→ P3 6→9；Dialog fade/菜单入退场守卫 → U3 7→8；修复 `package-windows.mjs` ISCC 默认路径转义并切 Inno `lzma2/ultra64`（安装器 23,414,347→**23,116,610 B**）；`nsh-style-audit` **36/36**；单测 117 passed ×2。
- **Rune 87.90 → 89.40**：Logbook 完成日头改独立非交互版式（`done_day_header`：✓ + 今日胶囊 + `N 条` + 分隔线；`done-*` 忽略折叠键，新增回归）→ U5 9→10；`cargo test --lib` **269 passed**，`rune-style-audit` **61/61**；干净 20k `perf_interact` update p95 **0.136–3.928ms**（P3 8→9）、`present_probe` 24 样本 **p50 6.813 / p95 24.024 / max 40.692ms**（U3 8→9）；`baselines.json#rune` 回写（阈值未放宽）。
- **GPUI 93.60 → 94.10**：`ListProjection`/`RowsCache` 改存 `snapshot.tasks` 下标，不再整表 clone 可见任务（默认列表视图零拷贝，视图消费者按需物化）；同夹具 100k WS 152–187→**133–141MB**（P6 9→10）、20k 98–109→**92–96MB**（P2 10 维持）；release exe 37,867,520 B + NSIS **10,298,924 B（9.82MiB）**；`pure_logic` 152、`workflow` 3、`ui_behavior` 6、`e2e-smoke` 21 步、fmt/clippy/check 全绿。
- **文档/边界**：新增 `docs/44_three-shell-r57-full-score-2026-12-23.md`；宿主机边界与性能残余如实登记（NSH P2 130 边界/P5 22.04MiB/P3 缺 GPU present 探针、Rune R-P1-3 上游内存回归、GPUI P1 487ms 与 100k 98,005 live 夹具口径）。

### R56：三壳满分冲刺续轮——core 快照索引、NSH 几何/平台/安装器、Rune LTO、GPUI 测试数据分区（2026-12-23）

- **Core（三壳共享）**：新增迁移 `0004_todo_tasks_keyset_updated.sql`（`idx_todo_tasks_keyset_updated (is_deleted, updated_at, id)`），20k 首屏 `updated DESC` 键集分页/单查询由 `idx_todo_tasks_is_deleted + TEMP B-TREE` 全表重排改为范围扫（Python 同库 601→108ms，5.6×）；新增 `business_api::list_todo_tasks_snapshot_with_description` 单查询 API；`migration_incremental_upgrade` 9 passed（含 `EXPLAIN QUERY PLAN` 无 TEMP B-TREE 回归）。
- **NSH 76.70 → 83.60**：`SettingsTitle` 18px 对齐 + 侧栏导航 ScrollArea/底部动作固定（900×600 不再裁设置入口）→ 跨壳几何 **10/10**；新增 36 组 UI 缩放/字号/亮暗矩阵 + 13 分区 × 2 窗 = **98 场景**零越界（总单测 **117 ×2**）；时间轴跨零点按日列拆分（`taskTimeBlockDayIndices` + 续块 resize 修正）；`ui_preferences.json` 20 键共享镜像（`prefs.get`/`prefs.merge` + 20 键常量 + 测试隔离）；Windows Credential Manager 同步密码缓存（`keystore.rs` + `keystore.selftest` 实测通过 + 启动静默恢复）；`perf.mark stage=integration` + `integration-probe.mjs`（tray=true/hotkey=true/单实例 secondExit=0）；首屏快照单查询 + `SnapshotPayload` 直序列化（bootRust snapshot 196ms、干净 20k **interactiveMs 628ms**、稳态 WS **129.3MB**、生产滚动 rAF p95 **13.24ms** dropped 0）；Inno Setup 6 安装器 **23,414,347 B** 写入 `artifact-manifest.json`（`package-windows.mjs` 接 ISCC）；`nsh-style-audit` 35/35；`nsh-parity` 共享 135 / Tauri 独有 26 / NSH 独有 8。
- **Rune 87.30 → 87.90**：release `lto="thin"` + `codegen-units=1`（保留 `strip`/`panic=abort`）→ exe **54,791,168 B（−4.0%）**；20k 干净夹具复采 WS **173.1/175.7MB**（≤180 → P2 8）；100k 256.0MB（P6 8）；NSIS `/FINAL` 重打 **17,882,648 B（17.05MiB）**；`cargo test --lib -- --test-threads=1` **268 ×2**；八门禁 ×2 全绿。
- **GPUI 93.00 → 93.60**：设置分区 13→**14**（独立「测试数据」`SettingsSection::TestData`，DEV 内容/生产说明，对齐 Tauri 独立 test-data 分类）；`ui-entry-parity` 映射与 `pure_logic` 14 分区断言更新；`gpui-style-audit` 99/99；release 重打含 core 0004 索引（exe 37,884,416 B）；`check-geometry` / `gpui-parity` / `gpui-gate` / 测试套件全绿。
- **文档/边界**：新增 `docs/43_three-shell-r56-full-score-2026-12-23.md`（三壳 19 项复评与剩余边界）；宿主机边界（非 Windows 真机、读屏、真实 175% 物理矩阵、签名升级、NSH UIA 宿主超时/无 fontFamily API/nsh 更新密钥）如实登记。

### GPUI G55：UI 表现力 / 功能覆盖 / 运行时性能满分冲刺（2026-12-23）

- **UI / 高 DPI / 字体（U1/U2/U4/U5）**：`pure_logic` 新增高 DPI × 主题 × 字号几何矩阵（29,400 组合）与字体家族往返；`ui_behavior` 新增分数 DPI（125%–200%）原语绘制；真实 175% 宿主 `dpi-matrix-probe` **62 场景**（7 主题 × 24 表面 × 1280×832/900×600 × 字号档轮转）62/62；主题强调色前景改按 WCAG 对比度择优；`font_family` 接通主题/外观页输入与 `FontFamilyChanged` 宿主事件；`ORBIT_THEME=dark|light` 同时覆盖 `theme_mode`，修复被窗口外观观察者覆写导致亮暗场景失真；新增 `perf-metrics/gpui-style-audit.mjs` **99/99**（18/18 视图共享 Palette/原语、裸 `px` ≤1、语义色约束）并接入 CI/parity-report。
- **修复 4 个真实运行缺陷（U3/U6，E2E 到屏暴露）**：事件泵在 GPUI 前台执行器上调用 `tokio::time::sleep` 导致「no reactor running」panic（`panic=abort` 下快速添加即进程退出）→ 改用 GPUI 定时器；退出前同步 12s `tokio::time::timeout` 移入 Tokio 任务；命令面板/搜索/新建抽屉关闭归还根焦点，新建抽屉注册 App 级 Esc 拦截器（脏草稿先转内联确认）；7 个关键输入框补 `accessibility_id`/`aria_label`，分段/开关补 `aria_selected`/`aria_toggled`。
- **功能对齐（F1）**：接入 `trash_api::trash_meta`、`sync_conflict_api::count_conflicts`（冲突页权威计数）、`full_sync_backup_api::save_backup_prefs`（async + 调度器统一）、`csv_import_api::import_limits`、`changelog_api::changelog_versions`；`gpui-parity` 共享 **132→137**、Tauri 独有 **29→24**、GPUI 独有 **13→12**，P0=0。
- **发布 / 包体（F4/P5）**：release `panic="abort"` 使 exe **56.5–59.8 MiB → 37,901,312 B（36.15 MiB）**；重打 0.1.5 侧装 NSIS `Orbit-GPUI_0.1.5_x64-setup.exe` **10,310,423 B（9.83 MiB，`/FINAL` + 64MB 字典；原 13.8 MiB）**；`release-artifacts-audit` `RELEASE_ARTIFACTS_OK version=0.1.5 stale=0 missing=0`。
- **测试 / 自动化（F7）**：`pure_logic` **152 ×2**、`workflow` 3、`ui_behavior` 6、`check --bins --examples`/`clippy --lib -D warnings`/`fmt` 全 0；新增 `scripts/e2e-smoke.ps1`（UIA 真实主窗 **21 步 ×2**）与 `scripts/visual-baseline.ps1`（6 场景 dHash **×2 零差异**）；`uia-probe` `action_ok=True/db_action=True`、`ime-probe` `composed=True [你好]`。
- **性能复采与边界**：干净 20k 首帧 **487ms** / WS **97.2MB** / render p95 **0.404ms** / idle **0 s/5s**；50k 499ms / 114.5MB；100k 520ms / **157.9MB**（>150 → P6 9）；`baselines.json#gpui` 已回写（measuredAt=2026-12-23）。docs/42 复评 **90.10 → 93.00**（UI 29.10 / 功能 35.00 / 性能 28.90）；三平台真机/读屏/真实签名升级/175% 以外物理 DPI、F1 余 24 条等价读白名单、F2 test-data 合并与 U3 present p95 探针仍为边界。


### Rune R55：满分冲刺复评——高 DPI/主题矩阵、UIA+IME 实测、跨壳 6 能力与 0.1.5 重打（2026-12-23）

- **UI 表现力 / 高 DPI 矩阵（U1/U4）**：新增 `src/lib.rs::tests::dpi_theme_overlay_matrix_have_no_escape`（150%/175% Env.scale × 6 套主题预设 × 亮暗 × 字号档 0/2/4 × 主视图 5 + 日历五档 + 快捷视图 8 + 3 页面 + 关于 4 页签 + 13 设置分区 + 20 弹层 + 详情编辑态 + 云端孤儿 = **354 场景**全零横向 Escape）；顺带修复 12 类真实溢出：详情截止/开始/时长/子任务编辑 `TextInput` 缺可收缩 flex 槽、标签芯片/关联行/提醒行未截断、提醒四档预设与相对档胶囊越界、标签选择器/重复模式段大字号溢出、日历窄格任务计数挤掉日期徽标、年视图迷你日号分数 DPI 溢出、四象限信息行按可用宽度预算（`measure` + `take`）、批量条 10 钮可收缩截断、`detail-resize` 贴卡片左缘。
- **无障碍（U6）**：修 `scripts/uia-probe.ps1`——输入后页头搜索框随查询词重建使旧 AutomationElement Pattern 失效 → 读值前按 AutomationId 重取节点；`SendKeys` 前 `AppActivate` 激活主窗。真实 release 进程实测：`CHECKBOXES=33 … FOCUSABLE=True`、`TOGGLE before=Off after=removed`、`IME_VALUE=你好 / IME_OK / UIA_OK`。
- **功能对齐（F1）**：跨壳共享能力 127→**133**：`cloud_sync_api::force_sync`（手动/退出/启动同步等待引擎空闲 3s）、`trash_api::trash_meta`、`full_sync_backup_api::save_backup_prefs`（async + `Msg::BackupPrefsSaved`）、`sync_conflict_api::count_conflicts`（权威待处理计数 + 角标/冲突页）、`csv_import_api::import_limits`（CSV 弹层限额）、`changelog_api::changelog_versions`（关于页/搜索目录）；`rune-parity` 白名单 34→**28** / Rune 独有 12→**11**，P0=0。
- **系统集成 / 数据安全（F3/F5）**：`aumid::identity_available()` + `identity_present()` 只读复用已有身份，身份缺失时跳过 `notify_due`/`notify_digest`/`notify_tray_hint` 防 notify-rust 等待线程自旋（+回归用例）；Windows Credential Manager 自检 `KEYRING_OK`。
- **发布/包体（F4/P5）**：release profile `panic = "abort"` + 平台专属 Rune 特性按 `target_os` 拆到 target-specific deps；生产 release `orbit-rune.exe` **57,092,096 B（54.45 MiB）**（−28.5%）；重打 0.1.5 NSIS `Orbit-Rune_0.1.5_x64-setup.exe` **17,764,508 B（16.94 MiB）**（原 19.85 MiB）；`release-artifacts-audit` Rune OK。
- **性能收口（承接并发会话遗留 WIP，本轮验证并纳入）**：`ListRow::Header(Box<ListHeader>)`（64→16B）、`Snapshot` 标签投影去重（`task_label_index` + `label_index` 单份标签定义）、看板整列子树 `rune::memo`。
- **测试/自动化（F7）**：`cargo test --lib` **268 passed**（单线程 ×2）；CI `rune-shell` 单测改 `-- --test-threads=1`；`rune-style-audit` 54→**60/60**（新增 6 组 R55 守卫）。
- **诚实回落与边界**：新 pin `f4b57769` 干净夹具复采 20k WS 183–185MB / private 153.5MB、50k 218.3MB、100k 255.0MB（R50 基线 125.2/193.0），登记 **R-P1-3 上游内存回归**（`baselines.json#rune.$r55Remarks`，门禁阈值未放宽）→ docs/41 复评分 P2 9→7、P6 9→8；总分 **84.90 → 87.30**（UI 27.10 / 功能 35.20 / 性能 25.00）。`perf_interact` 本轮受并行编译负载、`present_probe` 受限会话 0 trace 不作门禁；锁屏 GPU present 忙等、物理 175% 显示器、读屏、mac/Linux 真机、签名升级、rune-kit 两项硬编码、剩余 28 条快照/详情等价读白名单仍为边界。

### Rune R54：端到端全流程交付——上游追新 9c801146、功能/UI/性能审计收口（2026-12-22）

- **上游追新**：Rune / Rune Kit `4093099add` → 终验前追新至互联网最新 dev `f4b57769`（2026-12-22 12:20 +1100，自旧 pin +102 提交：GPU/DX12/Vulkan 提交与 PSO 缓存、render-fx 模糊/drop-shadow uniform 打包、SVG FilterGraph/tight-bbox 复用、paint glyph 索引、BlurAtlas 顶点流 GPU slab、PNG/JPEG/WebP/AVIF/GIF/APNG 流式解码、a11y RootWebArea/scroll 焦点重定向/UIA Link 与 live-document range 修复、flex min-size 布局修复、text/font 形状缓存、input/focus 修复等）；零 API 适配；关于页/诊断/README 版本串同步 `dev f4b57769`；三阶段计划落 `docs/39`。
- **功能对齐（Tauri 基准）**：新建抽屉/任务右键/详情三处项目候选取消 30/40/200 截断改为全量活跃项目；快捷键帮助抽 `SHORTCUT_GROUPS` 单一数据源（全局/任务列表/任务详情，含 Ctrl+Enter、Shift+点击勾选框等）并同步设置分区；`views/dialogs.rs::parse_hex` 改走 sRGB `theme::parse_hex_u32` + `theme::rgb`（修线性色偏与多字节切片 panic）；`task_mut` 乐观更新推进代际使今日条/关联索引/命令面板最近任务即时失效。
- **UI 优化**：快捷键手册分组渲染与行 `min_h`、设置字段/动作行大字号自适应；月历格高随字号缩放且容量不足允许 0 并保留 `+N` 行；日期选择器卡宽/时间行/今天行/按钮 `min_h` 响应式；折叠动画离页落地清理防永久 poll；reduced-motion 下设置定位高亮与图标 hover 不请求帧；长项目列表菜单滚动/截断/hover 收口；`rune-style-audit` 扩至 54/54。
- **性能优化**：分组折叠缓存 `flat_rows` 走 O(n) 快路径并同步刷新键盘行索引/可见计数；时间轴缓存按本地日分桶复用；年视图右栏总数随缓存携带；同步卡缓存 `(has_sync, unlocked, version)` 消除每帧锁 + 读盘 + JSON；设置搜索命中改 `Rc` 共享且动态指纹按代次复用消除每帧克隆/哈希。
- **验证**：`cargo test --lib` **266 passed ×2**；`cargo fmt --check` / `cargo check --all-targets --features tooling` / `cargo clippy --all-targets --features tooling -- -D warnings` 0；八门禁全绿（含 `RUNE_STYLE_AUDIT_OK（54/54）`、`RUNE_PARITY_OK` 127/34/12、`VERSION_SYNC_OK 0.1.5`、`RUNE_GATE_OK（20 项）`）；提交链 `b34f9bd8 → a1357e32 → 958bdfe2 → b5a6bbe4 → 3f3f8dad → 809d6740 → c595ffe6 → e4599784 → 36dd6ba7 → d7660bd0 → 6c093f9f → f926f754 → 52c84895 → 33f35fcf → 2f7b6721 → 2bf9aedd → 6d44b5b8 → 459c2e16 → 433acadb → 408ab5c4 → ac099944` 逐节点推送 `origin/main`；生产 release `orbit-rune.exe` **79,861,248 B**（sha256 前 16 `21f87f5e2b96e829`），`perf_probe.py` 真窗启动两跑成功（冷启 2510ms / 暖启 90ms，WS 155.4/153.1MB；受限会话 AUMID 错误码 5 空闲读数不作门禁）。

### GPUI / NSH 第七十五轮：最新工具链、功能对齐、虚拟化与性能探针（2026-12-22）

- **工具链追新**：GPUI `gpui-kit =1.1.0` + 官方 `gpui 0.3.0`（crates.io 最新；`about_data`/core OSS/`docs/20`/`parity-report` 同步锁版）；NSH 升至最新 nightly `31e5a00`（`nsh 0.10.0 nightly 2026-12-20`，zip SHA256 `b2537038…b089` 与官方一致；`nsh-kit` = 随行 `nsh/base`）。
- **NSH 功能对齐**：首屏快照计数改 SQL 全库聚合（200k 截断不影响 `all/undone/done/today/week/favorite/myDay/inbox/planned`，`tasksTruncated` 列表顶部提示）；`trash.meta` + 启动 `trash.purge_expired` 补跑；`import.limits` 限额贯穿选文件与界面；任务右键菜单补标签勾选 / 提醒预设与自定义时间 / 评论 / 截止日期时间弹层；全局 `QuickAddBar` 常驻所有任务视图底部；分诊键盘流（1-9/T/M/N/P/D/S/Enter/Backspace + 撤销）；批量/删除/顺延 30 条撤销栈 + Ctrl+Z；托盘不可用时关闭主窗退化为退出并首次提示收进托盘；快捷键速查补分诊组。
- **GPUI 功能/UI 对齐**：5 套主题预设（黑曜石/深海/暮光/翡翠夜/日光）与自定义主题/强调色互斥，共享偏好 `color_palette` 保留预设选择；日期时间弹层补农历/节气/节日副标签与休/班徽标；安全分区独立反馈与启用/清除主密码「立即重启」；同步表单按引擎切换 Endpoint/Access Key/Secret Key 与会话令牌；立即同步改 `force_sync` 等待引擎空闲；快速添加整小时收敛「N 小时」；修正模板区失效文案。
- **UI/性能**：NSH 看板列/四象限/日历周·日·议程改 `List` 虚拟化，`nsh-style-audit` 22→27 项且校正设置分区顺序断言；新增 `perf.mark`/`perf.report` 路由与 `armPerfProbe`（可交互首帧 + 120 帧滚动 rAF 间隔 p50/p95/max），`perf-probe-fixture.mjs` 输出 `interactiveMs`/`scrollP95Ms` 等；新增 `.github/workflows/nsh-probes.yml` 定时/手动 Windows workflow；gpui-parity 收回 `force_sync` 白名单。
- **验证**：GPUI `pure_logic` **149 passed**、`workflow` 3 passed、`PARITY_REPORT_OK（12/12）`、`GPUI_PARITY_OK`、release `orbit-gpui.exe` 59,272,704 B（56.5MiB）`check-geometry` OK；20k 441ms/89.1MB/p95 0.515ms、50k 458ms/111.8MB、100k 444ms/149.6MB、hidden 89.0MB/wake 15ms（基线回写 `measuredAt=2026-12-22`，`GPUI_GATE_OK（12 项）`；锁屏会话 idle 读数已在 `$measuredSource` 披露，沿用解锁桌面 0.47% 未放宽阈值）。NSH `nsh check` 0、`tsc` 0、无头用例 **76/76 passed**（×2 记录）、`NSH_PARITY_OK`、`NSH_STYLE_AUDIT_OK（27/27）`、`NSH_PACKAGE_OK version=0.1.5 build=11 exe=54788096 zip=32927479`、`ORBIT_NSH_SMOKE_OK version=0.1.5`；20k 探针 `bootMs=25 interactiveMs=980 WS 131.2MB idle 0`；headless 20k 滚动帧间隔 `p95=25.16ms`（打包版 rAF 受本机锁屏会话抑制，待解锁复采）；跨壳/静态门禁全绿，逐节点提交推送 `origin/main`。

### Rune R53：端到端全流程交付——上游追新 4093099a、云端孤儿逐项选择、字体族对齐与布局/性能收口（2026-12-22）

- **功能对齐（Tauri 基准）**：云端孤儿附件逐项勾选（全选/取消全选、已选汇总、5s 冷静期、选中/全部删除按 hash+epoch CAS、stale/部分失败/跳过文案、删后自动重扫）；`logic.rs` 新增体积/形态/显示名/日期/汇总/删除 hash 纯函数与用例。
- **字体族跨壳对齐**：`Prefs.font_family` 与共享 `ui_preferences` 往返（显式清空写空串）；外观页新增「字体族」输入/应用/清除；`theme::set_font_family` 用 Rune `Family::intern` 有界排版池接管默认 sans 槽（Mono/Display 不覆盖），热路径无锁原子读。
- **DEV 测试数据区**：诊断分区新增仅开发构建可见的测试数据区（300/1,200/5,000 规模、两步确认、生成/清除与结果提示），service release 返回不可用；`rune-parity` 收回 `dev_seed_api` 两条白名单（共享 127 / Tauri 独有 34 / Rune 独有 12）。
- **UI/布局/守卫**：云端孤儿行 hover/tooltip；900×600 × 字号档 0/2/4 全表面零 Escape 矩阵覆盖新行；表格方向/分组折叠/项目折叠/字体族持久化回归；`rune-style-audit` 42→**48/48**。
- **性能**：设置搜索命中缓存（查询串+动态来源指纹，单条有界，切分区/清搜索释放），搜索页每帧不再重建/排序动态目录。
- **验证**：`cargo test --lib` **245 passed ×2**（最终 pin `4093099a` 复跑）；`cargo fmt -p orbit-rune -- --check` / `cargo check --all-targets --features tooling` / `cargo clippy --all-targets --features tooling -- -D warnings` 0；八门禁全绿；生产 release `orbit-rune.exe` **79,917,568 B**（sha256 前 16 `61f5ef0c7763481a`）经 `perf_probe.py` 真窗启动两跑成功；提交链 `402b41f6 → 515660ed → f2b2f204 → c9625e3f → 2822bff4 → 166b3f17 → 831203cb → c3904298 → 853120a0`（逐节点推送 `origin/main`）。
- **上游追新**：`apps/desktop-rune` Rune / Rune Kit `c5cfdca44d` → `c43facd477`（+601 提交：paint/layout/text/runtime 热路径性能优化、a11y/input 修复、virtual-list/retain/partial-damage 修复），终验前再追新至互联网最新 dev `4093099add`（2026-12-22 05:09 +1100：SVG 渐变 LUT、ICC TRC LUT、BlurAtlas 复用、AAC/Opus 解码表缓存等性能提交）；零 API 适配；`Cargo.lock` 补 `rune-text-types` 依赖；关于页/诊断版本串同步 `dev 4093099a`；README 补 TEMP/TMP 构建说明；三阶段计划落 `docs/38`。

### CMP 第三十五轮：优化计划落地与 Flutter 转只读参考（2026-12-21）

- **Flutter 参考定位**：`apps/mobile` 更名为 `apps/mobile-flutter`（全仓路径引用同步：CI/发布工作流、CMP parity/token/release 脚本、perf-metrics、scripts 与文档）；`AGENTS.md` 新增「Flutter 移动端参考项目定位（2026-12-21 起）」，明确不再新增 Flutter 功能/修复/发布，当前活跃移动壳为 `apps/mobile-cmp`。
- **Rust FFI 业务域桥（P0-1）**：`orbit-cmp-ffi` 由 5 op 扩至 48 op（任务/项目/标签/子任务/评论/关联/提醒 CRUD、完成推进、分页/搜索/统计、OFS2 备份按路径导出/预览/导入）；`init` 支持可选 `db_key`；Kotlin 新增 `OrbitCoreBridge` 门面；Rust 单测 7/7，跨壳 DTO 键集对拍；挂桌面 FFI 库运行 `OrbitCoreBridgeTest`/`OrbitCoreFfiProbeTest` 通过。
- **完成时刻毫秒精度（P1-2）**：`Task.doneAtMs` 贯通完成/重开/批量/表单/状态切换；ICS `COMPLETED` 精确秒、OFS2 `done_at` 毫秒往返、CSV 14 列 `done_at` 往返、`TaskBridgeMapper` 映射；仍存 `updatedAt` 日粒度 LWW 边界。
- **附件 50MB + 打开端口（P1-3）**：单任务 20 个 / 50MB、单文件 50MB 对齐 Flutter；`PlatformFileIO.openBytes`（Android FileProvider ACTION_VIEW + `file_paths.xml open/`、桌面 `Desktop.open`、iOS 回落另存）；详情页非图片点按打开。
- **无障碍/视觉基线（P2-1）**：`OrbitA11yTest` 2→4 例（toggleable 语义、页头返回钮读屏/48dp、色板 48dp 点选）；`OrbitUiSmokeTest.capture` 增加 16px 采样像素守卫（颜色数≥4、非暗像素≥5%）。
- **桌面提醒托盘与依赖复核（P2-2/P2-3）**：`ReminderPlatform.notifyNow` 桌面前台提醒走 AWT `TrayIcon` 气泡（无托盘回落 toast）；复核 Miuix 最新 release 仍为 0.9.5-rc06 并留痕；跨壳夹具/FFI/附件/毫秒/无障碍 5 条常态门禁入 `parity-check`。边界：云同步协议互通依赖 P0-1 全量迁移、真机 jank 无设备、iOS Xcode 需 macOS。

### Rune R52 / GPUI G52 / NSH N52：界面与功能深度优化（2026-12-21）

- **Rune 跨壳偏好与持久化**：`SHARED_KEYS` 20 键接入 `ui_preferences_api`（启动按 mtime/updated_at 对账，save_prefs 镜像导出），主题预设/自定义主题按 Tauri/GPUI schema、视图 kanban↔board、排序键与方向、折叠键双向映射；`table_sort_desc`/`collapsed_groups`/`collapsed_projects` 落 `rune_settings.json`；GPUI 折叠键改 Tauri 逗号口径并兼容旧 JSON；`ui-entry-parity` 校验三壳 20 键同集，`rune-parity` 移除 `ui_preferences` 两条白名单（共享 125）。
- **Rune 功能补齐**：CSV/ICS 预览展示标签与 `stats.notes`；诊断新增运行环境与可复制设备标识；关于页开源组件支持查询、来源筛选（全部/Rune/第三方/Orbit）、名称/许可证/来源排序、升降序与详情展开；附件移除与子任务删除改 `simple_confirm` 二次确认。
- **Rune UI 细节多批优化**：列表分组头折叠态双箭头 + 角色/焦点/help/press；侧栏项目 caret 热区与待回顾/取消归档/筛选编辑反馈；日历年视图/月标题/任务 chip/日期格/议程/范围/年面板交互与焦点；看板收藏动态文案；表格排序头/列开关 press 与空表 EmptyState；矩阵行 press；详情标签/重复编辑/关联/子任务/附件反馈；设置导航/自定义主题/三套色板/回收站/全局搜索/命令面板的 hover/press/help/焦点收口。`rune-style-audit` 扩至 **38/38**。
- **GPUI 基线与空闲 CPU**：`baselines.json#gpui` 对齐第 39 轮（20k 569ms/107MB、idleCpuPct 1.24%、p95 0.49ms、measuredAt 2026-12-17）；定位 `tray.rs` 100ms 轮询为 idle 回退主因，改后台线程阻塞 tray-icon channel + 自建 `WakeSignal` 事件唤醒（去掉周期定时器）；idle 阈值暂 1.0→1.5 并在 targets 保留 1.0，复采待真机 release；UIA 探针增 Button/Edit 快照与「新建」按钮断言；`pure_logic` 增共享折叠键兼容用例。
- **NSH 静态门禁**：新增 `nsh-style-audit.mjs`（17/17：窗口几何/标题栏/Mica、token、5 套主题预设、零第三方 UI 库/零 nsh-miuix、kit 原语、46×48 窗口钮、setFontScale、List 虚拟化、13 设置分区）并接入 CI perf-gate；签名安装/外部密钥等宿主边界保留登记。
- **NSH 0.1.5 重打包与防陈旧**：`package-windows.mjs` 校验版本化产物并落 `artifact-manifest.json`（字节/sha256），`smoke-packaged.mjs` 拒绝与 `nsh.json` 版本不一致的旧包；`release.yml` 改走该脚本。重打 0.1.5：`Orbit.exe` 54,368,256 B、zip 32,752,936 B，冒烟 `ORBIT_NSH_SMOKE_OK version=0.1.5`；安装器仍缺 Inno Setup 6，更新密钥仍未配置（边界登记）。
- **GPUI G52 复采收口**：重打 release（59.8MiB）并用 20k 夹具复采 9 跑（干净窗口 6 跑：首帧中位 672ms、12s WS 中位 103.5MB、idle 中位 0.47%、render p95 中位 0.48ms，第三批并发负载离群未采纳）；`gpui-gate.mjs` 新增 `--record-probe`，基线回写 2026-12-21，`idleCpuPct` 拦停阈值收紧回 1.0%，`targetGaps` 清空。
- **Rune R-P1 静态回归守卫**：`rune-style-audit` 38→42/42（900×600+字号档4零逃逸用例、reduced-motion/高对比/文本缩放、modal_trap/焦点环/减少动效落定、60/30fps 上限+900 宽表格横滚）；本机 `cargo test` 受 `zstd-sys lib.exe 1104` 环境阻塞未重跑，沿用最新 238×2 记录；签名升级/非 Win/读屏/真实 175%/上游硬编码/探针 CI 化保留宿主边界。
- **NSH 快照分页与审计扩至 22/22**（含最终重打包：`Orbit.exe` 54,386,176 B / zip 32,760,506 B，sha256 `cb1350d950d532a0…` / `ccbcbdcd6fb52510…`，`ORBIT_NSH_SMOKE_OK version=0.1.5`；`NSH_PARITY_OK`）：`snapshot` 改 `updated_at DESC, id DESC` 键集循环（1000/页、200k 上限、显式 `tasksTruncated`，移除单页 100k 读取）；`Snapshot` 类型补 `tasksTruncated?`；`App.test.tsx` 新增分页标志断言；`nsh-style-audit` 17→22 项（分页/无 100k 单页/页面零裸控件/Dialog 语义与动效降级/产物清单与陈旧包冒烟）；`tsc` 通过，`NSH_STYLE_AUDIT_OK（22/22）`。
- **跨壳收口（第七十三轮）**：`cross-shell-geometry.mjs` 增窗口默认/最小尺寸基线（1280×832 / 900×600 × 四壳）；新增 `perf-metrics/release-artifacts-audit.mjs`（三壳产物版本/清单/sha256 新鲜度审计）；docs/36 §六 汇总全部计划项与边界，GPUI P4 新证据 0.47% 达 10 档（正式复评待采纳，理论总分 88.00）。
- **四框架第七十四轮复评（`docs/37`）**：按最新 HEAD `3b0ffcff` + 0.1.5/build 11 复跑 12 门禁与产物审计（GPUI release 59.8MiB、NSH exe 54,386,176B/zip 32,760,506B、Rune 0.1.5 未重打/GPUI 缺 0.1.5 安装器）；正式采纳 GPUI P4 9→10（idle 0.47%）与 NSH P6 8→9（首屏键集分页 200k/`tasksTruncated`），总评 **GPUI 88.00 > Rune 84.50 > Tauri 84.20（参考）> NSH 78.50**；输出填写说明、19 项锚点与逐项依据、权重/折算、两类框架适用场景及剩余修改计划表。
- **验证（2026-12-21）**：Rune `cargo fmt/check/clippy --features tooling` 0；`cargo test --lib` **238 passed ×2**（新增 900×600 + 字号档 4 全表面零 Escape 用例并修设置页 10 处大字号横向逃逸：`setting_row` 改上下两段 + 控件区横向滚动/文本截断/同步按钮纵向堆叠）；八门禁 + `RUNE_STYLE_AUDIT_OK（38/38）` + `RUNE_GATE_OK（20 项）`；GPUI `cargo check --lib` 0、`pure_logic` **147 passed**、`GPUI_GATE_OK（12 项）`（`targetGaps: idleCpuPct=1.24>1`）、`GPUI_PARITY_OK`；NSH `NSH_STYLE_AUDIT_OK（17/17）`/`NSH_PARITY_OK`；`audit-unbounded` 0、`oss-parity`/`VERSION_SYNC_OK: 0.1.5` 通过；逐节点提交推送 `origin/main`。详见 `docs/36`、`docs/19 §64`、`docs/21 §23`。

### CMP 第三十四轮：交互与数据语义收口（2026-12-21）

- **P1 数据安全/交互**：表单编辑提醒仅定位首条（清空只删该条、变更原地更新、未动跳过，详情页另加提醒保留）；`QuickParse` 纯触发词返回空标题，快加拒绝并提示「请输入任务标题」，分享回退原文且分钟口径统一；编辑态隐藏标签/子任务并保留原子任务树与标签；项目编辑缺失态显示「项目不存在或已删除」/空名提示/保存提示/删除回清单根；重复点击当前底栏页签回模块根；手动排序拖拽按可见未完成列表重排；任务详情缺失任务显示空态。
- **列表/日期/活动语义**：列表关键词匹配标题+描述、标题排序码元序大小写敏感；计划内组内按截止日+时刻排序；保存筛选器毫秒边界按日首毫秒换算；活动文案未知动作/非法 JSON 回退基础文案；相对日期仅今天/明天/昨天，截止文案零点不显示 00:00；持续提醒文案四舍五入。
- **CSV/ICS 与 core 互通**：Rust core `CsvImportRow.labels` + `TodoTaskCreateInput.percent_done`，Orbit 预设解析 labels/小数进度并在导入时按标题自动建/复用标签关联任务；CMP 小数进度四舍五入、跳过全空字段行、CSV 导出转义 CR；ICS UID 补 `@orbit`、跳过空描述、纯日期 DUE 本地时区 00:00 与导入午夜归一。
- **设置/组件/详情 P2**：小组件快照上限 5→7（含布局行 5/6）；回收站保留时间含自定义当前值；「立即清理过期」两段 3s 时停确认；自定义主题色作为下拉首项显示真实 hex；重复编辑器「下次 M月d日（周X）」预览（`previewNextRepeatDay`）；详情提醒行相对时间+重复徽标+预设/自定义编辑。
- **终验（2026-12-21）**：`desktopTest --rerun-tasks` **349/349 ×2**（4m41s / 4m47s，0 fail / 0 skip，95 XML）；静态门禁 10 项全 0 + `bump:check` 0.1.5；Rust `csv_import` 28/28、`cmp_backup_interop` 2/2、changelog 2/2、`cargo fmt --check`；Debug APK **20,255,835 B** / Release unsigned **3,951,500 B** / AAB **8,478,134 B** / 调试签名 Release **3,994,179 B** / desktop app **135,007,948 B（242 文件）** / MSI **71,229,071 B**；模拟器 `cmp-mobile --gate --allow-jank-skip --expect-version 0.1.5 --expect-code 11 --record`：冷启 p50 **1076ms** / p95 **1883ms**、热启 p50 **279ms** / p95 **1026ms**、PSS 中位 **33.5MB**、jank software-gpu `null` SKIP。详见 `apps/mobile-cmp/docs/PLAN-2026-12-21-round34.md`。

### CMP 第三十三轮：重复任务与提醒生命周期、CSV 进度列对齐 core（2026-12-21）

- **提醒生命周期**：完成重复/普通任务时清空已完成实例的提醒（对齐 core `complete_todo_task` 同事务软删旧提醒行），仅下一实例继承按 due 真实时间差平移的提醒副本；`dueReminders` 过滤已完成任务兜底历史/同步僵尸行；`ToggleResult.task` 返回完成后的任务态。
- **重复实例克隆字段**：下一实例按 core `plan_next_recurring_instance` 口径克隆（标题/描述/项目/优先级/收藏/时长/重复规则 + 子任务标题重置），不复制标签与附件；嵌套子任务父子 ID 全量重映射到新行；已完成实例清空提醒。
- **CSV 导入**：Orbit 14 列格式解析 `percent_done` 并随任务落库，导出→导入往返保留任务进度。
- **回归**：`LunarAndHolidayTest` / `RepeatRepositoryTest` / `CsvImportTest` 新增断言；详见 `apps/mobile-cmp/docs/PLAN-2026-12-21-round33.md`。

## [0.1.5] - 2026-12-21

> 本版归档自 `v0.1.4` 以来全部 `[Unreleased]` 改动（CMP 第二十二至三十二轮、Rune R46–R50、NSH 第 12–21 轮、GPUI 第 29–39 轮与四壳评估文档）。

### CMP 第三十二轮：Miuix OS4 纯栈收口、去 SaltUI 与可发布终验（2026-12-21）

- **纯 Miuix OS4 栈**：Compose Multiplatform 1.13.0 + Miuix 0.9.5-rc06 全家桶（`miuix-ui/blur/glass/preference/material/icons-symbol`）为唯一 UI 组件库，彻底移除 SaltUI 依赖/主题桥/Switcher/盐系 ripple；主题走 `ThemeController`（默认 `#3482FF` 原生亮/暗 + 18 档种子色 Monet 派生），页头/底栏走 `GlassTopAppBar` / `GlassNavigationBar`，模块根页 `HorizontalPager` 弹簧切页，设置/外观页改 `Card` 与 ArrowPreference/SwitchPreference/GlassDropdownPreference 偏好行，外观页亮暗预览卡 + 主题色种子下拉 + 自定义取色；ADR 0020 固化口径。
- **数据/交互/性能**：OFS2 `.orfullsync` 与 Flutter/Rust core 双向互通（11 表映射 + 扩展帧 + 跨语言夹具）、云同步信息/取消面板、冲突恢复多表与附件保留、附件上限统一、日期选择器节假日、活动流分页/格式化、搜索三态、窗口化加载更多；OFS2 >4MiB 跨帧修复、派生索引 `@Volatile` 发布、单落盘 worker、批量/搜索/日历热路径优化；新增 `orbitNativeGlassSupported()`，Android API<33 与模拟器软件 GPU 关闭 RuntimeShader 回退实色面（修复 SwiftShader `Shader compilation error 'w' : memory exhausted` 启动慢帧）。
- **发版/门禁/版本**：版本 0.1.5 归档（versionCode 11 / build 11），三处更新日志同源；`cmp-mobile` 版本绑定/14 项自检、`release-readiness` 8 项精确变异、`version-monotonic` fail-closed、`release-rollback` 13 项；文档链（README/RELEASE/PARITY/ADR 0020/对齐报告）同步。
- **终验（2026-12-21）**：`desktopTest` **330/330 ×2**（5m43s / 5m38s，0 fail / 0 skip）；Debug APK **20,105,399 B** / Release unsigned **3,951,064 B** / AAB **8,473,357 B** / 调试签名 Release **3,994,179 B** / desktop app **134,996,709 B（242 文件）** / MSI **71,220,881 B**；Rust `cmp_backup_interop` 2/2 + changelog 2/2、`release-consistency.test.ts` 12/12；模拟器 `cmp-mobile --gate --allow-jank-skip --expect-version 0.1.5 --expect-code 11 --record`：冷启 p50 **1126ms** / p95 **1761ms**、热启 p50 **374ms** / p95 **588ms**、PSS **33.4MB**、jank software-gpu `null` SKIP；静态门禁 9 项 + `bump:check` 全 0。详见 `apps/mobile-cmp/docs/PLAN-2026-12-21-round32.md`。

### Rune 壳 R51：四框架复评与 UI/功能全面对齐（2026-12-21）

- **四框架复评**：新增 `docs/35_四框架对比评估-GPUI-Rune-NSH-Tauri-2026-12-21.md`（19 项 1–10 分锚点与 100% 权重，含填写说明/维度定义/权重依据/评分结果四模块、逐项依据、分维度结论、两类框架适用场景与 R51 计划）；纳入 Rune R50 证据（GPU/Mica 默认 20k 86ms/125.2MB、交互 p95 ≤7.981ms、present p95 26.692ms、100k 193MB/100001 行、NSIS 19.85MiB），Rune U3 7→8、P2 10→9、P3 7→8，总分 **84.50**；排序 **GPUI 87.50 > Rune 84.50 > Tauri 84.20（参考）> NSH 78.00**。
- **UI 对齐/超出**：矩阵象限展示名对齐 Tauri 并补 Ⅰ-Ⅳ 罗马圆标、顶缘 3px 色带、象限色标题（徽标按亮度取字色）；统计页空库走页面级空态；今日条补「每日容量 / 480 占位 / min / tooltip」；全局搜索项目行按项目色；更新页补「复制下载链接」；损坏 `rune_settings.json` 隔离 `.corrupt-*`。
- **交互/无障碍/门禁**：Kit 改 8 套（亮暗×高对比×Mica×字号）从已解析 Palette 构建、setup 先恢复字号字重、切换字号/字重即时重建、清空输入 elevation、字阶缩放；系统减少动效下 fold 即时落定 + spinner 相位冻结；默认主题预设恢复跟随系统；附件预览 modal_trap+焦点；分段 radiogroup/radio/focus_group；导航 Current::Page；`rune-gate` 修复 `--record-*` 相对路径并纳入 100k 基线（20 项）。
- **批量与安全**：批量条补「移入进行中/移回待办」状态流转+撤销；批量「我的一天」动态加入/移出+撤销；批量移动项目按 Tauri midpoint 追加目标项目尾序+旧 project/position 撤销；修正项目菜单锚点并去 200 截断；批量删除先确认；规划今天保留弹层并记录 start/my_day 撤销；Esc 退出多选模式；通知历史渲染 100 条。
- **归档/同步/日历/提醒**：已归档项目可取消归档、归档当前项目退出过滤视图；同步提示去双前缀/跳过转 info、完成后刷新设置+账本+云备份、后台失败 toast、云端备份错误显式透出、同步卡内进度+取消；日历头部滚轮翻月/周/年（阈值+冷却）、「+N 条」展开当天任务浮层、年视图日期点击直达；日期选择器休/班+农历/节气/节日副标；新建/快速添加/右键提醒补相对截止档位。
- **验证**：`cargo fmt/check/clippy --features tooling` 0；`cargo test --lib` **228 passed ×2**；八门禁 + `RUNE_GATE_OK（20 项）` 全绿；截图 `r51-matrix-1280.png` / `r51-stats-empty-1280.png` 目检；逐节点提交 `6091350`→`fa96368`→`36e230d`→`db267be`→`fe629a2`→`d9054b9`→`851001b` 已推送 `origin/main`；边界见 `docs/19 §63.5`。

### Rune 壳 R50：主题预设/回收站 3s 时停/GPU-Mica 默认/>100k 键集分页与终验（2026-12-20）

- **外观主题预设**：`theme_presets.rs` 默认墨色 + Tauri 5 套（黑曜石/深海/暮光/翡翠夜/日光，同 id/亮暗/强调色/可读 sRGB token）；`Palette::with_preset` + `build_kit_with_preset`/`build_menu_kit_with_preset`；外观页两行三列色板卡片（预览/选中态/即时生效）；`theme_preset` 持久化，模式切换/自定义主题/预设互斥；设置搜索补「主题预设」。
- **回收站破坏性确认对齐**：`DangerConfirm.hold_seconds`（默认 5s）；清空回收站/清理过期改 3 秒冷静期弹层（后果文案 + 倒计时禁用确认），清空保留 5s 撤销；移除两段点击态；进入回收站撤防；危险弹层正文 `.wrap()` 长文案不裁切。
- **GPU/Mica 默认恢复**：复验 AMD 驱动 32.0.31007.5012 GPU/Mica 20k idle 0.0、WS 123.1–125.2MB、private 90.9–92.9MB、暖启 62–86ms；Windows 真窗默认 GPU/Mica + wheel_glide + `RUNE_SPATIAL_NODES` 新默认；新增 `ORBIT_RUNE_CPU=1` 回退（opaque + CpuPainter + wheel_glide(false) + spatial off），`ORBIT_OPAQUE_WINDOW=1` 保留自动化路径。
- **>100k 键集分页**：core `TaskSortKey::Updated`（`updated_at DESC, id DESC`）与 `list_todo_tasks_page_with_description`；Rune 快照改 1000/页键集循环，硬上限 100k→200k + 截断提示；`verify_snapshot` 100001 条 → `truncated=false`、`VERIFY_SNAPSHOT_OK`；`rune-parity` 白名单替换（共享 123 / Rune 独有 12）。
- **探针与门禁**：`rune-gate` 增 present 趋势段（p50/p95/max 硬上界 16.7/33.4/120，`--record-present`，17 项输出）；新增 `.github/workflows/rune-probes.yml`（schedule+dispatch 构建 release tooling / seed 20k / HeadlessStepper `perf_interact` / 回写校验）；Rune 单测增 900×600 表格横滚（`table-x-scroll`、卡片 ≥1020）；`cross-shell-geometry` 增圆角 4/字阶 4/色板 6 token 断言（GPUI/Rune/NSH）。
- **验证与产物**：fmt/check/clippy（含 tooling）0；`cargo test --lib` **214 passed ×2**；八门禁全绿（`RUNE_GATE_OK（17 项）`）；生产 release **78,930,432 B（75.27MiB，sha 前 16 `0fa1aa6471f2de61`）**；NSIS `Orbit-Rune_0.1.4_x64-setup.exe` **20,809,649 B（19.85MiB，sha 前 16 `fe3954ac9b9f9169`，`SetCompressorDictSize 64`）**；tooling release 84,754,944 B（sha 前 16 `4cfc3abcd17cf7cd`）；GPU/Mica 真窗 20k 86ms/125.2MB/private 92.9/idle 0、50k 65ms/158.9MB、100k 62ms/193.0MB；CPU 回退 20k 96.4MB/61.5MB/idle 0；`perf_interact` 干净 run6/7 上界 idle 0.06/tapBoard 7.981/tapList 6.349/scroll 4.582/openTask 5.058ms；`present_probe` 上界 p50 10.453/p95 26.692/max 59.4ms；截图 `r50-*` 目检；边界见 `docs/19 §62.4`（rune-kit 2 项上游硬编码、非 Win/读屏/真实 175%/签名升级、200k 硬上限、present 无头 CI 不实跑、安装包静默冒烟未完成）。

### 四框架对比评估更新（2026-12-20，R49 复评）

- **文档**：新增 `docs/34_四框架对比评估-GPUI-Rune-NSH-Tauri-2026-12-20.md`，沿用 19 项（UI 6 / 功能 7 / 性能 6）1–10 分锚点与 100% 逐项权重，完整包含填写说明/维度定义与量化标准/权重依据/评分结果四模块；刷新 Rune R49（209×2、20k 65ms/WS 93.8MB、50k 120.4MB、100k 164.7MB、交互 tapBoard 5.771/tapList 6.074ms、release 75.2MiB）、GPUI 第 39 轮（20k 首帧 561–607ms、WS 106.8–107MB、idle 0.094/0.062/0 s/5s）与 NSH 第 21 轮续、Tauri 参考基线；本机复跑 11 项门禁全绿。
- **评分校正与总评**：Rune P2 8→10（20k WS 93.8MB ≤100MB）；GPUI P4 10→9（第 39 轮 idle 中位 0.062s/5s 不满足 ≤0.05，`docs/33` 引用的是 gpui 0.3.0 升级前旧读数，`baselines.json#gpui` 的 `idleCpuPct=0.32` 亦为旧值，已登记 G-P1-2）；其余分项维持。总分 **GPUI 87.50 > Rune 84.20 = Tauri 84.20（参考基线，不再维护）> NSH 78.00**（活跃三壳 GPUI > Rune > NSH）。
- **分维度结论**：UI「GPUI 全面对齐+局部超越；Rune 主体对齐未全面；NSH 未对齐、差距明显」；功能「GPUI 基本全面对齐、发行闭环未完成；Rune 核心对齐、长尾有差距；NSH 部分对齐、明显差距」；性能「GPUI / Rune 全面超越（折算 26.90 vs 26.80 同档）；NSH 已测项部分超越但缺可交互首帧与同口径 p95、包体落后，未全面对齐」。
- **计划表**：P0 = NSH 签名安装/更新（Inno Setup 6 + `NSH_UPDATER_SECRET`）；P1 = GPUI 签名升级/Unix CI/读屏/175% 与 baseline 重采（含 idle CPU 回退排查）、Rune GPU/Mica 与 P3 口径/NSIS 重打/keyset/硬编码/探针入 CI、NSH 可交互首帧/p95 与快照分页/系统注册/UIA/IME/DPI/包体、跨壳 token 门禁；P2 = GPUI/Rune 视觉回归、NSH 原语审计与视觉/DPI 门禁、文档状态源同步；`docs/README` 索引已同步。

### Rune 壳 R49：最新上游 c5cfdca44d、筛选器日期选择器/热力图月份刻度与 20k 内存/交互 p95 收口（2026-12-20）

- **上游追新**：`apps/desktop-rune` Rune / Rune Kit `b8a1011e57` → `c5cfdca44d`（2026-12-20 dev HEAD，+27 提交：paint/layout/text 热路径、SpatialNode 纯滚动作用域/LiveRect/等待轨吸收、BankStamp/动画 prop 掩码、idle shadow trim 后 compact glyph 状态修复、web_focus 模态保焦、LatchOp::Pulse 进场续播、macOS 预编译管线/系统强调色、Linux 高分辨滚轮、Markdown 纯 LTR 跳过 BiDi 隔离符）；零 API 适配；关于页 `dev c5cfdca4`；复核 `rune-cpu-boot/src/painter.rs` 仍跳过 localized/tile scroll（Windows CPU 真窗保留 `RUNE_SPATIAL_NODES=0`，GPU/无头保持新默认）。
- **功能/UX 对齐 Tauri**：保存筛选器四个日期字段（截止起/截止止/创建起/完成起）改日期选择弹层（仅日期、隐藏时分、写回 `YYYY-MM-DD`、有值显示清除钮、截止区间与快捷档互斥）；项目/标签候选支持「任意」清空且项目不再截前 20、chip 自动折行；热力图补月份刻度（`heatmap_month_labels`：月首所在列「M月」、最小 4 列距防重叠、随格阵横滚）。
- **交互/无障碍/系统**：系统减少动效（`Cx::is_reduced_motion` → 停播自定义图标 hover 微动效，Rune 动效由 runtime 即时落定）；系统提高对比度（`Palette::with_increased_contrast` 强化描边/控件/文字对比，色相与几何不动）；系统文本缩放与设置页字号档相乘收敛 0.75–1.6；`ambient_fps(60)` + `unfocused_fps(30)`（参考 opencode）。
- **性能/内存**：特性裁剪（`rune` `default-features=false` 显式特性裁 web-browser/web-video/media/pdf/spellcheck/hunspell/devtools/json 等；`rune-kit` 仅 `menu` 裁 syntax/studio；`Cargo.lock` −54 行）；`TaskRef` 瘦身（`build_task_refs` 共享状态/截止文案 `Arc<str>`、纯小写/中文标题不存副本、描述关键词命中按需从快照计算）；列表行/分组头/看板卡片 `rune::memo` 记忆化 + `perf_interact` 探针补 memo/paint 计数与逐帧 dump。
- **验证**：fmt/check/clippy 0；`cargo test --lib` **209 passed ×2**；八门禁全绿（`rune-gate` 阈值收紧：20k WS 220→130、50k 260→180、private 100、exe 80、交互 8ms）；正式无 tooling release **78,811,648 B**（75.2MiB，sha 前 16 `4e46cfd95afee226`）；tooling release 84,609,536 B；真窗生产 exe 空库 68.7/32.5MB、20k 暖启 **65ms**/WS **93.8MB**/private 59.0MB/idle 0、50k 169ms/120.4MB、100k 164.7MB、GPU 逃生 138.4MB/idle 0.0；`perf_interact` 上界 idle 0.101/tapBoard **5.771**/tapList **6.074**/scroll 3.766/openTask 4.383ms（≤8ms；R48 12.9/13.062）；`present_probe` 20k 复跑 p50 8.32/p95 20.14ms、demo p50 8.97/p95 16.42ms；截图 `r49-*` 15 张目检通过；边界见 `docs/19 §61.6`。

### CMP 第三十一轮：残余交互、OFS2 跨帧正确性、性能热路径、视觉融合与发版门禁硬化（2026-12-20）

- **数据语义与同步**：冲突恢复保留本机附件并支持标签/模板/筛选器/任务关联；子对象写路径补 Flutter 同口径活动事件，`ActivityFormat` 支持 `repeat_rule`；重复引擎结束日/次数判定对齐 core，提醒按真实时间差平移并继承全部存活提醒，按完成日用完成时刻；云端合并/导入后重排闹钟，`rescheduleAll` 先清旧闹钟；CSV 导出含时刻/归档任务并可往返，ICS 用 IANA 时区并导出开始时刻；搜索命中子任务标题。
- **交互与 UI**：新增共享云同步信息面板（状态/上次/下次/失败/阶段进度/立即同步/取消，侧栏云图标打开）与设置主页内联同步进度+取消；侧栏补下拉刷新双向同步；展开同步配置取消不再被 `runCatching` 吞掉；附件上限统一 `AttachmentLimits`（移除 5MB 硬编码）；详情标签 `FlowRow`/完成时间恒显；日期选择器统一透传节假日；时间轴拖拽按块来源写 `startTime`/`dueTime` 并夹取起点；小组件卡仅 Android 展示。
- **OFS2 与性能**：`CoreBackupCodec.read` 按换行流重组跨帧表记录，修复 >4MiB 单行导出后无法读回；扩展帧直接拼 JSON 免树拷贝；仓库 `data` 引用相等策略、单落盘 worker + `@Volatile` 代次、`batchUpdate` Set 归一、`batchSetDone` 单趟扫描；CSV 导入哈希索引；日历月点/时间轴/年页缓存与侧栏手势闭包修复；新增 OFS2 大行/空库与 5k 批量/时间轴/搜索探针测试。
- **视觉融合**：轮廓 squircle chip（10dp/1dp 描边/13sp）、任务行 SaltUI ripple、选中态菜单隐藏冲突箭头、底栏弹簧指示器与选中图标缩放、任务列表空态语义化文案；Flutter token 逐值对拍 118/118 保持通过。
- **发版/性能门禁**：`cmp-mobile` `--record` 强制 `--gate` + 精确 CMP 包 + `--expect-version/--expect-code` 校验、adb 缺失 exit1、warmStartP95Ms 阈值、自检 14 项；发布流水线先传安装包/校验和后 `latest-cmp.json` 并远端复核；`release-readiness` 干净基线 + 8 项精确变异自检 + 基线版本绑定 + 签名空串守卫；`version-monotonic` 全程 fail-closed + 4 项自检；`release-log-check` 校验首个已发布版本段；`release-rollback` SemVer 数值预发布排序 + `--apply` 前校验上一版资产/SHA-256（13 项自检）；Gradle wrapper/ktlint 固定 SHA-256；CI 增性能模拟器门禁作业。
- **验证与边界**：定向逻辑/备份/性能/同步/UI 测试与离屏 UI 冒烟全绿（Round31LogicTest、Round31UiTest、CoreBackup*、PerformanceProbe 等）；全部静态门禁与自检 exit 0；0.1.5 升版与全量双跑/三端构建已在第三十二轮完成（见上方第三十二轮条目）。OFS2 跨端云同步协议/全量 Rust 业务桥仍属 ADR 0014/0017 架构边界。

### 四框架对比评估更新（2026-12-20）

- **文档**：新增 `docs/33_四框架对比评估-GPUI-Rune-NSH-Tauri-2026-12-20.md`，沿用 19 项（UI 6 / 功能 7 / 性能 6）1–10 分锚点与 100% 逐项权重，完整包含填写说明/维度定义与量化标准/权重依据/评分结果四模块，刷新 Rune R48、NSH 第 21 轮续（探针修正后 20k/50k/100k 读数、语义缺口闭环、71/71×2、几何 9/10）、GPUI `d333daa` 与 Tauri 参考基线；本机复跑 11 项门禁全绿。
- **严格阈值复算**：总分 **GPUI 88.00 > Tauri 84.20（参考基线，不再维护）> Rune 83.00 > NSH 78.00**；Rune P2 因 20k 稳态 WS 133.5MB 越过 130MB 阈值 9→8、P4 0.0 s/5s 严格落 10；NSH F1→9/F7→8/P1→9/P2→9/P4→10/P6→8；GPUI/Tauri 分项不变。
- **分维度结论**：UI「GPUI 全面对齐+局部超越；Rune 主体对齐未全面；NSH 未对齐、差距明显」；功能「GPUI 基本全面对齐、发行闭环未完成；Rune 核心对齐、长尾有差距；NSH 部分对齐、明显差距」；性能「GPUI / Rune 全面超越；NSH 已测项部分超越但缺可交互首帧与同口径 p95、包体落后，未全面对齐」。
- **计划表**：剩余 P0 = NSH 签名安装/更新（Inno Setup 6 + `NSH_UPDATER_SECRET`）；P1 = NSH 可交互首帧/p95 与快照分页、系统注册/UIA/IME/DPI、包体，GPUI 签名升级/Unix CI/读屏/175%，Rune GPU/Mica 与 CpuPainter 交互 p95、20k 内存回落 130MB 内/NSIS 重打/keyset/硬编码；P2 = NSH 原语审计与视觉门禁、Rune present/视觉回归、跨壳 token 门禁；`docs/README` 索引已同步。

### Rune 壳 R48：最新上游 b8a1011e57、功能缺口清零与 UI/交互/性能收口（2026-12-20）

- **上游追新**：`apps/desktop-rune` Rune / Rune Kit `a2c59a47` → `b8a1011e57`（2026-12-20 dev HEAD，+13 提交：`RUNE_SPATIAL_NODES` 默认启用、O(dirty) damage/精确 ScrollBlit、嵌套虚拟列表暖拼接、SplitView 弹层层次、procwatch 分片计数、Linux/Android 修复）；零 API 适配；关于页 `dev b8a1011e`；Windows CPU 真窗按上游 `painter.rs` 分支显式 `RUNE_SPATIAL_NODES=0` 保住 localized/tile scroll 快路径，GPU/无头/`ORBIT_RUNE_GPU=1` 保持新默认。
- **Tauri 功能对齐（P1 缺口清零）**：非列表四视图底部复用快速添加栏；自动备份补每小时分钟/每周星期/每月日期/每年月份+日期；提醒推迟锚点改 `max(remind_at, now)+minutes`（站内+系统通知同源）并逐条展示到期站内卡、详情打开时非相关 db-change 刷新详情；每日容量预算输入即时落盘；关联候选排除已关联任务；回收站剩余天数/即将清除、永久档禁用清理过期、进入复位确认、`trash_gen` 虚拟行；通知文案对齐（提醒到期/推迟/跳过/每日摘要）、历史 100 条、摘要通知点击唤起主窗；关于页数据库模式；侧栏项目待回顾徽标；已保存筛选器截止窗口扩 1/3/7/14/30/90 天+仅逾期；主题编辑器任意 HEX；`Ctrl+Shift+M` 多选；评论多行 TextArea（Enter 换行 / Ctrl+Enter 提交）；热力图日期/完成数 tooltip + 星期行标 + 少/多图例。
- **UI/布局/交互修复**：设置侧导航独立滚动（900×600 全条目可达）；规划今天弹层单滚动区+视口自适应高度；日历响应式（窄窗头部折行/右栏按宽隐藏/年视图 2 列/时间轴横滚+实测视口高/窄日格隐农历副标）；全模态键盘门控 + palette/search 短路；状态栏窄窗隐藏装饰文案且撤销块可收缩；侧栏有效宽统一标题栏/列表/表格/日历/统计；统计指标卡大字号收缩；看板列 Rc 共享+缓存补 `snapshot_gen`；分诊/日历右栏 O(1)；48 处交互角色补 focusable、Tab 可达、focus ring、reduced transparency；评论/日历/议程/年视图/回收站虚拟列表 overscan 收紧 0.75/0.35。
- **验证**：fmt/check/clippy 0；`cargo test --lib` **204 passed ×2**；八门禁全绿；正式无 tooling release 80,986,112 B（sha256 前 16 `124dbeef388dedaf` = 77.2MiB）；tooling release 85,625,856 B；20k 86/94ms·WS 133.3–133.5MB·idle 0；50k 110/83ms·WS 173.6–176.4MB·idle 0；100k 93ms·WS 220.3MB·idle 0；GPU 逃生 20k 403ms·WS 191.0MB·idle 1.453s/5s（维持 CpuPainter 默认）；`perf_interact` 上界 idle 0.246/tapBoard 12.9/tapList 13.062/scroll 6.167/openTask 7.475ms；`present_probe` p50 16.99/p95 26.64/max 27.01ms；截图 `r48-*` 目检通过；读数与未做边界见 `docs/19 §60.5/§60.6`。

### CMP 第三十轮：OFS2 备份互通、UI/数据缺口清零与发版门禁硬化（2026-12-20）

- **OFS2 `.orfullsync` 双向互通**：新增纯 Kotlin `CoreBackupCodec`（PBKDF2 600k 随机盐 + 分帧 AES-256-GCM + 帧序号 AAD + 截断/篡改/弱 KDF/表计数校验）；CMP ↔ Flutter/Rust core 11 张业务表双向映射（项目/任务/子任务/标签/关联/评论/关系/提醒/筛选器/模板；毫秒↔本地日、重复结束条件、ID/外键保留）；`end` 帧后追加加密 `cmp_extension` 帧无损保留附件/回收站/设置（core 读到 `end` 即停、忽略尾帧）；旧 CMP JSON 信封读兼容；备份页/本机文件/云端列表改字节流并同时列出两端备份，文件名对齐 `backupYYYY-MM-DD-device.orfullsync`；跨语言夹具 `fixtures/cross-shell/{core_v2_backup,cmp_core_v2_backup}.orfullsync.b64` + Rust `cmp_backup_interop` 2/2 验证双向导入。
- **UI/交互对齐**：已完成任务左滑「恢复」+ undo 图标（新增 `undo` 图标）；搜索防抖/加载/错误三态不再闪「没有找到相关内容」；保存筛选器支持自定义 N 天内截止；日期选择器标题点击循环日→月→年层级并叠加节假日休/班标记；日历选中日行保留描述标记；活动流默认 30 条→100 条分页并按 Flutter 同口径格式化结构化 detail；子任务/评论/提醒/附件变更回写父任务 `updatedAt`；恢复任务时解绑已删除项目。
- **数据/同步稳健性**：`mergeFromRemote` 远端 ID 重映射（同 uuid 复用本机 id，新实体分配新 id，并改写 projectId/labelIds/关系/模板/筛选器条件引用，消除跨端撞号）；`importJson` 先校验快照形状，显式拒绝 core `orbit.plaintext-export` 等异形 JSON（不再静默解成空库覆盖）；CSV 仅匹配存活项目/标签；统计完成数包含无 `doneAt` 行且可用年份限 1900..当前年；快速解析纯时刻按本地时刻含秒口径顺延；项目回顾按逾期天数降序+标题；`Round30LogicTest` 覆盖。
- **发版/性能门禁硬化**：`style-check` 计数移到扫描后并覆盖全部生产源集 + desktopApp；`cmp-mobile` 阈值缺失 exit 1、`--self-test` 10 项接入 CI/release、`--record` 禁止非 CMP 包污染基线；`version-monotonic` 浅克隆/解析失败 fail-closed；`sync-version`/`bump-version` 支持预发布版本；`ktlint-check` 覆盖 desktopApp 且 spawn 失败即失败；`release-rollback` 11 项（含预发布排序）；工作流补性能/回滚自检、单测双跑、APK `versionCode` 校验、等待主链 `latest.json` 就绪、dry-run 不误拦 CMP Secrets、`build-ffi` 跨平台 `llvm-ar`。
- **验证**：`desktopTest` **318/318 ×2**（4m39s / 4m18s，0 fail / 0 skip）；静态门禁 10 项 + `pnpm bump:check` 全 0；Rust `cmp_backup_interop` 2/2；Debug APK **35,264,798 B** / Release unsigned **4,061,571 B** / AAB **8,374,144 B** / desktop app **147,477,451 B**（254 文件）/ MSI **82,958,050 B**；模拟器 Release 冒烟通过 + 截图 `r30-today.png` 目检；性能 `--gate --allow-jank-skip --record` 通过：冷启动 p50 **964ms** / p95 **1200ms**、热启动 p50 **570ms**、PSS **37.1MB**、jank software-gpu `null` SKIP（cwd `apps/mobile-cmp`；Flutter 参照包在同 16KB 模拟器启动超时，不伪造同口径 A/B）。详见 `apps/mobile-cmp/docs/PLAN-2026-12-20-round30.md`。

### Rune 壳 R47：最新上游 a2c59a47、长尾清零与生产验收（2026-12-20）

- **上游追新**：`apps/desktop-rune` Rune / Rune Kit `4c426d10` → `a2c59a47`（2026-12-20 dev HEAD，+16 提交：EG1-PR5 空间节点裁剪窗口、平滑纯滚动、虚拟化离屏焦点保持、空间偏移绘制/命中一致、a11y 增量几何）；零 API 适配；`Cargo.lock` 依赖图不变；关于页开源组件版本同步 `dev a2c59a47`。
- **侧栏/列表交互**：窄窗自动折叠（`<1024` 自动收起，手动覆盖优先并持久化）；未分组参与侧栏拖拽排序（默认置顶，`sidebar_ungrouped_after` 前驱项目持久化 + 项目可见序重编号落库）；列表/表格 Shift 区间多选（`Mods::SHIFT` + 可见行序锚点扩选）。
- **菜单/标签/诊断**：右键「截止日期」补相对快捷档（一小时后/今天晚些时候 22:00 已过隐藏/明天 09:00/下周一 09:00 + 选择日期和时间/清除）；标签管理行内编辑（行内输入 + 保存/取消，隐藏底部新建行）；诊断云端卡（云端仅推送/云端先拉后推，`service::run_pull_then_push` / `run_push_only_manual`）；设置搜索索引补云端三项；`rune-parity` 白名单收敛。
- **UI/布局**：未分组按 Tauri 默认置顶修复 900×600/多项目下被侧栏滚动截断；项目行/未分组补 tooltip；标签行内输入改 grow 容器；外观页侧栏折叠开关与 rail 展开钮统一走手动覆盖口径。
- **验证**：`cargo test --lib` **198 passed ×2**；fmt/check/clippy 0；八门禁全绿；正式无 tooling release 80,662,016 B（sha256 前 16 `41925af5c00a4da7` = 76.9MiB）；20k 暖启 69ms/WS 132.7MB、50k 62ms/171.2MB、100k 90ms/216.2MB、idle 0；`ORBIT_RUNE_GPU=1` 20k 78ms/WS 191.5MB/idle 4.219s/5s（维持 CpuPainter 默认）；`perf_interact` 两次干净复采 idle 0.25 / tapBoard 17.78 / tapList 15.18 / scroll 5.63 / openTask 7.19ms；`present_probe` p50 16.97 / p95 33.30ms；截图 `r47-*` 目检通过；读数见 `docs/19 §59`。

### Rune 壳 R46：最新上游 4c426d10、功能长尾对齐与性能复验（2026-12-20）

- **上游追新**：`apps/desktop-rune` Rune / Rune Kit `9442f6c11` → `4c426d10`（2026-12-20 dev HEAD，+317 提交）；零 API 适配；`Cargo.lock` 依赖图同步；关于页开源组件版本 `dev 4c426d10`。
- **新建/快速添加**：新建抽屉与快速添加补齐自定义提醒时间选择器；快速添加非空显示可点「添加」钮；新建抽屉标签区内联新建（同名直选/新标签落库回填自动勾选）。
- **同步/备份确认**：新增普通二次确认弹层（断开同步、明文导出 JSON/CSV）；恢复预览补表计数 chips 与前 10 条任务样例（状态/截止/优先级/项目/墓碑）。
- **设置/诊断**：日历分区新增节假日缓存概览与按年分组单年更新；诊断本地未使用附件默认全选+逐项勾选删除（截前 20 项）；新增 `service::fetch_holiday_year` 写路径，`rune-parity` 移除已接入白名单项。
- **日历**：月/周右栏改为可见范围聚合虚拟列表（日头+任务行，选中日高亮/点日头定位/空态占位）；周视图跨列拖拽改期与空白列右键新建；时间轴重叠泳道、当前时间线、空态提示。
- **侧栏/筛选/列表**：侧栏已归档项目组默认折叠可展开；筛选器行内编辑入口；截止快捷档与自定义区间互斥（UI+保存双兜底）；列表行关联数量徽标（`relation_counts`）。
- **测试与门禁**：`cargo test --lib` 191 passed；fmt/check/clippy 0；八门禁全绿；release/探针读数见 `docs/19 §58`。

### NSH 第 21 轮：最新 nightly f82061a、同步进度/项目撤销闭环与生产级交付（2026-12-20）

- **工具链追新**：nsh CLI 与随行 `nsh/base`（nsh-kit）升级到 **nightly 2026-12-19（`f82061a`）**（zip SHA256 `88172d8c…adcbb` 与 GitHub digest 一致；`nsh --version` → `nsh 0.10.0 (f82061a nightly 2026-12-19)`）；CI `nsh-shell`、release `nsh-windows` / `publish-nsh-manifest` 统一改用官方安装脚本拉最新 nightly（`NSH_VERSION=nightly`，SHA256 校验），不再固定 0.10.1 稳定版。
- **同步逐模块进度**：`ext/orbit-native` 新增 `NshProgressSender` 单槽捕获 core `SyncProgress`（引擎由 `create_engine_noop` 切到 `create_engine` 注入），新增 `sync.progress` 路由（seq/running/percent/text/event）；`app/syncprogress.ts` 归一化 + `runSyncNow` 200ms 轮询，设置页同步卡显示逐模块文案/百分比进度条、状态栏显示同步进度；`nsh-parity` 共享能力 130→**131**（`create_engine` 移出白名单）。
- **项目删除 5 秒撤销**：新增 `app/undo.ts`（`createDelayedRun` 对齐 Tauri `undo-delete`）；`deleteProject` 乐观隐藏 + 5 秒撤销 toast + 超时真删（`pendingProjectDeletes` 防无关刷新复活）；设置项目删除与侧栏确认统一走该入口，文案统一「5 秒内可撤销」。
- **布局/响应式修复**：新增 `app/layout.ts` 按真实内容宽（窗口 − 侧栏 − 详情栏 − 页边距）判定断点并接入列表项目/截止列（≥680）、表格附加列/日历双栏（≥880），修复 1040/1100 窗口宽断点在详情展开或折叠轨下挤压、960 宽表格/日历无法并排；任务排序比较器前置读取档位/方向；侧栏 `NavRow`/`DataRow` 单行截断 + 计数 `shrink-0` 修复 5 位计数使「最近 7 天 / 全部任务」换行。
- **性能探针纠偏与复采**：`perf-probe-fixture.ps1` 的无 BOM UTF-8 中文注释被 Windows PowerShell 5.1 误解析吞掉 settle 的 `Start-Sleep`，此前「50k 空闲 CPU 1.2–1.6 s/5s」实为启动窗读数。改 ASCII-only 注释并加 `windowAtMs >= (settle+window)*1000` 守卫后复采：20k/50k/100k 稳态 WS **122.5–125.8 / 155.2–157.0 / 194.5–195.3MB**、5s 空闲 CPU **0–0.047 / 0–0.016 / 0 s**（窗口可见 16–73 / 18–87 / 18–41ms）；空库启动 126–489ms / RSS 83.7–86.9MB / 4s CPU 0.44–0.63s。
- **终版产物与真窗目检**：`Orbit.exe` 54,268,928 B、`Orbit-0.1.4-windows-x86_64.zip` 32,715,877 B（sha256 前 24 `4ee46256d556b00d88f9feca`）；20k 夹具真窗截图目检发现侧栏 5 位计数把「最近 7 天 / 全部任务」挤成两行，`NavRow`/`DataRow` 单行截断 + 计数 11px/`shrink-0` 修复后全称完整。
- **测试与门禁**：新增 4 条无头用例（同步进度归一化/延迟提交/路由空闲帧、项目删除撤销与 5 秒超时落库、真实内容宽断点、时间轴周日日期敏感修复）；`nsh test` **71/71 ×2**（1m1s / 1m4s）；`nsh check` 0/0；`tsc` 0；`ui-entry-parity` 纳入 NSH `ViewKey` 15 项并修 GPUI Page 枚举解析（`b1eb789`）；打包/冒烟/截图见 `docs/21 §21.5`。
- **详情草稿竞态修复与最终复验（第 21 轮续，`49c1488`）**：`linkedSignal` 按读取的 `detail()` 信号重算，同任务刷新会重置标题/描述/重复星期/月模式/月序数草稿（连点重复星期时 120ms 合并落库触发的 `refresh()` 会吞掉未落库点选）→ 新增 `createTaskDraft` 按任务 id 缓存草稿；最终包 04:41 重建（`Orbit.exe` 54,268,928 B sha256 `d6483c0e…`、`Orbit-0.1.4-windows-x86_64.zip` 32,716,099 B sha256 `f213d08f…`），冒烟 + 空库（boot 124ms / RSS 84.9MB / 4s CPU 0.39s）+ 20k/50k/100k 复采（91/22/43ms、WS 123.5/155.9/195.3MB、idle 0.016/0/0 s/5s）与真窗截图目检通过，见 `docs/21 §22`。
- **文档**：docs/21 §21（计划+终验）、docs/32 §4.10、AGENTS/docs/08、NSH README、账本同步；顺带修复并发 CMP 会话 rebase 提交进 `CHANGELOG.md` 的冲突标记（保留 Rune R46 / NSH 第 21 轮 / CMP 第二十九轮三段）。

### CMP 第二十九轮：可发布终局——稳定性、性能、发版可执行化与审计收口（2026-12-20）

- **稳定性与最新依赖**：日期敏感重复用例改 `todayLocal()`（固定 2026-12-13 在 12-20 成逾期假红）；`activity-compose 1.13.0 → 1.13.1` 同步 AboutContent/README/PARITY；其余依赖经 Maven/Google/Gradle 元数据核对均已是 2026-12-20 最新稳定线。
- **并发与热路径性能**：`OrbitRepository` 派生索引改不可变单对象 + `@Volatile` 整体发布、按业务列表引用复用（设置/主题写入不重建，20k 场景消除无谓全表重建）；新增 `businessWriteSeq`；看板五档分组单遍构建；日历月/周圆点单遍；列表派生键改修订号；保存筛选器 `today` 单次求值；`Round29LogicTest` 覆盖。
- **Flutter 审计 P1/P2 清零**：`setStatus`/完整表单/创建即完成统一走完成引擎派生重复下一期；表单补重复结束条件与每月第 N 星期字段；归档项目任务从聚合/计数/搜索/统计排除、主动进入项目视图放行；通知推迟按动作时刻计算并丢弃过期意图；「修改后立即同步」改业务写序号 + 推送期新写入下轮补推 + 进/退前台强制同步；回收站 TTL 启动首轮 + 每日自动清理；快捷磁贴冷启动改用 `applicationContext`；CSV 加 UTF-8 BOM + core `parse_date_ms` 兼容毫秒；ICS 含完成态/VTIMEZONE/UTC DTSTAMP/date-only DUE；云同步载荷剥离全部本机凭据；云端备份列表按 CMP 命名隔离 Flutter 备份并修正文案；设置页桌面隐藏摘要/小组件卡；摘要精确闹钟回退；小组件排序对齐 core + 整行可点；通知关闭时仍记历史轨迹。
- **发版可执行化**：新增 `scripts/release-rollback.mjs`（9 项正/负向自检）校验上一稳定版清单（版本严格低于当前、APK 命名、SHA-256）→ 生成回滚清单 → `gh release upload --clobber`；接入 CI / release workflow / `release-readiness` / `parity-report`（9 门禁）；RELEASE §4.3 回滚命令与检查单更新。
- **性能门禁诚实化**：`perf-metrics/cmp-mobile.mjs` fail-closed（阈值/指标缺项 exit 1；jank 无有效样本默认 exit 2 SKIP，仅显式 `--allow-jank-skip` 允许通过）；新增热启动耗时、设备/GPU/版本指纹、精确点击优先、水平翻页场景、SwiftShader 检测、`--self-test` 9 项；阈值校准（冷启动 p50/p95 3500/5000ms、热启动 p50 2500ms、PSS 55MB、jank 3%）。
- **验证**：`desktopTest` **305/305 ×2**（0 fail / 0 skip）；Debug APK **35,264,798 B** / Release unsigned **4,028,803 B** / AAB **8,273,821 B** / desktop app **147,376,434 B**（254 文件）；模拟器 Release 性能 `--gate --allow-jank-skip --record` 通过：冷启动 p50 **1535ms** / p95 **2323ms**、热启动 p50 **587ms** / p95 **1133ms**、PSS 中位 **39.7MB**、jank software-gpu `null` SKIP（默认 `--gate` 实测 exit 2 SKIP，不伪报通过）；静态门禁 9/9 + `pnpm bump:check` 全 0；Rust `csv_import_api::tests::date_formats` 通过。详见 `apps/mobile-cmp/docs/PLAN-2026-12-20-round29.md`。

### 四壳计划收口：Tauri 转参考、desktop 更名、CI 恢复与 Rune UI 细节优化（2026-12-19）

- **Tauri 参考归档**：`apps/desktop` 更名 `apps/desktop-tauri`（全仓活跃引用/脚本/CI/门禁同步）；AGENTS.md 新增「Tauri 参考项目定位」，自 2026-12-19 起不再维护，仅作能力/布局/性能基线；Tauri 专属优化项转档案。
- **CI 恢复**：取消注释 `.github/workflows/{ci,release,mobile-cmp,mobile-cmp-release}.yml` 的 `on:` 触发块（撤销 `a63b689` 的临时暂停），保留 jobs 定义。
- **Rune UI 细节优化**：新增 `RADIUS_CARD_INNER`/`RADIUS_PANEL`/`CHIP_HEIGHT` 与 `Palette::sidebar_active`/`card_soft`/`priority_soft`；`soft_chip`/`neutral_chip` 原语；侧栏活动行统一强调浅底（导航/项目/筛选/rail/设置/搜索）、工具栏圆钮与侧栏页脚内缩分隔；看板列面板/空列占位/计数胶囊/卡片内圆角与标题提示/优先级+截止软胶囊/标签行；列表快加聚焦描边、表头层级、逾期/标签胶囊、批量条；表格表头弱面板、排序激活底、列显隐胶囊、标签胶囊；统计柱状轨道与分布轨底色/分区标题点；日历今日实心徽章与选中强调描边；空态 48 圆形柔和底。179 单测 ×2 + 全表面 7 组零 Escape + 样式审计 28/28。
- **NSH 计划项**：新增 `perf-probe-fixture.mjs/.ps1` 复用 core 20k/50k 夹具测量窗口可见启动、稳态 WS 与 5s 空闲 CPU（20k 37–54ms/123–127MB；50k 36–89ms/155–157MB）；看板/四象限/周历/日面板/议程首屏窗口化（+显示更多）；`ui-entry-parity` 纳入 NSH 13 设置分区；OSS 缺口核实为与 Tauri 同口径（S3 兼容 endpoint）。
- **GPUI 门禁健壮性**：`parity-report.mjs` 统一 LF 归一，修复 Windows CRLF 检出下 Cargo.lock 精确匹配误报（12/12）。
- **Rune UI 二批（`66e9a8d`）**：新增 `widgets::panel` 20pt 嵌套弱面板与 `kbd` 复合提示拆分；看板/四象限/日历议程与年视图/列表/表格/详情/回收站/设置/日期选择/统计一致性收口（选中态、计数胶囊、柔和语义胶囊、空态、tooltip、focusable）；修复日期选择时间行与详情标题输入溢出、列表卡头 600 宽溢出、矩阵虚拟行高 52→50、议程行高统一；样式审计扩至 32/32，179 单测 ×2。
- **NSH 续收口**：时间轴单列块窗口化（首屏 40 块 + `+N 条` 展开）+ `taskMap` computed；`TaskList` 的 `taskRows/taskCount` 与 `TodayStrip` 今日聚合收敛 computed（消除 50k 渲染期逐帧 O(n) 扫描）；`perf-probe-fixture` 支持 `ORBIT_NSH_SETTLE_SEC`/`ORBIT_NSH_WINDOW_SEC`；`cross-shell-geometry` 纳入 NSH 9/10 项几何锚点（`settings_title=13` 设计差异登记）。
- **文档**：docs/32 增加 2026-12-19 执行回填与 OSS/NSH 性能修正；docs/19 §56–§57、docs/21 §19–§20、docs/README 索引同步。

### CMP 第二十八轮：剩余体验细项清零、拖拽/通知队列/窗口化与全量收口（2026-12-19）

- **批量操作 1:1**：底部工具条改横向滚动九动作（完成/状态/我的一天/收藏/优先级/改期/移项目/加标签/删除）；完成/状态/我的一天/收藏按选中集双向派生；重复任务批量完成同一次写库推进下一期；批量改期四档（今天/明天/下周一 18:00/清除截止）；删除二次确认 + 单次快照撤销。
- **列表与日历交互**：计划内四段组头可折叠并持久化 `plannedCollapsed`；任务行接入 `animateItem` 入场/位移动画，已完成折叠卡带高度 + 淡入淡出动画；议程档切换自动动画定位今天分组。
- **项目编辑 1:1**：四张视图线框预览卡（列表/看板/表格/矩阵，选中描边 + 对勾 + 标签高亮）；页头 ⋮ 收纳归档/取消归档/删除（删除保护单按钮告知未完成数）；移除底部重复动作卡。
- **分享与通知后台队列**：分享文本直接 NLP 建任务（标题剥离/日期时刻/优先级/项目/标签/时长/重复，带撤销）；图文同享保留文本；Android 通知「完成/推迟」改广播接收器落 SharedPreferences 队列并即时续排闹钟，解锁/回前台幂等落库（不再重开已完成任务）。
- **关于页全量**：更新日志与 core `data.rs` 全量同源（5 版本 63 条 + 分类徽标）；开源组件 28 条覆盖实际 Gradle 直接依赖与主要运行时传递依赖；Apache-2.0 / MIT / Lucide ISC 完整许可全文；组件页支持名称/说明搜索。
- **编辑操作 / 功能模块**：启用段与隐藏段连续拖拽（拖过边界即换段，空段可拖出/拖入）、拖拽中顶部预览/底栏预览实时跟随；功能模块未启用段可排序并持久化 `disabledModules`。
- **大列表窗口化**：列表/分组/表格首屏窗口 200 条并按页「加载更多」；看板每列与四象限每格初始 60 条，溢出改可点加载更多。
- **验证**：新增 `BatchActionsTest` 4 例 + `Round28LogicTest` 2 例 + `Round28InteractionUiTest` 4 例 + `Round28ShareAndSpoolTest` 2 例；`desktopTest` **296/296 ×2**（3m00s / 2m53s，0 fail / 0 skip）；Debug APK **28,199,465 B** / Release unsigned **4,028,803 B** / AAB **8,263,511 B** / desktop app **147,357,223 B**（254 文件）；模拟器 Release 冷启动 p50 **1273ms** / p95 **1550ms** / PSS **32.2MB**（Flutter 参照 2.31–4.59s / 90–97MB，jank software-gpu SKIP），`cmp-mobile.mjs --gate --record` 通过并回写基线；静态门禁全 0；PARITY §二仅余 iOS/桌面平台边界；构建与读数见 `apps/mobile-cmp/docs/PLAN-2026-12-19-round28.md` §四。

### NSH 第 18 轮：Tauri 交互面残余清零、主题体系与生产级收口（2026-12-19）

- **时间轴完整对齐**：新增 `app/timeblock.ts`（块起点/布局/车道/15 分钟吸附移动与缩放/落库 patch）；`TimelineGrid` 重写为 48px 小时网格 + 星期表头 + 今天红线 + 空态 + 自动滚动 + 分车道 + 任务块原生拖拽跨日改期 + 底边把手缩放时长（倒推块只改 due、不种 start）。
- **键盘导航**：列表 `j/k/↑/↓` 移动当前行（主色内描边 + 滚动跟随）、`Enter/Space` 打开详情；命令面板/全局搜索 `↑/↓` 高亮 + `Enter` 执行（输入法聚焦时仍可用）。
- **提醒弹卡**：Toast 支持多动作；到期提醒弹「查看任务 + 推迟 10 分钟/30 分钟/1 小时」，推迟锚点改为 `max(原 remind_at, now)`（`app/reminder.ts`）；启动解锁后立即拉一次 `reminder.poll`。
- **项目侧栏**：项目右键菜单（编辑项目弹窗/归档·恢复内联确认/删除保护：有未完成任务只告知不可删除）、已归档区可展开/点击进入/取消归档、父项目折叠箭头（钉行尾、叶子零占位）；删除/归档容错与 toast。
- **保存筛选器**：项目改多选；逾期 / N 天内 / 绝对区间三条件 UI 与提交双保险互斥（`app/filterform.ts`）。
- **同步/备份**：云端备份预览弹窗（元信息/来源设备/版本/schema 预警/任务统计/表计数/样例任务）；本地与云端孤儿附件改选择清理弹窗（全选/逐项/已选字节/确认）；同步账本卡（水位线/远端清单 epoch/设备/数据桶与墓碑桶指纹，`app/syncledger.ts`）。
- **外观**：5 套主题预设（黑曜石/深海/暮光/翡翠夜/日光）+ 自定义主题（名称/基底模式/强调色，可应用/删除），持久化与 `ThemeScope` 表面 token 合并（`app/themepresets.ts`）。
- **重复规则**：周几多选（星期位掩码）、每月第 N 个星期 X + 序数/单星期选择、规则预览行（`app/repeat.ts`）。
- **修复**：App Esc 绑定 `passThrough` 放行 nsh/base 对话框原生关闭；时间轴缩放按块起始日计算并移除把手自身落点；项目编辑弹窗先取值再清空目标避免 linkedSignal 归零。
- **验证**：`nsh check` 0 警告、`tsc` 0、`nsh test` **67/67 ×2**、`nsh-parity` 新增第 18 轮门禁并通过、打包 + 冒烟 + 性能采样见 `docs/21` §18.4。

### Rune R45：最新上游 9442f6c11、设置动态检索、最小窗/高 DPI 零溢出与 Tauri 功能对齐（2026-12-19）

- **上游追新**：Rune / Rune Kit `79686255` → **`9442f6c11`（2026-12-19 抓取 dev HEAD，+40 提交）**；DX12 资源/导出句柄 Arc 合并、文本布局与 ASCII 跳过、排序统一 `rune_core::sort`、FxHash 热路径、rune-kit `ButtonSkin` 图标 hover/pressed 态；零 API 适配；`Cargo.lock` 61 个 rune git 源一致（新增 `rune-alloc` 依赖边）。
- **版本账本**：关于页「开源许可/开源组件」Rune/Rune Kit 版本由陈旧 `dev 2f4529ff` 更新为 `dev 9442f6c1`，并新增防漂移单测读取 Cargo.toml rev 校验。
- **设置动态检索**：设置搜索新增运行时动态条目（诊断数据表/日志文件、本地与云端备份、模板名、OSS 组件、更新日志版本）索引与结果渲染；点击命中自动切到对应关于页签并定位高亮行；静态目录优先、同项去重。
- **最小窗/高 DPI 布局收口**：全表面溢出断言扩为 1280×832、900×600 × 1.0/1.5/1.75 七组（含详情展开）零 Escape；表格卡横向滚动（`TABLE_MIN_WIDTH=1020`）、列表卡横向滚动（`LIST_CARD_MIN_WIDTH=600`）；日历月格头/周列/年视图迷你月收缩、时间轴列宽扣卡描边余量；统计指标卡按 180pt 自适应列数、热力图横向滚动；矩阵与设置条件行 flex 收缩修复。
- **Tauri 功能对齐**：看板分组纳入已完成任务并保留状态/优先级/截止/项目/标签固定列与空列（优先级 P5→P0、状态「待办」）；列表 `hide_completed` 首次默认隐藏、今天/近7天/收藏/我的一天在关闭隐藏时含完成行、非手动排序完成沉尾；快速添加项目视图默认归属当前项目（显式「未分组」不回落）；同步密钥不匹配从任意页跳转设置→同步恢复面板、测试连接带 `session_token`（留空沿用已存）；列表 Space 激活当前行；新建抽屉开始日期默认今天；修复同步恢复文案多余空格。
- **验证**：`cargo test --lib` **179 passed ×2**；fmt/check/clippy 0；八门禁 0；正式 release **76,943,360 B**（sha256 前 16 `e694c8b1ae2a37ad` = 73.4MiB）；20k 171ms/122.8MB、50k 125ms/167.8MB、100k 167ms/227.9MB、idle 0；`perf_interact` 20k update p95 idle 0.160 / tapBoard 18.820 / tapList 14.010 / scroll 5.770 / openTask 5.930ms；截图 `r45-*` 15 张目检；详见 [`docs/19 §55.4`](docs/19_rune-desktop-plan.md)。

### CMP 第二十七轮：Flutter 1:1 回归、SaltUI 融合、最新依赖与可发布收口（2026-12-19）

- **依赖升级到最新可用版本**：Gradle **9.9.4**、Miuix **0.9.5-rc06**（`miuix-ui` + `miuix-blur`）、Ktor **3.6.3**、kotlinx-datetime **0.9.0**（`kotlin.time.Instant` / `TimeZoneContext` / `month.number` 新 API 迁移）、androidx.fragment **1.9.2**；CMP 1.13.0 / Kotlin 2.5.0 / AGP 9.5.3 / SaltUI 3.1.0 已为最新稳定线。R8 增 `-dontwarn java.time.zone.ZoneRulesProvider`（datetime 0.9 JVM 内部类）。
- **视觉体系回到 Flutter 现网 1:1**：回退 Apple-inspired 换血（e16266c），恢复 v2 色板（#F5F6F8 底 / #4E8CFF 主题色 / #3B82F6 待办色 / 六档优先级 / 四象限 `#F44336` 等）、6/10/14/20/28 圆角、18sp 页头、16/12/24 间距与 OS4 玻璃页头；新增 **`scripts/token-parity.mjs`** 逐值对拍 Flutter 现网源码（色板 16 字段×亮暗 / 强调色 / 优先级 / 状态 / 象限 / 快捷视图 / 10 色板 / Dimens 27 项 / Shapes 5 项 / 组件几何，118/118 通过），接入 `parity-check` / `parity-report` / `release-readiness` 与三处 CI 工作流。
- **Salt Player / SaltUI 美学融合**：`OrbitSaltTheme` 字阶/shapes/stroke 对齐 Flutter；设置分组卡改 SaltUI `RoundedColumn`（surface 卡面 + hairline 描边 + 14dp 圆角）；新增 `Modifier.orbitClickable` 统一 SaltUI `ripple()` 按压反馈；`OrbitSwitch` 保留 SaltUI `Switcher`（圆环→竖条形变 + folme 弹簧）。
- **列表与今天页签对齐 Flutter**：今天页签统一 `TaskListScreen(todayTab=true)`（标题即视图菜单 + 进度线 + 日期副标 + ⋮ 全量列表能力）；标准列表改「逾期置顶段（逾期 · N + 顺延）+ 其余任务分隔行 + 已完成折叠卡（默认收起 / 展开态持久化 / 直显 ≤20 + 查看全部）」；筛选收敛进 ⋮ 筛选弹层（状态多选含未完成快捷、优先级 0–5 单选、标签单选、清除全部）；默认排序 manual、看板默认分组 project；项目列表聚合全部子孙项目任务；跨模块返回历史（栈底回上一操作页面并保留页面栈）。
- **交互/数据语义对齐**：「下周」统一为下周一（`nextMonday`）；回收站过期「即将清除」危险色；项目 10 色预设 + 无颜色档 + 侧栏输入即建；项目回顾 `ReviewFormat`（每天档 / 逾期徽标 / 相对回顾时间 / Flutter 文案）；快速添加「更多」固定设置入口；节假日启动自动更新调度（30 天节流、失败静默）；同步冲突差异覆盖标签/模板/筛选器与任务扩展字段；完整任务表单补标题 NLP 预览与保存应用、截止快捷胶囊、完整重复编辑器（结束类型/次数/日期/第 N 个星期/按完成日）。
- **第三批审计差距清零（2026-12-19）**：同步改密 5s 冷静期 + 新密钥全量重传 + 上传失败回滚旧密码（`changePasswordAndRekey`，PBKDF2 结果缓存复用）；CSV 导出列对齐 core 14 列（毫秒日期/分号标签/完成与起止字段）且导入兼容旧列名；详情页行内子任务（进度条/加子级/提顶层/转独立/删除）与评论（灰底块/相对时间/3 条限高/内联输入）、活动流上限 100；左滑删除二次确认；日历月历上滑收周条、时间轴 48dp 比例块+车道+当前时刻红线+拖拽时刻预览+选中日农历副标；保存筛选器提醒/附件三态、日期选中高亮修复、行内 20 条预览、列表「保存为筛选器」预填构建器；编辑操作/功能模块实时预览 + 把手拖拽排序 + 横滑换段；同步历史类型筛选 + 单文件引擎账本诊断；TodayStrip 默认不设预算（三空真隐藏）；项目回顾周期开启起算/暂缓 max/关闭清暂缓；子任务转独立继承上下文并随迁整棵子树；快速添加模板进入完整表单；应用内更新解析 `apk`/`sha256` 并流式校验下载哈希。
- **性能与发版加固（2026-12-19）**：备份/恢复/自动备份/本地文件读取移入 `Dispatchers.Default`；派生索引单遍构建；搜索移出主线程；统计单遍聚合；图标路径全局缓存；任务列表/今日条/小组件/摘要/角标不再做无谓全表扫描；活动流有界。发版链：未签名 Release 默认硬失败（显式 `-PorbitCmpAllowUnsignedRelease=true` 才放行）；APK+AAB 双验签与 keystore 推导证书指纹；`aapt2` 元数据与资产集合/清单版本校验；性能门禁 CI 移除 `continue-on-error` 且 `--gate --record` 先判段再落盘（软件 GPU jank 记 `null`）；版本/日志门禁精确解析；回滚文档改为保留 `latest-cmp.json`（指向上一稳定版，不 404）。
- **验证**：新增 `Round27LogicTest` 9 例 + `Round27ListUiTest` 3 例 + `SavedFilterConditionsTest` / `UpdateServiceTest` / `CsvImportTest` 扩充；`desktopTest` **282/282 ×2**（0 fail / 0 skip，8m22s / 9m29s）；Debug APK **27,169,230 B** / Release unsigned **3,996,007 B** / AAB **8,183,231 B** / desktop app **147,261,946 B**（254 文件）；全量证据见 `apps/mobile-cmp/docs/PLAN-2026-12-19-round27.md` §五；第三批性能复测 Release 冷启动 p50 **1572ms** / p95 **2683ms** / PSS **39.9MB**（Flutter 参照 2.31–4.59s / 90–97MB；p50/PSS 优于参照，p95 落在参照区间内，jank 软件 GPU 记 `null` SKIP）。

### NSH 第 17 轮：nsh nightly 2026-12-18 升级、原生拖拽四域与 Tauri 交互面补齐（2026-12-19）

- **最新工具链**：本机 nsh 升级到 **nightly 2026-12-18（`f930f60`，晚于 v0.10.1 稳定版）**，Windows zip SHA256 与官方 digest 一致；`ext/orbit-native` 适配 `nsh-core = "=0.10.0"`（与 nightly 同线）；适配 nightly `nsh/desktop` 新 `FileDialog.saveFile` API（替代已移除的 `pickSavePath`）。
- **原生拖拽四域**：列表手工排序（上下半区插入线、拖拽预览、`task.position` 落库、非手工档提示）、看板跨列改归属（状态/六档优先级/项目）+ 列内重排、日历月/周格改期（保留原时刻，零点/无日期→18:00，开始日期口径零点）、项目侧栏树拖拽（同级重排、右移嵌套子项、拖到「项目」分区头移回顶层，防环）；纯函数收口 `app/drag.ts`。
- **今日上下文条**：新增 `TodayStrip`（今日已达成 + 今日已排/每日容量预算三档色 + 每日容量输入，Storage 持久化 `orbit_capacity_budget_minutes`，纯函数 `app/capacity.ts`）。
- **交互面补齐**：新建任务弹层带视图默认（今天/计划内 18:00、本周五 18:00、我的一天/收藏）；可复用日期时间选择器接详情截止/开始；描述改多行编辑 + 轻量 Markdown 渲染（标题/列表/引用/代码块）+ 任务行描述图标悬停预览（可关）；表格表头升降序切换与开始/时长列；右键菜单补优先级/项目二级面板/多选并接日历议程与周列表；子任务嵌套/加子项/移回顶层；关联任务搜索选择器；主密码启用/修改双确认与清除前 `master.verify` 校验、状态读取失败不降级；节假日按年份/区间拉取（可取消）；持续提醒默认间隔设置；窄窗页头搜索；`Ctrl+K/P` 输入中可用；`Ctrl+Z` 撤销删除提示；批量模式 Shift 区间多选。
- **偏好持久化**：布局 / 排序键与方向 / 显示已完成 / 日历口径 / 容量预算 / 描述预览开关 / 持续提醒默认间隔。
- **性能与动效**：日历月格与项目色映射、看板分列走 `computed` 缓存；拖拽态（`data-dragging:`）与落点高亮（`data-drag-over:`）、列/日格过渡；`nsh-parity` 新增第 17 轮/拖拽/选择器/Markdown 流程门禁。
- **验证**：`nsh check` 0；`tsc` 0；`nsh test` **53/53**（41 → 53 新增 12 例：列表/看板/日历/项目拖拽、TodayStrip、视图默认、日期选择器、多行描述 Markdown、子任务嵌套、关联搜索、表格排序持久化、右键菜单二级面板）；`nsh-parity` → `NSH_PARITY_OK`；打包/冒烟/性能读数见 `docs/21` §17.5。

### NSH 第 16 轮：nsh 0.10.1 升级、Tauri 功能面对齐与体验/性能收口（2026-12-18）

- **最新工具链**：`ext/orbit-native` `nsh-core` 0.10.0 → **0.10.1**（本机 CLI 即 0.10.1 `b799cb0`，2026-12-18 最新稳定版）；CI/release 的 `nsh-cli`/`nsh-windows-host`/`nsh-windows-app` 同步 0.10.1；`nsh-parity` 门禁更新，白名单 44 → 31 并新增 5 条流程门禁。
- **快速输入 NLP v2**：新增 `app/nlp.ts`（日期/时刻/时长/重复/优先级/#项目/@标签 + 视图默认注入 18:00/周五/我的一天/收藏），快速添加实时预览 chips；新建任务弹层补描述/开始/自定义截止/时长/重复/标签/模板子任务。
- **视图与批量**：新增 计划内 / 未完成 / 已完成（Logbook 按完成日倒序分组）；排序（手工/截止/优先级/标题/创建/完成 × 升降序）；批量选择工具条（完成/取消完成/改期/优先级/移动/收藏/我的一天/全选/删除）；任务右键菜单；侧栏筛选器分组；项目树父子嵌套与回顾周期编辑；任务状态（待办/进行中/已完成）与预计时长编辑；看板按状态/优先级/项目分组，表格排序表头与更多列。
- **日历五档**：月/周/年（12 迷你月 + 干支生肖）/议程/时间轴（日/三日/周/两周 24h 时间块）；农历/节气/节日副标签（移植 `lunar.ts` + `almanac.ts`）；截止/开始日期口径切换；选中日任务侧栏 + 当日 NLP 快速添加；右键日格新建；节假日更新/取消。
- **管理流程**：收件箱分诊（逐卡归项目/今明/清日期/优先级循环/跳过/删除/汇总）；引导式周回顾（逾期/无日期/停滞 + 批量顺延 + 唤醒）；项目回顾中心视图（到期项目/开始回顾/已回顾/稍后一周/周期切换）；全局搜索 Ctrl+K（core `search` FTS+拼音 tasks/projects/comments）；命令面板 Ctrl+P；快捷键速查更新。
- **同步/备份/系统**：新增 `sync.push_only`/`pull_then_push`/`force`/`cancel`/`status` 路由与 v2 改密自动 rekey（失败回滚）/v1→v2 升级；`sync_on_change` 5s 防抖；KeyMismatch 识别与恢复提示；同步历史范围筛选与 STS Session Token；备份 60s 定时调度 tick + 调度偏好（频率/时刻/星期/日期/月份/上次/下次）；云端/本地恢复与删除确认；节假日 `fetch_range`/`cancel_fetch`/`auto_update`/`is_on`、附件 `add_path` 拖放挂载与系统保存对话框导出/打开、CSV 导入进度与取消、每日摘要预览、开源组件清单、跨零点刷新。
- **P0 修复**：900–1199 折叠轨项目/标签不可达 + 折叠持久化；统计分布条比例 100% 错与失败空白/重试；详情加载竞态/旧数据/草稿覆写；ColorPalette HEX 逐字编辑与选中态；看板已完成列/状态；设置导航/筛选弹层溢出；备份偏好快照不响应；暗色 raw 颜色不可见；回收站单条确认/过期清理/到期文案；解锁 busy 态；`tooltip` 字符串告警清零。
- **性能与动效**：项目树/项目计数/筛选解析/热力图索引/年视图索引/象限分组/月历映射均走 `computed` 缓存；列表/表格/回收站 `List` 虚拟化、任务行自适应列宽；菜单入退场过渡、按钮/开关/色板 hover/active/focus-visible 与 `motion-reduce`；toast 桌面自动收起 + `role=status` + 底栏避让。
- **验证**：`nsh check` 0 error/0 warn；`tsc` 0；`nsh test` **41/41 ×2**（新增 8 例：NLP/Logbook/日历五档/分诊/周回顾/全局搜索/命令面板/批量）；`nsh-parity` → `NSH_PARITY_OK`（功能 130 共享、白名单 44→31）；打包/冒烟/性能读数见 `docs/21` §16.5。

### Rune R44：最新上游 79686255、交互/布局溢出收口与生产验证（2026-12-19）

- **上游追新**：Rune / Rune Kit `78e03cdc` → `0211f940`（+139）→ `1e27d303`（+17）→ **`79686255`（2026-12-19 收口时 dev HEAD，+27，共 +183 提交）**；零 API 适配；
  `Cargo.lock` 离线重生成（61 个 rune git 源一致）；新 API 含 `press_group`/`press_scale_xy`、`focus_group_memory`、wheel policy、
  `animated_height_auto`、Table 单列 resize、`virtual_keep_mounted_up_to`、`Runtime::overflow_warnings`。
- **交互收口**：开关轨道挂 `press_group()`、拇指 `group_press_scale_xy(17/14, 1.0)` 与 hover `group_scale(14/12)` 相乘，
  达成 Argus 12→hover 14→press 17×14 形变；新增无头用例 `toggle_knob_reaches_17x14_on_press` 四态断言（关闭 R-P1-2 一项）。
- **布局溢出收口**：用 `overflow_warnings` 新增 `all_surfaces_have_no_overflow_escapes`（亮/暗 × 5 视图 × 日历五档 × 5 页 × 设置 13 分区，
  首轮 772 处 Escape）；修复：侧栏 nav/project/filter 行去 `w_full` 改 flex stretch（消 4pt）、共享 `action_button` 底缘改 `pin`（消 3pt）、
  标题栏搜索 `TextInput` 包 `grow+min_w(0)` 槽（消 17/68pt）、月历日格补 `min_w(0)`（长标题不再撑宽 200pt）、时间轴滚动拇指改右缘内缩 2
  （原 `left=-6` 在裁剪区外不可见）、年视图右栏 `virtual_rows` 补 `.scroll()` 视口（修复 Rune 告警与列表无法滚动）。
- **时间轴体验**：日期表头移出 24h 滚动内容固定在视口上方（原滚走后看不到列日期）；列宽按窗口/侧栏/详情可用宽自适应，
  两周跨度与 900 最小窗不再裁列，拖拽换算用当帧列宽；扩展时间轴用例断言固定表头与两周/900 宽零溢出。
- **渲染路径**：最终 release 79686255 在 AMD RX 6600 XT（驱动 32.0.21045.35002）GPU 透明/Mica 20k idle 5.156/4.938s/5s·WS 273.5MB
  （1e27d303 debug GPU opaque 3.453/1.422s/5s·WS 443.3MB）；维持 Windows 真窗 CpuPainter opaque 默认（0 CPU·~123–125MB），新增 `ORBIT_RUNE_GPU=1` 逃生开关供非 AMD/上游修复后使用。
- **样式门禁**：新增 `perf-metrics/rune-style-audit.mjs`（28 项 Apple 色板/同心圆角/字阶/几何/禁旧蓝/原语约束）并接入 CI perf-gate。
- **验证**：fmt/clippy 0；`cargo test --lib` **172 passed ×2**；正式 release（无 tooling，11m46s）**77,067,776 B**（sha256 前 16 `1d5a4aefe2ef0be9`）；
  20k 暖启 89/115ms·WS 124.8MB、50k 暖启 61/71ms·WS 170.6MB、100k（100000 行不截断）启动 62/69ms·WS 216.2–216.7MB、idle 0；
  `perf_interact` 20k（tooling 1e27d303）两跑取上界 idle 0.239 / tapBoard 15.522 / tapList 15.472 / scroll 9.456 / openTask 7.481ms；八门禁 0；
  截图 `r44-*` 22 张目检通过。NSIS 本机缺 `makensis` 未重打（installerMB 沿用 18.6）。

### Rune R42：上游追新 78e03cdc、Apple 风格收口与 Windows CPU 渲染回退（2026-12-18）

- **上游追新**：Rune / Rune Kit `6a1c02300` → **`78e03cdc`（2026-12-18 最新 dev，+543 提交）**；
  零 API 适配；`Cargo.lock` 重新生成（61 个 rune git 源 + 22 个传递 crate 版本刷新）。
- **Apple 风格收口**：分段/视图段选中文字改 `on_accent`（原 ink 与胶囊同色致选中项不可见）；
  `Palette` 的 `over/composite/mix` 改 sRGB 空间合成，暗色卡片 `#4d4d4e` 灰块纠正为 `#202124`；
  复选框/键帽 6 圆角；主/次/幽灵/空态 CTA 胶囊化 + semibold；危险确认按钮改浅灰底 ember 字；
  标题栏搜索胶囊；kit 圆角 14/26/12/14；全部文本行高按 Apple 字阶补齐（指标卡随字号伸缩）；
  卡片阴影改纯黑（暗色不再白晕）。
- **布局修复**：日历月格按格高/字号动态计算 `+N 条` 预留（`month_chip_capacity`），修复
  12px 注字号下溢裁；表格排序摘要移入首列、列显隐胶囊芯片、列宽 280 与表体分隔占位对齐，
  修复 1280 宽表头溢出与表头/表体列错位。
- **Windows 渲染回退**：最新 Rune DX12 sRGB/透明合成路径在本机 AMD 驱动触发 `amdxc64.dll`
  着色器编译线程 100% CPU（GPU 常驻内存 ~250MB）；Windows 真窗口改走 Rune 官方 CpuPainter
  （opaque + `CpuFirst::Only` + `wheel_glide(false)`），空闲 0 CPU / 内存 123MB；无头
  `--snap/--script` 等保留 GPU 路径；macOS/Linux 保留 GPU/Mica（未实机复验）。
- **验证**：fmt/check/clippy 0；`cargo test --lib` **170 passed ×2**；七门禁 0；正式 release
  **77,017,088 B**（sha256 前 16 `f1de0a8d8ca714cf`）；20k warm 启动 192/195ms（首跑 2616ms
  冷扫离群）、WS 122.4–122.7MB、private 112.5–113.1MB、idle 0.0×3；50k 启动 77/118/128ms、
  WS 153.1–160.6MB、private 144.5–151.3MB、idle 0.0×3；`baselines.json#rune` 回写（含
  `perf_interact` 20k：idle 0.299 / tapBoard 11.5 / tapList 17.4 / scroll 9.6 / openTask 12.1ms）；
  真实窗口人工验证切视图/滚动/详情正常；截图 `r43-*` 目检通过。NSIS 本机缺 `makensis` 未重打。

### 四模块 Apple-inspired（iOS 26 Liquid Glass）全量界面风格重构（2026-12-18）

- **规范提取与校准**：按 `stringers.io/brands/md/apple.md` 提取 Apple-inspired 色彩/字阶/同心圆角/间距/组件蓝图，并对照四屏移动参考图校准比例与视觉密度；落地核心 tokens：air 底 `#F3F4F6`、air mesh 控制点（`#E4ECF4`/`#F1EEEA`/`#E3F0EA`）、近不透明白卡 surface、tile `#F4F4F6`、ink `#111114`、titanium `#63636A`、titanium-2 `#9C9CA3`、hairline `ink@7%`、jade `#1A9E6F`（仅正向数据）、ember `#D9480F`（仅破坏性/错误）；暗色同源反相（air `#0F1013` / surface `#1C1D22` / ink `#F5F5F7` / jade `#34C48F` / ember `#FF6B3D`）。约束遵循：无 `#0071E3`/`#007AFF`/旧主题蓝，无饱和整宽按钮，无玻璃卡片/玻璃套玻璃。
- **几何与字阶**：内容卡 26pt 连续圆角 + 同心内嵌 tile 12pt（卡内边距 14）+ 图标井 10pt、主卡/弹层 28pt；主操作/次操作/分段/输入框/芯片走胶囊（999）；大标题 32/粗、分区头 22/半粗、卡片题 17/半粗、正文 15、注 12–13（CJK 不低于 12）；卡片统一 1px hairline + 极轻环境阴影（black 5%，r18 y8 近似）。
- **CMP（mobile-cmp）**：`OrbitTheme.kt` 全量换血亮暗色板/同心圆角/字阶 tokens（新增 `OrbitType`、`ink`/`titanium`/`jade`/`ember`/`inkGlass` 语义别名，新增 `onAccent` 亮白暗墨）；`OrbitComponents.kt` 重绘页头（大字 32 粗 + 上方 13 钛灰 caption、44pt 玻璃圆钮、无染色导航底）、26pt 卡片、墨色玻璃胶囊主按钮、胶囊输入框、32pt tile 图标井行、胶囊选中片（ink 底白字）、28pt 数字统计块、整卡设置行；`OrbitGlass.kt` 透光玻璃 tint、`OrbitOverlay.kt` FAB 墨色玻璃、`HomeShell.kt` air mesh 背景 + ink 选中胶囊、`OrbitCardSegment.kt` 26pt 卡片分段、`TodayScreen.kt` 今日大标题、`TodayStrip.kt`/矩阵/任务卡片/默认色常量统一单色体系（Priority 六档钛墨-ember、四象限单色、默认项目/标签色 ink）。
- **NSH（desktop-nsh）**：`themes/orbit.json` 重写并 `gen-theme.mjs` 重新生成 `app/theme.ts`（108 项主题刻度改同心圆角 26/22/16/14/12/10 与胶囊按钮、字阶 32/22/20/17/15/13/12、light/dark 全套 Apple 色板 + `ink`/`titanium`/`jade`/`ember`/`ink-glass` 扩展 token）；`app/kit.tsx` 重绘文字层级、胶囊按钮（主=墨色玻璃，破坏性=浅灰底 ember 字）、圆形玻璃图标钮、胶囊输入/搜索、26pt 卡片带轻阴影、26pt 对话框、22pt 菜单与 12pt 行、悬浮胶囊底部导航 + ink 选中胶囊、胶囊分段页签；`App.tsx` toast 墨色玻璃胶囊；`ui.tsx`/`detail.tsx`/`dialogs.tsx`/`more_views.tsx`/`stats.tsx`/`views.tsx`/`settings*.tsx` 全量字号下限 12 与圆角层级、标题层级、单色象限/优先级/状态色、窗口关闭 ember；`format.ts` 优先级色同步单色。
- **GPUI（desktop-gpui）**：`theme.rs` light/dark 调色板整体换血 Apple tokens、`RADIUS` 12/14/26/999、`FONT_BASE` 15、SF Pro 回退链、系统强调色默认关闭（墨色基线）、图表单色+ jade/ember、priority 单色梯度；`ui/tokens.rs` 字阶（12/13/15/16/17/20/22/32/56）与圆角；`ui/widgets.rs` 墨色玻璃胶囊主按钮/玻璃次按钮/浅灰底 ember 破坏性按钮、圆形图标与工具条钮、26pt 卡片 + 轻阴影、选中态 ink、空态/分节标题/行内控件重排；`ui/shell.rs` 侧栏行 14pt 圆角与统一字体；`ui/segmented.rs` 胶囊轨道 + ink 选中胶囊白字；`app/chrome.rs` 搜索框胶囊；`state.rs`/`matrix_view.rs`/`kanban.rs` 单色语义色常量。
- **Rune（desktop-rune）**：`theme.rs` 对齐 GPUI Apple 调色板/字阶（15 正文/32 大标题）、`with_accent` 对比字改 `#111114`、priority 单色梯度、图表单色+jade/ember；`ui/tokens.rs` 同心圆角与字阶；`ui/widgets.rs` 26pt 卡片带轻阴影、胶囊主/次动作按钮（墨色玻璃主操作）、圆形图标钮、侧栏 14pt 圆角、胶囊分段 + ink 选中胶囊；`views/dialogs.rs` 阴影浓度对齐规范、`app.rs` 窗口关闭色 ember。
- **合规审计**：新增本地零依赖审计脚本（`.tmp/audit_apple.mjs`，未入库）扫描四模块主题/共享原语：核心 token 落地 21/21 PASS（含禁用旧蓝/饱和强调色 0 违规）。
- **验证**：
  - CMP：`:composeApp:compileKotlinDesktop` exit 0；`:composeApp:desktopTest --tests "*OrbitGlassTest"` 4/4 通过；`style-check` 通过（hex=0 white=3 black=1 duration=0）；`parity-check` PASS；`release-readiness --self-test` PASS。
  - NSH：`nsh check .` exit 0（orbit-native Checked + Built + TS 类型检查 0 错）；`nsh test .` **33/33 passed**（18.0s，headless runner 缓存后复跑；测试数据目录隔离清空后全绿），本轮新增样式告警 0（无 invalid style / unknown classes）。
  - GPUI：`cargo check --lib --bins` exit 0（Finished 58.33s）；`cargo test --test pure_logic` **146 passed / 0 failed**（含更新 Apple 墨色强调常量为 `0x111114` 的断言）；`cargo check --all-targets` 的 lib-test 目标在本机 rustc 1.100 上栈溢出（非代码错误，环境限制，已单列）。
  - Rune：`cargo --config .local.toml check --all-targets` exit 0；`cargo test --lib -- --test-threads=1` **165 passed / 0 failed**（单线程规避 `sync_crypto` 单例测试并发竞态；并行复跑 164/165 的同一用例隔离运行通过）。
  - 审计：`APPLE_STYLE_AUDIT_OK（21/21）`。
- **说明**：本批仅改动 rune/cmp/gpui/nsh 四模块及其共享主题/原语与测试断言，不动其他模块；`.tmp` 审计/构建脚本不入库；本机 CI 等价构建因 MSVC 14.44/14.51 工具链与受限环境使用本地临时包装（cl/nmake 去 `/Zi`/`/Z7` 并复用缓存 OpenSSL）完成验证，仓库源码未含包装逻辑。

### NSH 第 15 轮：升级 nsh 0.10 nightly、Mica/窗口钮 1:1 与响应式/虚拟化收口（2026-12-17）

- **工具链升级**：nsh 升级到互联网最新 **nightly 2026-12-16（`cff5125`，0.10.0 系列）**（SHA256 校验）；`ext/orbit-native` `nsh-core = "0.10.0"`、`nsh.json` `"nsh": ">=0.10"`；CI/发版脚本固定 `nsh-cli`/`nsh-windows-host`/`nsh-windows-app` 0.10.0。
- **Windows Mica**：`nsh.json` 启用 `window.backdrop = "window"`（Win11 22H2+ DWM Mica）；壳层根/标题栏/侧栏/状态栏改半透明表面透出系统背景（对齐 Tauri `bg-background/60 dark:bg-background/85`），真窗 PrintWindow 截图验证。
- **自绘窗口按钮 1:1**：`titleBar.controls = "app"` + 3 枚 `desktop={{ windowControl }}` 视图（46×32 顶对齐贴右，最小化/最大化⇄还原/关闭；最大化态由 `windowState()` 驱动，关闭悬停 `#c42b1c` 白图标），新增标题栏几何断言（1280/960/600 三档）。
- **字号档位**：五档改走 nsh 0.10 `setFontScale`（只缩文字不缩几何），移除整页 `globalScale` 与 `uiScale` 旧状态、保留 `orbit_ui_scale` 兼容映射；新增「字号缩放不改几何」用例。
- **长列表虚拟化**：任务列表与表格视图改 `List`（`estimatedItemSize=30`、回收行按访问器读值、`computed` 行类型分支），新增虚拟列表滚动回收绑定用例。
- **响应式正确性**：`TabRow`/`Tab` 选中态改值访问器实时跟随（原选中视觉不更新）；`Icon`/`UiText`/`Checkbox`/`ColorPalette`/`NavigationBarItem`/`DropdownMenuItem`/`ProgressIndicator`/`TextField`/`TaskRow` 与标题栏搜索宽度都改为绑定内读 props；对话框/详情/同步/摘要草稿改 `linkedSignal`、`ThemeScope`/store 写路径隔离 `untracked`（自有代码 debug 写告警 142→0；仅余 nsh-base 0.10 `Tabs`/`MenuItem` 上游 debug 告警，release 剥离）。
- **验证**：`nsh check` 0 error/0 warn；`tsc` 0；`nsh test` **33/33 ×2**；`nsh-parity` → `NSH_PARITY_OK`（+4 条门禁）；`NSH_VERSION_OK 0.1.4` / `VERSION_SYNC_OK: 0.1.4`；打包 22m39s 产出 `Orbit.exe` 53.5MB + zip 32.3MB；`ORBIT_NSH_SMOKE_OK booted=true`；`perf-probe` boot 126ms / RSS 78.7MB / CPU 0.39s（详见 `docs/21` §15.4）。

### CMP 第二十六轮：恢复 SaltUI —— Miuix 主体 + SaltUI Switcher 融合（2026-12-17）

- **恢复 SaltUI 3.1.0**：按用户「要包含 SaltUI」要求，在 `gradle/libs.versions.toml` 与 `composeApp` commonMain 恢复 `io.github.moriafly:salt-ui:3.1.0`（Maven Central 最新稳定，Apache-2.0）；技术栈为 Compose Multiplatform 1.13.0 + Miuix 0.9.4（`miuix-ui`/`miuix-blur`）+ SaltUI 3.1.0，仅两套 UI 库。
- **主题桥与开关融合**：`OrbitSaltTheme` 映射 Orbit token → SaltUI 色板/字阶/间距/圆角/形状（只包 SaltUI 子树、按引用缓存）；`OrbitSwitch` 改 SaltUI `Switcher`（圆环→竖条形变 + folme 弹簧）；玻璃继续走 Miuix `miuix-blur`，不恢复软件 GPU ANR 的 Haze 玻璃；Android `dependenciesInfo` 保持关闭。
- **门禁与文档**：`parity-check` / `release-readiness` 改为强制 Compose + Miuix + SaltUI、主题桥/Switcher 接入与无 Haze 直用；关于页开源清单新增 SaltUI；ADR 0019 部分取代 ADR 0018，README/PARITY/账本同步；`SettingsSubpagesParityTest` 断言 SaltUI 条目可见。

### CMP 第二十五轮：备份与恢复页 1:1 + 元数据/三段 5s 确认（2026-12-17）

- **备份与恢复四段页**：新 `BackupScreen.kt` 对齐 Flutter `backup_page.dart`——备份（.orfullsync 加密说明、上次备份、本机设备标识、导出本地备份 / 备份到云端）、恢复（从本地文件恢复 / 从云端副本恢复 + 份数）、自动备份、本机备份文件（整行恢复 + 删除确认）；明文 JSON/CSV/ICS 与导入迁移仍由设置主页数据卡承载。
- **自动备份下拉偏好行**：频率六档、每小时分钟（5 分步进）、小时 24 档、普通分钟 15 档、星期、日期 1–28、月 1–12 全部 `OrbitDropdownPreferenceRow` + 选择弹层；本机/云端目标至少保留一个；`OrbitSettingsSwitchRow` 整行可点。默认 `scheduleType=off`、双目标开启，`scheduleMinute` 可空兼容旧数据。
- **恢复预览与三段冷静期**：本地文件/云端副本/本机备份统一 peek → 预览（来源、备份时间、来源设备、应用版本、任务统计、抽样任务、破坏性说明；5s 倒计时）→ 最后确认（5s）→ schema 不一致追加「版本不一致仍要恢复」（5s），确认后覆盖恢复。
- **元数据与数据安全**：`FullBackupEnvelope` 增 `deviceId/schemaVersion/appVersion`（旧信封兼容）；`FullBackupPreview` 增来源设备/版本/schema 比对/存活/已完成/回收站统计/抽样任务（项目+完成态）；`AppSettings.deviceId` 首次导出懒生成；`importJson` / 全量恢复保留本机设备标识、主密码、同步配置、同步校验器、同步历史与备份排期，修复恢复后同步凭据被清空的缺陷。
- **测试**：`FullBackupTest` +2、`BackupSchedulerTest` +1、新增 `Round25BackupUiTest` 3 例；`desktopTest` **265/265 ×2**（0 fail / 0 skip）；`BackupStore.desktop` 支持 `orbit.backupDir` / `ORBIT_BACKUP_DIR`；`parity-check` 增备份结构与三段冷静期断言；截图 `25-backup-*.png`。

### CMP 第二十四轮：功能长尾对齐收口（2026-12-17）

- 快捷视图计数/过滤/重复任务下一实例对齐 core；筛选器补优先级下限/仅已逾期/未完成子任务并支持从列表保存条件；快速添加 NLP 全量移植 v2（54 向量）；提醒快捷档统一四入口。
- 长按任务菜单补编辑/多选/评论与日期快捷档；今天视图九档持久化；完整表单持续提醒、自定义时长、内联标签、评论删除确认、拍照附件；项目归档确认、日历紧凑时间线、垃圾箱 3s/两段确认与长按菜单；统计空态/星期分布/下拉刷新、空态动作、分诊改期共用、周回顾停滞边界。
- 新增 `Round24LogicTest` / `Round24ParityTest` / `SavedFilterConditionsTest` / `ReminderPresetsTest` / `QuickParseVectorsTest` 并扩充重复规则用例；发版脚本/CI 门禁对齐（`ac87151`、`30e101e` 等）。

### GPUI 第 39 轮：端到端对齐审计修复与热路径收口（2026-12-17）

- **设置全窗模态**：CSV 导入预览 / 同步密钥恢复浮层提升到 `OrbitApp` 根层渲染，遮罩覆盖标题栏/侧栏/状态栏并 `occlude`；打开期间阻断全局快捷键与列表导航，新增 App 级 Esc 拦截器（密码框聚焦时也可靠关闭）、`focus_trap`、关闭焦点归还与在途恢复不关遮罩；设置页模态与 `67-settings-sync-recovery` 截图/对齐门禁锚点入库。
- **设置数据正确性**：激活同步配置回填连接字段（endpoint/bucket/region/username/base_path/interval/timeout，空 base_path 默认 orbit）；同步保存/解锁/主密码修改/备份预览/恢复/节假日开关等异步回调补 `cx.notify()`；备份导出保留 `local_error`/`cloud_uploaded`/`cloud_error` 并如实提示；CSV 任务终态/失败清 `csv_job` 并关闭失败预览；模板保存/删除 emit `DataChanged` 同步主壳；主密码 service 下限对齐 4 位；通知历史补 `digest` 标签并取 100 条；恢复成功清 `pending_restore`；修改同步密码、本地/云端未引用附件清理、孤儿分桶回收统一 5 秒确认冷静期。
- **待办口径**：详情 `spawn_write` 成功后重拉详情并通知主壳；日历按开始日期口径拖拽写 `start_date`（新增 `reschedule_start_date` 纯函数，无值落零时/保留原时分）；矩阵行左键点击走 `select_task` 打开详情；非手排排序已完成（含 `status=done`）整段沉尾；近 7 天边界修为 `+7 天` 本地零点；计划内四桶按 due/position/created_at 排序；工具栏只勾「已完成」豁免 `hide_done` 且状态筛选兼容完成标记；新建抽屉脏判定纳入子任务/提醒。
- **热路径性能**：表格刷新键纳入 `(overdue_gen, today_zero)`；`release_task_view_caches` 在行 patch/全量 reload 释放 8 类任务 Rc 缓存；`smooth_scroll::GLIDES` 设 64 槽上界并在菜单/选择关闭时取消种子键；统计切年立即清旧数据/布局缓存；项目编辑浮层改 O(P) 索引 + `Rc` 菜单项；`NAV_ROW_BOUNDS` 512 槽上界。
- **验证**：fmt/check/clippy 0；`pure_logic` **146 passed ×2**（新增 5 条边界用例）、`workflow` 3 ×2、`ui_behavior` 5 ×2；`PARITY_REPORT_OK（12/12）`、`GPUI_PARITY_OK`、`UI_ENTRY_PARITY_OK`、`CROSS_SHELL_GEOMETRY_OK`、`audit-unbounded` 0、`GPUI_GATE_OK`、`oss-parity` 通过、`VERSION_SYNC_OK: 0.1.4`；release exe 62,633,472 B，几何 ×2，20k 探针 3 轮启动中位 543ms/首帧 569ms/WS 106.8MB/空闲 CPU 中位 0.062s；模态截屏与 Esc 实测通过（详见 `docs/29`）。

### GPUI 第 38 轮：交互与数据一致性缺陷审计修复（2026-12-17）

- **命令面板**：打开聚焦真实输入框（原聚焦面板根导致按键进不了 InputState）；打开期间注册 App 级按键拦截器接管 ↑↓/Enter/Esc，关闭/执行/打开任务时释放订阅。
- **弹层与焦点**：CSV 导入/同步恢复卡片补按下与点击 `stop_propagation`（点正文不再被遮罩关窗）；分诊/项目回顾打开即聚焦并加 `focus_trap`/Esc，根层 Esc 链覆盖分诊/回顾/设置浮层（`SettingsPage::dismiss_overlay`，忙碌态不关）；规划今天卡片可纵向滚动。
- **快速添加**：创建成功后标签挂载/提醒创建改为容错且必清空输入（防失败重试重复建任务）；尾部补显式「添加」主钮、焦点 Esc 重置、提醒菜单前置相对截止档、NLP 标签逐项独立 chip 与关闭键。
- **提醒**：贪睡锚点改 `max(remind_at, now) + minutes`（新增 `logic::snooze_remind_at` 纯函数与边界用例），站内/系统通知两条路径统一；删除旧行失败不阻断新建。
- **列表与性能**：Logbook 日头虚拟行高对齐 34（`LOGBOOK_DAY_HEIGHT`）；矩阵四象限总高入缓存；日历右栏任务行高 44 与 `CalendarTaskRow` 一致、总高入缓存、选中日无行不再每帧全扫；列表行时长徽标走 `format_minutes_short`（90m→1h30m）、Space 与 Enter 同为打开详情。
- **状态与筛选**：多选集合随可见任务变化裁剪，新增 `selection_anchor` 使 Shift 点击替换为锚点区间；工具栏状态/优先级/标签筛选仅快捷视图生效；详情栏开合进度分母改视口钳制目标宽度（窄窗不再永久半透明/偏移）。
- **行为口径**：容量偏紧阈值 85%→80%（补 159/200、160/200 边界断言）；逾期一键顺延逐条容错并只对成功条目挂撤销、失败提示「N 条中 M 条失败」；新建抽屉持续提醒支持 1/5/10/15/30/60 分钟间隔档。
- **验证**：check/clippy/fmt 0；`pure_logic` **141 passed**（新增贪睡锚点/容量边界/星期工具）、`workflow` 3、`ui_behavior` 5；parity/gpui-parity/ui-entry/cross-shell/audit-unbounded/gpui-gate/oss-parity/bump:check 全绿；日历五档与列表/新建/详情/日志截图目检无回归（详见 `docs/28`）。

### GPUI 第 38 轮：日历五档 1:1 对齐与交互性能收口（2026-12-17）

- **工具栏与口径**：日历外层工具栏对齐 Tauri（48 高标题 + 开始/截止二档 32 高分段 + 月/周/时间/年/议程五档图标切换 + 时间轴内嵌日/三日/周/两周跨度 + 议程/时间的今天与节假日按钮）；`CalendarDateField` 补开始/截止短标签与开始日期/截止日期全称；`calendar_go_today(keep_mode)` 按 Tauri 语义保留周/时间档。
- **月/周视图**：卡头改「大号月份或周范围标题 + 相对日副标 + 上下翻页 + 回到今天（LocateFixed）+ 更新节假日（RefreshCw）」四图标动作（带 tooltip）；月历 6 行等分填满高度、休/班/工作日/今天/周末与选中描边对齐 Tauri；日格内改优先级色圆点行（≤4 枚 + N）；周头窄宽标题截断不挤掉动作钮。
- **右栏与任务行**：月/周/年分栏改 50:50（间距 12）；头部标题/`N 条` 胶囊/「点击日期定位」对齐；日头实现选中左主色竖条 + 日期/星期/相对日/今天描边徽标/N 条；议程日头带休/班语义徽标与分隔线；空态按档位给「本月/本周/本年没有带{截止日期|开始日期}的任务」+ 引导；任务行抽 `calendar_task_row` 对齐 `CalendarTaskRow`（44 高、优先级竖条、标签 ≤2 +N、项目分隔点、提醒/描述/逾期 tooltip、行尾 HH:mm 或逾期红标）。
- **年/议程/时间轴**：年视图重写为 `YearOverviewPanel`（大年份点击回月 + 干支生肖 + 春节/初一图例 + 上下年钳制 1901–2100；12 迷你月 3×4 等分、今天 85% 高度主色方块、周末蓝字、农历初一月标志）；议程首挂/换月自动定位今天或最近未来日并带休班徽标；时间轴跨度栏收口到工具栏，删卡内重复行。
- **上游与验证**：稀疏索引核对 `gpui-kit 1.0.0` / `gpui 0.3.0` 为当日最新可达版本，本仓精确锁版与 `docs/20` 一致；`pure_logic` **141 passed ×2**（新增 `weekday_cn` 单测）、`workflow` 3 ×2、`ui_behavior` 5 ×2；check/clippy/fmt 0；`PARITY_REPORT_OK（12/12）`、`GPUI_PARITY_OK`、`UI_ENTRY_PARITY_OK`、`GPUI_GATE_OK（12 项）`、`audit-unbounded` 0、`oss-parity` 通过、`VERSION_SYNC_OK: 0.1.4`；release exe 62,584,320 B，几何 ×2、20k 探针 3 轮启动中位 669ms（热缓存 578ms）/首帧中位 684ms（热缓存 587ms）/WS 118.6–119.5MB/稳态空闲 CPU 中位 0.078s(5s)，五档日历截图目检修复周头裁切（详见 `docs/27`）。
### CMP 第二十三轮：设置子页逐屏 1:1、弹层层栈与调试测试数据页（2026-12-17）

- **设置原语**：`OrbitSettingsTitle` 支持 subtitle/trailing；新增 `OrbitDropdownPreferenceRow`（行内当前值 + 上下双箭头 + 摘要，点击经 Miuix `OverlayBottomSheet` 选择）、`OrbitColorSwatches`（36dp 色点/48 热区/2px 选中描边）；`OrbitTextButton` 支持 enabled/color、`OrbitTonalButton` 支持 danger、`OrbitConfirmSheet` 支持 `holdSeconds` 倒计时确认钮（「确认（3s）」禁用态）。
- **设置子页 1:1**：外观改四行下拉偏好（主题模式/字号/字重/强调色，10 色板 + 当前色补项 + 「自定义…」取色弹层 HEX 双向同步）；标签管理改分组卡 + 行内色点改色/编辑/删除 + 底部新建；任务模板改卡片点击编辑 + 不预填下拉（`TaskTemplate.priority` 可空）；通知历史改「提醒设置 / 历史记录」两组 + 类型下拉偏好 + 标题尾随清空；新增节假日数据缓存独立页（概览/按年/范围补写/单年更新，修复「更新今年与明年」只更一年）；诊断/存储清理/同步冲突/云同步配置/关于/更新日志（分类徽标）/开源组件（来源/排序下拉）/许可版式对齐 Flutter。
- **弹层层栈（P0 修复）**：`OrbitOverlayState` 单槽改层栈（`show` 压层 / `dismiss` 弹顶层 / `clear`）；快速添加面板上弹日期/提醒/优先级/标签/项目/模板/图片选择器不再销毁草稿，收层后焦点回输入框；确认弹层与选择器改为先收本层再回调；任务/批量菜单/规划今天/周回顾/筛选器编辑先收菜单再开选择器；完整表单补传 `status`；日历周档/时间轴翻页修复（49 天跳转 / 误走 `shiftMonth`）。
- **调试测试数据页（仅 debug）**：`isDebugBuild` 四端 expect/actual 门禁；三档 300/1200/5,000、两步确认 + 3 秒冷静期、`dev-seed-` 前缀幂等生成/清理（`devSeedDemoData/devSeedClear`）、生成/清理结果统计。
- **回归与产物**：新增 `DevSeedAndHolidayTest` 3 例 + `SettingsSubpagesParityTest` 6 例；`desktopTest` **236/236 ×2**（0 fail / 0 skip）；Debug APK **17,752,182 B** / Release **3,635,603 B**；`:desktopApp:createDistributable` 成功；`parity-check`（新增第二十三轮 11 条断言）/`style-check`/`ktlint`（基线随新源集重建）/`release-log`/`release-readiness`/`parity-report` 全 0；`PARITY.md`/`README.md`/`PLAN-2026-12-17-round23.md` 与对标报告回写。

### Rune 第 41 轮：上游追新 6a1c02300 与内容区图标一次性动效（2026-12-17）

- **上游追新**：Rune / Rune Kit 由 `2f4529ff` 追到上游最新 dev `6a1c02300`（+376 提交，含 `rune-el` 抽取、层钩子 `register_layer_isolation` 降级、排序统一 `rune_core::sort`、popup native_shadow / 透明 shadow_insets、锚点 fit 修正）；`Cargo.lock` 41 个 rune git 源更新；零 API 适配改动。
- **内容区图标一次性 hover 动效**：提取共用 `widgets::icon_hover_play`（hover 播一次、播完自动停、零常驻续帧）；`icon_button` / `icon_button_small` 升为 State 版并按 `icon_pose` 写姿态矩阵；接入侧栏 rail 7 钮、详情标题 4 钮与日期选择/子任务菜单、日历翻页/节假日刷新、时间步进、表格/列表/四象限行内我的一天·收藏、行内删除/编辑、toast/预览/批量标签关闭；补全 `toolbar_icon_button` 三处 `pose=None`、页面视图段 5 图标按钮与 `window-pin` 触发回调；`Motion::of` 补 `rail-*` / `detail-*` / `cal-*` / `picker-*` 与动态键族映射。
- **验证**：`cargo test --lib` **165 passed ×2**（新增 `content_icon_buttons_play_hover_motion_once`）、fmt/clippy --all-targets 0、七门禁 0；正式 release 重建与 20k/50k 性能复采留待下一批（登记 `docs/19 §52.3`）。

### Rune 第 40 轮：节假日账本文案修正、导航图标动效通用化与 50k 性能复采（2026-12-17）

- **节假日文案修正**：新增 `logic::holiday_status_text`（对齐 Tauri `holiday-meta.ts`）——`last_update_ms<=0` 显示「尚未成功更新过」（修复 0 被格式化为 `1970-01-01 08:00`），失败次数 >0 附「连续失败 N 次」；`SettingsData` 补 `holiday_failure_count`，设置「日历」上次更新与日历页节假日刷新 tooltip 共用。
- **导航图标一次性动效**：新增 State 版 `nav_row_motion` / `nav_row_motion_ex`（Argus `icon_motion` 同表；hover 播一次、播完自动停、静止回落 `group_scale`）；侧栏 8 快捷视图、回顾、页脚四入口与设置分区轨 13 项接入；设置当前分区不触发（`section_rail` 同口径）；`Motion::of` 补对应控件名映射。
- **20k/50k 性能复采**：正式无 tooling release 20k ×2（启动 84/66ms、WS 129.4/128.0MB、private 128.3/127.7MB、idle 0.0×2）与 50k 行复制夹具 ×3（暖启 64/85ms、WS 161.0–161.7MB、private 160.7–161.4MB、idle 0.0×3；新库首启 2714ms 为杀软冷扫离群）；`perf-metrics/baselines.json#rune` 同步，`RUNE_GATE_OK（14 项）`。
- **回归与产物**：`cargo test --lib` **164 passed ×2**、fmt / clippy --all-targets 0、七门禁 0；release 重建 **72,974,336 B**（sha256 前 16 `23a04f56f5c1e51e`）、NSIS **19,536,399 B**；截图 `r40-*` 全视图/设置分区目检（详见 `docs/19 §51`）。

### Rune 第 39 轮：上游追新 2f4529ff、设置折叠补全与到屏探针（2026-12-17）

- **上游追新**：Rune / Rune Kit 由 `ae4d6ab` 追到最新 dev `2f4529ff`（+705 提交；该 rev 退役 wgpu/winit/parley 等 vendor fork，改为自研 DirectX 12 + DirectComposition + 原生 Win32 窗口后端）；`Cargo.toml` 只保留两处 git rev 与 `cc` 补丁，`Cargo.lock` 同步 39 个 rune git 源（479 包），零 API 漂移。
- **透明窗栈预留**：新增 `build.rs` 对 Windows bins/examples 传 `/STACK:8388608`——2f4529ff 透明窗（Mica/DirectComposition）完整应用启动栈深实测超 1 MiB，默认 PE 1 MiB 栈在首帧前 `STATUS_STACK_OVERFLOW`（不透明窗不受影响），8 MiB 下真实窗口稳定。
- **设置条件折叠补齐**：`fold_block` key 泛化；云端备份区、恢复确认（`pending_restore_last` 缓存上一份预览，清空后仍播 200ms 折叠收场）、冲突清空确认、安全加密/明文条件组全部接入折叠动效；新增 2 条无头用例。
- **输入到呈现探针**：新增 `scripts/present_probe.py`（`RUNE_PERF=1` 本地 OTLP collector + `--window-script` 真实窗口回放，采集 `rune.input_to_present_ms`）；demo 13 样本 p50 25.27/p95 30.51ms，20k 两跑 p50 24.49/16.18、p95 31.98/28.23ms。
- **性能复采与基线**：20k `perf_interact` ×2（update p95：idle 0.154、tapBoard 8.038、tapList 9.063、scroll 5.830、openTask 6.317ms）与 `perf_probe.py` ×2（启动 87/60ms、WS 134.0/128.9MB、private 132.9/127.8MB、idle 0.0×2）；`perf-metrics/baselines.json#rune` 对应字段与交互段更新。
- **交付产物**：正式（无 tooling）release `orbit-rune.exe` **72,959,488 B**（sha256 前 16 `f3733cbe9a937353`），NSIS `Orbit-Rune_0.1.4_x64-setup.exe` **19,531,083 B**；截图 `r39-list/board/detail/settings-data/settings-security.png` 目检通过；`cargo test --lib` **163 passed ×2**、五门禁 0。

### CMP 第二十二轮：纯 Miuix 技术栈收敛、设置数据操作 1:1 与发版治理（2026-12-17）

- **依赖收敛（去 SaltUI）**：按「100% Compose Multiplatform + Miuix UI、禁止其他 UI 组件库」约束移除 SaltUI 3.1.0、`OrbitSaltTheme` 主题桥与全部 `com.moriafly.*` 引用；接入 Miuix 官方稳定模块 `miuix-blur 0.9.4`（ADR 0018）；`parity-check` / `release-readiness` 把 SaltUI 列为禁用依赖。
- **Miuix 原生玻璃与开关**：底栏/FAB/35 处页头改用 `LayerBackdrop` + `Modifier.layerBackdrop` + `Modifier.textureBlur`（20dp 高斯 + 表面混合，采样源与消费方保持兄弟节点）；`OrbitSwitch` 改 Miuix `Switch`（Orbit token 派生，11 处调用点零改动）；Android 用 `tools:overrideLibrary` 保留 minSdk 26，API<33 自动跳过模糊并回退实色面（`OrbitGlassTest` 像素采样 SD>8 通过）。
- **设置主页数据操作 1:1**：新增内联「数据导出（明文）」（JSON/CSV/ICS + 明文风险确认弹层 + 排除已删除开关）、「数据库维护」（`OrbitRepository.maintainStorage()` 裁剪通知历史 500/同步历史 20/冲突留档 500 并规范重写快照，不改任务与同步状态，卡内显示量化结果）、「导入文件（迁移）」（Orbit/Todoist/TickTick/ICS 四档 + 后台解析预览 + 复用 `CsvImportPreviewSheet`）。
- **发版治理**：新增 `release-readiness.mjs`（版本同源/签名四件/apksigner/三端产物/发布 job/灰度回滚文档/纯 Miuix 依赖，自带 `--self-test` 负向自检）与 `parity-report.mjs`（汇总 7 项静态门禁 + PARITY 差距生成报告并上传 CI artifact），接入 `mobile-cmp.yml` 与 `mobile-cmp-release.yml`；输出 `docs/对齐报告-CMP-2026-12-17.md`。
- **回归与产物**：`desktopTest` **227/227 ×2**（0 fail/0 skip，新增 `MaintenanceTest` 3 例 + `SettingsDataCardsTest` 1 例）；Debug APK **18,384,209 B** / Release **3,602,835 B**；desktop app **126MB** / MSI **67,689,162 B**；Android Debug 冷启动 3 次 COLD 2.996–3.783s 全成功；`parity/style/ktlint/release-log/release-readiness/parity-report` 全 0；修复日期写死导致的种子测试假红。

### Rune 第 38 轮：写路径局部快照收口与设置折叠动效（2026-12-16）

- **重复任务完成/批量/撤销局部 patch（R35）**：新增 `Snapshot::patch_and_upsert_details` / `patch_and_remove_details`、`Msg::TaskCompleted` / `BatchCompleted`（携带完成/下一期详情包）/ `CompletionUndone` 与 `spawn_task_complete` / `spawn_batch_complete` / `spawn_completion_undo` / `spawn_tasks_create`；列表勾选、详情状态循环、看板跨列完成、批量完成、完成态新建重复任务、字段撤销全部局部收敛，删除 `spawn_write` 整量通道。
- **子任务转出/设置实体域/项目删除撤销局部 patch（R36）**：新增 `MetaPatch` / `load_meta_patch` / `apply_meta_patch`，标签/筛选器/模板编辑器写后只重载实体域；`promote_subtask` 返回新任务 id 走父任务详情 + 新任务详情批量 upsert；项目删除撤销改项目域 patch；删除 `spawn_detail_write_full` / `Msg::DetailAndSnapshot` / `DetailOnly` 旧通道。
- **设置条件块折叠动效（R37）**：新增 `ui/fold.rs` 折叠原语，逐项对齐 Argus `folding` 参数（300ms 展开 / 200ms 折叠 / 24ms 阶梯上限 120ms / 8px 滑入 + 淡入、`on_layout_tx` 实测高度、`tick_folds` 续帧、收敛零开销）；同步恢复/升级确认/重加密确认/模板编辑器四处条件块接入。
- **上游追新评估**：当日上游 HEAD `b7b1a11b` 源包抓取两次失败（直连 codeload 900s 仅 39.6MB/106MB、gh-proxy 47MB 截断），保留已验证 `ae4d6ab` pin 并登记追新流程（`docs/19 §49.1`）。
- **验证**：`cargo check --all-targets --offline` 0；`cargo clippy --all-targets --offline -- -D warnings` 0；`fmt --check` 0；`cargo test --lib --offline -- --test-threads=1` **161 passed ×2**；`RUNE_PARITY_OK`、`RUNE_GATE_OK（14 项）`、`CROSS_SHELL_GEOMETRY_OK（10 项）`、`UI_ENTRY_PARITY_OK`、`audit-unbounded` 0、`VERSION_SYNC_OK: 0.1.4`。

### NSH 第 14 轮：系统集成、设置页 1:1 与详情/维护收口（2026-12-16）

- **系统集成**：`nsh.json` 启用 `singleInstance`，`Application.on("secondInstance"/"reopen")` 唤起主窗；`GlobalShortcut` 注册 `Alt+Shift+O` 唤起并打开快速添加；设置页新增「通用」分区（开机自启走 `Application.launchAtLogin`/`setLaunchAtLogin` 写系统真值并回读，单实例/全局热键状态、托盘驻留说明）；关窗收进托盘、托盘「退出」显式退出。
- **详情能力**：子任务支持行内重命名与提升为独立任务；提醒支持自定义 `YYYY-MM-DD HH:mm` 添加、行内编辑改时刻/持续开关/间隔（删旧建新，间隔 1/5/10/15/30/60 分钟）、持续间隔文案；附件支持剪贴板图片粘贴（`Clipboard.readImage` → 内容寻址）与导出到 `<数据目录>/exports/`（新路由 `attachment.export`，`asset_api::export_task_attachment`）。
- **设置页 1:1**：左导航 184 + 内容区最大 720 + GPUI 13 分区（外观/数据/待办/日历/安全/同步/备份/快捷键/模板/冲突记录/通知/诊断/关于），保留全部既有管理/高级能力；新增快捷键速查分区与 `?` 帮助弹层、`Ctrl+F` 聚焦标题栏搜索、`Ctrl+N` 新建任务；关于页展示 core 同源更新日志。
- **界面与维护**：标题栏居中搜索（280–480，视口 34%）；状态栏对齐 GPUI（版本胶囊可进更新日志、任务/未完成/已完成/今日计数、主题与 SQLCipher/SQLite 徽标）；诊断分区补齐云端孤儿附件扫描/清理与孤儿分桶回收入口。
- **发版与更新链**：`nsh.json` 的 `updater` 使用 `latest-nsh.json` 并补齐 bootstrap `publicKey`（否则 `nsh package` 拒绝自定义更新源），打包/启动冒烟/性能采样脚本齐备；私钥不入库，配置 `NSH_UPDATER_SECRET` 后签发可校验清单（详见 docs/08 §3.4 与 docs/21 §14.4）。
- **门禁与证据**：`nsh-parity` 白名单收缩（`export_task_attachment` 落地移除）并新增单实例声明、updater 公钥、零 miuix 依赖、性能探针与第 14 轮登记检查；新增 `scripts/perf-probe.mjs` 采样打包版启动耗时/内存/CPU；`docs/08` 更新 NSH 更新通道现状。

### Rune R34：详情新建标签与非重复完成局部 patch（2026-12-16）

- **详情新建标签**：新增 `Msg::DetailPatchedWithLabels` / `spawn_detail_write_with_labels`，`create_and_attach_label` 写后同时重载详情包与标签表，不再整量 `load_snapshot`。
- **非重复完成**：`cycle_status` 仅对 `repeat_mode != 0` 的重复任务保留整量路径，非重复任务完成改走 `spawn_detail_write(service::complete)` 局部 patch。
- **验证**：`fmt` 0；`clippy --lib -- -D warnings` 0；`cargo test --lib -- --test-threads=1` **155 passed ×2**；`RUNE_PARITY_OK`。

### Rune R33：快速添加新建项目/标签局部 patch（2026-12-16）

- **快速添加实体新建不再整量重载**：新增 `load_labels` / `Snapshot::apply_labels` 与 `Msg::TaskCreatedWithMeta`、`spawn_task_create_with_meta`；`submit_quick_add` 中会新建项目或 `@标签` 的分支写后装载任务详情 + 项目域 patch + 标签表，局部收敛快照。
- **验证**：`fmt` 0；`clippy --lib -- -D warnings` 0；`cargo test --lib -- --test-threads=1` **155 passed ×2**；`RUNE_PARITY_OK`。

### 文档：三壳 1–10 整数评分表与官方文档依据补全（2026-12-16）

- `docs/22 §13` 新增终版量化评分：UI 表现力 6 项 / 功能覆盖 7 项 / 运行时性能 6 项共 19 个细分项，逐项整数分与 §1.2 阈值锚点一一对应；按严格阈值重算 GPUI 性能均分 9.17、加权总分 8.77（Tauri 6.50/8.43，Rune 8.67/8.21）。
- 补充 Tauri 2 / GPUI 0.3.0 / Rune 官方文档特性与本仓实测交叉印证、分维度对齐/超越/差距结论、最优适用场景，以及 Rune R31–R32 优化执行状态。

### Rune R32：项目域与回收站彻底删除局部 patch（2026-12-16）

- **项目域局部 patch**：新增 `ProjectPatch` / `Snapshot::apply_project_patch` / `load_project_patch` 与 `Msg::ProjectsPatched`；项目新建/编辑/删除、归档、项目拖拽、回顾标记/暂缓/周期档循环写后只重载项目列表/归档/待回顾并重建索引，不再整量 `load_snapshot`。
- **彻底删除不再重拉**：新增 `Msg::WriteFinished` / `spawn_quiet_write`，回收站单条/清空/撤销窗到期物理删除只释放忙态并保留自写事件覆盖窗。
- **验证**：`fmt` 0；`clippy --lib -- -D warnings` 0；`cargo test --lib -- --test-threads=1` **155 passed ×2**（新增项目域局部 patch 等价性用例）；`RUNE_PARITY_OK`。

### Rune R31：批量/拖拽/周回顾/排程写局部 patch（2026-12-16）

- **批量单任务局部 patch**：新增 `Snapshot::patch_tasks_from_details`、`Msg::TasksPatched`、`State::spawn_tasks_patch`；批量未完成/收藏/改期/优先级/项目/我的一天/标签及对应撤销、逾期顺延、周回顾批量顺延、规划今天应用排程写后只重载相关任务详情包并统一重算计数，不再整量 `load_snapshot`。
- **单任务写接入**：周回顾单条顺延/唤醒、列表拖拽、看板列内排序、看板跨列（项目/优先级/截止/标签/非重复完成与状态）改走 `spawn_task_patch`；复制任务改走 `spawn_task_create`。
- **验证**：`fmt` 0；`clippy --lib -- -D warnings` 0；`cargo test --lib -- --test-threads=1` **154 passed ×2**（新增批量局部 patch 与整量快照逐字段等价用例）；`RUNE_PARITY_OK`。

### GPUI 第 37 轮：主路径工作流回归与 P2 性能长尾（2026-12-16）

- **主路径工作流回归**：新增 `apps/desktop-gpui/tests/workflow.rs`，真实临时库驱动 `service.rs` + `load_snapshot` 覆盖三条主路径——任务创建/完成/取消完成/删除/恢复/彻底删除、同步配置保存/读取/空凭据沿用、全量备份导出→改动库→导入恢复；CI Windows/Unix 双平台增加 workflow 步骤与失败日志上传，`parity-report` 增设 workflow 锚点（11→12 项）。
- **性能长尾三处**：周回顾三组桶改 `Rc` 共享，处置时就地 `make_mut` + `retain` 摘除并 O(1) 计剩余（新增 `logic::remove_review_task_ids` 纯逻辑用例）；详情「+ 标签」与「添加提醒」菜单改 `menu_button_lazy` 点击时构建；保存筛选条件解析缓存改 `Rc<SavedFilterConditions>`，侧栏/rail 逐行克隆不再深拷贝。
- **验证**：`check`/`clippy`/`fmt` 0；`workflow` **3 passed ×2**；`pure_logic` **139 passed**（新增周回顾就地摘除 1 条）；`ui_behavior` 5 passed；`parity-report` 12/12。

### GPUI 第 36 轮：滚动条 Argus 几何补齐与设置项级搜索（2026-12-16）

- **滚动条原语补齐 Argus 能力**：`ui/scrollbar.rs` 移植 `frame_edge` 贴框轨道、`track_margin` 轨道内缩、`view` 跨视图重绘构造器与 RTL 镜像几何（纵向条贴左、横向拇指倒排）；抽出 `scrollbar_track` / `scrollbar_thumb` 纯函数并保留既有 `content`/`rail_below`/`glide_key` 扩展；官方 gpui 0.3.0 无全局布局方向接口，RTL 开关默认 false 并在代码注释登记等待上游。
- **设置页对齐 Argus `section_search`**：`ui/settings.rs` 新增 13 分区设置目录 `SETTINGS_CATALOG` 与 `fold_search` / `parse_query` / `search_settings` 纯函数（大小写折叠、土耳其 İ/ı、多 token 跨分区、去空白紧凑匹配）；搜索框输入即跨分区过滤并展示按分区分组的结果页，点选切分区、清空搜索、滚动回顶并让目标行 1.8s 从左缘 3px 强调色条 + 12% 强调底缓出；`Esc` 经 App 级拦截器清空搜索，左侧导航不再因搜索被隐藏。
- **验证**：`check`/`clippy`/`fmt` 0；`pure_logic` **138 passed ×2**（新增滚动条几何 2 条 + 设置搜索/目录/高亮衰减 4 条）；`ui_behavior` 5 passed；debug/release exe 几何门禁均 `1280×832 / 48 / 32 / 31 / 184 / 348 / 30 / 30 / 34`；截图 65-settings-search / 66-settings-located 目检通过；release `orbit-gpui.exe` 62,334,976 B + NSIS 安装包 14,486,680 B（`INSTALLER_OK`）；`parity-report` 11/11（新增 Argus 原语锚点校验）、`gpui-parity` / `ui-entry-parity` / `cross-shell-geometry` / `audit-unbounded` / `gpui-gate` / `oss-parity` / `typecheck` / 发版守护 15 passed 全绿。

### Rune R30：平台钥匙串自检工具（2026-12-16）

- 新增 `examples/verify_keyring.rs`：独立测试条目走写入→读取→删除→确认已删，输出 `KEYRING_OK`；不触碰应用真实同步密码缓存。
- Windows 本机实跑 `KEYRING_OK`；macOS Keychain / Linux Secret Service 由目标宿主执行同命令验收。

### Rune R29：快速添加局部快照 patch（2026-12-16）

- **局部快速添加**：项目已存在且 `@标签` 全部已存在时改走 `spawn_task_create`，新任务只插快照，不再整量 `load_snapshot`。
- **回落边界**：输入会新建项目或标签（全局实体变化）时仍走 `spawn_write` 整量 reload；保持既有 `ensure_label` 与提醒写入语义。
- **验证**：`cargo test --lib` 153 passed；fmt/clippy 0；`RUNE_PARITY_OK`。

### Rune R28：批量删除/撤销恢复局部 patch（2026-12-16）

- **批量删除**：`batch_delete` 改走 `spawn_task_remove`，写后统一摘行清投影，不再整量 `load_snapshot`。
- **批量撤销恢复**：`BatchUndo::Delete` 改走 `spawn_tasks_restore` + `apply_details_upsert`，写后逐个装载详情并校验后批量 upsert。
- **验证**：remove/restore 用例扩展两条任务批量路径（153 passed）；`RUNE_PARITY_OK`；fmt/clippy 0。

### Rune R27：删除/恢复局部快照 patch（2026-12-16）

- **删除摘行**：新增 `Snapshot::remove_tasks` / `spawn_task_remove` / `Msg::TasksRemoved`；单条删除与分诊删除写成功后只摘行并清理该任务投影，不再 `load_snapshot`。
- **恢复 upsert**：回收站恢复与撤销删除走 `spawn_task_restore`，写后只重载任务详情并复用 R26 `upsert_from_detail` 插回快照。
- **边界**：批量删除/批量撤销、彻底删除、项目/排程/周回顾/快速添加仍整量 reload；补删除/恢复与整量快照逐字段等价用例（153 passed）。

### Rune R26：新建任务局部快照 patch（2026-12-16）

- **新建不再整量快照**：新增 `Snapshot::upsert_from_detail` 与 `spawn_task_create`；普通新建（含完成态非重复任务）写成功只重载新任务详情并插入快照，不再 `load_snapshot` 全量重查。
- **并发与回落**：沿用写序号，非最后一次写返回 `ReloadNeeded`；详情缺失/任务 id 不匹配回落整量 reload。完成态重复任务仍整量 reload（会派生下一期任务行）。
- **验证**：Rune `cargo test --lib` 152 passed（新增 upsert 与整量快照逐字段等价用例）；`RUNE_PARITY_OK`；fmt 0。

### CMP 第二十一轮：Rust FFI 探针 orbit-cmp-ffi 与构建矩阵（2026-12-16）

- **FFI 选型（ADR 0017）**：新增 `crates/orbit-cmp-ffi`（lib `orbit_cmp_ffi`，C 符号前缀
  `orbit_cmp_ffi_`，命名对齐 `orbit-flutter`；不叫 `orbit-cmp`/`orbit-cmpffi`）；采用
  **JSON-over-JNI + C ABI**：Android 与桌面 JVM 共用 JNI 符号
  `Java_cn_wait_orbit_cmp_core_ffi_OrbitCoreNativeJni_nativeCall`，iOS 走 staticlib
  `orbit_cmp_ffi_call/free` 供 cinterop；不采用 FRB（Dart 专属）与 UniFFI（KMP 不统一）。
- **Rust 探针**：`dispatch(op, payload)` 实现 `ping` / `init`（明文库初始化）/
  `create_task` / `get_task` / `list_tasks`（全部委托 `orbit-core::api::business_api`）；
  Rust 单测 3 例；桌面/Android 共用。
- **Kotlin 端口**：commonMain `OrbitCoreNative`（expect）+ `OrbitCoreProbe`；
  androidMain/desktopMain JNI actual（`ORBIT_CMP_FFI_LIB` 覆盖绝对路径）；iosMain 探针
  占位；desktopTest `OrbitCoreFfiProbeTest`（无原生库时跳过）。
- **构建脚本**：`apps/mobile-cmp/scripts/build-ffi.mjs`（NDK clang 交叉 + 桌面宿主构建，
  产物落 build/ffi，不入库）；Android x86_64 `.so` **24,361,696 B**（ELF Android 26/NDK r29）
  与 Windows DLL **11,262,976 B**（首编 22m49s，含 vendored OpenSSL）均含 JNI/C 符号；
  Rust 单测 **3/3**，Kotlin `OrbitCoreFfiProbeTest` 挂 `ORBIT_CMP_FFI_LIB` 实跑通过（1.24s）。
- **验证**：`desktopTest **223/223 ×2**`（新增探针单测；0 skip/0 fail）；Debug **25,839,601 B** /
  Release **3,979,266 B**；六门禁 0（`VERSION_SYNC_OK` / `VERSION_MONOTONIC_OK` / `PARITY_OK` /
  style / `RELEASE_LOG_OK` / `KTLINT_OK`）。

### CMP 第二十轮：页头实时玻璃采样与 iOS 平台能力（2026-12-16）

- **页头实时玻璃**：`OrbitPageHeader` 支持 `modifier/glass`，由 `LocalOrbitGlassSource`
  驱动 SaltUI `Modifier.glass(GlassEffect.Blur)`（72% 底色 + 主题渐变）；新增
  `OrbitGlassHeaderPage`（滚动内容进独立 GlassSource、页头作为源外后置兄弟节点，
  避免 Haze 自采样抹掉页头）；35 处页头全部迁移，主滚动页内容顶部留白 +56/+58，
  列表内容滚过页头下方实时模糊；Today 本地源 + TodayStrip overlay。
- **iOS 平台实现**：`IosFileIO`（UIDocumentPicker 导入/导出）、`ReminderPlatform.ios`
  （UNUserNotificationCenter 单次/持续/重排取消）、`DigestPlatform.ios`（每日
  UNCalendarNotificationTrigger）、`BackupStore.ios`（Application Support/backups
  原子写列表读删）、`BiometricVault.ios`（LAContext + Keychain ThisDeviceOnly）、
  `WidgetPlatform.ios`（App Group 共享 UserDefaults 快照/勾选队列）；
  iOSApp.swift 前台通知 delegate、Info.plist 用途说明、`iosApp/OrbitWidget` WidgetKit
  扩展源码与 entitlements、README 更新、CI 壳文件断言。
- **验证**：6 个 iosMain 实现经 `kotlinc-native -target ios_simulator_arm64 -produce library`
  类型检查通过；`desktopTest **222/222 ×2**`；Debug **25,839,601 B** / Release
  **3,979,266 B**；六门禁 0（ktlint 基线重建后 `KTLINT_OK`）；模拟器
  `android-r20-header-glass.png` 目检。
- **仍存边界**：Rust/FRB 桥为架构级替换，未接入（ADR 0014）；iOS 完整 framework 链接
  与 Xcode 工程/Widget target 需 macOS 验证。

### CMP 第十八/十九轮：列表矩阵、搜索/空态/快速添加、设置主页与 ktlint（2026-12-16）

- **列表矩阵视图档**：`TaskViewMode.MATRIX`；抽出共用 `EisenhowerMatrixBoard`，四象限页与
  任务列表筛选上下文共用；列表 ⋮ 菜单与项目默认视图自动四档。
- **搜索页对齐**：无副标页头、自动聚焦与清除钮、300ms 防抖、占位/空态/无结果文案对齐；
  三路结果行 16 页边 + 22 图标 + 项目色名 + `dueShort` 截止短标（逾期红/主题蓝）+ 评论图标。
- **空态原语**：`OrbitEmptyState` 改 56dp 图标（iconText 50%）+ 12 间距 + 14sp 居中文案 +
  可选动作钮，对齐 Flutter `EmptyState`。
- **快速添加面板**：`OrbitSheet` 支持无标题与自定义内边距；面板去掉标题/副标/预览胶囊，
  改输入框 + 42dp 工具栏（已选展开胶囊）+ 固定更多 + 40 发送，对齐 Flutter。
- **设置主页对齐**：新增 `OrbitSettingsTitle/Card/Row/SwitchRow/Divider/Desc/Note/Actions`
  版式原语；按 Flutter 顺序重写同步（引擎摘要/立即同步/冲突角标）、回收站、每日摘要、
  持续提醒、安全（lock 图标/加密态/主密码/指纹开关）、组织、日历与节假日、数据安全、
  桌面小组件、关于；新增 lock/lock-open 图标。
- **ktlint 门禁**：`scripts/ktlint-check.mjs`（按需下载 ktlint-cli 1.6.0、基线零新增）+
  `scripts/ktlint-baseline.xml`（182 文件）；CI 两工作流接入；本机 `KTLINT_OK`。
- **验证**：`desktopTest **222/222 ×2**`（0 skip/0 fail）；Debug **25,835,458 B** /
  Release **3,979,266 B**；六门禁 0（含 ktlint）；模拟器截图
  `android-r19-settings.png`/`android-r19-settings-bottom.png`/`android-r19-quickadd.png` 目检。

### CMP 第十七轮：看板五档分组与表格六列 1:1（2026-12-16）

- **看板对齐 Flutter 现网**：`BoardGroupBy` 扩为五档（按项目/按状态/按优先级/按标签/按截止日期），
  状态三列与优先级 P5–P0 六列常驻（含空列）、截止五桶按优先级板着色、标签按最小有效
  label id 单归属 + 未贴标签列；列宽 264 / 页边 12；列头色点 8 + 13/600 标题 + 12 总数；
  卡片圆角 14 + 1px 描边（选中强调色）+ compact 勾选 + 14/1.3 两行标题 + 已收藏星标 +
  脚注（日历+截止短标 / 铃铛+HH:mm / 进度% / 标签色点≤4）+ 非项目分组项目名；
  空列「暂无任务」、每列 60 条窗口与溢出提示、多选态选集指示。
- **表格对齐 Flutter 现网**：六列（完成 / 标题含星标+我的一天 32dp 开关与进度 / 项目 /
  标签色点≤2 / 截止+铃铛 / 时长），表头 32、行高 56、水平 12、底部 divider、选中 10%
  强调底；未设值显示「—」；表头「标题」内 64dp 占位与行内双开关同宽，列与数据行对齐。
- **交互与持久化**：`AppSettings.taskViewMode`/`kanbanGroupBy` 持久化（默认 LIST/STATUS），
  列表页切换即落库；列表/看板/表格长按统一弹任务操作菜单（对齐 Flutter），批量选择仍走
  ⋮ 菜单；新增 `sunrise` lucide 图标（我的一天）。
- **验证**：`:composeApp:desktopTest` **221/221 ×2**（新增 `ViewModesParityTest` 1 例，
  连跑两遍 0 skipped/0 failures/0 errors）；Debug **26,444,952 B** / Release **3,962,882 B**；
  五门禁 0；模拟器截图 `android-r17-board.png`/`android-r17-board-due.png`/`android-r17-table.png` 目检。

### CMP 第十六轮：启动性能 P0、侧栏项目卡/未分组与四象限 1:1（2026-12-16）

- **启动性能 P0（修 ANR/超时）**：定位到 `OrbitGlassPanel` 默认 `GlassEffect.Regular`
  （SaltUI 折射玻璃 / HazeGlass）在软件 GPU 下首帧耗时 >15s，RenderThread 100% kernel
  致输入焦点等待 5s 触发 ANR；改 `GlassEffect.Blur`（Haze 模糊档，保留采样/描边/高光）
  后同模拟器冷启动 **4.33–9.41s + 1 次 timeout → 1.42–3.09s 全部成功**（最终构建 6 次
  COLD 1.69–3.09s 中位 2.57s；Flutter 参考包 2.31–4.59s）；`OrbitGlassTest` 采样回归仍通过。
- **启动门控异步化**：`OrbitApp` 的整库读取/解密反序列化/首启种子构建全部移到
  `Dispatchers.Default`（`BootState` Loading/Locked/Ready/Failed），Loading 期只绘底色，
  大库不阻塞首帧；加密解锁门沿用后台 PBKDF2；`UnlockGateTest` 用 `waitUntil` 适配。
- **侧栏对齐 Flutter 现网**：功能卡收敛为 4 行（搜索/筛选器/回顾/回收站），分诊入口迁至
  任务列表 ⋮ 菜单「分诊未分组」；「项目」段标题 + 分段卡（项目行 = 深度×14 缩进 +
  折叠箭头 30×48 + 彩色 folder 22 + 标题 16/500 + 待回顾琥珀点 + 计数徽标 + 拖拽把手；
  新建项目为卡末段）；把手拖拽垂直重排落 `sortOrder`（`reorderProjects`）；已归档段
  （folder + 15sp 次要 + 恢复）与未分组独立单段卡；新增 `gripVertical` 图标。
- **四象限 1:1**：改 2×2 常驻满视口（不整页滚动、格内 LazyColumn 自滚、每象限上限 60
  与溢出提示）；四格等分剩余高度、页头去副标/说明菜单；卡头 16dp 语义色圆底白罗马数字 +
  行动短语 13/600 着色 + 计数 12/600 + 1px 分隔线、空象限居中「没有任务」；行 = compact
  方角勾选 + 标题 13/500 单行 + 次行（截止短标蓝/红 + 铃铛 + 进度%）+ 星标 32 热区；
  点进详情/长按操作/勾选完成/星标收藏；`OrbitCheckbox` 增 `compact` 参数。
- **发版收口**：`docs/RELEASE.md` 补灰度放量门槛表（Internal → Alpha → 1%…100%）、
  回滚触发标准、三端回滚动作（Play Halt/Release 下架/`latest-cmp.json` 只升不降/数据备份/
  热修复流程）与完整发布检查单；CI `mobile-cmp.yml` 增 `version-monotonic` 门禁并修正
  JDK 25 步骤名称。
- **验证**：`desktopTest **220/220 ×2**`（新增 `SidebarParityTest` 2 例、`MatrixParityTest`
  2 例；0 skip / 0 failure）；`:androidApp:assembleDebug` **26,424,726 B** /
  `assembleRelease` **3,962,882 B**；五门禁 0（`VERSION_SYNC_OK 0.1.4 (10)` /
  `VERSION_MONOTONIC_OK 10` / `PARITY_OK` / style 通过 / `RELEASE_LOG_OK 0.1.4`）；
  Pixel_9_Pro_XL 模拟器最终构建 6 次 COLD 冷启动 **1.69–3.09s**（中位 2.57s，全部成功）、
  PSS 34.8MB；截图 `android-r16-sidebar.png`/`android-r16-matrix.png` 目检通过（矩阵
  50% 换行缺陷已修为截止文案让位省略）。

### CMP 第十五轮：Flutter 现网 UI 1:1 对齐（原语、卡片任务行与侧栏，2026-12-16）

- **参考包同机实拍**：在 Pixel_9_Pro_XL 模拟器构建运行 Flutter x86_64 release（38.1MB），
  截取今天/侧栏/四象限/快速添加等界面，与 CMP 逐屏对照后整改（`flutter-round15-*.png`）。
- **原语对齐**：`OrbitCheckbox` 改方角自绘（22dp、4dp 圆角、2dp 描边、优先级描边色、
  完成灰底白勾、48 热区、120ms 动画；详情标题 28dp）；主/次/文字按钮统一 Miuix Button
  48 高 / 14 圆角 / 16×12 内边距 / 17sp、次级去描边；非 OS4 页头改左右 16 留白
  （返回 48、标题起点 16/64）并叠加主题色 8%/10% 渐变层。
- **底栏选中胶囊**：自绘底栏内容左右 8、槽宽 (W-16)/N、选中胶囊两侧探 5/上下 3、
  亮 6% 黑/暗 12% 白、220ms 快速缓动与按压 0.6 透明（对齐 `MiuixGlassNavigationBar`）。
- **卡片列表**：新增 `OrbitCardEdge`/`OrbitCardSegment`（填充 + 1dp 描边 + 段间 divider，
  四角圆弧与 Flutter painter 同笔法）；`TaskRow` 重写为左列标题 16/500 单行 + Wrap
  （标签色点 ≤3/项目色名/重复/提醒/时长/进度/关联图标），右列截止短标签（今天/明天/昨天/
  M月d日 + HH:mm，主题蓝/逾期红/完成灰）+ 我的一天/收藏 32dp 开关；今天页拼成
  「逾期头行（警示+计数+顺延）→ 逾期行 → 今天分隔行 → 今天行」一张卡，任务列表按组切段。
- **侧栏对齐**：快捷视图九行拼卡（彩色线性图标 22 + 16/500 标题 + 灰底计数徽标 + 22 右箭头）、
  功能行同款（保留未分组/收件箱分诊入口）；OS4 页头左云图标、右深色设置图标；新增
  link/triangle-alert/cloud/calendar-range/calendar-x 五枚 lucide 图标；快捷视图「近7天」。
- **验证**：`:composeApp:desktopTest` **216/216 ×2**（新增 `OrbitTaskRowTest` 2 例，
  `OrbitGlassTest` 扩到 4 例）；Debug **25,821,666 B** / Release **3,946,498 B**；
  `desktopApp:createDistributable` 成功；五门禁 0（parity 新增 11 条断言）；模拟器
  `android-round15-today.png`/sidebar 截图目检（修复了一处卡片末段描边弧线画成斜边与
  段数少算 1 的缺陷）。
- **同机 A/B（模拟器，软件 GPU）**：CMP Release PSS **31.5–40.8MB**、APK **3.95MB**，Flutter
  参考包 **90.1–97.3MB**、**38.1MB**；冷启动 CMP 成功轮次 2.05–3.17s（6 次中 2 次
  `am start -W` 超时约 10.4s），Flutter 2.31–4.59s 全部成功——内存/体积明显占优，
  启动稳定性列为下一轮性能专项。

### CMP 第十四轮：SaltUI 原生玻璃壳层、底栏/FAB 几何与页头对齐（2026-12-15）

- **原生玻璃壳层**：新增 `OrbitGlass.kt`，以 SaltUI 3.1.0 的 `rememberGlassSource` /
  `Modifier.glassSource` / `Modifier.glass` 建主壳采样源（Haze 实时采样 + 模糊/折射）；
  手机端页面内容铺到屏底（对齐 Flutter `extendBody`），悬浮底栏与 FAB 作为兄弟节点
  消费同一 source。ADR 0015 的「底栏/FAB 实色面」结论由本轮部分取代（页头实时玻璃
  采样仍未接，继续登记）。
- **底栏几何 1:1 Flutter**：自绘 `OrbitBottomNav` 替换 Miuix `FloatingNavigationBar`：
  高 54、左右 12、上 8、下 12 + 系统手势区、宽屏 520 封顶居中；纯图标 24dp、选中
  主题色、角标 9sp 99+；14 个带壳页面滚动尾部与多选操作条补 `orbitBottomNavClearance`，
  末行不再被玻璃栏遮挡；无壳页（设置子页/详情）仍避让系统底栏。
- **玻璃 FAB**：`OrbitFab` 圆形玻璃 + 描边 + 投影 + 主题色加号，保留点击/长按/语义；
  无 `glassSource` 时回落实心强调色（测试壳/独立页不依赖壳层接线）。
- **页头对齐**：`OrbitPageHeader` 新增 OS4 居中形态（20sp 标题 + 12sp 副标 + 两侧
  44dp 裸图标槽），清单根页改左云同步/右设置（搜索回列表功能行）；今天页头改
  「今天 ▾ 未完成计数 + 日期副标」，标题与 ⋮ 共开视图菜单。
- **验证**：`:composeApp:desktopTest` **213/213 通过 ×2**（新增 `OrbitGlassTest` 3 例：
  玻璃栏区域像素标准差 > 8、底栏/FAB 几何、OS4 页头居中）；`assembleDebug` /
  `assembleRelease` / `desktopApp:createDistributable` 成功；五门禁 0（parity-check
  新增玻璃底座/采样接线/底栏几何/OS4/今天页头/回归用例断言）；Pixel_9_Pro_XL
  模拟器截图核对底栏/FAB 玻璃与统计页滚动模糊。
### GPUI 第 35 轮：gpui-kit 1.0.0 升级收口与发版门禁补强（2026-12-15）

- **引擎升级**：`apps/desktop-gpui` 采用 `gpui-kit =1.0.0` + 官方 `gpui =0.3.0`（`gpui_platform` 0.3.0 默认后端），移除 `[patch.crates-io]` 的 vendor `gpui-pre 0.3.15` 补丁集；`about_data`、核心开源组件清单、`docs/20` 同步锁版与官方仓库地址。
- **滚轮滑行恢复**：新增 `ui/smooth_scroll.rs`，按 Argus/Chromium 同口径复刻 100/3px 行距、200→100ms 距离曲线、同向续速、反向当前帧、整页滚轮（Windows `WHEEL_PAGESCROLL` 超大行增量按 87.5% 可视范围还原）与设备像素对齐；接入任务列表/表格/回收站/议程/侧栏/菜单/选择浮层/帮助/确认弹层与自绘滚动条翻页；`pure_logic` 新增 4 条滑行金标用例。
- **动效与视觉**：页面入场改用零尺寸 canvas 的 paint 回调确认首个真正呈现帧后重锚时钟（恢复 18ai A34-2 等价语义）；Mica 默认窗口共享遮罩恢复 167ms 双向淡变；帮助/评论/项目编辑弹层补 `dialog_shadow`，帮助弹层描边对齐 `stroke_strong`；对话框 96%↔100% 缩放因官方 GPUI 无子树绘制期变换降级为 opacity 并在 `docs/20` 登记 API 边界（FLIP/列拖拽相对偏移同样登记）。
- **发版门禁 P0**：根/Tauri/GPUI 三个 lock 的 `serde_json` 升级到 1.0.157，消除 RUSTSEC-2026-0649/0650/0659；五份 lock `cargo audit` 全部通过。Tauri `notify-rust` 对齐 4.19.0，GPUI 约束改 4.19，共享开源组件清单与关于页同版并补齐 `keyring`/`raw-window-handle`/`windows`/`global-hotkey`/`winresource` 条目。
- **对齐度与发布文档**：`parity-report.mjs` 新增引擎锁版硬校验（Cargo/lock/about/oss/docs20 同版、无 vendor patch/API 残留、about 覆盖全部直接依赖）、发布链 `--locked`/`needs`/dry_run 校验、平台六键双向校验；`docs/08` 更新九 job/八清单四 lock/五 lock 审计口径，补 GPUI 独立通道回滚与 GPUI/Rune 安装包签名边界；`docs/20`、`docs/22`、`docs/18v`、`docs/18ac`、`docs/18ai` 历史/当前口径同步；GPUI macOS 打包支持 `APPLE_SIGNING_IDENTITY` + 公证可选钩子（无身份回退 ad-hoc）。
- **性能复采与基线修订**：新 release 62,033,408 B / NSIS 14,451,291 B，20k 首帧 497–631ms（中位 594.5ms）、12s 稳态 WS 98.3–103.7MB、render p95 0.43–0.49ms（干净窗）、空闲 CPU 0.078–0.203s/5s；官方 gpui 0.3.0 冷启动首帧较 18ai vendor 基线（310–335ms）高约 0.25s（空库同档，属平台后端初始化），`baselines.json#gpui` 20k 首帧基线改 600ms、阈值 500→750ms 并书面归因；内存/p95/包体阈值保持通过。
### NSH 桌面壳去 nsh-miuix，纯 nsh / nsh-base 组件层（2026-12-15）

- **组件层**：`apps/desktop-nsh` 彻底移除 `nsh-miuix` 依赖（`nsh.json` / `nsh.lock` /
  主题文件），新增 `app/kit.tsx`：全部由 nsh 原生 `View`/`Text`/`Scroll`/`Canvas` 与
  `nsh/base` 无样式行为原语（Button / Checkbox / Switch / Input / Menu / Dialog /
  Progress / Tabs）组成；几何对齐 GPUI（Argus 基线）：标题栏 48、侧栏 184/48、
  动作行 32、任务行 30、控件 28/32、菜单行 30、卡片 8 圆角。
- **图标**：`app/icons.ts` 24×24 描边路径表 + Canvas `Path2D` 原生绘制，替代符号字体；
  不引任何图标库或第三方 UI 包。
- **主题**：`themes/miuix.json` → `themes/orbit.json`（Argus 亮/暗两套 token）；
  `scripts/gen-theme.mjs` 生成 `app/theme.ts`，`ThemeScope` 以整份主题覆盖强调色，
  避免局部 `setTheme` 丢 token。
- **验证**：TypeScript `tsc -p apps/desktop-nsh` 退出码 0；`nsh check` / `nsh test`
  与打包冒烟证据见 `docs/21_nsh-desktop-plan.md` §13。

### CMP 移动端接入 SaltUI 3.1.0（2026-12-15）

- **依赖**：`apps/mobile-cmp` 引入 `io.github.moriafly:salt-ui:3.1.0`（与 Miuix 并列为
  仅有的两套 UI 库，版本目录单点）；SaltUI 桌面产物为 Java 25 字节码，桌面单测/打包与
  CI（mobile-cmp 两条流水线）统一升 JDK 25。
- **主题桥**：新增 `OrbitSaltTheme`，把 Orbit 色板/间距/圆角/字阶映射进 `SaltTheme`
  （`SaltColors`/`SaltDimens`/`SaltShapes`/`SaltTextStyles`）；只包 SaltUI 组件子树，
  不覆盖 Miuix 全局字色字号。
- **组件融合**：新增 `OrbitSwitch` 走 SaltUI `Switcher`（未选中圆环 → 选中竖条形变 +
  folme 回弹），设置/同步/备份 9 处布尔开关零业务改动替换；弹层/卡片/Toast 经逐项评估
  保留 Miuix 或自绘（Flutter 版式与既有交互验收优先），取舍登记 `docs/PARITY.md`。
- **发版硬化**：`androidApp` 关闭 `dependenciesInfo` 上报（SaltUI 使用 ART 内部 API，
  Google Play 上架要求）；`parity-check.mjs` 新增 SaltUI 依赖/主题桥/上报开关三条门禁。

### 三壳对比计划执行：Rune 100k/钥匙串与 GPUI 内存基线（2026-12-15）

- **Rune 跨平台钥匙串**：`keyring` 从仅 `windows-native` 改为按平台启用
  Windows Credential Manager / macOS Keychain / Linux Secret Service（`crypto-rust`），
  keystore 去掉 windows-only 门控；Linux 发版补 `libdbus-1-dev`，mac/Linux 不再明文降级。
- **Rune 大库**：首屏快照上限 50k→`SNAPSHOT_TASK_LIMIT=100000`（与 GPUI 同口径，超限才提示）；
  100k 明文库实测 `tasks=98001 truncated=false done=28001 undone=70000`，新增截断边界与
  新建/完成/删除/恢复/彻底删除主路径单测、`examples/verify_snapshot.rs`。
- **GPUI 内存基线纠偏**：用 18ac 同提交回建二进制同数据集复采（20k 104.2/119.1MB、
  100k 181.6MB），确认旧 92.8/155 是采样偏差而非回归；基线改 12s 稳态 120/180MB、
  阈值 128/190MB，`gpui-gate --gate` 恢复通过并能拦回归。
- **CI 修复**：发版护栏兼容 rustfmt 展开后的更新日志首条（web 单测）；GPUI `pure_logic`
  改串行执行收敛 runner 环境竞争；GPUI/Rune Linux 打包补 dbus 依赖。
- **文档**：新增 22 号三壳对比评估（19 项评分 + P0–P2 计划）与 23 号统一性能基准表；
  P2-3 偏好镜像明确键级 LWW 冲突策略并补单测。
- **Tauri 大库补测**：本机新建 release exe（16.3MB），用 `ab-probe.ps1 -UseDataDirOverride`
  采 20k/50k/100k：WS 稳定在 359–369 / 366–367 / 363–380MB（前端分页只驻留当前页）；
  启动 9.9–16.6s 与 18ab 的 1.3–2.5s 差异过大（冷启动/常驻隐藏实例/并发构建），
  启动读数暂不用于评分，待干净宿主复采。
- **未闭环（不宣称完成）**：GPUI 真实签名跨版本升级（无私钥/无 GPUI Release）、
  macOS/Linux 真机 smoke、Rune 设置页 vendor patch 与可变高虚拟化、Rune 安装包
  19.2MB→≤18MB 的进一步压缩。

### Rune R25：单任务写局部 patch（2026-12-16）

- **单任务写路径**：新增 `State::spawn_task_patch(task_id, fut)`——写成功后只重载该任务
  详情包（`Msg::TaskPatched`），复用 `Snapshot::patch_from_detail` 原地更新快照任务行、
  标签/提醒/附件/子任务/关联投影并用 `recompute_counts` 重算计数；与 `spawn_write`
  共用 `write_gen` 写序号，并发写非最后一次返回 `ReloadNeeded` 由合并 reload 收敛；
  详情打开时走既有 `Msg::DetailPatched`。
- **调用点收敛**：收藏 / 我的一天 / 截止 / 开始 / 优先级 / 更换项目 / 详情「排程」
  `update_task` / 提醒 / 评论 / 单任务标签 / 详情文本保存 / 非重复任务完成与重开 /
  分诊设置项目·顺延·清日期·优先级循环·撤销回溯 全部改走局部 patch；重复任务完成仍
  `complete_with_next` + 整量快照（会派生下一期新任务行），删除 / 新建 / 批量 / 项目 /
  恢复 / 应用排程等结构性写保持原路径（docs/19 §36.3）。
- **验证**：`cargo check --all-targets` 0、clippy 0（仅 vendored `wgpu-hal` 既有提示）、
  fmt 0、`cargo test --lib` **151 passed ×2**、五门禁 0。

### Rune R24：详情写局部 patch（2026-12-16）

- **局部投影**：新增 `Snapshot::patch_from_detail(&DetailData)`——用写后重载的详情包
  原地更新快照任务行（19 列同名字段）、标签投影（label id 升序 + primary）、提醒投影
  （`(remind_at, id)` 升序 + `reminder_task_ids`）、附件旗标、未完成子任务旗标、出边
  关联旗标，并用 `recompute_counts` 重算计数；详情缺失/任务不在快照时返回 false。
- **写路径分流**：`spawn_detail_write` 写成功后只 `load_detail` → `Msg::DetailPatched`
  → `apply_detail_patch`（推进 `snapshot_gen` + `rebuild_rows`；失败回落 `reload`）；
  新建标签、子任务转独立任务、状态切完成（可能派生重复下一期）三类写保留整量快照
  `spawn_detail_write_full`。评论/标签/子任务/提醒/附件/关系/开始时长/状态/重复等
  详情写不再整量重查 16 条查询并重读全部任务。
- **测试**：`detail_patch_matches_full_snapshot_reload` 逐步覆盖 15 类详情写，每步与全新
  `load_snapshot` 逐字段（计数 10 项 + 任务行 + 全部投影）等价；
  `detail_patch_updates_snapshot_without_full_reload` 覆盖状态层接入（代次推进、行表
  重建后 TaskRef 投影生效、缺失任务返回 false 不动快照）；`cargo test --lib`
  **151 passed ×2**；clippy 0、fmt 0、五门禁 0。
- **登记未做**：`spawn_write` 写族（完成/收藏/我的一天/删除/新建/批量/项目）与
  `save_detail` 文本保存仍整量快照；>100k keyset 分页、条件块折叠动效与 rune-kit
  vendor patch 四项（docs/19 §35.3）。

### Rune R23：首屏快照描述对齐与侧栏项目树跨快照复用（2026-12-16）

- **快照描述对齐（功能修复）**：`load_snapshot_with_limit` 从 `list_todo_tasks` 改为
  `list_todo_tasks_with_description`（与 GPUI `service.rs:363` 同口径）——此前列表通道
  按 Tauri IPC 体积裁剪 `description`，Rune 首屏快照恒为 None，导致 `has_description`
  恒 false（行内描述图标不显示）、列表关键词只匹配标题、`open_detail`/`save_detail`
  描述初值为空。
- **描述关键词**：`TaskRef` 增 `description_lower: Option<Arc<str>>`（装载时一次折叠
  小写，空/纯空白为 None）；`build_rows` 关键词过滤改为标题或描述命中（大小写不敏感）。
- **侧栏项目树跨快照复用**：`project_tree_cached` 去掉 `snapshot_gen` 键，改按输入指纹
  （归档槽 + 折叠集 + 项目顺序/id/标题/颜色/父级 + 每项目未完成计数）命中复用旧树与
  拖拽 id 表；仅任务字段变化的快照不再重建两级 HashMap 或克隆标题/颜色。
- **门禁**：`rune-parity.mjs` 白名单补 `business_api::list_todo_tasks`（Tauri 分页
  裁剪描述）与 `business_api::list_todo_tasks_with_description`（Rune 快照带描述）；
  `cargo test --lib` **149 passed ×2**（+3：描述关键词、快照描述、项目树复用）；
  clippy 0、fmt 0、五门禁 0；`r23-list-descriptions.png` 目检描述图标出现。
- **登记未做**：详情写局部 patch、>100k keyset 分页、条件块折叠动效与 rune-kit
  vendor patch 四项（docs/19 §34.3）；快照描述常驻内存需下轮正式包复采核对 20k/50k 基线。

### Rune R22：看板列与详情评论可变高虚拟化（2026-12-16）

- **看板列虚拟化**：移除每列 60 张硬上限（`MAX_CARDS`）与「还有 N 条 · 在列表查看」
  出口；每列卡片改 `col().growth(GrowthSpec).virtual_rows(count, 68.0, key, build)`，
  只挂载视口 ± 两屏内的卡并按 key 记忆实测高度；同列 manual 排序改用全量 id 表；
  列头计数保留全量（300 卡单列计数 300）；kit 滚动条保留且虚拟窗口/拇指正常。
- **评论全量虚拟化**：详情评论移除 30 条起渲染、+30「显示更多」与 600 条封顶
  （删除 `detail_comment_limit` 状态）；`detail-comments` 改 growth 栈 +
  `virtual_rows`（估算 46px、按评论 id 记忆高度），`comment_row` 单独成行构造；
  version 由评论数/首尾 id/`snapshot_gen` 组成。
- **测试**：`cargo test --lib` **146 passed ×2**（+2：`board_virtualizes_large_columns_without_cap`
  验证首屏挂载/远端不构建/全量计数/无上限出口；`detail_comments_virtualize_large_lists`
  验证 300 条评论只挂载窗口且无 `comments-more`）；clippy 0、fmt 0、五门禁 0；
  `r22-board.png` 目检（300 任务按项目分组，列内约 8 张卡 + 滚动拇指）。
- **登记未做**：侧栏项目树跨快照增量、详情写局部 patch、>100k keyset 分页、条件块
  折叠动效与 rune-kit vendor patch 四项（docs/19 §33.3）。

### Rune R21：设置页 1:1 对齐——68px 原语行、搜索定位与字段级错误（2026-12-15）

- **68px 设置行**：新增 `ui/settings.rs`（GPUI `ui/settings.rs` / Argus
  `pages/settings/cards.rs` 同语言）：`card_header` 18px 分区标题、68px 行
  `row_frame`、20px 图标列 + 13px 标题 + 12px 说明的 `label_cell`、只读
  `info_row`、提示/警告/小标题/空态；`setting_meta` 覆盖 13 分区 120+ 固定设置项
  （快捷键/模板表单只给图标，未知项回落齿轮）；补 9 枚 lucide 图标。设置页四个行
  原语全部改 68px 并把 125 处调用点切到 `(s, p, …)`。
- **设置搜索**：设置导航顶部 32px 搜索框（leading 搜索图标 + 清空按钮）；移植
  Argus `section_search` 纯函数（空白拆分、大小写折叠、土耳其 İ/ı→i、省略空格的
  紧凑匹配、分区名 + 标题/说明全 token 命中）；结果页按分区分组 68px 命中行，
  点开即切分区并定位；空结果给清空入口；Esc 清空搜索。
- **深链定位高亮**：`State::locate_setting(section, title)` 用 Argus `located_tint`
  同款 1.8 秒 `(1-t)^3` 缓出（起始满强度 12% 强调色底 + 左缘 3px 强调色条），
  `poll` 续帧、走完自动清空；标题栏同步徽标未配置时定位「服务器地址」。
- **字段级错误**：`State::set_settings_error(field, message)` 同时写顶部提示与
  行内错误（Argus `card_error` 同语义）：备份时刻/摘要时间/服务器地址/同步密码/
  当前·新同步密码/主密码/确认主密码/新密码/开机自启；备份路径按当前分区落到
  「从路径恢复」或「恢复备份」；顶部提示被成功消息替换后行内错误自动隐藏。
- **门禁**：`cross-shell-geometry.mjs` 增 `settings_row=68` / `settings_title=18`
  两项（GPUI/Rune 源常量对齐，共 10 项）；`cargo test --lib` 132→144（目录完整性、
  Argus 搜索匹配语义、无头搜索/定位/字段错误用例）。
- **登记未做**：条件块折叠动效（需接 growth 栈 `fold_glide`）、搜索目录不含动态行
  （OSS 组件名/日志文件名/版本号）、§31.4 其余 vendor patch 与虚拟化长尾。

### Rune R20：跨壳偏好、启动维护与交互门禁（2026-12-15）

- **跨壳加密偏好（P1）**：Rune 启动/解锁最早期注册 `EncryptedConfigStorage`
  （CEK 走钥匙串 `orbit.sync-crypto/config-cek`，与 Tauri/GPUI 同条目）——此前
  Tauri 写下的 `full_sync_backup_prefs.enc` / `sync_config.enc` 在 Rune 侧被当成
  不存在，自动备份计划与设备名回退默认值并以明文重写。
- **启动轻维护（P1）**：首屏就绪 15s 后跑一次 `db_maintenance_routine`（WAL
  checkpoint、孤儿附件 GC、2GB 附件缓存 LRU、日志 TTL；不含 VACUUM），失败只留日志。
- **隐藏自启兜底（P1）**：`--hidden` 启动且托盘注册失败（降权/沙箱拒绝
  `Shell_NotifyIcon`）时直接退出，不再留下无窗口无托盘的幽灵进程。
- **改后即同步（P2）**：写后 2s 静默窗改走 `push_only(Background)`（与 Tauri
  `sync_on_change` 同口径），不再每次编辑跑完整拉取+合并；未设同步密码/未解锁时静默跳过。
- **偏好与清单**：备份偏好保存前先 `validate_schedule`；关于页开源组件清单补
  reqwest/minisign-verify/regex/semver/base64 并把 rune rev 修正为 `ae4d6ab`；
  诊断分区补「本地未使用附件」扫描/二次确认删除（Tauri `attachments_unused_*` 同口径）。
- **性能**：行表 `Rc` 共享（无收窄零拷贝）+ 手动档已序跳过整表排序；今日条缓存
  随最终快照代次刷新（修掉永久差一代导致每次提交全表扫）；侧栏筛选条件/项目标题
  借用；同步进度文案 `Arc<str>`；键盘导航缓存行 id/位置；标签选择 `HashSet`；
  双向关联谓词下推 `todo_api::list_task_relations`（关系表超一页不再漏行）；
  缩略图 FIFO 逐出（不再满 48 整体清空）；四象限格内 `virtual_rows` 虚拟化并移除
  「显示更多」上限。
- **交互门禁**：新增 `examples/perf_interact.rs`（HeadlessStepper 虚拟时钟量
  idle/tap/scroll/open-task 帧 update/layout/paint p50/p95），`rune-gate` 增加
  交互段与 `--record-interaction` 回写，CI 校验落盘读数。
- **菜单对齐**：勾选行只画前置勾槽（不再叠动作图标），行图标 16 走 lead 槽
  （标签左缘与 Argus 同为 36）。

### GPUI 桌面壳第 34 轮：键盘安全、批量语义与入场时钟（apps/desktop-gpui，2026-12-15）

- **确认弹层 Enter 安全（A34-1，P1）**：Tab 焦点落在「取消」时按 Enter 不再执行
  删除/清空等主动作——卡片级 key-down 让给按钮自己处理（Argus `dialogs.rs` 同口径）。
- **回收站过期清理走守卫（T34-1）**：手动「清理已过期」改调 core
  `maybe_purge_expired`（24h 节流 + 未上云墓碑守卫），按 purged/guarded 如实提示；
  不再由壳层本地预筛逐条物理删。
- **批量完成派生跟踪（T34-2）**：跳过已完成项、收集重复任务的下一期 id（撤销一并
  软删）、补「已为 N 条重复任务生成下一期」提示；单条失败不再中止后续。
- **页面入场重锚（A34-2）**：切页 250ms 滑入改为呈现时钟起算——首帧 layout-only
  时下一帧重锚，快速段不再被吞（Argus `hold_entrance` 同口径）。
- **时间轴块对比度（T34-6）**：块文字由项目色改默认前景，完成态整块 50% 透明 +
  删除线（Tauri 时间轴同口径）；绿/橙/青块文字恢复可读。
- **批量语义对齐 Tauri（T34-3/4/5）**：移动到项目按目标项目尾位 `midpoint` 重排
  position 并随撤销恢复；改期按各任务原截止保留时分秒、同日跳过；字段写逐条容错，
  提示「N 条中 M 条失败」并精确回滚失败行。
- **原语修正（A34-3/4/5）**：下拉选择卡高计入 1px 边框（末项不再被裁）；子菜单
  左侧展开时 ←/→ 按可见侧镜像；确认/快捷键弹层正文补共享滚动条（10px 槽 + 4px 拇指）。

### GPUI 桌面壳第 33 轮：对话框姿态续播、同步缓存清除与页签间距（apps/desktop-gpui，2026-12-15）

- **对话框姿态续播（A33-1/A29-8）**：四个根级对话框（确认/评论/项目编辑/快捷键帮助）
  改用共享 `ui::presence` 时钟——入场 250ms（前 83ms 淡入）、退场 167ms（前 100ms
  淡出），关闭发生在入场窗内时从当前缩放/不透明度继续收，不再跳回满格重播；
  退场窗内重开时旧卸载定时器不误关新弹层。
- **锁定态清除同步密码缓存（T33-1）**：同步密码行新增「忘记密码缓存」（有密码即
  显示，锁定/解锁均可），行内二次确认，只清系统钥匙串缓存、不锁定当前会话；
  取代旧「忘记会话」（= 锁定 + 清缓存，能力不减）。
- **页签动作组间距（A33-3）**：控件间距 2→8、分隔线左右 6→4，对齐 Argus
  `page_bar`（`gap_2` / `mx_1`）。
- **复核关闭**：列表 j/k/↑↓/Page/Home/End 导航已实现（与 Tauri 行级 `tabIndex`
  同构）；Input 普通态 Esc 会 `cx.propagate()`，根级关闭路径可达；设置卡分组
  维持 Tauri 分组 IA（18o §2.3 裁决）。

### GPUI 桌面壳第 32 轮：共享遮罩、标题栏与功能面对齐（apps/desktop-gpui，2026-12-15）

- **对话框共享遮罩（A29-15）**：四个根级对话框改共用单一 `ScrimState`——
  167ms 线性双向、关闭时从当前不透明度反向续播、面板移除后淡出尾巴画完；
  Mica + 合成层窗口走 `paint_fading_overlay`，减少动效保留固定暗度。
- **子菜单跟随父菜单滚动（A29-10）**：父菜单滚动时按当前偏移重算子菜单落位
  （左右翻转 + 四边钳制），不再停在打开瞬间的位置。
- **选择浮层焦点（A29-11）**：焦点留在触发钮、键位由触发钮转宿主处理，
  展开期间焦点环不丢；忽略库内合成的键盘 click 防选中后重开。
- **控件焦点视觉（A29-20）**：由 3px 外扩光晕改为 `gpui-base` 同口径的
  `focus_visible` 整体 0.7 透明度；输入框 2px 强调环不变。
- **标题栏（X32-1/2）**：搜索框按视口居中并钳在品牌块与动作组之间；
  中部空白整段可拖动窗口。
- **对话框/表格（X32-4/5/6）**：评论/项目编辑/帮助标题统一 display 20px/500，
  快捷键面板宽 780，表格行选中底改圆角。
- **折叠栏/状态栏（X32-3/7/8）**：折叠栏条目 40×36 + 选中 hover_strong + 页面
  tooltip；版本徽标悬停显示完整版本、右键复制；侧栏 8px 热区 + 2×32 握把。
- **行内提醒（Y32-1）**：列表/表格/看板/日历显示 HH:mm，已到期未完成转
  BellRing 红态；完成实例不再警示。
- **快捷日期（Y32-2）**：日期级入口（开始/快速添加日期）落本地零点与下周一，
  时间级入口（截止/提醒）用 22:00/09:00 分档；过 22:00 隐藏「今天晚些时候」。
- **功能长尾（Y32-3~8）**：状态筛选「已完成」时隐藏已完成置灰；拖拽顺序档隐藏
  排序方向；详情删除确认补连带范围说明；提醒行补重复徽标；备份预览前 10 条
  逐行字段；新建项目默认色按 10 色预设轮换。
- **验证**：见 `docs/18ag-gpui-round32.md` §5（check/clippy/fmt、pure_logic、
  ui_behavior、geometry、parity 四脚本、release 构建与截图）。

### GPUI 桌面壳第 31 轮：云端附件多选、表级焦点与退出遮罩（apps/desktop-gpui，2026-12-14）

- **云端孤儿附件逐项多选（T29-1）**：诊断页扫描结果展开为清单（全选/逐项勾选/
  单行移除），汇总已选条数与体积；「删除选中/全部删除」均走行内二次确认，
  删除成功后按原 epoch 结果自动重扫收敛清单。体积口径密文优先、本地账本明文
  兜底，名称/形态/最后写入日期与 Tauri `cloud-unused-attachments-*` 同源。
- **选择浮层离场姿态（A29-8）**：收起动画从关闭瞬间的入场高度继续收场，
  入场 167ms 内点外部/选中不再跳回满格；83ms 线性收场与减少动效摘层不变。
- **表格表级焦点（A29-7）**：行与行内勾选框退出 Tab 序列，整表只保留一个
  表级停靠点；↑↓/Home/End/Enter/Space 仍由宿主根路由与表级动作处理，
  键盘聚焦态画 1px 内描边，鼠标点击不画环。
- **退出前同步遮罩（T29-12）**：托盘/关闭触发退出同步时整窗阻塞，显示转圈与
  「最多等待 12 秒」；期间全局快捷键与列表导航停用，同步完成/超时后照常退出。
- **托盘快速添加（T29-4）**：托盘菜单改为聚焦列表行内快加条，与全局快捷键
  同一落点，不再打开完整新建抽屉。
- **DEV 播种确认（T29-3）**：生成/清除示例数据改为行内两段确认，写明规模与
  `dev-seed-` 范围，确认后才执行。
- **侧栏滚动条（A29-17）**：侧栏接自有滚动句柄与自绘滚动条，内容溢出时出现
  并在滚动期间右让位；无溢出时不占位。
- **验证**：见 `docs/18af-gpui-round31.md` §5（check/clippy/fmt、pure_logic、
  geometry、parity 四脚本、release 构建与截图子集）。
### CMP 第十一轮：提醒生命周期、发版链与 UI 几何对齐（2026-12-15）

- **应用内更新（P0）**：CMP 改读自有 `latest-cmp.json` 并直链
  `Orbit-CMP_<ver>.apk`——原实现拼 Flutter 的 `Orbit_<ver>.apk`（applicationId
  不同），点击安装的是另一个应用；发版作业生成清单并随 Release 上传。
- **发版链**：publish 改为等主链创建 Release 后 `gh release upload` 挂载资产，
  不再抢跑创建/公开半套 Release；workflow_dispatch 非 tag 禁正式发布；
  新增 `version-monotonic.mjs`（versionCode 对照上一 tag 严格递增）；签名门禁补
  keystore 别名/口令与可选证书 SHA-256 指纹；iOS framework 只做编译验证、
  不再作为不可安装资产上传；桌面 CMP 壳改名 Orbit CMP，避免与 Tauri 覆盖安装。
- **提醒（P0）**：Android 持续提醒由后台接收器续排下一次（原只响一次），
  冷启动先注入 Application context；勾选/删除/改期后 400ms 合并
  `cancelAll + 全量重排`；重复任务下一实例继承提醒并按到期差平移；
  声明 `SCHEDULE_EXACT_ALARM` 优先 `setAlarmClock`、无权限回落
  `setAndAllowWhileIdle`；通知动作扩为「完成 + 推迟 10/30/60 分钟」。
- **数据安全**：明文 JSON 备份剥离 WebDAV/S3 凭据与主密码/同步口令校验器；
  云同步「仅上传」改为「覆盖云端」并加破坏性二次确认；侧栏补「未分组」与
  云同步状态入口；逾期「全部顺延」落 18:00、18 点后顺延到明天。
- **同步**：标签/模板/筛选器新增 `uuid/updatedAt`（旧库按 id 稳定回填），
  合并从整表替换改为按实体 LWW，远端新增与本机独有同时保留（删除墓碑仍待立项）。
- **UI**：月历对齐 Flutter（74dp 日格/19.5sp 日号/12sp 副标/4dp 圆点/今天
  10dp 圆角块、周末识别蓝与休班徽标、公历/农历节日与除夕副标）；日历页
  去卡片化 + 月份大字页头；底栏换 Miuix 悬浮导航栏（纯图标/破坏红 99+ 角标）；
  ≥840dp 常驻 Miuix NavigationRail；列表标题 16/w500、勾选 22、滑动 26% 相对宽；
  统计 3+2 卡/值 24sp/条 6dp；模板套用改预填快速添加表单。
- **性能**：滑动行拖动不再逐 delta 起协程、位移只在 layout 读取（去每帧重组）；
  四象限列表改 LazyColumn；派生缓存键改 tasks/projects/labels 分域修订号。
- **验证**：`:composeApp:desktopTest` **200/200 ×2**；Debug/Release APK 可构建；
  `PARITY_OK` / `VERSION_SYNC_OK` / `VERSION_MONOTONIC_OK` / style / release-log 全 0。

### CMP 第十二轮：剩余对标项清零（2026-12-15）

- **删除墓碑**：项目/标签/模板/筛选器改软删墓碑（`deletedAt`）并随整份 JSON 同步参与
  LWW——同刻删除胜出、更新日编辑可复活，旧设备不再把已删实体带回；读路径/明文备份/
  搜索/诊断统一过滤，加载期 90 天过期回收。
- **每日摘要**：任意时分（0–23 时 / 0–59 分滚轮）+ 正文预览；正文按 core `summary_body`
  （今日 N 项 · 逾期 M 项 · 已完成 K 项）；独立 `todo_digest` 渠道，权限未授予不排闹钟。
- **任务进度**：详情改只读；仅子任务勾选/转独立时重算（对齐 core），完成任务不再强制
  100%；快速添加移除手动进度档。
- **排序/搜索**：新增「开始时间」档；截止/开始按日+分钟复合键（含时刻）、方向只翻主键、
  空值恒沉底、同值回 created 降序、priority 默认降序；搜索对齐 Flutter 每类 20 条并改
  只读行 + Lazy 虚拟化。
- **统计/诊断/开源页**：热力图当前年滚动 365 天窗口 + 月份/周一三五标签 + 年份列 +
  点选信息行 + 固定四档色阶；诊断补进程 PSS/JVM 堆峰值与场景标签；开源页补搜索、
  来源筛选与四档排序，并修正 Kotlin/Activity/Biometric 版本号漂移。
- **进度与角标**：同步阶段（连接/下载/合并/上传）进度条与取消（协程取消 Ktor 请求）；
  APK 下载进度条与取消（分块检查 + 关连接删半成品）；Android 启动器角标走厂商广播
  （原生/MIUI/EMUI），口径=今日截止含逾期的未完成数。
- **UI**：列表与统计接入 Miuix 原生 `PullToRefresh`。
- **验证**：`:composeApp:desktopTest` **210/210 ×2**；Debug/Release 可构建；五门禁 0。

### Rune R19：§29.4 登记项落地、正式包复核与 Argus 原语收口（2026-12-15）

- **功能（对齐 Tauri 桌面版）**：看板列满「在列表查看」可点击（优先级/状态列带筛选后
  切列表）；日历月/周日期格右键以该日期新建（按截止/开始口径预填 18:00 或日期）；
  年视图右栏「{年}年的任务」按月分节虚拟行 + 条数徽标与空态；详情提醒到期态显示
  BellRing + destructive 文案；标签选择全量（新建抽屉/保存筛选器不再截前 10/20，
  标签快照 page_size 1000）；批量撤销覆盖完成/未完成/收藏/改期/优先级/项目/标签/删除
  （30 条 LIFO，Ctrl+Z 一次回滚整批，重复任务推进的下一期由完成消息回填后一并回收）；
  冲突记录展开改逐字段 diff（字段 / 当前胜方 / 被覆盖败方，载荷损坏明确提示）；
  节假日范围更新弹层（起止年份 2013–今年+1、进度、取消）；分诊键盘流（Esc、数字 1–9
  归项目、T 今天、M 明天、N 清日期、P 优先级、S/Enter 跳过、D 删除、Backspace 撤销）；
  评论与提醒删除二次确认弹层；标题栏同步提示补上次同步/下次自动同步时间。
- **性能**：周回顾桶行按显示上限克隆、项目回顾改引用迭代（不再深拷贝作用域 50k）；
  Markdown 解析单条目缓存（详情与悬浮预览共享）；活动摘要/子任务树/完成数装载期
  一次预计算（渲染期零 JSON parse/DFS）；评论默认 30 条 + 显示更多；侧栏项目树按
  （快照代次, 折叠指纹）双槽缓存；命令面板最近任务按快照代次缓存；矩阵「显示更多」
  随数据代次复位；spinner 重绘按 60Hz 栅格节流；热力图色阶改 22/45/68/90% 四档
  （effectiveMax≥4，与 Tauri/GPUI 同源）。
- **Argus 原语**：状态栏胶囊补 12px 图标（加密盾/明文锁）；对话框标题使用 Display
  字族（Segoe UI Variable Display，缺失回落 sans）；页头四个次级动作收口 32×32
  tool face（排序筛选/多选/详情/更多，含图标动效与 control_edge 底缘）。
- **发版**：正式（无 tooling）release 用官方 cargo 1.100 + RUSTUP_TOOLCHAIN=1.99.1 +
  独立 target-official 重建成功（77,364,224 B），NSIS 安装包同源复建（R17 起登记的
  「正式包复核」关闭）；版本 0.1.4 不变。
- **验证**：check / clippy -D warnings / fmt 0；`cargo test --lib` 129 passed（+2）。

### Rune R18：三路审计实施——性能无界项/功能 P1/Argus 原语（2026-12-15）

- **性能**：系统通知改单 worker + 有界队列（64）+ 按提醒 id 去重，`show` 与等待线程
  全部移出 UI 线程（原实现每条持续提醒一个 `Timeout::Never` 线程，可累积数百/天）；
  详情/编辑器写补 1s 覆盖标记（一次写不再触发双份 50k 全量 reload）；同步运行期
  `DbChanged` 按 3s 窗口合并并结束时补一次最终 reload；表格/回收站可见行守卫与列表
  同口径（delta ≤1 不重跑，防分数像素抖动自旋）；关联任务搜索按快照代次缓存小写索引
  （输入清空/详情关闭即释放，不再逐键全表 `to_lowercase`）；窗口拖动/缩放位置改后台
  200ms 合并落盘（关闭/退出仍同步写，拖动不再每帧文件 IO）。
- **功能（对齐 Tauri）**：视图内新建默认（今天/计划内 18:00、近7天本周五 18:00
  周末→周日 18:00、我的一天/收藏静默标记），快加与新建抽屉共用同一实现 + 单测；
  Ctrl+Z 撤销白名单扩到项目归属与标题/描述；重复任务完成后撤销会连同推进生成的
  下一期一起软删；S3 同步表单补「会话令牌 / Session Token」（留空沿用已存值）；
  看板支持同列纵向拖拽排序（manual 档，邻位中值写 position）。
- **Argus 原语**：窗控组提升为根级覆盖层（弹层/抽屉的遮罩不再吞关闭/最小化/最大化/
  置顶点击）；关闭钮红改 `theme::rgb(0xc42b1c)`（原值直接写线性通道显示偏亮），
  窗控图标 16→14、置顶钮接入图标动效；标题栏搜索按窗口居中并夹取（原在 brand 与
  动作区之间居中，1280 宽左偏约 69px）、聚焦/已填充不再叠 hover、快捷键提示改轻量
  11px 档；品牌 pl16/常规字重；侧栏导航行 px12/gap12/常规字重、指示条 r2、选中项
  hover/press 改替换语义（不再越悬停越深）；项目/筛选行统一 36/r4/13/ink；折叠 rail
  钮 40×36、选中改中性 `hover_strong`+ink；次按钮/标题栏工具钮 hover 改替换语义、
  次按钮补底缘 `control_edge`、主按钮按下有可见反馈；开关拇指 off3/on23（行程 20
  对齐 Argus）、标签 13px；设置分区轨 pl14/pr12/gap10/13px、未选中 muted、选中 1px
  描边 + bar top8/r2；分段控件轨道 6/胶囊 5；环形加载轨道 .22、800ms/圈；对话框
  改双层投影（亮 8/28 .14 + 2/6 .06；暗 12/32 .42 + 2/8 .25）、入场淡入线性、
  退场缩放缓动 `(0,0,0,1)`。
- **验证**：`cargo test --lib` 127 ×2；check/clippy（`-D warnings`）/fmt 0；
  rune-parity / audit-unbounded / ui-entry-parity / cross-shell-geometry / rune-gate /
  bump:check 全 0；tooling release 出帧 + 截图目检。

### Rune R17：登记项清零与全链复验（2026-12-14）

- **上游追新**：Rune / Rune Kit `861363b` → `ae4d6ab`（当日 dev tip；含 IME 候选区
  定位、Win32 compositor clock、意见层/虚拟列表/菜单度量等上游改动），七处 rev 与
  lock 同步；本地 `.cargo/local.toml` 指向 codeload 源码包（git fetch-pack 在本机
  网络下不可用，断点续传亦不支持 Range）。
- **功能（对齐 Tauri）**：任务右键「设置提醒」（文本 + 日历/时分弹层）与「添加评论」；
  四象限行升级为 Argus h-50 两行版式（标签/项目/提醒/截止/进度/星标）且不再静默
  截断（「显示更多」每次 +80）；看板卡片提醒徽标（Bell + HH:mm，到期红色）与进度
  百分比；表格行尾「我的一天」；日历月格与周列休/班徽标 + 页头节假日更新入口
  （tooltip 带上次成功）；详情删除二次确认；设置页「持续提醒默认间隔」六档
  （本机 prefs，新建抽屉单次可选）；关于页更新日志原地两段式（分类徽标 + 全量版本）；
  诊断日志清单（目录/最新/最多 20 个文件、可读性提示、系统打开）；同步历史四档
  中文类型 + 耗时/冲突/错误（上限 50）；同步账本卡（水位线/epoch/设备/桶指纹）。
- **Argus 原语**：Mica 窗口背景分层（`window_backdrop` 激活时窗口底透明、卡片走
  半透明 layer + 带 alpha 合成；不支持时保持实色，不出现透明黑窗）；设置页导航行
  36 + 选中 `layer_strong` + 3×18 主题条、内容列最宽 960、卡片行最小 68；侧栏
  项目/筛选器选中统一中性 `hover_strong` + ink + 3×16 主题条；置顶钮并入窗控组
  （4×46×32）；对话框退场拆分（scale 167ms + fade 100ms）；标题栏搜索框聚焦
  改底部 2px 主题底线（空态 control_edge，无整圈 ring）；开关拇指统一 12→hover 14。
- **性能**：侧栏筛选器条件装载期预解析、列表借用快照（不再逐帧 clone）；折叠
  空集直接复用行表（省 1.6MB/次克隆）；时间轴拖拽预览只对拖拽块求值、标题分配
  移到当天过滤后；每帧 `outer_size` 只查一次；设置 3s tick 无变化不读盘。
- **修复**：四象限勾选框按真实完成态渲染（此前恒为未完成）；置顶钮入窗控组后
  标题栏动作区避让同步扩到 4 钮（点击不再被遮挡）。

### Rune R16：上游追新与三路审计收口（2026-12-14）

- **上游追新（评估后保留原 pin）**：尝试 Rune / Rune Kit `861363b` → `bdba6e304`
  （109 个提交）零适配通过编译与 124 用例；因新 rev 未在非 opaque 真实窗口口径
  完成空闲复验，保留 R15 已验证的 `861363b`，升级登记下一轮单独批次。本轮同时
  隔离出与 rev 无关的既有问题：有数据时可见/最小化窗口空闲 CPU 4.9s/5s，
  `--hidden` 与空库 0.0（见 docs/19 §27.6，登记待修）。
- **功能**：新建即完成改走 core 完成引擎（重复任务正确推进下一期）；回收站新增
  「清理过期」与 0 档「永久保留」语义；同步密钥可「锁定」/「忘记本机缓存」；
  列表超 50k 装载上限显示不完整条幅；损坏筛选器禁止保存；周回顾逐条跳过与
  全部顺延明天。
- **原语（Argus 1:1）**：`control_edge` 改 remainder 公式、次按钮恢复四边描边、
  勾选框 17×17/1px/选中强调色实底、表格表头与行内距共用 4、确认/丢弃对话框
  改 Argus 帧（标题 20/正文 13/页脚条/按钮最小宽 96）、对话框入场 scale 250ms +
  fade 83ms、分段控件 32/30/r5/r4、主色 hover 改 HSL 提亮（不再洗成灰蓝）。
- **性能**：`TaskRef.title_lower` 预计算（50k 搜索/标题排序去掉逐行分配）；装载
  失败态 loading 复位（消除失败后 60fps 自旋）；统计兜底聚合与热力图按代际缓存
  （每帧不再 2×50k 扫描/371 字符串）；`rune-gate` 增 `idleCpuS5s_50k` 必填与
  阈值硬上界。
- **验证**：check/clippy/fmt 0；`cargo test --lib` 124 passed ×2；rune-parity /
  audit-unbounded / ui-entry-parity / cross-shell-geometry / rune-gate / bump:check
  全 0；release 构建与 20k/50k 探针读数见 docs/19 §27.6。

### NSH 第 12 轮：Argus 1:1 与 Tauri 功能/发版对齐（2026-12-14）

- **视觉基线**：`themes/miuix.json` 全量改成 Argus token（亮 #0067c0 / 暗 #4cc2ff、
  圆角 4/6/8、控件 32、勾选框 18 方、字号 13/11/10、菜单/卡片/弹层 8、开关 40×20），
  布局从 miuix 240/64 rail + 52 TopAppBar 切到 Argus 184/48 自绘侧栏、32 动作行、
  31 状态栏、8 圆角卡 + 40 卡头 + 34 表头 + 30 单行任务；去掉右下玻璃 FAB，新建入口
  回动作行；标题栏品牌块 184、窗口按钮顶对齐。
- **设置**：字号五档（0.923–1.231）+ 字重五档（300–700）落盘，替换旧「界面缩放」；
  设置行 68，新增安全（主密码启停/改密）、同步密钥（改密/锁定/密钥包导入导出/
  KeyMismatch 重加密）、同步冲突留档、云端备份、日历节假日、每日摘要、项目回顾、
  诊断维护九个分区。
- **任务详情**：关联任务（双向列表/新增/移除）、活动流（创建/更新/完成/关联轨迹）、
  列表行描述/附件/子任务/关联角标；规划今天预览（core 排程 → 勾选 → 写入我的一天）。
- **Rust 桥**：新增 master.*、relation.*、activity.list、conflict.*、sync.rekey、
  sync.crypto.lock/change/bundle.*、backup.cloud.*、holiday.*、planner.*、review.*、
  digest.*、diagnostics.snapshot、maintenance.*、trash.retention.set/purge、task.flags、
  changelog.versions；`nsh-parity` 白名单从 92 项收缩到 45 项后仍 `NSH_PARITY_OK`。
- **发版**：`nsh.json` 更新源从 Tauri `latest.json` 改为 NSH 独立
  `latest-nsh.json`；parity 流程门禁新增更新源与签名门禁断言。签名密钥
  `NSH_UPDATER_SECRET`/`publicKey` 仍是待补边界（见 docs/21 §12.4）。
- **验证**：`cargo check --all-targets` 28m58s、`nsh check` 27m17s（缓存 2.8s）、
  `NSH_PARITY_OK`、`NSH_VERSION_OK`/`VERSION_SYNC_OK` 均退出码 0；无头用例与打包冒烟
  因 `nsh test` 在独立 target 重编 vendored OpenSSL、本机 CPU 被他项目占满未在本轮完成，
  21 个用例待安静窗口复跑（不是用例失败）。

### CMP 第六轮：对比整改（安全/更新/S3 历史/门禁/契约，2026-12-14）

- **安全**：`allowBackup=false` + `fullBackupContent=false` + `dataExtractionRules`
  全量排除，APK manifest 与 parity-check 双断言；本地库/同步凭据不再进系统云备份。
- **应用内更新**：关于页新增「检查更新」——拉取 `latest.json`、版本三段比较、
  下载 APK 到 `cacheDir/update`、FileProvider 交系统安装器；模拟器实测检查链路
  返回「已是最新版本（0.1.4）」。
- **S3 备份历史**：`ListObjectsV2` SigV4 query 签名 + XML 解析 + 分页游标；云端恢复
  可选具体 key，不再只有 `latest` 单槽；假服务用例覆盖历史倒序与指定副本下载。
- **性能门禁**：新增 `perf-metrics/cmp-mobile.mjs`（冷启动/PSS/jank）；Release 实测
  冷启动 p50 5.5s / P95 6.8s / PSS 37.3MB（无头 swiftshader，绝对值不外推）；
  jank 在 software-gpu 环境自动 SKIP，CI 无设备 SKIP。
- **Flutter A/B**：Flutter 3.50.2 release 构建成功（universal 95.7MB / per-ABI
  30.9–38.0MB，Rust Android targets 补齐）；universal 在 16KB/SwiftShader 模拟器
  启动即 `libflutter.so` SIGSEGV，x86_64 split 首启 6466ms，完整冷启动/PSS 待稳定真机复测。
- **UI/无障碍**：`style-check.mjs`（0 裸 hex / 10 白 / 2 黑 / 0 裸 Duration）、
  `OrbitA11yTest` 48dp、快速添加弹层关闭后输入焦点回归（修复 `focusPending`
  重开未复位导致的 IME 焦点丢失）。
- **架构边界**：ADR 0014（CMP Kotlin 仓库 vs Rust 核心）+ 共享夹具
  `fixtures/cross-shell/` + `TaskBridgeMapperTest`；ADR 0015 登记 CMP 暂不接
  OS4 实时玻璃的有意差异。
- **验证**：CMP `desktopTest` 112/112、Debug/Release APK、parity/style/version
  门禁全绿；Windows 真实桌面会话启动截图。

### 三壳对比整改：Rune 探针/门禁与跨壳几何（2026-12-14）

- **Rune 真机探针**：新增 `apps/desktop-rune/scripts/perf_probe.py`（Win32 ctypes：
  窗口可见 / WS / private / 空闲 CPU）与 `uia-probe.ps1`（UIA 复选框 Toggle + 搜索框
  TextPattern 回读 IME）；20k 三次、50k 两次读数写入 `perf-metrics/baselines.json#rune`，
  并由新增 `perf-metrics/rune-gate.mjs --gate` 校验。
- **跨壳门禁**：`ui-entry-parity.mjs` 扩到 Rune（13 设置分区 + 5 顶层路由）；新增
  `perf-metrics/cross-shell-geometry.mjs`（8 项壳层几何 × GPUI/Rune）；两项均已接入
  CI `perf-gate`。
- **Rune 交互收口**：同步配置保存对 `http://` 地址给出明文链路告警；状态栏高度随字号档
  增长（默认仍 31px）。
- **GPUI 一键重启**：关于页新增「立即重启」（2s 延迟拉起同 exe + `cx.quit()`），
  主密码启用/清除迁移后无需用户手动关开；`pure_logic` 111 passed。
- **新发现（登记未修）**：Rune 跑**跨壳同数据集**（GPUI seed 的 50k/100k）空闲 CPU
  4.3–5.0s/5s（20k 为 0，Rune 自有 seed 50k 也为 0），已写入
  `baselines.json#rune.$knownIssues`，下一批定位。
- **对比报告实测**：Rune 20k WS 186MB / private 158MB / 窗口可见 85ms；Tauri 同 20k
  A/B 首帧 2464/1309ms、WS 465–472MB；Tauri 启动 target 1200ms 仍未达成（记为 2600ms
  回归上界）。

### GPUI 桌面壳第 30 轮：滚轮口径、回顾每天档与节假日清单（apps/desktop-gpui，2026-12-14）

- **日历滚轮（Tauri `wheel-nav` 1:1）**：新增 `ui/wheel.rs` 纯累积器——24px 阈值、
  单次位移最多一步、换向清零、行模式 ×16/页模式按一屏折算；月/周/年三视图共用，
  150ms 前后沿节流（冷却期外立即翻档、期内累积期满一次结算），触控板连滑不再连翻
  数月且零丢档。
- **项目回顾「每天」档**：项目编辑五档（关闭/每天/每周/每两周/每月）与 Tauri
  `REVIEW_INTERVAL_PRESETS` 同集；回顾中心快捷档同步补「每天」（保留季度档）。
- **同步明文警告**：保存 `http://` 地址成功后常驻危险色提示行（同网段可嗅探、
  建议 https），改用 https 重新保存或断开云同步即清除；新增设置页 `warning_line` 原语。
- **状态栏字号自适应**：高度按 Argus `17 + text_growth(12,1.4)` 随字号档增长，
  默认档精确 31（几何基线不漂移），Toast 底距与几何探针同源。
- **节假日缓存**：设置页按年折叠清单（最新年默认展开），逐日显示 `M月D日` +
  休/班徽标 + 名称；范围补写接入 core 进度广播，显示准备/逐年/完成/错误四阶段文案
  与进度条，在途可取消、终态可收起。
- **登记复核**：统计热力图逐格悬停提示与首次关闭托盘提示此前已实现，本轮关闭登记；
  详情描述为全量内联渲染（无 max-h 截断），其悬浮预览按「不做超需求」登记为不采纳。

### Compose Multiplatform 壳第四轮：快速添加/详情/性能与发版硬化（apps/mobile-cmp，2026-12-14）

- 快速添加对齐 Flutter：8 档快捷操作（日期/提醒/优先级/标签/项目/图片/模板/全屏）可配置，
  工具栏/更多两段顺序即时生效；任意日期与提醒时刻、多图待挂、模板预填、完整表单
  （开始/时长/进度/重复星期/子任务）。NLP 支持 `!1-!5`、今晚/明晚、上午/下午 X点、半小时、每周X。
- 详情补齐开始日期/预计时长/进度/完成时间/重复规则；子任务按 parentId 树缩进，支持
  加子级/提顶层/转独立任务/级联删除；活动流可展开全部。
- 列表批量操作扩展（优先级/改期/移项目/加标签/状态/我的一天/收藏），状态筛选与全量标签芯片，
  逾期组一键整组顺延。
- 存活期通知点击/动作修复（StateFlow 意图通道）；持久化改后台单飞合并落盘，派生索引缓存、
  单遍计数、搜索防抖；附件单任务 20 个/25MB 上限、缩略图降采样、冲突留档剥离附件。
- 勾选框/输入框/图标钮/分割线/进度条换 Miuix 原语，弹层/轻提示动效改库内 folmeSpring。
- 新增诊断页、存储清理页、更新日志/开源组件/许可页；关于页版本取构建期常量；
  设置子页隐藏底栏/FAB。
- Android：启动器三档快捷方式、ACTION_SEND 文本/图片分享、每日摘要闹钟与开机恢复。
- 发版：release 先跑测试，签名四件缺一失败并 apksigner 复核，APK/AAB/MSI + SHA256SUMS
  附同一 `vX.Y.Z` Release；tag 口径与主仓统一。
- 终验：desktopTest 87/87（连跑两遍）、Debug 17.4MB / Release 3.27MB、parity/version 门禁 0；Release PSS 38.5MB（模拟器）。

### Rune 桌面壳 R15-5：新建抽屉滚动与终验收口（apps/desktop-rune，2026-12-14）

- 新建抽屉表单区改独立滚动（标题/底栏固定）：重复编辑器展开后内容超窗高时，
  底部「取消 / 创建」仍固定可见可点；不再出现展开编辑器就够不到提交的问题。
- 终验：check/clippy/fmt 0；120 tests ×2；`rune-parity` OK；`audit-unbounded` 0；
  release 82,671,104 B（官方 rustc 1.100.0）；20k 首帧 156/135ms、滚动 p95
  0.357ms；50k 暖机 352/347ms、滚动 p95 0.103ms（冷 I/O 763ms 单列）。

### Rune 桌面壳 R15-3：图标一次性 hover 动效（apps/desktop-rune，2026-12-14）

- 移植 Argus `icon_motion`：转动/摆动/位移/鼓一下/眨动五种动作，时长与贝塞尔
  曲线逐字对齐（Spin 420/620ms、Swing 460ms、Nudge 420ms、Pop 320ms、Blink 240ms）；
  指针进入播放一次，播完回到静止，不随 hover 状态停在中途。
- 标题栏五个工具栏图标（同步/刷新/主题/置顶/侧栏）接入；姿态按播放起点时钟
  计算并由 poll 续帧，结束后条目自动清理，静止时零动画层与零续帧。

### Rune 桌面壳 R15-2：新建抽屉完整重复编辑器（apps/desktop-rune，2026-12-14）

- 新建任务抽屉的「重复」从 6 档循环按钮改为与详情同源的完整编辑器：模式六档、
  每 N 天/周/月/年、星期多选、工作日、每月第 N 个周X、按完成日推进、结束日期/
  剩余次数；关闭抽屉草稿判脏，展开/收起不丢配置。
- 新建提交一次写全 `repeat_end_type/end_param/from_done/month_mode/nth_week`；
  详情行摘要改为完整口径（含间隔、第 N 个周X、结束条件）。

### Rune 桌面壳 R15-1：快速输入 NLP v2（apps/desktop-rune，2026-12-14）

- 新增 `src/quick_input.rs`：逐条移植 Tauri `parse-quick-input.ts` 全语法——日期
  （今天/明天/后天/大后天/今晚/明晚/周X/下周X/M月D日）、时刻（HH:mm 含全角冒号、
  时段词+X点(半)、X点半/点钟、今晚明晚X点）、**时长**（N小时/N分钟/Nh/N小时M分钟/
  半小时）、**重复**（每天/每周X/每周/每月X号/每月）、优先级、项目、标签；
  长词优先/命中互斥/未命中保原文，双端共享向量 54 条全部通过。
- 快速添加接通时长与重复：chip 可取消、落库写 `duration_minutes` 与
  `repeat_mode/after/weekdays`；`#项目`/`@标签` 未命中保留内联创建扩展。
- 新增 `logic::RepeatDraft`/`RepeatColumns` 纯函数：UI 六档（无/每天/每周/工作日/
  每月/每年）与 core 五模式显式收敛——修正「工作日」被当 core mode 3（按月）写库
  的错位；摘要含间隔、月第 N 个周X、结束条件与按完成日。

### Rune 桌面壳 R14：全量收尾——搜索/命令面板、功能长尾与热路径（apps/desktop-rune，2026-12-14）

- **上游**：Rune/rune-kit 与五个 patch 升到 `dev` `861363b`（77 commits：虚拟列表
  overscan、滚动条样式可配、输入插入符、a11y/渲染修复）；`Cargo.lock` 按 git source
  重生成，干净机器照常解析。
- **全局搜索**：改为 GPUI 同款卡片（卡宽 560 / 顶部 84 / 输入行 44 / 结果行 40 /
  结果区 360 / 空态 140 / 底栏 32），卡内输入框 + Esc 键帽 + 结果数；`Ctrl+K` 打开
  空态浮层（清空关键字仍保留卡片），`Ctrl+F` 仍聚焦标题栏搜索框。
- **命令面板**：最近任务置顶；28 条命令按「动作 / 视图 / 页面 / 设置与导航」四组
  稳定排序并渲染分组头，结果区高度 380。
- **壳层**：普通 Toast 统一 5 秒停留；标题栏换真实品牌图标（与 Tauri/移动端同源
  `app-icon.png`；解码前保留圆环兜底）；折叠 rail 中段可滚动并列出全部项目与保存
  筛选器；表格表头行内距 4；Tooltip 最大宽 420；日期选择器时/分可键入（clamp
  0–23 / 0–59，步进与文本双向同步）。
- **功能**：日历右栏与议程任务行右键菜单；活动流解析字段 diff（「字段 旧→新」，
  加载更多后显示全部已拉取条数）；云端未缓存附件「立即同步」、开启「改后即同步」
  后写路径 2 秒静默窗自动推送；同步历史四档筛选（全部/增量/仅推/仅拉）；每日摘要
  任意 HH:mm；明文导出「不含已删除行」开关；首次关闭到托盘发一次系统通知。
- **导入**：CSV/ICS 导入改为 core 后台任务（`start_csv_import_job`），弹层显示
  已处理/总行数并可取消；结束后按 stats/错误/取消三态收口。
- **性能**：`TaskRef` 预计算截止文案与「我的一天=今天」（跨本地零点主动重建基线
  行，文案不回滞），列表/表格/看板行渲染共用帧级 `now`，删除每可见行多次
  `chrono::Local` 与逐行格式化。
- **工程**：`audit-unbounded` 扫描范围纳入 `apps/desktop-rune/src`（农历表标注
  `bounded-by-data`，违例 0）；`rune-parity` 增补 Rune 独有 `digest_api::parse_hhmm`
  白名单；无头用例 99 → 105。

### GPUI 桌面壳第 29 轮：置顶钮、分段控件与原语几何（apps/desktop-gpui，2026-12-14）

- **标题栏置顶（Argus 1:1）**：补第 4 个窗口按钮——`window_pin.rs` 走 Win32
  `SetWindowPos(HWND_TOPMOST/NOTOPMOST)`（NOMOVE/NOSIZE/NOACTIVATE），与 Argus
  `keep_on_top` 同路径；46×32 pin 图标，开启转强调色，`aria_toggled` +
  `accessibility_id("caption-on-top")`；`settings.always_on_top` 落盘并在启动恢复，
  非 Windows 宿主不画钮。新增 `scripts/pin-probe.ps1` 真机取证（启动非置顶→点击→
  `WS_EX_TOPMOST`→落盘→重启恢复→再点取消），168 DPI 实测 `PIN_PROBE_OK`。
- **分段控件**：纯图标选项按自身无障碍标签挂 500ms tooltip（图标不自明）；新增
  `segments_at_epoch`，视图模式分段接页面序号——命令面板/快捷键在离页期间改选中，
  回页首帧直接落位，不再从旧位置滑入；页内点选仍保留 250ms 滑动。
- **原语几何对齐 Argus**：侧导航 icon-label 间距与内边距 8→12、项目间距 2→4；设置行
  图标 16 muted→20 ink；品牌字去 semibold、左距 16；输入框/搜索框聚焦 2px 强调底线
  移到无 border 外层（不再被描边盖掉下半截），输入框底直接吃半透明 control（与按钮
  同源）；页签「⋯」改 32 方形 tool_face，菜单新增右下锚点（`Side::Below`）；提示卡
  离指针 12px；进度线轨道 accent 16% + r2；可排序表头 hover 只换底不染字。
- **审计登记（不宣称完成）**：表格行级 Tab 停靠（需先做表级 roving focus）、
  弹层「入场未播完即关闭」姿态接续、菜单失焦/滚动跟随、选择浮层焦点归属、状态栏
  字号自适应；Tauri 功能面残余：云端孤儿附件逐项删除、主密码迁移后一键重启、
  DEV 播种确认、日历滚轮、热力图提示等 12 项列入 `docs/18ad` §2.3。

### Rune 桌面壳 R13：三路审计收口——P0/P1、性能与自定义主题（apps/desktop-rune，2026-12-13）

- **功能 P0**：项目编辑器新增「回顾周期」五档（关闭/每周/双周/每月/每季度），新建项目
  也能一次开启，回顾中心不再是 Rune-only 用户的死入口；落库走
  `project_review_api::set_project_review_interval`（开启补 last_at、关闭清暂缓）。
- **功能 P1**：快速添加统一入口 `open_quick_add`——列表视图聚焦快加框，看板/日历/
  表格/矩阵与命令面板/托盘/全局热键/页头「更多」改为直接开新建抽屉；项目删除增加
  未完成任务拦截与 5s 撤销窗口（乐观摘行、到期才软删、toast 可撤销）；子任务支持多层
  嵌套（DFS 缩进）与「添加子级 / 上移一级 / 转为独立任务 / 删除」行菜单；新建抽屉
  关闭时按打开基线判脏，弹「放弃这份草稿？」；备份恢复新增原生文件选择，选择/手输
  路径都先解密预览再确认覆盖。
- **安全交互**：不可逆操作统一 5 秒冷静期确认弹层（确认钮倒计时禁用），接入备份恢复、
  以本机为准重置云端、同步密钥 v1→v2 升级、云端孤儿附件删除。
- **自定义主题**：外观页新增主题列表 CRUD（名称/浅深基底/12 色强调色/实时预览/删除
  二次确认）；`Palette::with_accent` 同步覆盖 accent/selection/on_accent（按线性亮度
  选字色）并重建 kit；列表与激活项存 `rune_settings.json`。
- **描述悬浮预览**：详情描述展示态封顶 256 并在块内滚动，停留 0.3–3 秒（默认 0.8，
  设置可调/可关）后弹全量浮层，仅内容确有溢出才弹。
- **同步徽标**：同步引擎改接 core `ProgressSender`，标题栏进行中显示阶段文案 + 百分比
  + 取消钮（`request_cancel`，已传部分保留）。
- **年视图农历**：标题叠加农历年名，迷你月历初一蓝杠/春节红杠（关农历不显示）。
- **批量条**：补齐「完成/未完成」「收藏/取消收藏」动态钮与改期菜单（今天/明天/下周一/
  清除截止，保原时刻、零点归 18:00）。
- **性能**：表格可见索引按 rows_gen 缓存 `Rc`；四象限/时间轴/统计逾期计数缓存；
  时间轴改 `task_refs` 且只存下标不克隆标题；统计项目/优先级兜底单遍聚合；快照新增
  `project_index`，行内项目名与关联任务 O(1)；看板 group_keys 改 Rc；附件缩略图/失败
  哈希有界（48/128）。
- **原语对齐 Argus**：菜单进场只淡入 167ms、关闭即时、分组间距 9/9→4/4；键帽
  stroke_strong+ink；开关文案 13px；勾选完成态 13px+background；亮色分段胶囊 8% 阴影；
  工具栏/窗控图标 ink + control_hover；Toast `role=alert`；状态徽标 `my(-2)`；回收站
  虚拟列表补 4px 常显拇指；搜索/命令面板补 `role=dialog` + `modal_trap`；设置页输入框
  统一 32 高/px10/r4 并去掉双重内框。
- **测试**：`cargo test --lib` 95 → 99（`due_on_day`、`flatten_subtasks`、
  `custom_accent_overrides_palette`、冷静期倒计时兜底）。

### Rune 桌面壳 R12：P2 长尾——全站滚动条/回收站撤销/命令面板最近任务（apps/desktop-rune，2026-12-13）

- **上游**：Rune / Rune Kit 升 `c849129`（本机 cargo 缓存最新 checkout；七个 git source
  同 rev，零 API 适配）。
- **全站滚动条**：新增 `scroll_with_bar` / `ScrollWithBar` 原语（Argus 口径：10px 透明槽、
  4px 拇指、hover 6px、最短 17px、常显），接入设置/关于/详情/看板/四象限/日历五块/
  回顾三块/统计/命令面板/搜索/侧栏/标签/筛选器/CSV 预览/批量标签 25 处；虚拟列表保留
  自绘拇指。
- **回收站撤销**：彻底删除/清空改 5s 延迟提交（`PendingPurge` + 代次定时器），toast
  撤销窗口内只重载不写库，到期才 `purge_ids` 物理 DELETE；清空整批单笔提交。
- **命令面板**：新增「最近任务」组（`updated_at` 降序前 5、过滤软删），回车回待办页
  打开详情；`Ctrl+K` 文案修正为全局搜索。
- **统计**：新增「星期分布（已完成）」卡（core `by_weekday`，首帧快照兜底缓存）。
- **其它**：清单空态「新建任务」；关于页「技术栈」；设置「冲突记录」未处理计数胶囊；
  项目上级候选排除自身与后代并显示祖先路径（防成环）；开关拇指关闭态 hover 12→14；
  Toast 宽度随视口钳制；详情面板宽度上限取窗口 45%。

### 原生组件收口与官方响应式：NSH 桌面壳第 11 轮（apps/desktop-nsh，2026-12-13）

- **侧栏导航**：手搓行改官方 `NavigationRail` + `NavigationRailItem`（`Badge` 角标、
  header 折叠钮），项目/标签树按业务行保留色点语义。
- **外观页**：主题三档手搓按钮组改官方 `TabRow` + `Tab`；新增「界面缩放」
  `SliderPreference`（80–110%，keyPoint 吸附，`ThemeScope.globalScale` 弹簧跟随，
  松手落盘 `orbit_ui_scale`）；新增强调色 `ColorPalette`（7×12 网格 + HEX + 预览）
  写入 `ThemeScope.tokens.primary/on-primary`（`readableOnColor` 按相对亮度选字色），
  偏好键 `orbit_accent`，可一键重置跟随主题。
- **响应式三档**（对齐 nsh-miuix `responsive.rs` / `AdaptiveUtils.kt`）：≥1200 展开侧栏、
  840–1199 强制图标栏、<840 隐藏侧栏改底部官方 `NavigationBar`（我的一天/今天/收件箱/
  全部任务/设置，`iconWithSelectedLabel` + 角标）；窄窗在页头「更多」补位最近 7 天 /
  收藏 / 项目·标签子菜单（`DropdownMenuSub`），折叠钮只在可展开档出现。
- **功能补齐**：提醒行「推迟」10/30/60 分钟（core `reminder.snooze`）；附件可点开预览
  （`attachment.read` → `data:` URL 交 `Image`，非图片与解码失败各有提示）；重复规则补
  结束条件（永不/按日期/按次数 + 7/30/90/365 天后 + 3/5/10/20 次）；新建项目/标签与
  设置改色统一走官方 `ColorPalette`。
- **验证**：`nsh check` 0；无头用例 12 → 17（外观主题、三档响应式、提醒推迟、附件预览、
  重复结束、项目色板 HEX 行）全绿；`nsh-parity` 功能与流程门禁保持 0；打包冒烟升级为
  「boot 真落库」判据（`settings.json` + `orbit.db` 出现才算过，防「活着但停在启动失败页」），
  打包版主窗经 `PrintWindow` 留证。

### Rune 桌面壳 R11：功能 P1 清零与壳层原语对齐（apps/desktop-rune，2026-12-13）

- **上游**：Rune / Rune Kit 升 `a75c68a`（DX12 SIMD32 字形、缓存 backdrop filter、
  memo/虚拟列表预算、a11y 节流；17 个提交零 API 适配）。
- **筛选**：列表状态筛选改多选位集——全部 / 未完成（派生档）/ 待办 / 进行中 / 已完成
  可连选，三项全选归零等同全部，菜单原地重开支持连续勾选。
- **同步配置**：补定时同步开关、五档间隔（10/30/60/120/360 分钟）、修改后立即同步、
  请求超时输入，落 core `sync_config` 同名字段。
- **新建抽屉**：补状态三档 / 开始日期 / 预计时长 / 单条提醒（含持续开关）；视图默认
  对齐 Tauri（今日·近 7 天截止 18:00、我的一天打标、日历选中日为开始）；模板菜单改为
  payload 预填抽屉（不再跳过表单直接落库）。
- **看板/分诊/回顾**：看板空态补「新建任务」；分诊补明天 / 清日期 / 优先级循环 /
  撤销栈（LIFO 原位置插回，删除走底部撤销提示同通道）；项目回顾中心补「开始回顾」
  （按项目含子项目归集三步向导，完成标记已回顾）。
- **今日条**：新增今日上下文条——今日已达成 N 项 + 今日已排 X / 预算 Y（容量三档
  着色 + 预算输入即时生效并落偏好）。
- **撤销**：Ctrl+Z 升级为字段级撤销（due/start/priority/done/favorite/my_day 六类，
  30 条 LIFO 有界），栈空再走删除撤销。
- **壳层原语**：表单输入框去 plain 统一 boxed field（标签编辑/筛选器/同步表单）；
  开关对齐 Argus（26px 开/关文案 + 40×20 轨道 + 拇指 12×12↔17×14）；模态/抽屉收进
  常驻宿主播 167ms 退场（scale .96 + 淡出）；设置标签列 180→132；键帽四边描边。
- **登记未做**（docs/19 §21.4）：全站 overlay 滚动条原语、开关 hover 尺寸增强
  （需 group size 动画）、表头 px4/详情 45% 上限/Toast 卡几何/菜单描边/图标一次性
  动效/status 徽标负边距/resize 键盘操作等 P2 长尾。

### 功能与发版链：NSH 桌面壳对标补齐（apps/desktop-nsh，2026-12-13）

- **提醒**：详情/新建可编辑一次性与持续提醒（1 小时/今天 18:00/明天 09:00/持续档）、删除；
  20s 轮询 `list_due_reminders → advance_fired_reminder` 并弹系统通知，通知点击直达任务；
  新增通知授权开关与通知历史（读取/清空）。
- **重复/开始日期**：详情支持每天/每周/每月/每年与开始日期档位，写回 core 重复引擎。
- **管理面**：设置页新增模板 CRUD + 套用（标题/优先级/截止偏移/子任务）、保存筛选器
  7 键编辑 + 页头套用、标签改名/改色/删除、项目编辑/归档/恢复/删除与归档项目区。
- **同步/备份**：WebDAV/S3 配置保存、同步加密会话（设置/解锁）、连接测试、立即同步、
  同步历史、断开；全量备份导出（本地/云端副本）、列表、预览、恢复、删除与偏好开关。
- **导入导出**：CSV/ICS 四预设预览 + 可取消导入作业（进度轮询）；ICS / 明文 JSON /
  明文 CSV 导出到 `<数据目录>/exports/`。
- **附件**：内容寻址添加（Picker 字节）/列表/删除/读取，单文件 20MB 上限。
- **统计**：`stats.aggregate` 单次往返渲染年度热力图（年份切换）+ 连续完成 + 项目/
  优先级/星期分布。
- **系统集成**：托盘（显示/新建/退出）、系统通知、通知历史、主题（系统/浅/深）。
- **发版链**：`pnpm bump` 纳入 `apps/desktop-nsh/nsh.json`（version/build）与发版护栏
  交叉断言；release.yml 新增 `nsh-windows`（nsh package + 启动冒烟）与
  `publish-nsh-manifest`（`latest-nsh.json` 单点合成，不覆盖 Tauri 清单）；CI 新增
  `nsh-shell` job（check + 无头回归）与 perf-gate 的 `nsh-parity` 功能/流程对标门禁。
### 新增：双壳 UI 偏好共享镜像（Tauri ↔ GPUI，2026-12-13）

- **core**：新增 `ui_preferences_api`（应用数据目录 `ui_preferences.json`）：键值合并写
  （`None` 删除、未知键保留）、`updated_at` 防时钟倒流、损坏隔离 `.corrupt-*`、原子写；
  4 个单测覆盖合并/删除/防倒流/坏档。
- **Tauri**：新增 `ui_preferences_read` / `ui_preferences_merge` 薄命令；`main.tsx` 在
  主题/字体初始化与 React 挂载前 hydrate；20 个白名单键 300ms 合并镜像 + `beforeunload`
  补写；浏览器 mock 同步实现。首次启用镜像（无 `synced_at`）先导出本地、不导入，避免
  覆盖既有主题。
- **GPUI**：`settings.rs` 增 `SHARED_KEYS` 与纯映射（主题含自定义主题、字体/字号/字重、
  视图/排序/隐藏完成/日历口径、描述预览、提醒间隔、未分组、折叠段）；`load` 按 settings
  文件 mtime 与共享 `updated_at` 对账，`save` 合并导出。空主题/空 accent/空可空字段不导出，
  防止首次迁移清掉另一壳已有值。
- **门禁**：`ui-entry-parity.mjs` 同时校验 20 个共享键两侧同集；`parity-report` 9/9。
- 验证：core 4 passed / GPUI `pure_logic` **106 passed** / vitest 4 passed（全量 839）/
  Playwright **86 passed** / typecheck 0 / Tauri `cargo check` 0 / clippy 0。

### 修复：Tauri 发布链测试覆盖 Rune 三平台作业（2026-12-13）

- `release-workflow.test.ts` 的 `needs: [audit, ci]` 计数由 2 更正为 5（GPUI ×2 + Rune ×3），
  `[audit, ci, desktop]` 保持 3；此前 Rune 发版链上线后该断言假红。

### 优化：GPUI 设置卡与跨壳入口（apps/desktop-gpui，2026-12-13）

- **设置卡列结构**：`label_cell` 统一为 20px 图标列 + 标题/说明两行，标题到图标/
  说明由 `setting_meta` 集中登记（约 90 项，未知标题回落齿轮）；`input_row` /
  `segmented_row` 全部自动继承；强调色、跟随系统强调色、同步账本三处手搓行补同源
  图标；平台能力 5 行差异清单从 68px 行移到整宽 body 块，修复跨行溢出。
- **跨壳 UI 入口门禁**：新增 `perf-metrics/ui-entry-parity.mjs`：Tauri 13 个设置
  分类 ↔ GPUI 13 个设置分区（同步与备份拆两页、DEV 测试数据在诊断内均写明）、
  Tauri 命令面板 5 条顶层路由 ↔ GPUI `Page`；已接 CI `perf-gate`，`parity-report`
  升至 9/9。
- **Tauri 去留决策**：保留 Tauri 作为 macOS/Linux 跨平台与签名更新链回退壳；退出
  条件为 `gpui-shell-unix` 双平台 CI 绿 + 签名 GPUI Release 实测 + macOS/Linux
  安装/IME/读屏/托盘验收，三项未闭环前不删除、不做功能分叉。
- **包体 A/B**：thin **60,856,832 B** vs fat **59,411,968 B（−2.37%）**；fat 的
  20k WS/private 稳定 +10.5/+11.7MB（114.5/111.1MB，超 110MB 目标），按
  「体积降 ≥2% 且首帧/p95 不劣化 >10%」判据回退 thin；`panic=abort` 因 GPUI
  用 `catch_unwind` 维持窗口存活不可用，`opt-level=s` 牺牲帧时间不采纳。

### 优化：GPUI 计划表续批（apps/desktop-gpui，2026-12-13）

- **勾选框视觉**：通用勾选框按 Argus 收口为 18×18 / 4 圆角 / 2px 描边，完成态
  accent 实底 + 白勾（原 20×20 弱化灰）；表格视图 `CHECKBOX_SIZE` 与
  `TITLE_INDENT` 同源跟随，列表/表格切换行首不再跳。
- **输入占位统一 faint**：gpui-component 每次渲染都把主题 `muted_foreground` 投影进
  `InputEditorStyle`，逐 state 覆写会被冲掉；主题映射改取 `faint`，61 处
  `InputState::new().placeholder(...)` 零改动统一落地 Argus 占位观感。
- **页内弹层动效统一**：帮助、评论、项目编辑三个弹层与确认弹层同口径——遮罩
  167ms 淡入 / 100ms 淡出，卡面 96%→100% settle 入场、167ms 回缩退场，退场
  100ms 后卸载；评论卡补上此前缺失的卡面入场。
- **单实例心跳/看门狗留痕**：首实例 UI 主循环每 2s 写 `singleton.heartbeat`，第二
  实例启动时读心跳，超过 15s 判定首实例可能卡死并在 `app_log.log` 留 warn 后再
  尝试唤起；正常退出清理心跳；`single_instance::heartbeat_stale` 纯函数 + 用例。
- **DEV 测试数据 UI**：设置-诊断分区新增「测试数据（仅开发构建）」：300 / 1,200 /
  5,000 三档 + 清除，走 core `dev_seed_api`（幂等、先清上一批、不碰手工数据），
  release 构建整段不编译。
- 测试：`pure_logic` 102 → **103 passed**（新增心跳陈旧判定）。

### 优化：GPUI 对齐计划表落地（apps/desktop-gpui，2026-12-13）

- **快速添加相对提醒**：新建抽屉有截止时间时补「截止当天 09:00 / 截止前 1h·30m·15m」
  四档，同刻去重；`relative_reminder_options` 纯函数 + `pure_logic` 用例。
- **未分组虚拟项拖拽**：未分组并入项目可见序列（默认最前），拖拽记录前驱项目 id 到
  `settings.json.ungrouped_after`，重启恢复；插入下标/前驱计算抽
  `logic::ungrouped_insert_index` / `ungrouped_predecessor` + 用例。
- **标题栏同步时间**：同步配置加载后记录 `last_synced_at` / 自动间隔，tooltip 显示
  「上次 / 下次」；成功同步后刷新；`logic::next_sync_at` 覆盖未开启/非法间隔。
- **设置行高**：`ui/settings.rs` 行高 44→68（Argus 设置卡片档），89 处 `row_frame`
  调用点同源；设置页截图目检无溢出。
- **无障碍**：确认弹层关闭后把焦点归还打开前的触发钮/行（打开时记录
  `window.focused`，下一帧恢复）；任务/表格复选框补稳定
  `accessibility_id("task-checkbox-<id>")`（UIA AutomationId）；UIA 探针改为
  轮询 + 按数值 id 查库，复验 `action_ok=True / db_action=True`。`toggle_state=missing`
  是任务完成后行被重排移出可见窗，不是动作未到壳层。
- **性能基线**：`perf-metrics/baselines.json#gpui.measured` 入账 20k/50k/100k、
  隐藏/唤醒、exe/安装包实测，注明来源 18ac §5。
- **性能门禁**：新增 `perf-metrics/gpui-gate.mjs`，20k/50k/100k + 隐藏/唤醒 + 包体
  必须同时有 measured，阈值收紧到 20k ≤500ms、50k ≤600ms、p95 ≤2ms、WS
  20k/50k/100k ≤110/150/180MB、隐藏 ≤120MB、唤醒 ≤100ms、exe ≤70MB、
  installer ≤20MB；已接 CI `perf-gate`（本机 `GPUI_GATE_OK（12 项）`）。
- **CI**：`gpui-shell-unix` 的 Linux 依赖补 `libxkbcommon-x11-dev` / `libxcb-randr0-dev` /
  `libxcb-xkb-dev` / `libasound2-dev` / `libpulse-dev`（对齐 WSL 实编链路）。

### 修复与交付：GPUI 对标检查与第 28 轮收口（apps/desktop-gpui，2026-12-13）

- **发版链（P0/P1）**：修复 Windows 安装包构建命令的相对路径被二次拼接（GPUI 发版必然
  失败）；`dry_run` 不再跳过 GPUI，三平台照常构建+安装冒烟、仅上传/清单收紧；macOS/Linux
  发布作业改等 `desktop` 先建 Release（消除上传 404 竞态）；Windows 发版构建回走
  `build_gpui.bat`；`SHA256SUMS` 收尾等待 GPUI 清单。
- **应用内更新**：检查与安装统一读 `latest-gpui.json`（此前检查读 Tauri `latest.json`，
  会「提示有新版本、点安装却说已最新」）；安装启动失败回传 UI；macOS/Linux 替换失败
  自动回滚旧版本；NSIS 安装/卸载前等待（静默 10s 后结束）运行中的旧进程。
- **诊断与崩溃留痕**：启动即写 `logs/app_log.log`（4MB×5 轮转）并安装 panic hook 写
  `logs/crash.log`（1MB×2），与 Tauri 壳同口径；设置页日志清单按修改时间倒序、上限 20 条。
- **数据安全**：同步冲突载荷损坏时禁止展开/恢复（仅可忽略）；设置 JSON 损坏时抢救
  device_id 并留档 `.json.corrupt`（云同步身份不再被静默重置）；CSV/ICS 导入先按 stat
  体积预检；恢复预览显示备份来源设备。
- **交互对齐 Argus**：命令面板/全局搜索 ↑↓ 高亮自动滚入可视区；命令面板/搜索/快捷键
  帮助补 Dialog 语义与焦点陷阱，帮助正文限高滚动；日期选择器支持方向键/Home/End/Enter；
  表头双击按内容自适应列宽（兑现「自动调整」提示）。
- **维护与动效**：启动 15s 后投后台常规维护（WAL/附件 GC/日志 TTL，不 VACUUM）；
  主题切暗色时关闭 Mica（Tauri `use-mica-effect` 同口径）。
- **对齐度校验机制**：新增 `apps/desktop-gpui/scripts/parity-report.mjs`（版本单一源 /
  CI 双平台 job / 三平台发布与安装冒烟 / NSIS 卸载保留数据 / 更新清单与公钥同源 /
  清单平台键与 updater 查找键 / 跨壳能力），接入 CI perf-gate，8 项全绿。

### 修复与交付：GPUI P2 残余清零（apps/desktop-gpui，2026-12-13）

- **IME 组合守卫**：9 处 `PressEnter` 提交点（每日容量/快速添加/主密码/详情标题/新建项目/
  抽屉标题/子任务/新标签/全局搜索）以 `InputState::is_composing()` 拦截，中文候选提交
  不再误触发本地提交动作。
- **文本原生可选**：详情 Markdown 预览的无链接行改 `gpui_base::SelectableText`，复用根
  `TextSelectionLayer` 支持拖选、双击选词与 Ctrl+C 复制；含链接行仍走可点击的
  `InteractiveText`。
- **高对比度**：Windows `SPI_GETHIGHCONTRAST` 检测后切 `Palette::high_contrast_palette`
  （纯黑白文字/描边、不透明表面），主窗同时退 `Opaque` 背景（不叠 Mica）；系统档位变化
  时调色板即时跟随，窗口背景待重启切换。单测断言正文/次级/弱化文字对背景 ≥7:1。
- **焦点陷阱**：确认/日期之外，评论、项目编辑、新建抽屉、标签管理、保存筛选、周回顾、
  规划今天 7 处卡面补 `focus_trap`，Tab 不再逃出弹层。
- **验证**：`cargo check` 0、`clippy --lib -D warnings` 0、`cargo fmt --check` 0、
  `pure_logic` 97 passed（新增高对比度对比度用例）。

### 修复与交付：GPUI P0/P1/P2 审计整改（apps/desktop-gpui，2026-12-12）

按用户给出的三平台替代审计逐项落地（P0-1 CI / P0-2 发布链 / P0-3 平台能力 / P0-4 无障碍 /
P1 数据安全与 UI / P2 打磨）：

- **CI（P0-1）**：`gpui-shell` 与 `gpui-shell-unix` 的测试输出改为 `tee` 到
  `pure-logic.log` / `ui-behavior.log`，失败时上传 artifact（未登录也能拿到失败用例与 panic）；
  unix job 加 `RUST_BACKTRACE=1` 与 `--nocapture`；`ui_behavior`（`--features ui-test`）正式进 CI。
  Linux 失败根因仍未定位：WSL Ubuntu 24.04 同代码 `pure_logic` **96/96 通过**，需下一次 CI artifact。
- **单实例（P0-3）**：Linux/macOS 从 no-op 改为 `$XDG_RUNTIME_DIR`（或临时目录）Unix domain socket：
  首个实例监听并经原子标记唤起主窗，第二实例发 `activate` 后退出；崩溃遗留 socket 自动回收。
- **平台能力透明化（P0-3）**：设置-数据新增「平台能力」行，明确关闭到托盘（macOS/Linux 退化为
  最小化）、关机提醒（仅 Windows 系统计划通知）、全局热键（Wayland 不可用）、系统强调色（仅 Windows）；
  通知/快捷键卡同步加注。热键 Wayland 会话改为显式告警，模块注释漂移修正。
- **无障碍（P0-4）**：列表行/表格行/看板卡补 `Role` + `aria_selected` + `tab_index(0)` + 焦点环 +
  Enter/Space；勾选框补显式 `AccessibleAction::Click`（UIA TogglePattern 不再依赖合成鼠标事件）、
  Tab 可聚焦、Space/Enter 切换；Toast 补 `Role::Alert` + 合并标题/正文的 aria_label（live region）。
- **弹层（P1）**：项目编辑 / 评论 / 周回顾 / 日期选择 / 新建抽屉的卡面点击改为真正
  `stop_propagation`（此前空 listener 不是吞事件，点卡片空白会误关）；卡片补 `Role::Dialog` 与 Esc；
  根层 Esc 兜底按「确认 → 日期 → 评论 → 项目编辑 → 周回顾 → 规划 → 标签 → 筛选 → 新建」顺序关闭；
  新建项目 Esc 从「提交」改为「取消并清空」。
- **数据安全（P1）**：自动备份补齐 `schedule_minute` / `schedule_weekday` / `schedule_day_of_month` /
  `schedule_month`（小时/周/月/年选择器，保存时按 core 校验并重算下次运行）；恢复预览补全表计数、
  任务存活/完成/回收站统计与前 5 条样例；恢复改为「两段确认 + 5 秒冷静期」，schema 不一致必须
  单独勾选「已知晓并强制导入」，不再自动强制。
- **P2 打磨**：Markdown 链接可点击（`InteractiveText` + 系统浏览器）；系统主题实时跟随；
  冲突详情补字段级 diff（字段/本机被覆盖/云端胜出）；明文导出加「未加密」二次确认；诊断页补
  版本/设备 ID/系统；看板列截断时给「在列表中查看」出口；取消归档加确认；重复间隔补 ± 步进；
  详情描述补一键复制；日期快捷档补「今晚 / 一小时后」；详情栏宽度文档校正为 300–560。
- **性能基线**：`perf-metrics/baselines.json` 新增 `gpui` 段（20k/50k 首帧、空闲 CPU、隐藏驻留、
  render p95 阈值），由 `scripts/perf-probe.ps1` 本机回写 `measured`；growth-curve CI 不消费。

### 交付：Rune 桌面壳 R10 最新框架与性能/视觉收口（apps/desktop-rune，2026-12-13）

- **框架升级**：Rune/Rune Kit pin `82bf855` → `ea50a8f`（上游最新，794 个提交；
  仅 3 类 API 漂移：`IntoMemoKey`/`IntoTextStr`/`PopupRowMetrics.selected_fill`）；
  `Cargo.lock` 记录 git source，`pnpm bump` 与 release 链路不变。
- **性能**：搜索/筛选 120ms 防抖 + 快照基线行缓存（`TaskRef` 标题/状态改 `Arc<str>`，
  50k 行重建零字符串复制）；看板项目/标签分组一次建索引；议程改虚拟行并对齐可见过滤；
  写路径单飞重载 + 写序号丢弃过期快照（N 次写最多 2 次全量装载）；日历 `by_day`、
  统计近 7 天/首帧热力图缓存；回收站虚拟化；矩阵一次分桶；表格索引 Rc 共享。
- **视觉/原语**：自绘窗控贴右上角 32 高（关闭钮固定 Windows 红）；统一 32/13px 动作钮；
  勾选框未勾选 card 面 + hover 强调描边；Toast Success 转主题蓝；开关 off 透明底+描边；
  标题栏同步钮已配置即一键同步、未配置跳同步分区；侧栏跨 section 单条弹簧指示条。
- **发版链路**：修复 Tauri latest.json 收尾清理误删 `Orbit-Rune_*.sig` 导致
  `latest-rune.json` 合成 404 的 P0；`rune-parity.mjs` 增 6 项硬门禁（签名保留/
  三平台键/updater 键/CI 作业）与 Markdown 对标报告（Job Summary + artifact）；
  CI 新增 `rune-shell` 作业（check --all-targets / fmt / clippy / test）。
- **验收**：check/clippy/fmt 0；`cargo test --lib` 82 passed；详见 docs/19 §20.5。

### 交付：NSH 桌面壳首版（apps/desktop-nsh，2026-12-13）

按 [`docs/21`](docs/21_nsh-desktop-plan.md) 落地 Native Shell 0.9 + nsh-miuix 0.1.5 桌面壳：

- **数据桥**：`ext/orbit-native` 的 `OrbitCore.request(route, body)` JSON 路由直连
  `orbit-core`，共用同一 SQLCipher 库/主密码/设备标识；TSX 不写业务。
- **壳层**：自绘 48 标题栏 + 184/48 侧栏 + 列表/详情；智能视图、项目/标签、分组列表、
  快速添加、完成/删除撤销、搜索、我的一天/收藏。
- **视图**：表格/看板/日历/四象限/统计/回收站/设置；<760pt 详情整屏、≥760pt 右侧 348。
- **验收**：`nsh check` 0；`nsh test` 4/4（boot / 创建 / 快速添加 / 布局切换）。
- 未接登记：同步/备份/提醒调度/托盘/通知/自动更新（docs/21 §6）。

### 交付：Rune 桌面壳 R9 发版链路与对标机制（apps/desktop-rune，2026-12-13）

按 [`docs/19`](docs/19_rune-desktop-plan.md) §19 执行：发版流程全面看齐 Tauri/GPUI，
并建立功能与流程的对标校验机制。

- **发版链路**：`pnpm bump` 纳入 Rune（`Cargo.toml [package]` + `Cargo.lock`
  `orbit-rune`/`orbit-core`，七处清单 + 四个 lock）；`release-consistency` 测试独立
  交叉断言；`release.yml` 新增 `rune-windows` / `rune-macos` / `rune-linux` 三平台
  作业与 `latest-rune.json` 单点合成；安装包由 `build-installer.ps1` +
  `orbit-rune.nsi` 生成（侧装 `%LOCALAPPDATA%\Orbit Rune`，`-Replace` 覆盖
  `orbit.exe`），CI 强制 install → `/UPDATE` → uninstall 三段 smoke。
- **应用内更新**：新增 `updater.rs`（与 GPUI 同语义）：`latest-rune.json` → 下载 →
  minisign 验签（trusted comment 版本一致）→ NSIS `/UPDATE`（macOS 替换 `.app`、
  Linux 替换 AppImage）→ 退出本进程；关于页「检查更新 / 下载并安装」接真实链路，
  发布页保留为兜底；`ORBIT_RUNE_UPDATE_MANIFEST` 可切通道做 A/B。
- **对标校验机制**：`perf-metrics/rune-parity.mjs` 一次输出两段报告——功能（Tauri
  命令体 core API vs Rune 同域调用差集，47+9 项白名单逐条写明另一侧由什么覆盖）与
  流程（版本清单/发版护栏/三平台作业/latest-rune/audit/安装包/文档/默认清单一共
  14 项）；接入 CI `perf-gate`，本地同一入口。
- **功能长尾**：项目侧栏拖拽（同级重排 + 横向嵌套/提升、拒绝拖入自身子树、逐项
  `sort_order` 落库）；子任务行内重命名；规划今天排程偏好（工作/午休时段、粒度、
  默认时长、含逾期，保存即重排）；通知分区「今日摘要预览」；日历设置「更新三年」
  节假日；详情面板 `Ctrl+V` 粘贴剪贴板图片（PNG 字节内容寻址入库）；侧栏项目/
  筛选器选中条改绝对弹簧条。
- 测试 70 → **78 passed**；登记余项：`TaskRef` 标题去克隆（性能微优化，20k 首帧
  仍 <60ms）与侧栏「跨 section 连续滑移」（视图/项目/筛选器各自已有绝对弹簧条，
  跨区连续变形未做），见 docs/19 §19.5。

### 交付：Rune 桌面壳 R8 增量对齐（apps/desktop-rune，2026-12-12）

按 [`docs/19`](docs/19_rune-desktop-plan.md) §18 关闭 R7 登记未做项：

- **字号/字重五档**：`theme::style` 全局缩放（字号乘倍率、裸文字跟随字重档，显式
  MEDIUM/SEMIBOLD 保持绝对值），外观页两行档位即时生效并落盘；344 处文本样式统一走
  缩放入口。
- **分段滑块原语**：新增 `ui::widgets::segmented`（`rune::text::measure` 量宽、Argus
  浮起胶囊 + 250ms 弹簧），设置 5 处 / 日历档 / CSV 预设 / 重复模式 / 提醒间隔全站化。
- **提醒**：轻提示标题 + 动作（查看 / 推迟 10·30·60 分钟，删旧建新沿用持续提醒属性）；
  详情提醒行内编辑（时间 + 持续提醒开关 + 6 档间隔）；相对截止档（结束时 / 09:00 /
  前 1h·30m·15m），系统通知与站内入口共用 core 语义。
- **日历**：月/周右栏 260 固定任务清单 + 空态 + 按日新建；「按截止 / 按开始」日期口径
  切换并持久化；选中日高亮与今天强调并存。
- **重复**：结束条件（永不 / 按日期 / 按次数）、每月第 N 个/最后一个周X、按完成日推进
  全字段经 core 落库与回读。
- **视觉**：关于页四页签（应用信息 / 更新日志 / 开源许可 / 开源组件）、菜单关闭 167ms
  逆形变（`El::child_exit` 常驻宿主）、spinner 改 36 点轨道 + 90° 亮弧。
- **附件**：图片附件 22×22 缩略图 + 820×600 lightbox（Esc/遮罩关闭，`ImageCache`
  内容寻址解码，跨任务复用）。
- 登记未做（docs/19 §18.4）：侧栏跨 section 滑移指示条、附件粘贴、`TaskRef` 标题去克隆。

### 交付：GPUI 8 条全面替代判据落地（apps/desktop-gpui + orbit-core，2026-12-12）

按 [`docs/18ab-gpui-total-replacement-audit.md`](docs/18ab-gpui-total-replacement-audit.md) 盘点并执行用户给出的 8 条「真正对齐」判据：

- **100k 无截断**：解除首屏 50k 硬截断（`SNAPSHOT_TASK_LIMIT=100_000`，core 种子上限同步 100k）；
  新增 `verify_snapshot` 探针验证 100k 装载 98,001 条存活行、搜索/完成态筛选/六档排序/core 统计一致。
- **描述搜索修复**：首屏快照改走 `list_todo_tasks_with_description`，不再把 `description` 裁成 NULL；
  此前 GPUI 内存搜索只能搜标题（`logic.rs` 谓词支持描述但快照拿不到原文）。
- **可访问性**：列表/表格勾选框补 `Role::CheckBox` + `aria_toggled` + 任务名；Windows UIA 实测读到
  20 个复选框（11 Off / 9 On），即 NVDA 同源读数。
- **隐藏驻留**：新增 `hidden-probe.ps1`；20k 数据隐藏 5 分钟 WS 92.2→91.8MB 持平、CPU 0.328s，
  scheduler tick 6 次 / reminder poll 16 次，唤起可见中位 46ms。
- **Windows IME**：新增 `ime-probe.ps1`，中文输入法下 `nihao` + 空格提交为「你好」。
- **A/B 与维护策略**：新增 `ab-probe.ps1` 做 Tauri/GPUI 同数据同口径进程树 WS/首帧对比；
  新增 [`docs/20_gpui上游维护与升级策略.md`](docs/20_gpui上游维护与升级策略.md)。
- **构建**：`build_gpui.bat` 兼容新版 cargo 的 `openssl-sys/<hash>` 构建目录，release 复用 debug OpenSSL。
- **边界**：CI 当前仍红（`gpui-shell-unix` 纯逻辑测试 exit 101，日志需登录；本机 WSL 同代码 96/96 绿）；
  macOS/Linux 安装/IME/读屏、真实签名 Release 升级、本机 NSIS 静默安装（宿主拦截）不可完成，逐项登记。

### 修复与交付：GPUI 桌面壳 18aa 残余清零批（apps/desktop-gpui，2026-12-12）

按 [`docs/18aa-gpui-residual-close.md`](docs/18aa-gpui-residual-close.md) 关闭 18z §7 代码残余并复采终验：

- **18z 残余**：状态筛选子菜单改多选连选（`keep_open` + 动作后按最新状态重建勾选/父项文案）；
  标题栏同步期间显示 core 进度文案（首同步无账本即「正在做全量比对（本机无同步账本，可能较慢）…」，
  结束丢弃上轮残留事件）；菜单打开/翻转按 Argus `opening_size(0.96)` 落位（宽度钳制不缩、减少动效为 1，
  打开/渲染/子菜单父缘同一口径）。
- **双路审计**：菜单跨触发钮 SHUT 误吞（P0，仅命中旧菜单自身触发钮才记）、输入框右键菜单本地化
  （剪切/复制/粘贴/全选 + 能力禁用态）、菜单 tidy 首尾/连续分隔线、子菜单只钳视口、悬停子菜单
  不吞 ↑/↓ 与首次 Esc、键帽四边描边/ink 字色、占位行高 20px、转圈描边 size/8、分隔线 flex_shrink_0；
  同步 v1→v2 / 以本机为准重加密确认 5 秒冷静期（确认钮禁用 + 「请阅读后果（Ns）」）、项目编辑上级候选
  排除全部后代并带祖先路径、关于页引擎版本改为 0.12/0.3.15 真值并加 Cargo 清单守护。
- **验收**：check/clippy/fmt ×2 0；pure_logic 96 ×2；geometry ×2 不变；63/63 截图；20k 温暖中位
  310ms/91.6–93.2MB/p95 ≤0.672、50k 中位 312.5ms/119.2–120.3MB/p95 ≤0.697；release 60,024,320 B；
  NSIS 安装包 14,145,547 B；`GPUI_PARITY_OK` / `VERSION_SYNC_OK: 0.1.4`。

### 修复：GPUI 桌面壳 18z 审计与内存归因批（apps/desktop-gpui，2026-12-12）

按 [`docs/18z-gpui-memory-and-final-close.md`](docs/18z-gpui-memory-and-final-close.md) 关闭第 21 轮审计：

- **功能面**：详情单字段编辑（标题/描述/优先级/截止/开始/项目/我的一天/收藏）进
  Ctrl+Z 撤销栈；分诊改打开时快照 + 单向游标（跳过不再轮回、走完显示汇总不自动关闭）、
  删除挂 5 秒撤销条、优先级三档（无→高→紧急）、队列窗口对齐 10000；更多菜单补
  「搜索或跳转 Ctrl+P」；看板视图级空态补「新建任务」。
- **原语**：可滚动菜单补自绘滚动条、子菜单纵向叠加父菜单滚动偏移、Tab 无操作；
  Tooltip 改光标右下 (1,1) 锚点与越界翻边、移除 167ms 淡入；共享按钮/小按钮/图标钮/
  分段选项统一吞 mousedown/click（行内按钮不再连带打开详情）；Select 开态触发钮保持
  `control_hover` 面、收起线性 83ms、点当前项不回调、收起期不拦截背景点击；裸框
  内边距 11、表头列宽 hover 线 22px/0.8、列复位 wash 尊重减少动效。
- **性能/内存**：18y 登记的 20k WS +13MB 归因关闭——温暖复采 91.5–93MB / private
  83.5–84.9MB 与 18x 基线一致，冷复制目录首跑 130MB 为环境态；50k 同二进制未复现
  单调上浮（首跑 105.5 → 稳态 119–120.7MB，与 18x 同档）；窗口表面尺寸假设经
  1510×979/1280×832 A/B 证伪；perf-probe 增 12s 稳态 WS/私有内存采样。
### Rune 桌面壳 R7 增量对齐（apps/desktop-rune，2026-12-12）

按 [`docs/19`](docs/19_rune-desktop-plan.md) §17 关闭 R6 之后重新审计的可见差距：

- **列表与快加**：列表补 34 高列头（26/flex/120/92/118/48，与行同列宽）、逾期分组
  「顺延」两档处置、卡头 2px 完成进度线；快速添加补日期/提醒/优先级/项目四工具与
  可逐项取消的解析 chips（NLP 显式 token 优先，提交时创建提醒）。
- **日期与 Markdown**：新增 300 宽月历+时分选择弹层（详情截止/开始、新建截止、快速
  添加共用）；详情描述改「Markdown 预览/编辑」双态（标题/列表/任务清单/引用/代码/
  删除线/链接），并修描述始终为空的装载 bug（列表模型不带 description，改从详情包回填）。
- **排序筛选与统计**：六档全局排序（手动/截止/开始/优先级/标题/创建）+ 升降序 +
  状态/优先级/标签快捷筛选（动作行菜单，不写库）；统计热力图按 core 年度窗口铺整年
  周网格，近 7 天柱与年份档解耦；修保存筛选器/项目作用域下 `ListRow::Task` 指向
  错误任务的索引域混用 bug。
- **壳层与系统**：标题栏五钮改 tool_face（control 底 + 描边 + 底缘线）、自绘 46×32
  窗控（保留 resize/Aero Snap，放弃 Win11 悬停 snap flyout）、主按钮 hover 实色反馈、
  搜索框三态、状态栏版本胶囊可点/加密文案/主题实际亮暗、分段滑块外扩 1px、键帽
  仅底边 2px、快捷视图图标与 GPUI 一一对应；新建任务改右侧 560 全高抽屉；折叠 rail
  补未分组/回顾/项目/回收站；跨视图批量条与行内元信息（完成划线/描述/重复/提醒/
  关联/进度/时长）；右键菜单补打开详情/多选/标签/选择日期时间。
- **通知**：移植 GPUI AUMID 注册（HKCU `AppUserModelId\cn.wait.orbit` + 内嵌 ICO
  导出）与退出前 Windows 计划通知（未来 24h 提醒排进 WinRT 调度器，启动见 marker
  才清理防双弹）。
- **性能**：list/table 接 `virtual_rows_version(rows_gen)`（行表未变跳过全行重键）；
  可见任务索引在 `rebuild_rows` 一次算好供四视图共享；修一次写触发两次 50k 全量
  reload 的去重窗口；`task()/task_mut()` 走 `snapshot.task_by_id` O(1)。
- **登记未做**：字号/字重五档、Toast 标题+动作、设置/日历分段滑块全站化、跨行统一
  滑移指示条、日历右栏/按开始日期口径、附件缩略图/lightbox、重复规则结束条件、
  提醒相对截止档、菜单退场动画、环形 spinner 精确弧（详见 docs/19 §17.4）。

### Rune 桌面壳 R6 长尾收口（apps/desktop-rune，2026-12-12）

按 [`docs/19`](docs/19_rune-desktop-plan.md) §16 关闭 §15.2 剩余 ⬜/◐：

- **动效与浮层**：菜单行补图标与危险行（按动作 id/标题映射 lucide），菜单卡
  167ms scale .96 + fade 进场（定位/翻转/键盘/子菜单仍走 `rune_kit::Menu`）；
  轻提示进 250ms（上移 16 + 淡入）/ 出 167ms（左移 24 + 淡出）；弹层遮罩淡入 +
  卡面 scale .96→1；工具栏图标 hover 微缩放；侧栏选中指示条跨行弹簧滑移；
  标题栏置顶（pin）走 `WindowHandle::set_always_on_top`。
- **交互**：详情面板左描边 5px 拖拽调宽（280–560，落盘恢复）；时间轴块拖拽改期
  （跨列改日 + 15 分钟吸附）与拖底边改时长（落库口径同 Tauri：显式 start 写
  start、截止倒推只写 due、时长写 duration）；批量标签多选弹层（交集基线 +
  差异增删）。
- **系统与数据**：窗口位置恢复（`on_placement` 节流落盘 `window_placement.json`，
  启动 `window_placement` 还原）；托盘退出/无托盘关闭前同步（全屏遮罩 + 15s
  超时放行）；诊断分区新增云端孤儿附件扫描→确认删除（epoch CAS）与孤儿分桶回收。
- **性能与滚动**：清单/表格虚拟行改自绘 4px 拇指（`on_visible_rows` 可见窗几何，
  拖拽 `scroll_to_y` 同帧落位），不再用会打断 `virtual_rows` 的 `ScrollBar` wrap。
- **边界登记**：Windows 计划通知（需 AUMID + 系统 Toast 调度）、分段控件全站滑块
  （Rune 无公开文本测量）、`rune::memo` 整树缓存（20k/50k 实测已达标）分别按
  能力边界/负收益登记，不做假按钮。


**R7 终验（2026-12-12）**：`check --all-targets` / `clippy -D warnings` / `fmt --check`
全 0；`cargo test --lib` **66 passed ×2**；release `orbit-rune.exe` 71,410,688 B；
20k 暖机首帧 113/188/75ms（中位 113ms，≤400ms）、889 instances；50k 暖机
440/766/410ms（并发 rustc 负载下）；20k 同帧 150 次滚轮 at-rest p95
1.68–4.51ms（安静样本 1.68ms）。截图 18 张（本机 `docs/screenshots/rune/r7-*`）。

### 修复：GPUI 桌面壳 18y 全面终态批（apps/desktop-gpui，2026-12-11）

按 [`docs/18y-gpui-complete-parity.md`](docs/18y-gpui-complete-parity.md) 关闭第 20 轮审计项：

- **功能面**：四象限排除已完成、行版式对齐 Tauri（元信息/收藏/就地完成/键盘打开）、
  格头色带与空态、新建抽屉标签草稿、快捷键单一来源、看板分组锚定菜单、详情删除
  hover 显现、保存筛选器档位菜单。
- **原语**：Select 遮罩/长列表滚动/press、子菜单卡面 hover、页面入场像素取整、
  带图标按钮图标前置、搜索框单键帽提示、窗控 active 档、表格选中强调条、菜单
  `aria_keyshortcuts`、Tooltip 与菜单/Select 互斥。
- **性能**：详情任务借用 + 选项源 `Rc`、`Rc<StatsData>`、表格选中惰性复制、
  周回顾剩余计数 O(1)、隐藏窗口轮询降频 1s、启动 WinRT 清理投后台；
  N3（谓词下推单趟）与 N4（侧栏后代计数快照预算）已关闭，N2 等 P2 长尾登记下一轮。
- **工程门禁**：GPUI CI 纳入 lib 单测（`cargo test --lib --test pure_logic`）与无头交互
  测试（`tests/ui_behavior.rs`，Enter/Space 走同一 `on_click`）；安装包 smoke 转硬门禁并
  覆盖 install → `/UPDATE` → uninstall，本机实跑三条路径退出码均 0。
- **壳层结构（R5）**：`app.rs` 17,318 → **8,165 行（-53%）**，拆出 sidebar / chrome /
  cards / calendar_view / matrix_view / trash_view / about_view / overlays /
  detail_pane / todo_page / task_row / kanban_view 共 12 个模块；行为不变，逐批 `check` 通过。
- **交互测试**：抽出有界 `logic::UndoStack<T>`（30 条 LIFO）与 `next_cursor_index`，
  补撤销/容量/光标边界/快捷键分组完整性用例；Windows CI 改走 `build_gpui.bat` 环境，
  Linux 补 `libdbus-1-dev`/`libssl-dev`，三平台编译口径统一。
- **跨平台运行时**：macOS LaunchAgent / Linux XDG 自启、Keychain / Secret Service 钥匙串、
  `global-hotkey` 全局热键（Linux X11）、非 Windows 托盘显示、macOS `.app.tar.gz` 与
  Linux AppImage 更新安装；新增 `gpui-shell-unix` 三平台编译/测试 job。
- **三平台发布链**：`gpui-macos` / `gpui-linux` 打包 job 与 macOS `.app`、Linux AppImage
  产物；`latest-gpui.json` 增加 `darwin-aarch64(-app)`、`linux-x86_64(-appimage)` 键。

### 新增：GPUI 收尾批——N2 行级 patch、跨壳门禁与 CI 修复（2026-12-11）

- **N2 行模型增量 patch**：新增 `logic::optimistic_patch_touches_order`，按当前排序键 /
  搜索维度判断字段写是否影响行集合与顺序；描述/进度/时长/重复档与非排序键标题走
  `patch_rows_content` 原地更新行缓存任务副本，`TableView::patch_rows` 同步按 id 增量刷新
  表格模型——20k/50k 下不再因一次字段写整表重投影与重建。pure_logic 新增排序敏感字段
  分类用例（90/90）。
- **跨壳能力门禁**：新增 `perf-metrics/gpui-parity.mjs`，扫描 Tauri 桌面命令与 GPUI 壳对
  `orbit-core` 的 `*_api::fn` 调用差集；125 项共享，Tauri 独有 34 / GPUI 独有 13 全部白名单
  写明另一侧覆盖方式，入 CI perf-gate。
- **app.rs 拆分收尾**：再拆 writes / navigation / queries / menus 四模块，17,318 → **4,445 行
  （-74%）**，共 16 个模块；几何 ×2 与截图 63/63 通过。
- **行为测试**：`ui_behavior` 增至 4 例——按钮 Enter/Space，菜单 Down 跳禁用项 + Enter、
  → 展开子菜单 + Enter、Esc 只关不触发（真实建窗 + `gpui_kit::init` 主题全局）。
- **性能复采**：release 重建（48m43s）后 20k 首帧中位 303ms / WS 106.9–109.5MB / p95 ≤0.79；
  50k 281ms / 119.6–131.5MB / p95 ≤0.62，首帧与 p95 达 18x 阈值（50k WS 重复样本上浮已登记）。
- **CI 修复**：clippy `-D warnings` 清零（type_complexity / too_many_arguments / needless_borrow 等
  6 处）；移动端节假日徽标用例翻月步数放宽到 12（日期敏感假红）；release-workflow 断言随
  desktop/android/gpui-macos/gpui-linux 四作业矩阵更新。

### 新增：Rune 桌面壳可运行版（apps/desktop-rune，2026-12-11）

计划与状态：[`docs/19_rune-desktop-plan.md`](docs/19_rune-desktop-plan.md)。用
Rune + Rune Kit（`dev` rev `82bf855`）在独立 workspace 落地的桌面壳，已接真实库：

- **壳层**：1280×832 / min 900×600 / 48 标题栏 + Mica；184 侧栏（rail 48）、
  32 动作行、31 状态栏；Argus Palette 亮暗全量令牌与原语层（卡片/勾选/胶囊/键帽）。
- **数据**：`service` 直连 `orbit-core`（数据目录/主密码解锁/池/首屏快照/写路径），
  与 Tauri/GPUI 共用同一 SQLite 与备份目录；`Msg`+`poll` 后台装载；`rune_settings.json`
  持久化主题等壳层偏好。
- **功能**：8 快捷视图 + 项目/未分组；列表（逾期/完成日分组、虚拟行、标签 chip、
  我的一天/收藏/行尾动作）、详情（标题/描述编辑、优先级/截止/项目、分区空态）、
  快速添加（今天/明天/周X、`!1-5`、`#项目` 自动建项目）、勾选完成、删除+状态栏撤销；
  看板（按项目）、月历、表格、四象限、统计（指标/近 7 天/项目分布）、回收站
  （恢复/彻底删除/二次确认清空）、设置（外观/待办/同步说明/关于）、Ctrl+K 命令面板。
- **验证**：`cargo test` 13 条通过（含列表分桶/完成日/折叠/快加解析）；真实库脚本
  验证勾选、快加、建项目、删除/撤销；`--snap` 生成 11 张视图截图（本机留存）。
- **边界**：同步/备份/标签/子任务/评论/日历多档/托盘/热键等见 docs/19 §9.4，
  不以占位页冒充已完成；构建注意（TEMP/OpenSSL/本地离线 patch）见 README。
- **R2 收口批（2026-12-11）**：按 docs/19 §10 分七阶段独立提交（R2-1…R2-6），补齐
  服务层全量端口（标签/子任务/评论/提醒/附件/模板/筛选器/备份/同步/诊断/主密码）、
  详情面板标签-子任务-评论-提醒-附件-活动流、设置 11 分区（含 WebDAV/S3 配置+
  连接测试+同步密钥+手动同步+同步历史、全量备份导出/恢复/删除、明文 JSON/CSV、ICS、
  数据库维护、主密码设置/修改/清除）、全局搜索分组面板与 21 条命令动作、看板五维
  分组、表格排序与列宽拖拽、日历月/周/议程/年四档（农历/节气/节假日副标签）、统计热力图与优先级分布、多选
  批量、右键原生菜单、列表拖拽排序、托盘/单实例/原生文件对话框、20 秒提醒轮询与
  应用内 toast。验证见 docs/19 §9.4/§11：`cargo test` 26 条、clippy `-D warnings` 0、
  release tooling 构建通过。诚实边界：Rune 无系统通知/全局热键公开 API，自动更新
  签名链仍由 Tauri 壳承担；50k 性能与云备份列表/冲突 UI 留后续批。
- **R3 收口批（2026-12-11）**：按 docs/19 §12 关闭 §11.3 剩余项——保存筛选器 14 键
  条件解析/匹配（与 GPUI 同语义）、侧栏筛选器组（应用/清除/右键菜单）、筛选器管理 +
  条件编辑弹层、标签管理弹层（新建/改名/改色/删除/行内确认）、模板结构化编辑器
  （标题/备注/优先级/偏移/子任务，替代原始 JSON 手写）；设置对齐 GPUI 13 分区（新增
  「数据」「冲突记录」）：云备份列表/下载恢复预览、自动备份 6 档调度 + 时刻 + 下次
  时间、同步冲突查看/恢复/忽略/清空；系统集成补齐 `rune::global_shortcut`
  （Alt+Shift+O 唤起并聚焦快速添加）与 `notify-rust` 系统通知（完成/推迟 10/30/60
  分钟、点击打开任务详情）；看板按当前分组维度跨列拖拽写回、表格 4 列显隐开关。
  验证与边界见 docs/19 §13。
- **R4 增量对齐批（2026-12-11）**：四路只读审计（壳层/内容/系统/动效性能）后按
  R4-1…R4-4 四个独立提交收口。数据真源：db-change 事件泵（250ms 合并 + 显式 reload
  去重）、自动同步（间隔/失败退避/启动先拉后推）、keyring 同步密码静默恢复、60s 管家
  （节假日/回收站 TTL/日志 TTL/每日摘要系统通知+留痕）、提醒不再截断 3 条、自动备份
  本地失败不再误判成功。视图一致性：看板/日历/四象限共用可见任务集、看板跨列键统一
  `project:/priority:/label:/due:/status:`、逾期按时间戳（当天 18:00 后即逾期）、表格
  不再受列表折叠影响。壳层/原语：右键与文本菜单改应用内浮层（Argus 卡面/30 行高/描边/
  无投影）、模板与「更多」接真实菜单、21 处滚动视口接 4px 拇指滚动条、键帽按单键拆、
  tooltip 上方弹出、页面 24px 上滑 250ms、右下角 4 条轻提示栈（悬停暂停/可关闭）、
  弹层 modal_trap、标题栏搜索聚焦/清空/宽度 30% 夹 280–480、侧栏 5px 拖拽持久化、
  X 收托盘 + 窗口尺寸恢复、Ctrl+P/K/Z 快捷键、回收站行内二次确认。内容面：完整新建
  抽屉（日期/优先级/项目/标签/重复/子任务）、项目树+项目编辑器+后代作用域、列表键盘
  导航（j/k/↑↓/Pg/Home/End/Enter/Space/x/Delete）、详情状态/开始/时长/进度、看板卡片
  勾选收藏、日历芯片拖拽改期、项目回顾中心（已回顾/暂缓/周期）。验证：33 条无头用例
  全绿 ×2、check/clippy/fmt 0、release tooling `68,024,320 B`；20k 首帧中位 58ms、
  同帧注入 150 次滚轮 p95 1.47–1.69ms、901 instances；未做项逐条登记于 docs/19 §14.3
  （含虚拟列表滚动条原语边界，见 §14.5）。
- **R5 增量对齐批（2026-12-11）**：关闭 docs/19 §14.3 登记的 P2/P3 长尾，按
  R5-1…R5-7 七个独立提交收口。数据面：CSV/ICS 导入（原生打开对话框、循迹/Todoist/
  滴答/ICS 四档预设、前 50 行预览、确认写库）、明文 JSON/CSV 与 ICS 导出改原生保存
  对话框、设置「通知」分区最近 50 条通知历史与清空。同步密钥：v1/v2 方案展示、改密
  （v2 失败自动回滚）、密钥包导出/导入（强制覆盖确认）、v1→v2 升级并 rekey、
  KeyMismatch 恢复面板（导入密钥包/以本机为准）；主密码启用/清除改为进程内
  boot_dir 重启，丢弃迁移后已关闭的旧连接池。任务流程：周回顾三步向导（逾期/无日期/
  停滞）、规划今天（core day_planner 预览 + 勾选应用）、分诊（未分组逐条指派项目/
  今天到期/跳过/删除）。日历与详情：时间轴档（1/3/7/14 天、24h 网格、带时刻块）、
  详情提醒预设、结构化重复编辑器、关联任务搜索与双向列表、活动流加载更多。统计与
  列表：统计页改读 core `stats_api::aggregate`（年份切换/streak/近 7/30 天）、表格
  标签与开始列（6 列显隐/拖宽）、快速添加解析扩展（今晚/明晚、下周X、M月D日、HH:mm、
  N点/点半、@标签挂载）、批量优先级与移动项目。系统与偏好：开机自启（Rune login
  item，`--hidden` 只留托盘）、视图/表格/日历布局偏好落 rune_settings.json 并启动恢复、
  重复任务下一期 toast、错误类型 toast、`logs/orbit.log` 文件日志与打开日志目录、
  关于页发布页入口；原语补环形 spinner（详情装载态）、`?` 快捷键手册、Ctrl+Tab 循环
  视图、Shift 区间多选、搜索 150ms 防抖。验证：46 条无头用例全绿 ×2、
  check/clippy/fmt 0、release tooling 产物见 docs/19 §15.3；窗口位置恢复（无 getter）、
  时间轴块拖拽、批量标签、云孤儿清理等已登记下一批。

### 新增：GPUI 18x 终局审计——功能 7 / 原语 19 / 性能 20 项（2026-12-11）

计划、逐项状态与证据：[`docs/18x-gpui-final-audit-close.md`](docs/18x-gpui-final-audit-close.md)。
新一轮三路只读审计（Tauri 功能面 / Argus 原语 / 性能架构）回传 46 项，按批清零：

- **功能面**：议程任务行补右键菜单与 Tauri 两行版式（标签/项目/提醒/描述/逾期红标，
  行高 44）、议程空态补「新建任务」；主密码最小长度对齐 Tauri 4 位；同步密码首次设置
  补 ≥6 位与二次确认、修改同补最低长度；重复任务完成补「已生成下一期：M月d日（周X）」
  Toast；关联类型标签补 subtask/relates_to/duplicates/duplicated_by。
- **共享原语**：菜单触发钮改 Bounds 锚点（贴下沿 +4、SHUT_CLICK 二次点击可收起）；
  菜单 hover 与键盘高亮分离、子菜单收回可取消且悬停不预亮、关闭归还焦点、窗口失活/
  改尺寸关闭、overlay 吞滚轮、打开时抑制 Tooltip；Select 打开/键盘移动滚到当前项、
  外部滚轮收起、行 press 态、主边框 + control_edge；输入框清零库内边距、搜索框空闲
  hover 面与 clearable；表格标题列 hover/press 与 Role/aria；标题栏三键顶对齐 + 16px
  拖拽带并去底边框；页面入场设备像素取整；确认弹层 body 限高滚动、遮罩线性 + 100ms
  移除；Spinner 改自绘 22% 轨道 + 90° 弧；键帽几何、Toast 行高、`button_with_icon`
  图标动效全部对齐 Argus。
- **性能**：事件泵只对快照覆盖表 reload（活动日志/评论不再触发 50k 全量）；详情纯字段
  写改本地 patch + 主壳乐观 patch/5s 自写抑制（不再 `fetch_all` 六类查询）；快速添加
  项目菜单点击时构建；表格 `content_height` 与 id→index 入 `set_data`；标签映射按
  snapshot_rev 共享；日历右栏缓存键改范围首日（点日不再整月重建）。
- **文档**：回填 18t §2.2 已由 18u 关闭的 P2 行；AGENTS 状态源指向 18v/18w/18x。

### 新增：GPUI 18w 残余清零——弹层懒创建/设置数据行/可访问性（2026-12-10）

计划与逐项证据：[`docs/18w-gpui-residual-close.md`](docs/18w-gpui-residual-close.md)。
关闭 18t §2.2 最后两项 P2（P-P2-22 / P-P2-25），并补 18v P6 可访问性尾巴：

- **弹层按需创建**：命令面板、分诊、项目回顾、周回顾、保存筛选器、标签管理、规划今天
  与全局搜索不再随启动批量建实体，首次打开时 `ensure_*` 创建；关闭即清空队列/项目/
  标签/筛选器/三步桶/排程预览/选中集/池引用（订阅仍只注册一次）。
- **设置页数据行**：冲突/模板/通知/本地与云端备份行改按引用遍历，渲染帧不再克隆整张
  表；冲突 200 / 通知 50 的 core 上限与 Argus 设置分区同构，不引入改变版式的内嵌滚动。
- **可访问性**：命令面板结果行补 `Role::MenuItem`，设置页五类数据行补
  `Role::ListItem` + `aria_label`（状态编入名字）；复选框勾选态仍受上游 `aria_checked`
  缺失限制，与 Argus 同档。
- **验证**：check/clippy/fmt 0；pure_logic 82 ×2；geometry ×2；release 59,730,432 B；
  截图 **63/63**（新增命令面板场景）；20k 中位 302ms / 104.6MB / p95 0.44ms；
  50k 中位 302ms / 123.8MB / p95 0.43ms——同数据集 A/B 与 18u 旧 exe 同档
  （124.0 vs 123.7–124.0MB），差异来自新种子数据；安装包 14,095,817 B（smoke 受宿主拦截）。

### 新增：GPUI 18u P2 长尾清零——原语/功能/性能三批（2026-12-10）

计划与逐项状态：[`docs/18u-gpui-p2-zero.md`](docs/18u-gpui-p2-zero.md)。18r/18s/18t
剩余 P0/P1 之后，本轮把 18t §2.2 的 P2 长尾清零（共 49 项关闭，2 项登记独立批次）：

- **原语对齐 Argus**：tooltip 改 popover 面色 + 实测宽高 + 宽限期立即换文案；按钮全档
  1px 描边与 nowrap/不收缩；菜单子菜单 250ms 延迟收起 + MenuItem 语义/aria + right-4/
  row_top-5 落位；表头列缩进单算、行内距 4、表头随字号增高、拖宽线贯穿表体；select
  触发钮按最长选项定宽；设置分段/多选去自绘，改共享分段原语与 18px 复选框。
- **功能面对齐 Tauri**：标题拼音排序、表格键盘行导航、看板/矩阵空态、日历快捷添加栏、
  新建项目 Blur/Esc/树尾、优先级六档子菜单、归档确认与跳转、reload 失败重试条、
  rail 保存筛选与提示、列表拖到空白追加、50k 截断提示、退出前 Windows 计划提醒排程；
  详情子任务/评论/关联删除与清日期二次确认、关联类型与跳转；备份恢复时停、冲突计数
  徽标、保存筛选器删除确认。
- **性能数据链**：过滤链单遍、行缓存键瘦身、快照后台索引与 11 路并发、详情写不再双
  reload、统计代次守卫与年概览/热力图缓存、年视图农历缓存、关于页去 fs stat 与
  changelog 单拷贝、议程/回收站高度缓存、侧栏作用域/回顾/筛选器/项目树缓存、快速添加
  NLP 缓存、偏好写盘防抖、切页释放统计/设置/详情大对象。
- **修复**：切页关闭详情改 `close_silent`，避免 `OrbitApp::update` 内再次 `app.update`
  造成同一实体双重借用 panic；启动清理计划通知按标记懒初始化 WinRT，无提醒用户不再为
  系统通知库付常驻内存（50k WS 因此回落）。

验证：check/clippy/fmt 0；pure_logic 82 ×2；geometry ×2；release 59,639,296 B；
62/62 截图；20k 264ms/93.4MB、50k 263ms/119.6MB（首帧/WS/p95 均达标）。
设置页段落级虚拟化与弹层懒创建登记为独立批次。

### 新增：GPUI 18v 生产化——CI、Windows 安装包与独立更新链（2026-12-10）

计划、边界与证据：[`docs/18v-gpui-productionization.md`](docs/18v-gpui-productionization.md)。

- **CI**：新增 Windows `gpui-shell` job，覆盖 `cargo check --all-targets`、`fmt`、
  `clippy --lib -D warnings`、`test --test pure_logic`；GPUI 独立 workspace 不再游离于门禁之外。
- **版本同步**：`bump-version` 纳入 GPUI `Cargo.toml` 与独立 `Cargo.lock`（六处清单 + 三个 lock）；
  `release-consistency` 与 release audit 同步补断言，避免 GPUI 更新检查基准静默漂移。
- **Windows 安装包**：新增 NSIS 安装器与构建脚本；默认侧装 `Orbit GPUI`，`-Replace` 覆盖
  `%LOCALAPPDATA%\Orbit\orbit.exe`，`/UPDATE` 静默升级并保留用户数据。
- **独立更新链**：新增 `latest-gpui.json`（`gpui-windows` + `publish-gpui-manifest`），
  GPUI `updater.rs` 默认读该清单，构建期可用 `ORBIT_GPUI_UPDATE_MANIFEST=latest.json` 回退；
  现有 Tauri `latest.json` 与三平台发布矩阵不动。
- **边界**：macOS/Linux 自启/热键/托盘/钥匙串/更新仍是 stub，本轮只承诺 Windows x64；
  安装器运行时 smoke 在本机被宿主拦截（最小 NSIS 安装器同样 exit 2），CI 先非阻断留证。

### 新增：GPUI 18t 增量清零——时间轴窗口化、ListRow 单一来源与三路审计首批（2026-12-09）

计划、审计台账与证据：[`docs/18t-gpui-zero-residual.md`](docs/18t-gpui-zero-residual.md)。

- **P3 时间轴窗口化**：新增可视窗/覆盖/块相交纯函数；刻度、整点线、今日线与
  任务块按滚动窗口裁剪，滚动只在滚出 1 小时缓冲后扩窗重绘（prepaint 监听），
  14 天档不再整网格构建。首屏定位改为布局完成后补帧（负向 offset），修复时间轴
  一直停在 00:00 的问题（A16 真正落地）；新增 `ORBIT_START_TIMELINE_SCROLL`
  验收钩子与截图 61。
- **P5 ListRow 单一来源**：行模型改存可见任务下标，行缓存持有唯一任务 Rc；
  列表行渲染、导航索引、FLIP 基线与日历/看板/矩阵/表格投影共用同一份，20k 档
  不再整份克隆任务两遍。附带修正：折叠分组的任务不再从其它视图消失。
- **B16 菜单 detail 第二列**：`MenuItem::detail` 右对齐 faint 12px（Argus
  `menus.rs` 计数位）+ `menu_row_width` 单点测宽；页面菜单「标签管理」接标签总数。
- **审计性能批**：看板列定义/标签 chip/项目 id 集并入缓存（按项目分桶从 N×P
  改 O(1)）；矩阵四象限下标 Rc；详情加载代次守卫（快速切任务不被旧响应覆盖）；
  列表内容高度随行缓存；表格跨截止/跨日补数据同步；Toast 上限只数未退场卡并加
  8 条硬上限。
- **功能审计 P1 批**：日历档恢复详情面板（月/周/年/议程可与 348 详情并排）；
  多选态普通点击行/前导框改切换勾选；搜索/折叠 rail/筛选入口统一补表数据同步；
  Space 与 Enter 同为打开详情；`?` 在输入框内不触发帮助；快捷视图 0 计数不渲染；
  主题切换三态循环（system/light/dark）；关窗改 SW_HIDE 收进托盘（任务栏不残留）；
  「隐藏已完成」在完成历史/计划内禁用；列表空态文案指向真实快速添加入口。
- **撤销栈（F-P1-2）**：单槽改 30 条 LIFO（VecDeque）；软删/批量/彻底删除/顺延
  共用，彻底删除各持 5s 计时，撤销按 token 跳过提交；完成态/批量字段撤销保留
  5s 窗口防覆盖后续编辑。
- **同步密码持久会话（F-P1-5）**：新增 `keystore`（Windows Credential Manager，
  service/account 与 Tauri 同条目）；解锁/设置/恢复/改密成功写缓存，启动静默
  恢复后再跑启动同步，忘记会话清缓存。
- **原语 P1**：Select 83ms 收起动画 + 归还焦点 + ↑/↓ 展开 + control_edge/hover；
  菜单 SHUT_CLICK 守卫与键盘高亮滚动；Tooltip 按下/滚轮/键盘即时收起；设置页
  field 原语聚焦 2px accent_edge，三个裸输入框改走原语。
- **派生缓存（P-P1-6/7/8）**：项目映射按 snapshot_rev 缓存（任务行/日历行 O(1)）；
  日历右栏 sizes 与日头计数入缓存；议程档行模型/行高按（任务 Rc, 月份, 口径）缓存。
- **写路径 P1（2026-12-09）**：纯字段写（标题/日期/项目/优先级/收藏/我的一天/
  普通完成/批量字段）成功后不再全量 reload，失败仍回滚；自写 todo_tasks Update
  事件按 id + 5s 窗口抑制，避免同一笔写触发第二次全量快照；重复任务派生下一期、
  标签/提醒等派生场景保留 reload。详情包改 `Rc` 持有，六个分区渲染只克隆指针；
  命令面板最近任务补全池按快照代次缓存前 5，不再每次打开全表排序。
- **仍登记**：统计/侧栏/设置长尾与 P2 小项；逐项证据与理由见 18t §2.2。

### 新增：GPUI 18s 收官对齐——三路审计 58 项、日历/看板视图与响应性长尾（2026-12-09）

计划、差距表与证据：[`docs/18s-gpui-parity-close.md`](docs/18s-gpui-parity-close.md)。

- **日历右栏重构（A1）**：右栏由「选中日清单」改为当前范围分组清单——月/周按日、
  年按月分节，行模型只存任务下标共享快照，虚拟滚动 + 选中日高亮；派生缓存按任务
  Rc 指针/档位/月份/口径/今天键控；时间轴/议程改全宽（Tauri 同布局）。
- **看板卡片与落点（A2/A3）**：卡片补标签 chips（前 2）/完成进度/提醒铃铛/收藏星标/
  逾期红底截止胶囊；卡片级落点按上/下取 position 中值（manual 档乐观 patch + reload），
  异列改归属并同时插入目标位置；列满出口带优先级/状态筛选切列表（A7）。
- **视图交互长尾**：今日上下文条跨列表/表格/看板/矩阵/日历五视图（A6）；manual 档
  逾期行留在原位参与拖拽、顶部只读总览条（A4）；列表逾期红胶囊（A23）；表格行尾
  我的一天 + 截止列提醒铃铛（A13）；时间轴初始滚动贴当前时刻并隐藏日期口径开关
  （A16/A24）；窄窗默认折叠侧栏（A21）；快加 chips 取消键带解析值（A22）。
- **数据与安全**：损坏筛选器禁止保存（A5）；项目删除 5 秒撤销窗（A9）；逾期段/项目树
  折叠集合落 settings.json（A10）。
- **富面板**：热力图逐格日期/完成数提示 + 全部年份菜单（A14）；年视图春节/初一农历杠、
  周末着色、点月份回月视图（A15）；分诊进度条/当前卡元信息/三段汇总（A17）；折叠条
  补未分组/筛选器/项目直达（A18）；快速添加与新建抽屉补自定义日期/提醒选择（A11/A12）。
- **共享原语对齐 Argus**：表格选中行 hover/透明表头/排序强调与 CELL_PADDING 内距
  （B1/B2/B4/B7）；select 32 控件面 + 键盘展开（B3）；Toast 材质与退场（B5）；
  Tooltip popover 底 px8/py2/r6（B6）；开关文字、按钮族 tool_face/small、语义色与
  图表五色、图标 back-out、窗控 hover、菜单截断、模态 presence（B8/B9/B11/B13–B18）；
  焦点环 3px@50% 与设置输入聚焦态（B10/B12，并行会话提交）。
- **性能（P1/P4/P6/P10/P15）**：快照 id→下标与行导航索引（批量判定/j-k/区间选择去
  O(S×N)/O(N)）；勾选/收藏/我的一天/字段 patch/批量 patch 先乐观改快照再写库（失败
  reload 回滚）；表格仅数据换代重建行（选中态只同步集合）；逾期派生改下一条截止时刻
  驱动失效（空闲不再每分钟全量重算）；日历右栏派生缓存。
- **并行会话补齐（18s 同轮）**：看板多选视觉与键盘（A8）、同步历史四档筛选与日历
  自选范围补写（A19/A20）、标签删除 5 秒撤销窗、标题排序缓存键与关键词 needle
  小写（P8/P9）、Toast 栈独立宿主（P14）、统计派生单遍与热力图缓存（P13）、
  CalendarIndex + 看板/矩阵派生缓存 + 项目克隆收敛（P2/P7/P5 局部）、周回顾共享
  列表 + 详情缩略图复用（P11/P12）。
- **修复**：议程档虚拟列表中间层缺 `display:flex`，自 18l 起左侧列表整块空白（仅右栏
  可见）；补 flex 后恢复按日分组列表。
- **边界**：菜单 detail 列（B16）、ListRow 单一来源（P5 剩余）、时间轴块窗口化
  （P3 剩余）登记下轮，理由见 18s §7。

### 新增：GPUI 18r 终局补全——表头拖拽重排、单元格提示、五档字重与详情栏对齐（2026-12-08）

计划、差距表与证据：[`docs/18r-gpui-final-gaps.md`](docs/18r-gpui-final-gaps.md)。

- **表头整列拖拽重排**：可选列整列拖动，拖动列中心越过邻列中心即交换；邻列按
  `ui::flip::Flips` 220ms `ease_out` 滑行，被拖列 `paint_transform` 跟随指针并画
  贯通表头到行底的抬起条（priority 10/20 压住邻居）；释放后从指针位置滑入新列位，
  顺序经 `table_column_order` 落盘。标题列/行尾操作列固定，隐藏列跳过。
- **表头与表体列对齐修复**：表头尾部（排序 select + 列选择钮）与表体行尾（收藏 28px）
  宽度不一致导致整列错位约 120px；两端统一 `TRAILING_WIDTH=160` 尾部区，收藏钮在
  尾部区右对齐（2026-12-08 截图与真实鼠标拖拽实测）。
- **表格截断单元格提示**：`tooltip` 原语增 `trigger_styled`（保持 flex 宽度）与
  最大宽档；标题全量、项目/标签按 CJK/ASCII 估算仅截断时挂提示，按 Argus
  `tips.rs` 上限 420px 换行，普通提示仍单行自然宽。
- **五档字重全局生效**：外观页由三档改五档（细/常规/中等/半粗/粗体 =
  300/400/500/600/700，每档标签按自身字重预览）；根 `Font` 与文本测量共用全局基字重，
  启动与切换即时生效；显式 `MEDIUM/SEMIBOLD/BOLD` 保持绝对，显式 `NORMAL` 跟随基字重
  （对齐 Tauri `<html>` 继承语义）；Markdown 正文同步。
- **详情栏宽度对齐 Argus**：248–520 → **300–560**，并新增视口 **45%** 上限；启动读取、
  拖拽、键盘步进与每帧展示共用 `clamp_details_width(width, viewport)`；默认 348 不变。
- **验收**：check/clippy/fmt 0；`pure_logic` **71 passed ×2**；几何断言 ×2 默认档不漂移；
  截图 **60/60**（57 基线 + 58 拖动中 + 59 单元格提示 + 60 粗字重）；20k 列表视图首帧中位
  **251ms** / WS **88.2–88.5MB** / 滚动 p95 **0.600–0.676ms**，50k 首帧 **223ms** /
  WS **112.3–112.8MB** / p95 **0.735–0.830ms**（20k 表格视图 WS 93.8–95.5MB，均 ≤ 阈值）。

### 新增：GPUI 18q 后置项清零——Argus 同版运行时与 11 项长尾收口（2026-12-08）

计划、差距表与证据：[`docs/18q-gpui-retained-parity-plan.md`](docs/18q-gpui-retained-parity-plan.md)。

- **Argus 同版运行时**：vendor `gpui-pre` 0.3.15 + `gpui-pre-windows`（Apache-2.0，
  保留 `ARGUS-PATCHES.md`），`[patch.crates-io]` 指向本地路径——解锁视觉变换
  （`with_visual_transform` / `Style::paint_transform`）、文本测量跨帧缓存与滚轮
  滑行 glide；适配新增 `ScrollDelta::Pages`。
- **11 项后置全清**：侧栏改单条 3×16 共享滑动指示条（250ms `ease_move`，去侧栏
  宽度补间）；表格右键行 1px `selection` 描边（菜单 `on_close` 清态）；列宽双击
  复位 700ms accent wash + 边缘静止 700ms 提示；FLIP 补 `place()/quiet()` 且行归位
  与页面入场改 `paint_transform`（布局/命中测试不随绘制移动）；`toggle_with(disabled)`
  禁用态；WinRT `UISettings` 系统强调色（亮 AccentDark1 / 暗 AccentLight2，外观页
  「跟随系统强调色」开关，自选强调色优先）；select 改 Argus listbox（行 32 / 选中
  3×16 强调条 / 键盘 + 点外关闭 / 上下翻转 / 167ms 展开，独立 `SelectHost`）；
  自绘滚动条（10px 槽 / 4px 拇指 / 轨道按压 87.5% 翻页 + 250/50ms 连翻 + wheel
  glide）接线列表/表格/议程/回收站；右键「设置提醒」相对档子菜单；设置-日历
  「更新三年」（core `fetch_holiday_range`）。
- **观感细节**：确认弹层由 6px 位移近似改为 Argus `dialogs/presence.rs` 的
  96%→100% 真缩放（250ms settle + 前 83ms 淡入 / 退场 167ms）。
- **验收**：check/clippy/fmt 0；`pure_logic` **67 ×2**；几何 ×2 不漂移；release
  58,395,136 B；截图 **57/57**（新增禁用开关/select listbox/右键提醒菜单/表格右键
  描边四景）；20k 首帧中位 **237ms** / WS 88.2–88.6MB / 滚动 p95 **0.525–0.618ms**，
  50k 首帧中位 **242ms** / WS 112.3–112.5MB / p95 0.583–0.917ms（均不劣于 18p 基线）。

### 调整：GPUI 18p 最终交付——Argus 同版工具链与三路审计收口（2026-12-08）

计划、差距表与证据：[`docs/18p-gpui-final-delivery-plan.md`](docs/18p-gpui-final-delivery-plan.md)。

- **工具链对齐 Argus**：`apps/desktop-gpui` 由 gpui-kit 0.11.0 / gpui-pre 0.3.14 / Rust 1.96
  升到 **gpui-kit 0.12.0 / gpui-pre 0.3.15 / Rust 1.100**（目录级 `rust-toolchain.toml`，
  根 workspace 仍锁 1.96）；零代码迁移，仅 `autostart` 一处新 lint。
- **组件/动效（Argus 源码逐项）**：确认弹层点卡片内不再误关（stop_propagation）且取消/点遮罩
  播 167ms 淡出下移退场；菜单超高限高 + 10px 滚动条槽、入场改纯淡入；Tooltip 上方优先 +
  300ms 宽限 + 单行自然宽 + tip 底 r4；Toast 补标题/动作钮/右上 ×、上限 4 条且最旧优雅退场；
  开关补「开/关」文字；表格去行分隔线、hover 提亮、去列表选中强调条；列宽拖拽改 2px 强调
  竖线；输入框底边外扩 1px/占位行高 1.25、描述框改 4px 控件面；`mix()` 改预乘 sRGB；
  标题栏关闭键固定 Windows 红；分段控件按实测文字宽定位胶囊；侧栏标签统一 500。
- **功能对齐 Tauri**：项目回顾向导完成即写 `review_last_at`；启动延迟 1.5s 强制同步一次；
  详情提醒菜单补「结束时 / 截止当天 09:00 / 截止前 1h·30m·15m」；日历设置补节假日缓存按年
  浏览与按年补写；手动同步显示 core 实时进度（`正在上传/下载… · N%`）；窗口可见时新增站内
  到期提醒卡（查看任务 + 推迟 10/30/60，停留 10s）；列表行补关联徽标；未缓存附件行内「立即
  同步」；未分组行 hover 分诊入口；命令面板最近任务首启按 updated_at 补全；完成/取消完成与
  规划今天应用均支持 Ctrl+Z 撤销；清空通知历史补二次确认。
- **登记后置（不阻塞主路径）**：侧栏共享滑动指示条/折叠栏形态、表格右键行描边、列复位 wash、
  FLIP `place()`、开关 disabled、系统强调色接管、select listbox 形态、dirty-region 文本缓存、
  滚动条按住连翻、右键「设置提醒」相对档、节假日范围批量补写——理由见 18p §2；
  **2026-12-08 18q 已全部关闭**。
- **验收**：check/clippy/fmt 0；`pure_logic` 65 ×2；几何 ×2 不漂移；release 构建 0；
  53/53 截图；20k 首帧 263/284/265ms（中位 265）/ 50k 261/271/276ms（中位 271）、
  WS 87.3–112.5MB、滚动 p95 0.777–0.825 / 0.782–0.811ms（均不劣于 18o 基线）。

### 调整：GPUI 18o 最终交付对齐（2026-12-08）

计划与关闭表：[`docs/18o-gpui-final-parity-plan.md`](docs/18o-gpui-final-parity-plan.md)。

- **动效**：页面切换按 Argus 侧导航口径从 32px 横向改为 **24px 纵向滑动**
  （250ms `ease_enter`、无淡入，首帧不播）；Toast 默认停留 3s → **5s**
  （Argus 默认档；悬停冻结与移开 2.5s 不变）。
- **同步态**：标题栏云同步徽标对齐 Tauri——成功后云朵换对勾并驻留 1.8s，
  失败红点常驻到下次成功；tooltip 四态（正在同步 / 失败原因 / 上次成功 / 已配置或设置）。
- **完成进度线**：任务卡头底缘新增 2px 主题色进度线（完成占比；全完成/全未完成不画），
  与 Tauri 工具栏底缘同款。
- **压测入口**：测试数据 seed 上限 20k → **50k**（core `dev_seed_api::MAX_TASKS`
  同步，仍低于十万行护栏），支持 50k 样本库实测。
- **文档/注释漂移收口**：`app.rs` 布局头（导航行 36 / 状态栏 31 / 顶页签已撤）、
  `ui/shell.rs` 头、命令面板 Ctrl+P（Ctrl+K 为全局搜索）、`views/matrix.rs`
  标注未接线、`service.rs` 删除撤销说明、18j F4 贪睡现状。
- 口径裁决：Tauri 布局 × Argus 组件冲突项按 18d 既定裁决执行（标题栏 48/侧栏 184/
  详情内嵌 348/状态栏/Toast 右下等），逐条登记在 18o §2.3，不属缺口。
- 验收：check/clippy/fmt 0；`pure_logic` 65 passed ×2；geometry ×2 OK；release
  6m39s；截图 **53/53**；20k 安静窗口首帧 374/363/375ms、WS 87.6–91.1MB、
  空闲 0.062s/5s、滚动 p95 0.772–0.859ms；50k 首帧 385/387/391ms、
  WS 112.2–112.3MB、空闲 0.094–0.172s/5s、滚动 p95 0.835–0.845ms（P7 关闭，
  50k 全量装载为受支持上限）。

### 调整：顶部页签撤销、窗口三键与列表列头对齐（2026-12-07）

- 顶部页签（待办/统计/回收站/设置/关于）撤销：统计、回收站移入左侧底部，
  与设置、关于同组；待办页保留动作工具行（新建/模板/视图/详情/更多），
  并与标题栏之间增加 6px 间距。
- 窗口右上最小化/最大化/关闭与左侧动作按钮同一垂直中线；移除整条标题栏的
  拖拽命中区（父命中框会抢走三键的 HTMINBUTTON/HTMAXBUTTON/HTCLOSE），
  三键恢复可点击（实测最小化/最大化/关闭均生效）。
- 列表/表格表头固定列不收缩、不换行（flex_shrink_0 + nowrap/truncate），
  行内截止/优先级/项目/创建/状态同口径；表头行尾留白 48px 与两枚行尾
  快捷钮对齐，修复窄窗口下「项目」竖向换行与列错位。

### 新增：GPUI 18n 长尾全清（2026-12-07）

计划与关闭表：[`docs/18n-gpui-longtail-close.md`](docs/18n-gpui-longtail-close.md)。

- **同步诊断（F21）**：同步分区顶部「同步账本」折叠卡（上次同步/推拉水位线/
  清单 epoch/设备 + 数据桶与墓碑桶指纹）；诊断·云端存储新增「回收孤儿
  数据桶」（行内危险确认，只动 `tables/`、24h 窗口）；「仅推送 / 先拉后推」
  单向排障；Mica 材质读数（Windows 版本 / Mica 支持 / 系统透明效果 / 请求材质）。
- **CSV 导入（F25）**：改 core 可取消任务 + 150ms 轮询，显示已处理/总数、
  百分比与进度条；「取消导入」按行边界生效，已写入行保留。
- **详情长尾（F28/F29/F30）**：嵌套子任务「提到顶层」；活动 30→100「显示更多」；
  图片附件 28px 缩略图（仅本机缓存、加载时后台解码）；标题/描述 Esc 还原
  （不写库），再按 Esc 才收详情。
- **自定义主题（F22）**：外观页新增自定义主题卡片网格与添加/编辑/删除
  （名称 + 深/浅基底 + 7 预设色 + HEX 校验，删除行内确认）；应用即切
  模式与强调色并记录当前主题，手动改主题/强调色自动退出。
- **右键快捷图标行（F27）**：任务右键顶部新增日期图标行（一小时后 /
  今天晚些时候（22:00 后隐藏）/ 明天 09:00 / 下周一 09:00 / 选择日期时间 /
  清除）与优先级六档旗标行；菜单新增 `icon_row` 原语。
- **可访问性（K12）**：确认弹层容器级 Tab 焦点圈定 + `AlertDialog` 语义与标题；
  菜单按 Tab 关闭不漏焦点。
- **表格列布局（A3）**：五列可拖宽（双击复位）、列选择器显隐、左移/右移重排，
  宽度/顺序/隐藏列落盘；表头新增排序下拉。
- **原语层（A4/A9）**：设置卡/行原语抽到 `ui/settings.rs`；共享 select
  下拉 `ui/select.rs`（当前值按钮 + 菜单键盘导航 + ComboBox 语义）。
- **侧栏（A8）**：折叠/展开 250ms 宽度过渡；展开态右缘拖拽调宽（150–320，
  双击复位 184，键盘 ←/→/Home/End），宽度落盘。
- **补批（F15/F18/F23/A10）**：时间轴横向滚轮/触控板按跨度翻页（纵向留
  24h 滚动）；侧栏筛选器右键菜单（应用/管理/以该条件另存/删除）+ 行内删除
  确认；开源组件行可展开详情并「打开主页/复制链接」；统计页迷你柱/星期
  分布/热力图已覆盖趋势读数，不引图表库。
- 验收：check/clippy/fmt 0；`pure_logic` 65 passed；geometry ×2；release
  2m52s（补批 5m38s）；53/53 截图；20k 安静窗口首帧 310/315/390ms、WS 87–88MB、
  滚动 p95 0.707–0.810ms、稳态空闲 0.094–0.141s/5s；系统高负载复测
  首帧 520/578/608ms（环境 WARN，与 18m 终验同档）、WS 100MB。

### 调整：待办摘要卡移入统计页 + Windows 任务栏图标（2026-12-07）

- 待办页顶部 5 张摘要卡（今日 / 全部任务 / 完成率 / 逾期 / 收藏）移到统计页
  首屏，并保留「连续完成 / 近 30 天完成」摘要条；待办列表回归单卡片布局。
- Windows 构建把品牌 `.ico` 嵌入 exe（`build.rs` + `winresource`），AUMID
  `IconUri` 改用 `.ico`，修复任务栏/开始菜单显示系统占位图标。

### 新增：GPUI 18m 生产就绪收口（2026-12-07）

- 计划与状态表：[`docs/18m-gpui-production-parity-plan.md`](docs/18m-gpui-production-parity-plan.md)
  （三路审计差距表 + M1–M5 阶段；登记项与理由见 §2）。
- **Argus 组件/动效**：图标悬停动效（齿轮/刷新/箭头/眼睛/弹入；按 ElementId
  注册表 512 上限、减少动效闸门）；通用 FLIP（220ms `ease_out`，支持中断续播，
  任务行与项目行接入）；键帽按 `+` 一键一框；忙态 Spinner（统计/设置/详情/
  分诊/规划/筛选/标签加载态统一转圈）；确认弹层 6px 下移淡入近似 96% 落位。
- **Tauri 功能面**：批量动作撤销（字段逆 patch/批量完成/批量删除）；项目回顾
  「开始回顾」按项目任务子集开周回顾；回收站清理/清空两段确认 + 3s 冷静期；
  看板列满 60 条出口；矩阵格内虚拟化；分诊全键位（1-9/T/M/N/P/D/Enter/
  Backspace）；创建/详情新建标签；设置-日历立即更新；今日容量预算与今日
  已达成/已排修复（此前恒 0）；规划今天午休/粒度/无时长兜底/逾期开关；
  后台同步 KeyMismatch 自动打开恢复浮层；状态筛选多选；表格七列对齐
  （完成/标题/项目/标签/开始/截止/时长 + 多选态勾选框）；列表行元信息
  （我的一天快捷钮、提醒/重复/进度/时长/全部标签）；日历右栏行元信息、
  空态新建、+N 展开、周/年滚轮翻页；侧栏「回顾」入口与折叠条入口；
  筛选器损坏项保留与另存预填；冲突记录待处理/全部筛选；更新失败复制
  Release 链接与上次检查时间；首次关闭到托盘系统提示；Shift+F10/菜单键
  唤起任务菜单；详情子任务添加子级、活动字段前后值、标签/回收站恢复确认；
  列表/表格空态新建；工具栏独立模板下拉；开源组件筛选与排序。
- **性能**：写后整快照双跑去重（事件泵按「快照重拉已覆盖事件」跳过）；
  快照 5 路 overview 改已载任务单遍聚合（少 10 次全表 COUNT/GROUP）；
  窗口状态仅变化时落盘；perf 探针新增 12s 稳态空闲口径（保留 6s 早窗对照）。
- **登记未做（理由见 18m §2）**：表格列宽拖拽（A3，Tauri 亦固定列宽）、
  设置行原语抽取（A4，纯重构）、侧栏宽度过渡（A8，GPUI 0.3.14 无 div
  transform 通道）、同步账本/孤儿桶（F21）、自定义主题 CRUD（F22）、
  CSV 导入进度（F25）、详情 Esc 取消编辑（F30，InputState 吞 Esc）、
  时间轴滚轮翻页（F15 其余三档已接，时间轴滚轮保留给 24h 滚动）、
  详情关联/附件缩略图（F29 活动前后值已补）。

### 新增：GPUI 18l 长尾闭环（R4/R10/R11/R15，2026-12-07）

- **R4 拖拽 FLIP**：列表 drag/drop 记录落位前后各任务行的 Y 偏移，reload 落地后
  对移动的行做 220ms 相对偏移归位动画（`ease_out`；减少动效时直接落位），与既有
  上/下半区 2px 插入线共同构成完整拖拽反馈。
- **R10 退出前同步**：托盘「退出」与（托盘不可用时的）窗口 X 统一改为「退出请求」
  → `OrbitApp::request_quit`；设置页同步分区新增「退出时同步」（默认开启），
  已配置云同步时先同步一次（12 秒上限，超时/失败记日志后仍退出），退出前
  强制 flush 待写设置。
- **R11 长尾**：
  - 命令面板新增「最近任务」组（本会话最近打开 5 条，标题子串过滤；回车/点击
    直达详情）。
  - 详情描述只读态支持 Markdown 子集渲染（标题/段落/列表/任务清单/引用/围栏代码/
    分隔线；粗体、斜体、行内代码、删除线、链接着色），解析为纯函数并有单测。
  - 字段级 Ctrl+Z：焦点在标题/描述/评论/子任务/关联等输入框时，根级不再拦截
    Ctrl+Z，交给 InputState 原生 undo；无输入焦点时仍撤销「上一次删除」。
  - 外观新增「强调色」自定义：默认 + 蓝/青/绿/橙/红/紫/粉 7 预设，切档即时
    重绘（`theme::Palette` 缓存按强调色分键），进程重启后从 settings.json 恢复。
- **R15 性能长尾**：
  - 日历议程与回收站改 `v_virtual_list`（日头/任务行/回收站行只渲染可见窗口）。
  - 设置页写盘改 300ms 去抖（后台单飞线程只落最新快照），进程内 `load()` 返回
    最新值，退出前 `flush_pending` 兜底。
  - 本地/云端备份列表统一截断为最近 50 条（防止历史备份累积后一次建出上千行）。

### 新增：GPUI 18l 全量复刻收口（2026-12-07）

- 计划与状态表：[`docs/18l-gpui-full-parity-plan.md`](docs/18l-gpui-full-parity-plan.md)
  （R1–R15 逐项关闭/登记；基线 HEAD `f422239`）。
- **操作路径**：项目树拖拽改父/排序（移植 Tauri `planProjectDrop`，48px 横移阈值、
  嵌套/提升/同级重排三态、全量 DFS 重编号）；任务右键菜单抽 `open_task_menu`
  统一接入列表/表格/看板/矩阵/日历；表格 Ctrl/Shift 多选；日历「按截止/按开始」
  口径、日格右键新建、滚轮翻月。
- **详情体验**：24px 滑入/淡入与关闭保留绘制；切换任务保留旧详情占位且加载中
  阻断写路径；分隔条可聚焦（←/→/Home/End 调宽）；列表拖拽插入线。
- **功能补齐**：`views/repeat_editor.rs` 完整重复规则（模式/间隔/星期/结束次数与
  日期/按完成日/月高级语义/预览）接入详情与新建；快加 NLP chips 逐项取消 +
  视图默认（我的一天/今天/计划内/本周/收藏）；项目回顾角标、回收站剩余天数、
  筛选器损坏提示；评论输入改多行（Ctrl+Enter/按钮提交）、日历工具栏
  「更新节假日」。
- **可访问性/同步**：`theme::font()` 字号五档全量缩放（444 处 text_size）；
  标题栏云同步菜单（立即同步/取消/设置）、同步中态与离线/网络异常提示。
- **性能**：可见任务投影 Rc 缓存（非列表视图零深拷贝）、矩阵/议程减拷贝、
  reload 单飞合并、统计项目未完成数改快照聚合。

### 新增：GPUI 18k 复刻终验（2026-12-06）

- 计划与基线：[`docs/18k-gpui-final-parity-plan.md`](docs/18k-gpui-final-parity-plan.md)
  冻结 18j 之后剩余差距，按 P0–P5 阶段施工；O1–O9 为完成判据。
- **原语/视觉**：新增 `ui/segmented`（Argus 轨道 + `control_checked` 滑动胶囊，
  视图切换改接）；状态栏版本徽标（20 高胶囊、点击进更新日志）+ figure 双色 +
  数据库模式徽标；根行高 1.4、输入框统一 13px/faint 占位、表头 12/400/muted、
  按钮 400/底部强边、分组底色 8%、tooltip flyout/py2/px8、菜单不预亮/子菜单 Esc/
  外部点击一次穿透；确认弹层 420 宽 + 20 display 标题 + layer footer + 主按钮在前。
- **交互**：全部按钮/页签/导航/开关/分段选项 Tab 可达 + 2px accent 焦点环；
  `ui/toast` 栈（380 宽、flyout、3s、hover 暂停、成功/信息/错误图标、进 250ms/出 167ms），
  历史 51 处状态栏 notice 统一转 Toast；确认弹层聚焦卡片、Enter 确认 / Esc 取消，
  菜单/确认打开时根层不再执行全局快捷键；`switch_page` 统一页签/侧栏/状态栏/
  命令面板切页动画；Ctrl+Tab / Ctrl+1–5、列表 Home/End/PageUp/PageDown + Shift 连选 +
  光标滚入视野；`reduce_motion` 接入 GPUI 全局闸门。
- **功能**：详情「状态=已完成」、新建选「已完成」、看板拖入完成列三入口统一走完成引擎
  （写 done/done_at、重复任务续排）；父项目视图聚合全部后代任务与计数；
  底部居中批量条（完成/状态/我的一天/收藏/取消收藏/优先级六档/改期/移动项目/删除）；
  逾期分组「顺延到今天/明天」（保留时分，零点归 18:00）。
- **性能**：搜索 150ms 防抖 + 代次丢弃、仅表格视图推 `sync_views`；快捷视图计数
  代次缓存；TableView 行尺寸与 rows 同生命周期。20k release 热启动首帧 291–311ms、
  WS 102.3MB、空闲 CPU 0.094s/5s、滚动 p95 0.86–0.94ms（18j 1.53–1.84ms）。
- **验收**：pure_logic 48 passed ×2、clippy/fmt/geometry ×2 全绿、release 4m03s、
  48/48 场景截图（新增 Toast 亮暗/焦点环/批量条/确认弹层）。
- 登记下一轮：项目拖拽改父/排序、详情开合动画与分隔条键盘、拖拽 FLIP、
  其他视图右键菜单、重复规则完整编辑、快加 NLP 预览、日历开始/截止口径、
  字号档 FONT_SCALE、同步状态按钮/退出同步等（18k §2.4 R1–R15）。

### 新增：GPUI 18j Argus 字面对齐（2026-12-06）

- 组件原语按 Argus 源码重定：滚动条 10px 透明槽 + 4→6px 拇指；自绘弹出菜单
  （行 30 / 圆角 8 / 最小宽 220 / 无投影 / 子菜单 250ms / 键鼠导航）替换全部
  `PopupMenu`/`DropdownMenu`/`ContextMenu`；分段控件改为 250ms 滑动胶囊；
  设置表单统一 `ui::field`；自绘 TooltipHost（500ms/12px/无投影）替换全部 12 处按钮提示；
  `accent_soft` 对齐 accent@15%；40×20 开关与 Plain 按钮底部强边。
- 动效接线：页面切换 250ms 32px 滑入、页签指示条 250ms 滑动、菜单 167ms
  scale .96、对话框 scrim/卡面淡入、撤销 toast 250ms 上移；全部走 reduced-motion。
- 壳层几何切 Argus 源码值：列表/表格行 30、表头 34、状态栏 31（12px）、
  侧导航行 36/圆角 4/`hover_strong`、页签指示条 16×3 距底 2；设置页导航 184。
- 详情面板 248–520 可拖（双击复位、宽度落盘、开合 167ms 过渡）。
- Tauri 功能长尾：详情 Ctrl+V 剪贴板图片、系统文件拖入附件区、列表 TodayStrip
  （今日已达成/今日已排）、标题栏云同步状态入口。
- 性能：统计卡/行高/行计数/DB 模式缓存；20k 任务滚动 render p50 0.67–1.15ms、
  p95 1.95–2.06ms（优化前 14.6–18.8ms），WS 101.5MB，空闲 0.047–0.109s/5s；
  新增 `scripts/perf-probe.ps1` 与 `ORBIT_FRAME_TRACE`。
- 验收：纯逻辑 42 passed、clippy/fmt 绿、几何断言切新基线（status 31/row 30/
  table_header 34）、42 场景亮暗截图。Argus release 在未提权会话需要管理员任务
  管理器助手，同口径启动/内存不可测（已登记），滚动帧与其文档 2.3ms 同档。

### 新增：GPUI 桌面壳最终交付收口（2026-12-05 起，12-06 G19 收尾）

- 同步恢复闭环：密钥包导出/导入、v1→v2 升级、云端 rekey，以及 `[key_mismatch]`
  同步失败时自动展开的三路恢复浮层（密码解锁 / 导入密钥包 / 以本机为准）。
- 设置长尾补齐：回收站保留 7/30/90/永久、每日摘要开关与时刻、描述预览开关/延迟、
  持续提醒默认间隔、模板新建/编辑/删除、明文导出 JSON/CSV、CSV/ICS 导入预览、
  数据库维护（附件 GC + 日志 TTL + ANALYZE + VACUUM）、自动备份偏好、云端孤儿附件。
- 安全分区支持首次启用加密与清除主密码（整体库迁移，完成后提示重启）。
- 交互/AX：按钮原语统一 `Role::Button` + aria_label，详情 Esc 分层回退；
  新增 `scripts/check-geometry.mjs`（Argus 几何逐项断言）与
  `scripts/capture-screens.ps1`（锁屏会话 PrintWindow 截图）。
- G19 第二批：全局搜索接入评论结果；任务详情关联区改为关键词搜索浮层；回收站
  彻底删除/清空/过期清理统一延迟 5 秒提交并支持撤销；日历时间轴支持日/三日/周/两周
  跨度与拖拽改期、拖底改时长；任务右键菜单补齐日期、优先级、标签、项目、复制、
  提醒、评论与多选；设置·诊断新增日志目录入口，附件缓存支持逐项勾选清理。
- 任务详情提醒支持行内编辑：点提醒时间改期、持续提醒开关与 1/5/10/15/30/60
  分钟档、行上「持续 · 每 N 分钟」徽标一键翻转、删除前二次确认。
- 验收证据：33 张截图入库 `docs/screenshots/gpui/2026-12-06-final/`；
  20k 任务库 release 二次启动 336/314/330ms / 工作集 103MB / 空闲 CPU
  0.047–0.078s/5s；`pure_logic` 39 passed；几何断言与 release 构建均通过。

### 新增：GPUI 第三轮功能补齐（2026-12-05）

- **同步会话管理**：锁定/忘记会话、修改同步密码（v2 改密后全量重传，失败自动回滚）、
  测试连接、断开云同步；同步配置补自动同步/随改同步/超时/跳过 TLS/会话令牌。
- **备份闭环**：导出并上传云端副本、云端备份列表与恢复、外部 `.orfullsync` 导入、
  恢复前解密预览（版本/任务/项目/schema 警告）、设备 ID 展示。
- **任务级周回顾向导**：逾期/无日期/停滞三步，逐条顺延今天/明天/下周一、
  「动一动」或跳过，批量顺延；菜单同时保留「项目回顾」。
- **保存筛选器 14 键编辑器**：状态/优先级下限/项目/标签/截止范围/收藏/截止区间/
  创建时间/完成时间/有提醒/有附件/有未完成子任务；已存筛选器可改条件。
- **长尾第一批**：统计页优先级/星期分布；ICS 导出与「含已删除」开关；
  同步取消；子任务删除/上提；排程作息持久化；分诊补定明天/清日期/优先级/删除；
  冲突记录字段 diff；详情自定义提醒时间。

### 新增：GPUI 生产级终局对齐第二轮（2026-12-05）

- **已完成视图接入 Logbook**：按完成日倒序分组（「今天」徽标 + 「M月d日 星期X」），
  组内按完成时刻倒序；替换原先按列表排序平铺的语义。
- **侧栏补「已归档」折叠区**：归档项目可选中读任务、行尾/右键恢复；修复归档后
  从侧栏消失且无法恢复的断链。
- **关于页四分类**：应用信息（含实时数据库模式）/ 更新日志（core 同源）/
  开源许可 / 开源组件；移除「Tauri 版 / 视觉基线 Argus」等内部口径文案。
- **任务筛选**：状态（待处理/进行中/已完成）、优先级六档、标签筛选，标题栏显示
  可一键清除的筛选胶囊；全局搜索的项目/标签结果不再是无动作死行。
- **项目编辑**：右键「编辑项目…」支持重命名、10 色预设、上级文件夹、回顾节奏；
  归档区行可恢复。
- **同步配置补字段**：自动同步、随改同步、超时秒数、跳过 TLS 校验、S3 会话令牌
  （令牌留空沿用已存值，不回显）。
- **视觉收口**：设置分段选择器改为 Argus `control_checked` 浮起胶囊；列表/表格
  勾选框统一为 Tauri 方角规格（20 / 4 圆角 / 2px）；次按钮补 1px 描边；状态栏
  改为真实 `GPUI · SQLCipher/SQLite` 标识。
- **验收工具**：首帧探针补 `first_frame_ms`；截图脚本改为按窗口类名枚举 HWND
  （GPUI 的 DirectComposition 窗口在 `MainWindowHandle` 上恒为 0）。
- **仍待下一批**：同步会话管理（锁定/改密/忘记/测试/断开）、云备份上传与预览、
  任务级周回顾向导、保存筛选器 14 键条件编辑器，以及 P2 长尾清单（见 `docs/18i` §2）。

### 修复：主密码启用/清除的数据库迁移在连接池多连接下失败（2026-12-05）

- `migrate_to_plaintext` / `migrate_to_encrypted` 的 `ATTACH DATABASE` 是连接级
  状态；原实现经 `SqlitePool` 分多次执行，`sqlcipher_export` 可能落到另一条连接，
  报 `unknown database enc`。改为在单条池连接内完成
  `CHECKPOINT → ATTACH → sqlcipher_export → DETACH`，并补主密码全链路测试
  （启用加密 → 重启进解锁页 → 解锁 → 清除密码 → 回到明文库）。

## [0.1.4] - 2026-11-28

### 修复：关窗驻留回收后主窗建出来却打不开（2026-11-28）

- **现象**：关窗驻留超过 5 分钟（主窗被回收销毁）后，点托盘或再双击 exe 都没反应；
  之后每双击一次 exe 就多一个卡死的进程（现场 11 个，父进程 explorer）。
- **根因**：唤起入口在**窗口过程**里同步重建主窗（托盘 WndProc / 单实例插件
  `WM_COPYDATA` WndProc / 热键 WndProc），此时 tao 不在事件回调内，窗口几何变化
  产生的 Moved/Resized 被内联派发；与 `restore_state()` 持有的 window-state 插件
  互斥量互等 → 主线程卡在 futex 上永不返回（现场 RIP =
  `ntdll!ZwWaitForAlertByThreadId`）。是否触发取决于旧状态是否真的改变窗口几何，
  故表现为「有时候」。
- **修复**：唤起统一入口只切原子状态，建窗/恢复几何改为「工作线程 →
  `run_on_main_thread`」投递进事件循环，保证落在 tao 事件回调上下文（窗口事件
  排队而非内联）；单实例插件用同步 `SendMessageW` 转交 argv（无超时），新增启动
  看门狗——30s 未完成 setup 且首实例 `IsHungAppWindow` + 1s `WM_NULL` 探测双条件
  成立才结束它并重新拉起（判不出来只留痕，不误杀）；补主线程心跳（20s 无响应写
  `crash.log`）；冷启动 8s 兜底 show 不再重弹用户自己关掉的窗口。
- 详见 ADR 0006 §八（含现场取证与 0.1.3 复现步骤）。

### 修复：桌面到期提醒卡改为 10 秒自动收（2026-11-27）

- 到期提醒卡（`ReminderToast`，含「查看任务」+ 三档推迟）此前 `duration: Infinity`
  常驻，会一直压在右上角挡标题栏（用户反馈「这个一直没收」）。改为停留 10 秒自动收，
  与 04 §六 的提醒兜底口径一致；悬停/按在卡上时 sonner 暂停计时，操作不会被打断。
- 补 `onAutoClose` 清理 `reminderToastIds`：sonner 到点自动收只回调 `onAutoClose`，
  不回调 `onDismiss`，漏挂会留下指向已消失卡片的僵尸登记项。

## [0.1.3] - 2026-11-27

### 新增：移动端列表状态筛选多选（2026-11-27）

- **对齐桌面 #118**：桌面工具栏状态早于 2026-10-28 改为多选，移动端筛选抽屉仍是单档；
  本次把状态 chip 改为多选（全部 / 未完成 / 待办 / 进行中 / 已完成），多档之间为「或」，
  空集 = 全部状态。「未完成」保留为一键选中/取消「待办 + 进行中」的派生快捷档。
- **下推 core `status_in`**：恰好单档待办/进行中仍走原等值谓词（SQL 更省）；已完成或
  多档并选改走集合谓词——`done` 档兼容 `done=1` 与 `status='done'` 两种来源，未知
  `status` 回落 `pending`（与 core `status_in` 派生状态口径同源）。FRB DTO 早已有
  `status_in`，本次只补移动端 DTO/桥/mock 映射。
- **派生查询同步**：逾期置顶段剔除 done（只剩 done 时恒空）；「已完成 N」卡与 Logbook
  仅在状态集合含已完成时取 done 子集；保存筛选器的等值 `status` 与列表多选取交集。
- **验证**：`flutter analyze` 零问题、`flutter test` 全量 1341 绿（新增筛选多选 widget
  用例与纯函数/下推用例）；桌面 `vitest` 830 绿、`tsc` 零错误。

### 修复：桌面详情「添加提醒」缺相对截止/结束档（2026-11-27）

- **现象**：任务已有带时刻的截止日期时，详情页编辑既有提醒能看到「结束与截止」组
  （结束时 / 截止当天 09:00 / 截止前 1 小时·30·15 分钟），但点「添加提醒」的新提醒
  草稿弹层只有一小时后 / 今天晚些时候 / 明天 / 下周——两组提醒入口行为不一致。
- **根因**：`RemindersSection` 的两条渲染分支中，编辑既有提醒的 `DateTimePicker` 传了
  `dueDateMs` / `endMs`，新增提醒分支漏传；快捷选项组件据此不渲染相对组。
- **修复**：新增提醒分支补齐同一组上下文（并加 `data-testid="reminder-draft"` 便于
  回归）；新增 Playwright 用例断言 seed 任务（截止今天 10:00）上「结束与截止」组可见。

### 修复：同步快照、备份分页与迁移 0003——数据层一致性与不可见数据（2026-11-25）

- **同步 push 不再把远端清单记成已消费**：push 结束时原会 `update_from_manifest`——把
  `manifest_epoch` 与本机从未下载过的他端桶指纹一起写进 `sync_state`，下一轮 pull 要么
  命中 epoch 快路径整轮早退、要么逐桶比对命中假快照跳过，他端数据在本机永久不可见。
  快照改为只由 pull 在真正应用完一轮后写；代价是本轮自推的桶下次 pull 重下一次
  （LWW 同版本幂等），用一点流量换正确性。
- **v2 备份导出改键集分页**：原 `LIMIT/OFFSET` 每页独立读快照，导出期间软删会让后续行
  前移（跳行）、插入会重复，恢复侧 `actual != declared` 会整份拒收，等于备份失败；
  改 `WHERE is_deleted = 0 AND rowid > ? ORDER BY rowid`，游标 rowid 只作分页不进 JSON。
- **迁移 0003 补齐 uuid 唯一索引与 FTS 活行谓词**：attachments / saved_filters / templates
  三张同步表此前只有普通 `idx_uuid`，缺 UNIQUE 就丢了「同步主键防僵尸行复活」的兜底
  （先回填/去重再建索引，已有脏数据的老库不会启动即迁移失败）；四个 FTS `*_ai` 触发器
  补 `is_deleted = 0`（与 `*_au` 同构）并清理已索引墓碑——同步合并/备份恢复直写墓碑会
  占 MATCH 名额，导致存活结果漏命中。docs/03 登记 0003。
- **输入边界与解析一组修正**：`repeat_after` 增上界 1000（weekly 掩码分支逐日扫描按 N
  线性放大，脏数据可把 async 工作线程钉死），另两处 `as u32` 截断一并钳制；项目列表
  分页 offset 改用规范化后的 `page_size`（`page_size=0` 时第 2 页起恒返第一页）；CSV
  空行跳过改迭代实现（递归下 20MB 纯换行文件栈深=行数，panic=abort 直接退进程，且空行
  不计入 20 万行闸门）；迁移 ATTACH 路径补单引号转义（与 pool.rs 的 key 注入口径统一）。

### 修复：日界与缓存——ICS 往返、节假日跨年写入、热力图与小组件（2026-11-25）

- **ICS 导出日期按本地取、导入去 BOM**：`DTSTART;VALUE=DATE` 原先毫秒 → UTC 再截前 8 位，
  东八区本地零点落到前一天，导出 → 导入每往返一次再退一天；改取本地日期。`unfold_ics`
  补去 UTF-8 BOM：带 BOM 的 ICS 首行识别失败会整份解析出 0 行（CSV 侧早有剥离，ICS 漏了）。
- **节假日缓存三处修正**：`cfg_holidays.created_at` 改用毫秒（此前写秒，比全库小 1000 倍）；
  整年替换改 `INSERT OR REPLACE`（date 有 UNIQUE，12 月跨年条目会被两个年份的响应各给
  一次，裸 INSERT 让整年事务因约束冲突整体回滚）；自动更新失败也累加 `failure_count`
  （SQL 侧原子自增），设置页「连续失败 N 次」此前对自动更新恒为 0。
- **统计热力图日界与小组件「今天」**：热力图窗口去掉 `NaiveDate → and_utc →
  local_day_index` 往返——负偏移时区整体错一天并丢掉当年 12-31（东八区恰好正确，既有
  单测不会红）；小组件「今天」改明日本地零点，原先 `now+24h` 会在 18:00 后把明天任务
  算进今天，与角标/列表日界口径冲突。

### 修复：桌面写路径失败反馈与乐观回滚（2026-11-25）

- 回顾中心/周回顾失败此前是裸 `try/finally` 或只 `console.error`，用户点了没反应；统一
  toast + `errMsg`，回顾中心改为「先写库成功再关向导」，周回顾顺延部分失败不再整批标
  处置（失败行会从清单里消失）。
- 星标撤销白名单字段名 `favorite` → `is_favorite`（此前恒不命中、静默不可撤销）；子任务
  删除、项目拖拽失败补 catch，拖拽失败重拉真值回滚乐观排序；删除不存在的 `["count"]`
  失效（角标实际键是 `todo_tasks/sidebar-counts`）。

### 修复：桌面窗口化视图弹窗空数据、筛选重算与跨零点日界（2026-11-25）

- 周回顾/收件箱分诊在看板/日历/四象限/Logbook 下拿到空数组：数据源判据漏了
  `board/calendar`，`review/triage` 查询的 `enabled` 也漏 `calendar`；统一 `windowedTasks`。
- `visibleTasks` 的 memo 补 `taskReminders/attachmentTaskIds/openSubtaskTaskIds` 依赖：
  保存筛选器里「有提醒/有附件/有未完成子任务」条件此前不重算。
- 壳层 `todayZero` 只算一次：托盘跨零点后「我的一天」与今日角标停在昨天，补 60s tick。

### 修复：移动端失效链、订阅清理与交互细节（2026-11-25）

- **失效链**：`todo_labels` 补 `taskLabelProjection`——标签改名/改色后列表行内 chip 不再
  停在旧颜色（桌面同表映射早已带 projection）。
- **订阅与守卫**：节日补写进度层被返回键弹掉后不再误关节日缓存页；`ref.invalidate` 前先
  判 `mounted`；CSV 预览 await 后补 mounted 守卫；`BootGate` 保存 `listenManual` 订阅并在
  dispose close（重建后不再挂在已销毁 State 上）；提醒重排进行中的请求记 dirty、结束后
  补跑（此前直接丢弃且没有第二个定时器 → 漏排）。
- **交互细节**：搜索页区分加载/失败（此前两者都渲染成「输入关键词…」引导空态，失败零
  反馈）；保存筛选器展开只列 20 条补「共 N 条，以下只列前 20 条」；回顾中心「开始回顾」改
  `OrbitButton.secondary(compact)` 与同排另两颗同档；子任务「提到顶层」失败不再弹成功
  （`_mutate` 返回 bool，成功才提示）。

### 修复：设置页断开同步缓存、诊断缓存键与自启回读（2026-11-25）

- 断开云同步补失效 `["sync-config"]`：断开不产生 sync-progress 事件，标题栏云图标此前
  仍显示已配置。
- 诊断卡用 `["sync_config"]`、设置页/状态钮用 `["sync-config"]`，同一份数据两份缓存；
  统一 key，保存后诊断卡不再最长 60s 读旧值。
- CSV 导入轮询失败/异常在 finally 回收 job 并清 `jobRef`（此前双残留）；自启回读失败不再
  拿假设值冒充系统真值，改为「已提交但未核实」提示。

### 构建：开源组件清单对齐真实依赖并加一致性门禁（2026-11-25）

- 清单补 npm 18 条、Rust 31 条（许可证/仓库取自 `cargo metadata` 与 `node_modules`，
  非手填）；删跨来源重名的 flutter_rust_bridge，并移除零使用的 anyhow 依赖与其条目。
- 新增 `perf-metrics/oss-parity.mjs`：按四个 `Cargo.toml` + `package.json` +
  `pubspec.yaml` 的直接依赖比对「未登记 / 幽灵条目 / 重名」，`--gate` 缺项即红；接入 CI
  perf-gate。清单 119 条 vs 依赖 120 名（跨 npm/crates 去重），门禁通过。

### 修复：托盘/任务栏唤起打不开界面（2026-11-25）

- **现象**：关窗驻留托盘超过 5 分钟（主窗被超时回收销毁）后，点托盘图标（或点提醒通知正文）
  窗口虽被重建，却停在 IDE / 微信等窗口**后面**且不聚焦——观感就是「点了完全没反应、
  界面打不开」，反复点也一样；右下角提醒横幅弹出时最容易撞上这个时机（提醒在后台照常弹，
  用户顺手去点托盘，此时窗口往往已被回收）。
- **根因**：重建窗口的显隐仍由前端 `main.tsx` 首帧后 `show()` 决定（与冷启动同口径，
  `visible:false` 防空窗闪白），而 Windows 前台锁（foreground lock）只放行「持有前台权」
  的进程调 `SetForegroundWindow`；托盘单击与通知正文点击的输入事件都发生在 shell / 通知
  宿主进程里，本进程不是前台进程 → `show()` 只把窗口显示在 z 序原位并拒绝激活，
  Tauri 的 `set_focus()` 在后台进程语境下同样被静默拒绝。实测（release 0.1.2）：重建窗口
  `visible=true`、webview 已渲染、后台同步正常，但前台窗口始终是别的应用。
- **修复**：唤起统一走 `window_recycler::activate_window`——`show + unminimize` 之外，
  Windows 上补 `SetWindowPos(HWND_TOP)`（即使前台锁拒绝激活也保证「看得见」）+ 经典
  AttachThreadInput 绕前台锁（临时附加前台线程 → `SetForegroundWindow` → 立即解除）
  + `set_focus`；重建分支随后起守候泵 `watch_rebuilt_window`：窗口一出现就补最大化保留
  + 置前 + 聚焦，180ms 后复核未聚焦再补一次，5s 仍不显示则壳层兜底 `show`（对齐冷启动
  8s 兜底语义），10s 超时留痕。
- **顺带收口**：① **最大化态重建丢失**——实测 window-state 插件在重建窗口上只恢复了
  位置/尺寸，最大化没生效（重建后回到 1280×832）；回收销毁前记下 `is_maximized`，
  重建可见后由壳层补回（读一次即清，不泄漏到后续唤起）。② **重建并发防护**——托盘连点 /
  通知与托盘同时唤起只允许一个重建者（第二次 build 撞同 label 必然报错），失败按「窗口
  是否真的不在」重试一次。③ **唤起链路可诊断**——改用 `log::info!/warn!/error!` 落
  `app_log.log`（此前 `eprintln` 在 release 下不可见，重建失败等于无声悬案）。
- **验证**：`cargo test --lib window_recycler` 5 例（守候泵单拍决策/时长关系/最大化态
  一次性消费）；release 0.1.2 上复现了原缺陷（回收销毁后托盘唤起 → 窗口重建且
  `visible=true`、webview 与后台守护正常，但 `GetForegroundWindow()` 始终不是它），并用
  同一组 Win32 调用单独验证了「AttachThreadInput + SetForegroundWindow」在后台进程里能
  把前台抢回来。本机沙箱内子进程为低完整性（托盘注册被拒、无法对正式版窗口投递消息），
  重建全程的实机联调留在用户机器上按「关窗等待 >5 分钟 → 点托盘」复核。

### 新增：移动端应用内下载并安装 APK（2026-11-21）

- **此前只能跳发布页**：移动端「检查更新」发现新版本后打开 GitHub Release，用户需在浏览器里下载 APK 再手动安装，网络受限时尤其难受；本次对齐 PiggyCount 的「应用内下载 → 交系统安装器」链路。
- **core 给直链**：`update_api::LatestReleaseInfo` 新增 `apk_url`（`apk_download_url` 纯函数按 §3.4 的 `Orbit_<ver>.apk` 资产名与 `v<ver>` tag 拼出，容忍 `v` 前缀/空白），FRB `update.rs` DTO 镜像 + 移动 `UpdateInfo.apkUrl` 同步。
- **Android 壳**：新增 `UpdateInstallChannel`（`canRequestPackageInstalls` 检查、未知来源授权页跳转、FileProvider `content://` + 安装器 Intent）与 `res/xml/file_paths.xml`（只白名单 `cacheDir/update/`），Manifest 补 `REQUEST_INSTALL_PACKAGES`、FileProvider 与 `application/vnd.android.package-archive` 的包可见性查询。
- **下载与 UI**：`services/app_update_service.dart` 用 `HttpClient` 流式下载到 `getTemporaryDirectory()/update/`（200ms 节流进度、可取消、不完整/非 ZIP 头拒绝、版本串净化防路径穿越）；关于页新增权限闸门 → 下载进度弹层（浮起圆角卡片，失败可重试）→ 下载完成确认 → 调起系统安装器；未授权/下载失败/拉起失败均以发布页为兜底。
- **边界不变**：仍只在用户点击「检查更新」时请求一次，不轮询、不静默安装、不上报设备标识；覆盖安装的签名一致性由 Android 安装器按固定 release keystore 判定（`docs/08` §3.6）。
- **验证**：core `apk_download_url` 2 例、移动 `apkFileName`/`formatDownloadBytes` 5 例、`flutter analyze` 零问题。

### 构建：依赖审计基线补录两条 zip 4.6.1 advisory（2026-11-20）

- `v0.1.2` 首发时 `release.yml` 的 audit job 被 `RUSTSEC-2026-0545`（AES 条目未校验
  认证码，severity 6.5）与 `RUSTSEC-2026-0548`（本地头名与中央目录不一致）当场拦下——
  两条均为 advisory-db 在 0.1.1 发布后新补录，此前基线（2026-11-15）尚无此编号。
- 二者同属 `zip 4.6.1` 的读取/解包路径，与既有四条例外同源（`tauri-plugin-updater
  2.11.0` 锁定 `zip = "4"`，升 zip 9 需 Tauri 2.12 整套栈；updater 解包前先验签，
  归档来自本仓已签名 Release），按原口径并入 `.cargo/audit.toml`，解除条件不变。
- docs/08「依赖审计基线」节同步补录编号、日期与最新告警计数（两份 lock 现 5 / 15 条
  warning），并在复跑方式里补「cargo-audit < 0.23 无法解析新 advisory 格式」的前置要求。

### 构建：依赖升级消除两条新 advisory + 桌面壳 lock 同步（2026-11-27）

- `v0.1.3` 首推 tag 时 `release.yml` 的 audit job 被 `RUSTSEC-2026-0594`（cookie 0.18.2：
  fork 进程里私有 cookie nonce 可能重复）与 `RUSTSEC-2026-0592`（url 2.5.8：`Url::origin()`
  遇嵌套 `blob:` 栈溢出）拦下——两条都是 advisory-db 在 0.1.2 发布后补录，与代码改动无关。
- 二者都能按 patch 升级消除（不登记例外）：`cookie 0.18.2 → 0.18.3`、`url 2.5.8 → 2.5.9`
  （连带 `form_urlencoded 1.2.2 → 1.2.3`），两个 workspace 的 `Cargo.lock` 同步后复跑
  `cargo audit` 均 `exit 0`，warning 计数维持 5 / 15。
- 顺带修正桌面壳 `Cargo.lock` 的本地包漂移：`orbit-core` 版本跟上 0.1.3、去掉上一批已移除的
  `anyhow` 依赖行；`scripts/bump-version.mjs` 与 `bump:check`、发版一致性护栏一并覆盖桌面壳
  lock 的 `orbit-core`，下次 `pnpm bump` 不再漏。

## [0.1.2] - 2026-11-20

### 新增：持续提醒可设置「提醒间隔」（2026-11-17）

- **此前写死 5 分钟**：`is_constant=1` 的提醒到期未完成时按 `CONSTANT_REARM_INTERVAL_MS`
  原地顺延，用户对节奏无任何控制权——「吃药每 15 分钟催」与「周报每小时催」只能二选一。
- **行级间隔落库**：`todo_reminders.constant_interval_ms`（迁移
  `0002_reminder_constant_interval.sql`，`DEFAULT 300000`，存量行语义零变化）；core
  写入侧 `clamp_constant_interval_ms` 钳到 [1 分钟, 24 小时]，`0/负值` 回落 5 分钟。
- **全链路随行传递**：到期扫描 `list_due_reminders` 带出行级间隔 → `advance_fired_reminder`
  按行间隔顺延 → 重复任务实例平移时间隔随 `is_constant` 一并复制 → 双端推迟（桌面
  `snoozeReminder` / 系统通知推迟、移动 `landSnoozeInDb`）与移动后台补齐计划均继承原间隔，
  不会因点了一次推迟回落默认档。
- **桌面 UI**：详情/新建抽屉「持续提醒」开关下方新增「提醒间隔」档位（1/5/10/15/30/60
  分钟，shadcn Select 原语，共用 `ReminderConstantFields`）；行内徽标改「持续 · 每 15 分钟」，
  悬停与系统通知正文同步真实间隔。
- **移动 UI**：表单抽屉在开关下方给出「提醒间隔」行（`showOrbitSelectMenu` 档位菜单）；
  详情页「持续」徽标点按改为间隔菜单（间隔档 + 「关闭持续提醒」），未开启时预设指向设置页默认档。
- **设置页默认值（只作新建初值）**：桌面 设置 → 待办、移动 设置 → 持续提醒 各加「默认提醒间隔」
  （本机 localStorage / `LocalPrefs`，`todo_constant_interval_default`，不随云同步）；改它
  不回改已有提醒——单条间隔始终在行上显式可见、可单独调整。
- **验证**：core 新增 2 例（自定义间隔顺延 / 写入归一钳制）+ 迁移守护补 1 断言；
  桌面 vitest 830 绿、`tsc --noEmit` 通过、壳层 `cargo check` 通过；移动 `flutter analyze`
  零告警、全量单测绿（新增 `constant_interval_test`，推迟继承间隔补断言）。

### 修复：桌面端多实例——每次双击 exe 都在托盘里多出一个「循迹」图标（2026-11-17）

- **根因**：桌面壳从未注册单实例插件（`tauri-plugin-single-instance` 既不在
  `apps/desktop-tauri/src-tauri/Cargo.toml` 也不在 `lib.rs` 的 Builder 链上），而托盘在
  `setup` 里由 `TrayIconBuilder::with_id("orbit-tray")` 无条件创建——该 id 只在
  **单进程内**唯一，跨进程不构成互斥，双击 N 次就有 N 个进程、N 个托盘图标；
  连带的同步 60s 调度器、提醒 20s 轮询、备份调度器、回收站 TTL 与 SQLCipher
  连接池也全部成倍重复。
- **修复**：`lib.rs` 在 Builder 链**最前面**注册 `tauri_plugin_single_instance`
  （Windows = 命名互斥 + 隐藏消息窗 `WM_COPYDATA` 转发 argv；macOS = socket；
  Linux = D-Bus）。第二实例在插件 setup 阶段就把命令行交给首实例并
  `exit(0)`——早于 app `setup`，因此不会创建窗口、托盘与任何守护线程。
- **第二实例处置**：唤起并聚焦首实例主窗（窗口已被 300s 超时回收则经
  `window_recycler::show_or_create_main_window` 重建，与托盘单机/热键同一路径，
  这也是「托盘常驻进程被回收后双击 exe 能找回界面」的新入口）；`--hidden`
  自启姿态不抢焦点，首实例退出中（托盘「退出」的 15s 退出同步窗口期）不重建
  窗口，避免闪一下白窗。
- **已知边界**：单实例 key 取 `tauri.conf.json` 的 identifier（`cn.wait.orbit`），
  dev 构建与安装版共用同一把锁——dev 实例常驻时双击安装版会唤起 dev 实例（Tauri
  官方口径，不另作区分）。

### 修复：`--hidden` 自启驻留后唤起主窗不出现（2026-11-17，与上一条同批排查）

- **根因**：`startup_launched_hidden` 是 `setup` 阶段落定的进程级原子量，前端
  `main.tsx` 只在它为 false 时 `getCurrentWindow().show()`。窗口被 300s 空闲回收
  销毁后重建，新 webview 重跑启动链仍读到 true → 跳过 show，只剩后台 WebView；
  托盘单击 / 全局热键唤起走同一重建路径，同样踩到。
- **修复**：`window_recycler::show_or_create_main_window`（托盘、热键、重复双击 exe
  的统一入口）先调 `startup_cmd::mark_activated()` 清除该标志——显式唤起即脱离
  静默驻留姿态；8s 冷启动兜底 show 与「托盘不可用则关窗真退出」的判定随之读取
  正确状态。新增单测 `mark_activated_clears_hidden_state`。

## [0.1.1] - 2026-11-16

### 新增：计划内视图——按「先前 / 今天 / 明天 / 稍后」四段查看（2026-11-16）

- **双端快捷视图新增「计划内」**（对齐微软 To Do）：全部有截止日期的未完成任务，按本地日界分「先前 / 今天 / 明天 / 稍后」四段；空段不占位，段头带条数与折叠箭头（折叠态 `todo_planned_collapsed` 落本机，双端键名同族）。
- **取数复用既有谓词**：`has_due = true` + `done = false`（移动端 `buildPagedQuery` / 桌面 `taskPredicate`），无 schema / 同步白名单改动；侧栏角标各加一路 COUNT（移动端 8 路、桌面 7 路）。
- **分组口径**：`groupPlannedByDay`（移动端 `task_logic.dart` / 桌面 `task-filters.ts` 逐字同义）按日界分桶——今天 18:00 到期的任务在今天下午不算「先前」；组内按截止时刻升序，同刻回落拖拽序。计划内不叠逾期置顶段（「先前」段即逾期集），并禁用拖拽重排（段序由截止日决定）。
- **入口体验**：视图菜单 / 侧栏快捷行自动出现；视图内新建任务默认截止今天 18:00（避免建完即从视图消失）；空态文案引导补日期。
- **测试**：两端分组纯函数单测（日界边界、空桶省略、组内排序）+ 筛选与角标用例。

### 修复：Android 启动器图标黑底——自适应背景层改白底板（2026-11-16）

- **现象与归因**：移动端图标背景是黑的——自适应图标背景层为全透明（`ic_launcher_background
  = #00000000`），部分 ROM 的系统页（应用信息 / 最近任务 / 权限页）与启动器在绘制图标前会
  先铺一层不透光黑底，透明处即露黑；该合成按 alpha 判可见，改 `#00FFFFFF` 无效。
  2026-11-13 曾归因 ROM 并保持透明，本次按用户新口径「如果实在不行，改成白色的背景」收口。
- **改动**：`res/values{,-night}/colors.xml` 的 `ic_launcher_background` 改 `#FFFFFFFF`
  （亮暗同值，深色系统也不转深卡）；`values-v31`/`values-night-v31` 共用的
  `windowSplashScreenIconBackgroundColor` 随之变白（白圆底压在白启动屏上不可见，口径自洽）。
  `scripts/generate_icons.py` 与 `mipmap-anydpi-v26/{ic_launcher,ic_launcher_round}.xml`
  的产出注释同步改为白底板，重生成不会退回透明。
- **代价**：启动器上图标显示为白色（圆角）方块——2026-09-19 曾因该观感拒绝白底，现按用户
  口径接受；桌面图标、启动屏图、`assets/app_icon.png` 不受影响，仍为透明底。
- **验证**：白底 + 前景层（60% 安全区）按圆形/圆角方遮罩合成预览无裁切；纯资源改动，
  不涉 Dart/Rust 代码，无单测关联。

## [0.1.0] - 2026-11-15

### 构建：依赖审计门禁通过首发基线（2026-11-15）

- **首发卡点**：首次推 `v0.1.0` tag 时 release 流水线的 `audit` job 当场失败——根 `Cargo.lock`
  24 条、桌面壳 `Cargo.lock` 29 条 RUSTSEC 告警，`desktop` / `android` 构建与 Release 创建全部未启动；
- **升级消除**：`zip 2.4.2→9.5.1`、`quick-xml 0.36.2→0.42.0`、`rustls 0.23.43→0.23.46`、
  `rustls-webpki 0.103.15→0.103.17`、`webpki-roots 1.0.9→1.0.12`、`zstd 0.13.3→0.13.5`、
  `zstd-safe 7.2.4→7.4.1`、`zstd-sys 2.0.16→2.1.3`、`quinn-proto 0.11.17→0.11.19`、
  `quinn-udp 0.5.15→0.5.16`、`webpki-root-certs 1.0.9→1.0.12`——两份 lock 的审计从 24 / 29 条降到 0 条；
- **API 迁移**：quick-xml 0.42 移除 `BytesText::unescape()`（改 `xml10_content()`）、实体引用改为独立的
  `Event::GeneralRef` 事件、`QName::as_ref()` 由 `&[u8]` 变 `&str`——`s3::list_objects` 与 `webdav::propfind`
  补 `GeneralRef` 分支（否则 S3 键 / WebDAV href 里的 `&` 会被静默吞掉），并各补一条实体解码回归用例；
  zip 9 的 `ZipFile::name()` 返回 `ZipResult<Cow<str>>`，`full_sync_backup::decoder` 按坏包处理而非静默空名；
- **登记例外**：新增 `.cargo/audit.toml`，逐条登记 6 个上游受限项（`libsqlite3-sys` 的 sqlcipher-src 未跟进
  SQLite 3.54、`sqlx-mysql` 传递引入的 `rsa 0.9`、`tauri-plugin-updater` 2.11 锁定的 `zip 4.6`），每条附解除
  条件，基线结论写入 `docs/08` §「依赖审计基线」。

### 验证：同步功能 WebDAV / S3 端到端测试报告 run7（2026-11-15）

- **报告落库**：`docs/同步功能WebDAV端到端测试报告-2026-11-09.md` 与
  `docs/同步功能S3端到端测试报告-2026-11-09.md` 按 runId `20261115-run7` 重写执行记录
  （沿用 11-09 文件名便于逐轮对比），另新增 `docs/同步功能WebDAV端到端测试报告-2026-11-14.md`
  存档 run6（三实例 m1/m2/desktop，未重跑真机 GUI）。
- **本轮口径**：三端真机 GUI + Tauri 真壳全链路（自建 WsgiDAV 18080；移动二端改 5557 端口避免与
  桌面同机互撞），附件分片 `assets_parts` 与大附件走真实协议而非 mock；服务端对象逐项清点，
  OSS 深圳用隔离前缀 `orbit-sync-test/20261115-run7/s3`，测试数据不污染既有桶。
- **覆盖**：阶段 5 四项异常场景（限流 / 瞬断 / 半截体 / 时钟偏差）、冲突裁决与墓碑跨端传播。
- 本轮只补文档与结论，不改代码；结论与遗留项见报告正文。

### 修复：损坏数据覆盖 / device_id 全仓收口 / 冲突载荷可见化（2026-11-14）

- **P1 桌面三条「解析失败 → 空值 → 一保存就覆盖」路径**（第一批只修了移动端 `saved_filters_screen.dart`，桌面同型路径仍在）：
  - `saved-filter-builder.ts::parseConditions` 原先把非法 JSON 回落 `EMPTY_FILTER_FORM`，而编辑弹窗会把它经 `buildConditions` 序列化成 `"{}"` 提交 → **空条件覆盖原筛选器且不可逆**。更糟的是 `saved-filter-builder.test.ts` 把「`parseConditions("not-json")` 等于空表单」当成预期行为锁住了，静默损坏被测试固化。现改为返回 `FilterFormState | null`，弹窗区分「合法空条件 `{}`」与「损坏 null」，后者显示红色横幅、禁用保存并在提交处二次拦截；测试同步改为断言 `null`（另补 `null` / `[]` / `42` 三类非对象）。
  - `templates-section.tsx::draftOf` 解析失败「按空编辑」，保存时 `draftToPayload` + `templateUpdate` 会把空 payload 写回覆盖模板。现返回 `TemplateDraft | null`，列表摘要显示「（内容损坏）」时编辑入口同样拒绝打开并提示删除重建。
  - `color-theme.ts::readCustomThemes` 解析失败回落 `[]`，而 add/update/rename/remove 都是「先读 → 改 → `writeCustomThemes` 整体写回」，**一次新增就把损坏前的全部自定义主题覆盖掉**。现读侧留痕（`hasCorruptedCustomThemes()`）、写侧抛错拒绝、原始值备份到 `color_theme_custom_themes__corrupt_backup`；`theme-section.tsx` 的增/改/删补 try/catch 与可见提示，不再出现「调用抛错但 UI 报已保存」的假成功。
  - 新增 `corrupt-data-guard.test.ts` 锁住三条路径的「损坏不得被空值覆盖」契约。
- **P1 device_id 全仓收口（上一批「全入口」名不副实，11 处只改了 4 处）**：
  - `context.rs` 新增 `require_device_id()` 作为唯一云端写入口径（返回 `[config]` 可操作错误），`get_device_id()` 注释改为分级口径（事件元数据可空、云端写入绝不可空）。
  - `cloud_sync/push.rs` 增加 `ensure_device_id` 最终防线，置于 `push_all_impl` 任何副作用（读账本 / 取密钥 / 构造适配器）之前，覆盖漏网与新增调用点；`CloudSyncError` 新增 `Config` 变体并在 `category_tag()` 映射为 `config`，避免被当成网络故障无限重试或引导跳解锁页。
  - 写入链路全部改为 `require_device_id` / `?` 传播：桌面 `sync_runtime::engine_config_of_record`（返回 `Result`，`cloud_sync_cmd` 4 处 + `sync_crypto_cmd` 2 处传播）、`sync_scheduler` 两个后台入口（另补 `log::warn!/error!` 留痕，不再「定时同步无声无息一直失败」）、移动端 `orbit-flutter` 的 `engine_config_of_record` / `full_sync_backup.rs`。仅用于展示与备份 manifest 元数据的两处保留空串兜底，并逐一注明不参与云端 manifest / 检查点。
  - **更正一处技术口径错误**：多份注释与上一批 CHANGELOG 称「device_id 为空会让 `generic_repo` 跳过 Lamport 版本号写入」——不成立。v1 架构已移除 `lamport_version` 列，版本号由 SQL `version = version + 1` 维护，`generic_repo::current_device_id()` 只用于 `DbEvent.device_id`。真正受影响的是 `push.rs` 的 `manifest.device_id`、`touch_device()` 的 DeviceCheckpoint 与 `verify_manifest_write()` 的 CAS 比对，相关文案已全部改正。
  - `mobile-device-id-guard.test.ts` 护栏从「只读 `sync.rs` 一个文件」扩到 core + 桌面壳 + 移动桥三层，锁住「写入链路无 `unwrap_or_default`」「桌面 `engine_config_of_record` 返回 `Result` 且 6 个调用点带 `?`」「`push_all_impl` 首行调用 `ensure_device_id`」「展示类空串兜底必须带注释」。
- **P2 同步冲突页解析失败静默吞掉字段差异（双端）**：`sync-conflict-section.tsx::parsePayload` 与 `sync_conflicts_page.dart::_parse` 解析失败都回落空对象，`diffFields` 拿到两个空对象产出空差异表——用户在**看不到任何内容**时点「恢复」，可能把错误版本写回。现两侧都返回 `null`，渲染层显示「载荷损坏」并禁用展开与恢复（`parsePayload` 的行为测试同步改为断言 `null`，并保留「合法空对象 `{}` 仍返回 `{}`」）。
- **P3 损坏留痕与可见性**：`applySavedFilter` / 分页下推在条件损坏时是「忽略条件」，列表看着正常实际是全量数据——`task-panel.tsx` 标题旁新增常驻「条件损坏」徽标（含 `data-testid` 供 e2e 断言）。`day_planner_api::get_day_plan_prefs` 非法 JSON 回落默认后，UI 回显再保存会把损坏值整键覆盖，现首次读到损坏值时先原样备份到 `day_plan_prefs.corrupt`（新增 1 例 core 测试）。
- **发布构建显式置空 mock 开关**：`release.yml` 桌面构建步增加 `VITE_E2E_MOCK: ""`，覆盖可能从仓库/组织级 Actions Variables 继承的同名开关——原护栏只断言「文件里不含该字符串」，若组织级变量为 `1`，正式包会带 `window.__orbitMock` 而护栏仍全绿。`ipc-contract.test.ts` 改为「必须显式置空且不得为 `1`」，`docs/08` 同步更新措辞。
- **验证**：`tsc --noEmit` 绿；vitest **75 文件 / 818 例**全绿（新增 2 例损坏留痕护栏、1 例 core 行为对齐）；`cargo check --workspace --all-targets` 与桌面壳 `--all-targets` 均 exit 0；`cargo clippy --workspace --all-targets -- -D warnings` 绿；`cargo test --workspace --tests` 全部 `test result: ok`（`orbit-core` 982 例、`sync_fault_matrix` 14 例单独补跑 306s 全绿）；`flutter analyze` 零问题、`flutter test` **1316 例**全绿；Playwright **85 例**全绿；FRB 重生成后差异仅为 `full_sync_backup.dart` 一行文档注释（对应桥层文案改动，已入库）；`audit-unbounded` / `mobile-bridge-audit` / `bridge-parity` / `bump-version --check`（`VERSION_SYNC_OK: 0.1.0`）全绿；无开关的正式构建 `✓ built in 4.93s` 且 `dist` 中 `__orbitMock` **零命中**。**本批不含任何 tag、Secrets、dry_run、真机验收动作。**

### 修复：CI 双红灯 / 读取失败伪装业务状态 / device_id 全入口收口（2026-11-14）

- **P0 CI 两个 job 红灯（推 tag 会被发布链的 `needs: [audit, ci]` 直接挡住）**：`8746af50` 的 `ci` run `43579100108` 里 `rust-core` / `web` / `desktop-shell` 绿，`perf-gate` step 9「内存增长曲线与泄漏门禁」4 秒失败、`flutter-mobile` step 7「FRB codegen 一致性校验」失败。
  - `perf-gate` 根因不是内存回归：第一批给 `main.tsx` 的 `installBrowserIpc()` 加了 `import.meta.env.DEV` 守卫，生产构建时 Rollup 把整个 mock 分支摇掉，而 `growth-curve.mjs --gate` 量的**正是生产 dist 口径**、首步就要 `window.__orbitMock` 预置万行数据，缺桩即 `GROWTH_CURVE_FAIL` 秒退。现给 `main.tsx` 增加显式开关 `VITE_E2E_MOCK === "1"`，只在 `ci.yml` 的 perf-gate 生产构建步骤注入；`release.yml` 与正式发布构建不设该变量，dist 仍无 mock 特征字符串（已实测）。`ipc-contract.test.ts` 护栏改为「只在 DEV / 显式内存门禁构建生效」，并断言 `ci.yml` 有开关、`release.yml` 绝无开关。
  - `flutter-mobile` 根因是第四批新增私有函数 `current_device_id()` 未同步 FRB 生成物：`apps/mobile-flutter/lib/src/rust/api/sync.dart` 的 ignored functions 注释漏了该名字，CI 重新 codegen 后 `git diff --exit-code` 失败。本地用同一版本 `flutter_rust_bridge_codegen v2.12.0` 重生成并 `cargo fmt --all` 后补齐；`frb_generated.rs` 仅 import 顺序抖动，rustfmt 后无差异。
- **P2-A 读取失败伪装成业务状态（第五轮只读复核的 5 处漏网）**：`about-page.tsx` 的「数据库模式」、 `security-section.tsx` 的主密码状态原先把 `masterAuthHas()` 读失败 `.catch(() => setHasMasterAuth(false))`，会把加密库误报成「明文 / 未设置主密码」并摆出设置按钮——安全状态误报最危险。现改三态（`null` = 未知）+ `toast.error` + `console.error` + 错误卡与重试按钮；`sync-status-button.tsx` 的 `syncCryptoStatus().catch(() => null)` 会让点「立即同步」被莫名带到设置页且零提示，现明确报错并中止；`use-startup-sync.ts` 两处启动 catch 补日志（仍不阻断启动）。
- **P2-B device_id 前置校验覆盖全部云端入口（更正上一批口径）**：上一条 CHANGELOG 写「rekey / 改密 / 升级 v2 三条路径刻意保持 `unwrap_or_default()` 原口径，提前 `?` 会跳过失败补偿文案」——复核后该判断过于保守：`engine_config_of_record` 在这三条路径里都位于本机状态变更与云端写入**之前**，由它统一校验即可，完全不影响 `rekey_cloud` 失败时的补偿文案 / 密码回滚。现把 `engine_config_of_record` 改为返回 `Result<Option<SyncConfig>, String>` 并在构造时取 `current_device_id()?`，8 个调用点（now / force / 孤儿扫描 / 孤儿删除 / 分桶 GC / 升级 v2 / rekey / v2 改密）全部传播 `?`；三处 `context::get_device_id().unwrap_or_default()` 换成 `current_device_id()?`。v1 改密只换本机包装、不构造 SyncConfig，故仍不被拦。新增 `mobile-device-id-guard.test.ts` 4 例静态护栏锁住「无静默回落 / 每个调用点带 `?` / v1 分支不受影响」。
- **P3 裸 invoke 与重复实现**：`use-mica-effect.ts` 是全仓唯一绕过 `OrbitIpcError` 的裸 `invoke`（`apply_mica` / `disable_mica`），现由 `tauri.ts` 的 `micaApply()` / `micaDisable()` 包装层统一；两处组件各写一份、注释口径还相反的 `errMsg` 抽到 `@/lib/error-text`，`ipc-error-tag.test.ts` 护栏要求两处都从共享模块导入。
- **文档口径**：`docs/08` 的「审计观察期连续 2 次发版后再去掉 `continue-on-error`」已作废（硬拦截早已生效，首发时该条件永远无法满足），改为「首发前必须单独跑一次 audit 拿依赖基线」；首次发布验证清单第 2 条补上「main 上 `ci` workflow 全绿」与 `VITE_E2E_MOCK=1` 的 perf-gate 说明，护栏数 2 → 4。
- **验证**：`tsc --noEmit` 绿；vitest **74 文件 / 809 例**全绿（新增 4 例 bridge 护栏）；`cargo check --workspace --all-targets` / `cargo clippy --workspace --all-targets -- -D warnings` / `cargo test -p orbit-flutter --tests` 全绿（clippy 仅 Windows 增量锁文件 `os error 5` 环境噪声）；`flutter analyze` 零问题、`flutter test` **1316 例**全绿；Playwright **85 例**全绿；FRB codegen 重生成后仅 `sync.dart` 一行注释差异；`growth-curve.mjs --gate` **PERF_GATE_OK（win32：11 项阈值全过、跳过 0 项、3 档 × 3 次中位）**；`audit-unbounded` / `mobile-bridge-audit` / `bridge-parity` / `bump-version --check`（`VERSION_SYNC_OK: 0.1.0`）全绿；正式发布构建 `✓ built in 4.30s` 且 dist 无 `__orbitMock`。**本批不含任何 tag、Secrets、dry_run、真机验收动作。**

### 修复：代码-only 复核整改 · IPC 错误 tag 通道 / device_id 前置校验 / 解析上下文（2026-11-14）

- **P1 回归（第三批引入）IPC 包装打断 `[tag]` 错误通道**：`OrbitIpcError` 原先把 message 写成 `IPC 命令 xxx 失败：${detail}`，而 Rust 侧 `cloud_sync_cmd::err_tagged` 用 `[tag] message` 前缀、`syncErrorTag` 用 `/^\[(\w+)\]/` 从开头解析 → 6 个调用点全部失配：启动同步的 `key_mismatch` 不再跳恢复页、`cancelled` 从「已取消同步」变红色故障、解锁 / 改密的 `wrong_password` 文案失效、两处 `errMsg` 剥不掉 tag。与 2026-09-10 的 `[[key_mismatch]]` 双括号事故（见 `cloud_sync/error.rs::category_tag` 注释）同型。现让 detail 原样开头、命令名后置；`syncErrorTag` 另加从 `OrbitIpcError.reason` 解包的结构化兜底，不再单纯依赖字符串排列顺序。新增 `ipc-error-tag.test.ts` 9 例覆盖 5 类 tag 经包装后的解析与 `syncErrorAction` 路由，`ipc-contract.test.ts` 补静态反例护栏。
- **P2 移动端 device_id 静默降级**：`boot_gate.dart` 注释谎称「桌面同口径」，但桌面已是 await 的启动门控 + 回读断言，移动端因 fake_async 下 path_provider 永不 resolve 只能不 await、失败仅 `debugPrint`。现修正注释写明两端口径差异，并在 Rust 桥层新增 `current_device_id()`：`cloud_sync_now` / `cloud_sync_force` 两个无副作用的同步执行入口不再 `unwrap_or_default()` 回落空串（会跳过 Lamport 版本号写入、深层 `validate_config` 只报一句「device_id 不能为空」），改为 `[config]` 可操作错误「请重启应用后再同步」。rekey / 改密 / 升级 v2 三条路径在本机密钥已变更后才取 device_id，提前 `?` 会跳过既有失败补偿文案，故刻意保持原口径。
- **P3 解析与可见性收口**：`tauri.ts` 六处同步返回值的 `JSON.parse` 与 `cloud_sync_get_state` 原先挂在 `.then()` 里，invoke 包装只覆盖 reject，resolve 后的解析失败会抛裸 `SyntaxError`（既无命令名也无 tag）；现统一包装成带命令名的 `OrbitIpcError`。`sync-section.tsx` 的 `errMsg` 注释「保留 tag 前缀」与实现（剥前缀）不一致，已改正。`App.tsx` 启动门控错误页补「重启应用并重试」按钮——`useEffect([])` 不会重跑，此前用户只看到一行错误文字却没有可操作入口。
- **验证**：`tsc --noEmit` 绿；vitest 73 文件 / 805 例绿（新增 9 例 tag 回归 + 1 例静态护栏；首次与 cargo/flutter 并发跑时出现 forks worker 启动超时的环境噪声，串行重跑全绿）；`cargo check -p orbit-flutter --lib` 与 `cargo test -p orbit-flutter --lib` 绿（该 crate 无库单测，仅编译校验），本批改动段落经 `rustfmt --edition 2024 --check` 无差异（文件里另有两处**既有**格式差异，未动）；`flutter analyze lib/modules/shell/boot_gate.dart` 零问题；`flutter test` BootGate 两个文件 5 例全绿；Playwright `e2e/smoke.spec.ts` 36 例全绿（EXIT 0）。**core 与桌面壳 Rust 本批零改动**。

### 修复：上线就绪评估第三批整改 · 启动标识 / 发布硬门禁 / 错误可见性收口（2026-11-14）

- **P0 发布链此前没有真正的门禁**：`release.yml` 的 `audit` job 里 `cargo audit` / `pnpm audit` 都带 `continue-on-error: true`（第一批只删掉内层 `|| true`），且 `desktop` / `android` 仅 `needs: [audit]`，整条链与 `ci.yml` 无依赖 → tag 一推，即便 CI 全红、依赖有 CVE 也照常构建并公开 Release。现删掉两处观察期开关（审计转硬拦截），给 `ci.yml` 加 `workflow_call:` 后由 `release.yml` 以官方 reusable workflow 复用成 `ci` job，`desktop` / `android` 改为 `needs: [audit, ci]`。**口径说明**：跨 workflow 没有 `needs: ci` 语法；改用 `workflow_run` 会改变「tag 推送即发布 / dry_run / 手动 dispatch」的触发语义，风险更高，故选 reusable workflow（代价是发版时重跑一次 CI，正是「CI 不绿不得发版」的应有成本）。`release-workflow.test.ts` 新增用例锁住「审计不得再放水」与「两个构建作业必须等 CI」。转硬拦截前需先跑一次 audit 拿依赖基线，避免被存量告警卡住发版。
- **P1 device_id 设置失败被静默吞掉**：`App.tsx:41` 原 `dbSetDeviceId(id).catch(() => {})`。后端 `context.rs` 的 `OnceCell` 未写入时 `get_device_id()` 返回 Err、调用方回退空串并**跳过 Lamport 版本号写入** → 本地改动照常落库、界面照常可用，但云同步 `DeviceCheckpoint` / 真并发冲突判定静默失真。现失败（除幂等的 `already set`）一律上抛成启动门控可见错误；新增 `db_get_device_id` 回读断言非空（后端 `db_cmd.rs:213` 已有该 command，未设置时返回空串）；解锁分支补 catch 回到启动错误页，避免变成未处理 rejection。浏览器 mock 同步补 `db_get_device_id`，冒烟启动链不断。
- **P1 IPC 错误没有命令上下文**：`tauri.ts` 全部 `invoke<T>()` 只有编译期泛型断言、无运行时 schema（给几百个 command 全量加 zod/valibot 属 0.2 结构性改造）。首发版落零侵入第一层：把 `invoke` 改成本地包装，所有失败统一抛 `OrbitIpcError`（带 `command` 与原始 `reason`）；调用点形式不变，故 `ipc-contract` 的静态命令提取与 mock 契约不受影响。`playwright.config.ts` 明确写出 e2e「不覆盖真 Tauri 壳」的边界，`ipc-contract.test.ts` 新增 2 例护栏锁住包装与 DEV 守卫，防止把 mock IPC 全绿当成真壳验收证据。
- **P2 剩余静默吞错清零**：桌面 `sync-section.tsx` 六处配置/状态读取的 `.catch(() => {})` 改为 `toast.error`；`AutoBackupCard` 读偏好失败与 `BackupCard` 读设备标识失败同步可见化；`use-global-quick-add.ts` 唤起主窗失败改 `console.error`。`perf-marker.ts` 的度量打点**刻意保留静默**（注释已写明「度量链路绝不影响启动」）。移动端最后 3 处空 catch（`boot_gate.dart` 僵尸行清理、`notification_service.dart` 时区 fallback / 僵尸行清理）补 `debugPrint`，降级语义不变。
- **顺带清理**：`boot_gate.dart` 的 `Ref.exists` 在 Riverpod 3 被标 deprecated，analyzer 建议的 `provider.exist` 在 `FutureProvider` 上实测不存在（`undefined_getter`）；该处必须保留「不初始化 provider 就判断缓存是否就绪」的语义（直接 `ref.read` 会把万行任务全量拉回），故回退原写法 + 局部 `// ignore: deprecated_member_use` 并写明原因，`flutter analyze` 恢复零问题。
- **审查结论（未改代码）**：`cloud_sync/push.rs` 的 10 处 `log::warn!` 逐处核对，均属带状态登记的降级（计入 `failed_modules` / 不推进水位线 / 保留条目下轮重试 / 空数据覆盖守卫返回 Err），不存在「失败即丢数据」的静默分支，故本批不动同步引擎。
- **验证**：`tsc --noEmit` 绿；vitest 72 文件 / 795 例绿（含新增 3 例护栏）；`ci.yml` / `release.yml` 经 PyYAML `safe_load` 语法校验通过；`flutter analyze` 两个改动文件零问题；`flutter test` 定向 6 文件 63 例全绿；Playwright `e2e/smoke.spec.ts` 36 例全绿（新启动链含 `db_get_device_id` 断言在浏览器冒烟里跑通）。**core 与桌面壳 Rust 本批零改动**，沿用上一批 979 绿 / `cargo check --all-targets` 绿。

### 修复：上线就绪评估第二批整改 · 索引自愈 / 崩溃留痕 / 错误可见性（2026-11-14）

- **P2 拼音索引补偿写失败不置脏**：`todo_api.rs` 三处裸 INSERT（子任务提升为任务、重复任务下一实例、复制任务）在事务提交后调 `search_pinyin::sync_row`，失败只 `log::warn!`；注释声称「置脏兜底」但并无调用。哨兵行停在 `dirty=0` → `ensure_fresh` 走 O(1) 快路径跳过 `reconcile`，该任务在拼音搜索里长期不可见，直到下一次云同步/全量备份/导入恰好置脏。现统一走新增的 `sync_row_or_mark_dirty`：补偿写失败即 `mark_dirty`，下一次拼音查询必定对账补齐；`mark_dirty` 也失败时记 `error` 但不回抛（业务写已提交，回抛会被误判成整单失败）。新增 `sync_row_failure_marks_dirty_so_reconcile_can_repair_it` 锁住行为；`search_index_guard` 台账说明同步更新（SQL 语句条数不变，仍为 3）。
- **P2 崩溃日志超限整体清库**：桌面 `append_crash_log` 原在 `crash.log` 超 1MB 时用 `std::fs::write` 整体重建，一次崩溃就抹掉此前全部现场——排障最需要的「同一 panic 是否反复出现」序列丢失。现抽为 `append_bounded_crash_entry`：超限先轮转为 `crash.log.1`（保留上一代、覆盖更旧一代）再新建写入，磁盘占用上界约 2MB；轮转失败退回追加，宁可暂时超限也绝不覆盖历史。`PRIVACY.md §五` 同步披露轮转口径；新增 2 例桌面壳单测（未超限不轮转 / 超限保留上一代）。
- **P2 状态假成功**：分享建任务（`share_receiver.dart`）与任务表单（`form_bottom_sheet.dart`）的标签/子/模板子任务逐条挂载失败一律空 catch，最后仍弹「已从分享创建任务」或静默关闭面板。现累计失败数，关闭前用 `WaitToast.warning` 如实提示「有 N 项未创建成功，可在详情中补建」；主任务落库仍不被附属项失败阻断（部分成功口径不变）。
- **P2 静默吞错留痕**：`reminder_snooze.dart` 的推迟意图落盘 / drain 读取失败，`notification_service.dart` 的通知初始化降级、完成动作取消与确认横幅、pending 列表读取（影响启动补齐）、闹钟取消（可能残留僵尸闹钟）等空 catch 改为 `debugPrint` 留日志；容错语义与降级行为全部不变（后台 isolate 仍不弹 UI）。`BootGate._landSpooledSnoozes` 原已有日志，未改。
- **P2 桌面错误可见性**：`sync-section.tsx` 把「读取失败」伪装成「空列表」的三处（同步历史、本地备份历史、云端备份列表）改为 `toast.error` + 保留空列表（不卡加载态）——用户据这份列表决策「有没有备份可恢复」，静默失败会直接误导；`syncCryptoLock()` 的 `.catch(() => {})` 改为可见错误，避免用户以为 Data Key 已清出内存而实际仍可解密。新增 `error-visibility.test.ts` 3 例静态护栏锁住口径。
- **核验结论修正（Tauri fs scope）**：前批 CHANGELOG 记「零 scope 语义需真机核验」。本次核对 Tauri 2 官方 API 文档：`open()` / `save()` 返回的路径会**自动加入 filesystem scope**（会话级、重启清空）；而项目内 5 处 `@tauri-apps/plugin-fs` 调用（`sync-recovery-page.tsx` ×1、`sync-section.tsx` ×4）的路径**全部**来自 dialog。因此 `capabilities/default.json` 无静态 `allow` scope 并不导致 `forbidden path`，静态放通 `$HOME` 等反而扩大攻击面。决定**不改权限集**，只在 `description` 写入口径与「新增非 dialog 路径须补 `fs:scope` + 真机冒烟」的约束，并由静态护栏锁住「fs 权限不得配宽泛 allow scope」。**仍需真机权限冒烟**作为发布前验收项（浏览器 mock / 静态检查不能替代 WebView2 运行时）。
- **验证**：`cargo test -p orbit-core --lib` 979 绿（含新增置脏用例，468s）；`cargo test -p orbit-core --test search_index_guard` 1 绿；桌面壳 `cargo test --lib crash_log_tests` 2 绿、`cargo check --all-targets` 绿（仅增量锁文件 os error 5 环境噪声）；`tsc --noEmit` 绿；vitest 72 文件 / 792 例绿（含新增 3 例护栏）；`flutter analyze` 四个改动文件零问题；`flutter test` 定向 6 个文件 63 例全绿。

### 修复：上线就绪评估代码层整改 · 数据空洞 / 静默损坏 / 发布门禁（2026-11-14）

- **P1 墓碑静默空洞**：`cloud_sync/merge.rs` 旧格式墓碑（无整行快照且子表含必填外键）无法物化时此前只 `log::warn`，`errors` 为空 → `pull.rs` F86 不登记 `failed_modules` → 本轮 commit、桶指纹被记成已消费、epoch 推进，下轮命中跳过，该软删行永久不落库且不再重试。现登记行级错误，让 push 跳过本表、桶指纹回滚、下轮强制重拉；`legacy_tombstone_on_child_table_reports_failure` 锁住行为（含错误条数与 uuid 断言）。
- **P1 筛选条件静默覆盖**：移动端 `saved_filters_screen.dart` 编辑态 `jsonDecode(conditions)` 失败回落 `{}`、项目/标签加载失败回落空列表，保存即用空条件覆盖原筛选器且不可逆。现两类失败一律提示并拒绝打开编辑器；Controller 创建移到所有提前 return 之后，避免泄漏。
- **P1 发布审计双重放水**：`release.yml` 的 cargo audit 段除 `continue-on-error: true` 外，内层 `cargo install` / `cargo audit` 还各带 `|| true`——去掉外层也不会拦截。现只保留外层观察期开关；`release-workflow.test.ts` 新增用例锁住「审计段不得出现 `|| true`」。转硬拦截只需删两行 `continue-on-error`（口径见 `docs/08 §6`）。
- **P2 去 panic**：`csv_import_api.rs` 的 `unreachable!("ICS preset 已分流")` 改为 `Err`，并在 pub 入口 `csv_import_rows` 直接拒绝 Ics 预设（新增单测）；`tray.rs` 托盘图标 `expect` 改 `tauri::Error::AssetNotFound` 向上抛（setup 已有 `if let Err` 记录）。二者在 `panic="abort"` 下原会让整个进程消失。
- **P2 更新提示语义**：`updater-section.tsx` 拆分「下载安装」与 `relaunch` 的 catch；包已装好但重启失败时提示「手动重启」，不再误导用户重新下载。
- **隐私披露**：`PRIVACY.md` 补 v2 确定性派生口径——密钥强度完全取决于同步密码、同口令用户密钥相同、可离线猜测（每轮 600k PBKDF2）、忘密不可恢复、改密需完成云端 rekey。
- **生产入口**：`main.tsx` 的 mock IPC 安装加 `import.meta.env.DEV && !__TAURI_INTERNALS__` 守卫（保持同步调用不动启动时序；dist 产物实测已被 Rollup 摇掉 mock 模块）。
- **刻意未改**：`capabilities/default.json` 的 fs/shell 权限零 scope 未收紧——收紧会破坏「用户自选任意路径导出明文/备份」，且 Tauri 2 空 scope 语义需真机核验，留到发布前权限冒烟再定。
- **验证**：`cargo test -p orbit-core --lib` 978 绿；`cargo test -p orbit-core --tests` 全绿（lib 978 + 13 个集成目标，含 sync_fault_matrix 14 例，0 failed）；`cargo check --manifest-path apps/desktop-tauri/src-tauri/Cargo.toml --all-targets` 绿；`tsc --noEmit` 绿；vitest 71 文件 / 789 例绿（含新增审计护栏）；`flutter analyze saved_filters_screen.dart` 无 issue。

### 文档：Android 系统页图标黑底归因 ROM，保持透明底不处理（2026-11-13）

- **现象**：部分 ROM 的系统「最近任务 / 应用信息」页把启动器图标画在黑底上，观感像缺底板。
- **三种方案实测均拒**：实色白底板 → 全平台启动器出现白方块；`#00FFFFFF`（alpha=0）→ 该 ROM
  仍渲染黑底（其合成按 alpha 判可见、RGB 不参与）；深浅双底板 → 需拆启动屏色资源，且深色系统下
  启动器反而变深卡。
- **结论**：保持透明底（与桌面端一致），归因记入 `docs/adr/0004-release-engineering.md`，不改图标
  管线；日后若要动，先按该条复核。

### 修复：上线前代码收口 · 崩溃留痕 / 隐私边界 / 备份轮转 / 门禁补齐（2026-11-12）

- **CI 恢复绿**：`trash_api` 复用 TTL 物理清理路径后，`search_index_guard` 台账仍记 3 处（实际 2 处）导致 `cargo test --workspace --tests` 红，CI `rust-core` 连续失败；台账按实际处数下调并写明收敛原因。新增 `desktop-shell` job（`cargo check --manifest-path apps/desktop-tauri/src-tauri`，带 Linux webkit2gtk 依赖）——壳层此前只在发版矩阵首次编译，改坏要等打 tag 才发现。
- **崩溃留痕（兑现 PRIVACY 承诺）**：桌面 `run()` 安装 panic hook，`panic = "abort"` 退出前把位置与载荷追加到 `{app_log_dir}/crash.log`（1MB 上限自重建）；Builder 失败由 `.expect()` 改为 `unwrap_or_else` 写同款日志后退 1。移动端 `main.dart` 补 `FlutterError.onError` + `PlatformDispatcher.instance.onError`，落应用数据目录 `crash.log`，不上报远端。
- **日志窗口可用**：`tauri-plugin-log` 从默认 40KB/KeepOne 改为 4MB/KeepSome(5)，一次同步失败仍可回溯。
- **锁中毒不再 abort**：`crypto_cmd::PendingDbKey`、桌面提醒轮询、移动端提醒轮询的去重集合改 `unwrap_or_else(|p| p.into_inner())`；`panic = "abort"` 下原 `lock().unwrap()` 会把「少弹一条提醒」升级为整个进程消失。
- **core 生产路径去 panic**：重复任务月推进的 `expect` / `last_day_of_month` 的 `unwrap` 改为越界回退（保持原日期 / 28 天）并 `log::warn!`；续传重试的 `set_len` 从静默吞错改为失败即中止（避免落盘半截错位文件）。
- **备份目录有界**：新增 `MAX_AUTO_BACKUPS = 10` 与 `prune_backups`，自动备份（同步前 / 定时）按份数轮转；手动导出不参与裁剪。备份历史与轮转失败由静默改为 `log::warn!`。
- **Android 隐私边界**：`allowBackup=false` + `dataExtractionRules` 全量排除（明文库、`sync_configs.credential`、小组件 SharedPreferences 不再进系统云备份 / `adb backup`）；`usesCleartextTraffic` 保留（局域网自建 WebDAV），改由两端同步设置页在保存 `http://` 端点时明确告警。`PRIVACY.md` 同步披露凭据列、系统备份关闭、明文 HTTP 风险，并修正 `.orfullsync` 扩展名与日志口径。
- **桌面 CSP 收紧**：`tauri.conf.json` 的 `csp: null` 改为白名单策略（`script-src 'self'`、`style-src 'self' 'unsafe-inline'`、`connect-src ipc: http://ipc.localhost`、`img-src` 含 `asset:`/`blob:`/`data:`）。**桌面冒烟已确认（2026-11-12，CDP 接管真实 WebView2）**：文档响应头按白名单注入且动态内联脚本被 `script-src-elem` 拦（证明策略生效），启动全程无其他违规；IPC 通（`ping` / `crypto_sha256` 8ms）、附件 blob 图片与音视频预览均正常。**口径提醒：桌面 `tauri dev` 不注入 CSP**（Tauri `PROXY_DEV_SERVER = cfg!(all(dev, mobile))`，dev 直连 `devUrl`，实测文档响应头为 `null`），验证只能用构建产物：`pnpm tauri build --debug --no-bundle` 后跑 `src-tauri/target/debug/orbit.exe`（加 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222` 即可接 CDP 复现）。现策略下 `connect-src` 不含 `'self'`，前端不得新增同源 `fetch()`（目前无此调用，刷新一律走 IPC）。
- 验证：`cargo check -p orbit-core --all-targets` / `orbit-flutter` / 桌面壳全绿；clippy `-D warnings` 绿；`search_index_guard`、`backup_repository`（14）、`full_sync_backup_api`（12）、`http_client`（14）、`todo_api`（63）定向绿；vitest 788 绿；移动端提醒推迟 31 例绿、`flutter analyze` 零问题；`pnpm typecheck` 绿。

### 修复：首发前代码缺陷收口 · 数据一致性与基线护栏（2026-11-12）

- **清空回收站纳入同步守卫**：`trash_api.rs::purge_all_trashed_tasks` 改为复用 `purge_todo_tasks_before(pool, i64::MAX)`，与 TTL 同源判定「删除早于上次成功 push 才允许物理清」；此前清空会一次抹掉整批未上云墓碑，云端旧存活数据在 pull 时批量复活。子表集合式 DELETE / 独立 id-uuid 投影 / db-change 事件口径全部复用，返回值仍为删除数，被守卫跳过的墓碑待下次成功 push 后再清。新增两条回归用例；`ADR 0005` 的「手动 purge 无守卫」例外收窄到单任务彻底删除（§3.1/§3.2/§五同步）。
- **迁移基线冻结与可操作错误**：`db/pool.rs::init_pool` 对 `MigrateError::VersionMismatch` 返回「先备份当前库（含 -wal/-shm）→ 云同步 / 全量备份恢复 → 切勿直接删库」的中文指引，不再只抛 `migration 1 was previously applied but has been modified`；`tests/migration_incremental_upgrade.rs` 新增 `baseline_migration_checksum_is_frozen`，把 0001 字节 SHA-256 锁成常量（CI `cargo test --workspace --tests` 拦截误改基线），常量按 2026-11-12 并回 0002 后的基线定稿。本批未改 `0001_init.sql`，其头注「init_pool 无兜底」的旧描述以 `pool.rs` 实现为准。
- **Android 必败加密入口**：`settings_screen.dart` 安全卡按 `defaultTargetPlatform` 门控——Android 明文库不再摆「开启加密（设置主密码）」（`sqlcipher_export` 在纯 SQLite 下必报 no such function，ADR 0001 §1.2），改为「本机加密暂不可用」只读说明；非 Android 入口不变。新增 `test/settings_encryption_test.dart` 两例锁住两端分支（debug 平台变量须在 test body 内复位，否则 `_verifyInvariants` 抢在 tearDown 前报错）；`ADR 0001 §七-③` 的「设置页只读设计」结论随本次复核更新。
- **验证**：core lib 975 绿、`trash_api` 16 绿、`db::pool` 3 绿、迁移守护 8 绿、`cargo clippy --workspace --all-targets -- -D warnings` 绿；`flutter analyze` 零问题、全量 `flutter test` 1316 绿（含新增 2 例）。`%TEMP%` 权限假红按既有口径重定向后复跑。

### 变更：未发布的 0002 增量迁移并回 0001 基线（2026-11-12）

- `0002_task_start_sort_index.sql`（开始时间档键集分页索引 `idx_todo_tasks_keyset_start`，2026-10-30 引入）晚于 v0.1.1 tag、未随任何 release 发布，按「未发布可合并」档并回 `0001_init.sql` 的键集索引段并删除增量文件；schema 与「0001 + 0002」等效，`_sqlx_migrations` 从 2 条收敛为 1 条。
- 代价仍是 version 1 校验和变化：已有本地库下次启动判 `VersionMismatch`，须删库重建 + 云同步 / `.orsync` 恢复（与 2026-10-27 全量并回同一处置）。
- 同步口径：`0001` 头部来源清单、迁移守护测试新增索引回归、`docs/03 §二` 并回对照表与例外记录。

### 修复：首发前代码缺陷收口（2026-11-12）

- **发布流水线**：`release.yml` 的 Release 资产枚举从不存在的 `releases/assets/{id}/assets` 改为 `releases/{id}/assets`；枚举结果先落变量并显式检查 `gh api` 退出码——原先放在进程替换 `< <(...)` 内，失败不会触发 `set -e`，会被读成「空资产表」再误报成签名密钥不匹配。首发时「上一轮 latest.json 回落签名」必然为空，故该错误必然导致空清单拒绝发布。新增 `apps/desktop-tauri/src/test/release-workflow.test.ts` 静态护栏（`dry_run` 不执行 manifest 作业，端点写错在预演里发现不了）。
- **加密格式首发定型**：确定性 nonce 从 hex 字符串前 12 个 ASCII 字符（48-bit 有效熵、生日界约 2^24）改为 SHA-256 原始摘要前 12 字节（96-bit）；`crypto/sha256.rs` 新增 `sha256_bytes` 并让 `sha256_hex` 复用；`cloud_sync/crypto_io.rs` 与 `cloud_sync/asset_container.rs` 同口径。读侧从 payload / 容器头取 nonce、不重算派生式，故格式仍为 0x01、旧密文可解（补回归用例），在零存量数据的首发窗口一次定型，不留兼容分支。
- **KDF 单调不降级**：`sync_crypto/service.rs` 导入云端 `crypto/config` 时，iterations 低于本地 meta 即在 PBKDF2 之前返回 `Bundle`（`force` 不豁免——force 只授权切换 Data Key）；此前降级只会表现为「密码错误」。全局 `MIN_KDF_ITERATIONS` 保持 200k：v1 备份容器头固定写 200k，抬高下限会直接破坏备份读写。
- **明文残留**：`db/migrate.rs` 新增 `cleanup_orphan_migration_tmp`，`db/pool.rs` 在 `init_pool` 最前面清扫 `*.db.plain_tmp` / `*.db.enc_tmp`，覆盖「导出成功 → rename 前进程崩溃」留下整库明文副本的窗口（F80 此前只清导出失败路径）。
- **CI 门禁**：`ci.yml` rust-core 由 `cargo test --workspace --lib` 改为 `--tests`（覆盖 12 个此前从不进 CI 的集成测试文件），新增 `cargo clippy --workspace --all-targets -- -D warnings`，去掉重复的 `sync_fault_matrix` 步骤；`AGENTS.md` 同步口径。门禁一接上即抓到 `search_index_guard` 台账漏登记 `dev_seed_api` 四组直写路径（生产代码已 `mark_dirty`，补齐台账即绿）；另以等价重构清掉 `generic_repo.rs` 两处 clippy 告警，使 `-D warnings` 可用。
- **配置与文档**：`.gitignore` 补 `.env` / 私钥规则；修正 `AGENTS.md` 的 `fl_chart` 依赖声明、`docs/adr/0004` 的 Android debug 回落描述、`docs/07 §六` 与 `#114` 已完成状态的矛盾；`docs/08` 首次发布清单补 manifest 端点护栏校验步骤。
- **验证**：vitest 788 绿、`pnpm typecheck` 绿、`pnpm build` 绿、Playwright 冒烟 85/85 绿（20 spec）、`flutter analyze` 零问题、全量 `flutter test` 1314 绿、core lib 970 绿（首次全量的 166 个 `PermissionDenied` 是 `%TEMP%` 对 cargo 子进程拒写的环境性假红，重定向后消失）、集成测试目标全绿、`cargo clippy -D warnings` 绿、`bump:check` / 无界审计 / 双端桥门禁全绿。`release` 的 `dry_run` 预演属远端 Actions 动作、本地不执行，由 `release-workflow` 静态护栏与 `docs/08` 清单第 3 步覆盖 manifest 端点。
- **刻意保留**：`csp: null`、`usesCleartextTraffic`、移动端空 catch、AAD 渐进绑定、v1 备份 200k、桌面壳 clippy/rustfmt 债——分别需要真机验证、产品决策或牵连备份格式，不在本批范围。

### 变更：发版流程补「已发布更新日志事后纠偏」例外口径（2026-11-11）

- **背景**：上一条应用内 `0.1.0` 日志按当前代码重写是用户显式要求的内容纠偏，不是发版动作；原 `docs/08` §3.2 只写「按 tag 边界提炼、不改历史段落」，会被读成版本漂移。
- **口径**：`AGENTS.md` 发版流程节与 `docs/08` §3.2 增例外条款，`data.rs` 头注释自证——`version` / `date` 与仓库 `## [0.1.0]` 归档段不动，纠偏说明及发版后逐批明细留 `[Unreleased]`，下次 bump 仍按 tag 边界追加；护栏只校验版本号与日期格式，内容口径由用户确认。
- 本次只改文档与注释，不改 `0.1.0` 条目内容，也不改版本号。
- **后续（2026-11-15）**：用户显式要求「0.1.0 发布日期就是今天」，该指令优先级高于上述例外条款的「date 不动」——两份日志的 0.1.0 日期统一改为 `2026-11-15`，`[Unreleased]` 清空，原 [Unreleased] 内全部批次一并归入 0.1.0 归档段（口径见本文件开头的「发布日期口径」引注与 `docs/08 §3.2` 的同名例外条）。

### 变更：应用内 0.1.0 更新日志按当前代码重写（2026-11-11）

- **双端同一份**：桌面 `changelog_versions` 命令与移动 FRB 同名桥都读
  `crates/orbit-core/src/models/changelog/data.rs`，壳层只渲染，分类标签同口径；本次只改
  这一处，两端「关于 → 更新日志」内容一致（测试用 mock 各自占位，不属生产口径）。
- **按代码纠偏**：云同步改「WebDAV / S3 兼容存储」两档（OSS 是 S3 方言）、视图改五档 +
  Logbook 特殊态、备份包改 `.orfullsync`（`.orsync` 仅遗留读兼容）、首模块「今天」更名
  「视图」、应用内更新按端区分（桌面下载→验签→安装重启 / 移动只打开发布页）、Android
  主屏小组件/磁贴/角标与桌面托盘各归其端，不再笼统写「双端全功能」。
- **补齐发版后批次**：把 2026-09-26 至 11-11 的工作按模块归并进同一条目
  （规划今天/收件箱分诊/回顾、时间轴与多档日历、拼音搜索与 NLP v2、流式备份与同步诊断、
  flutter_miuix 玻璃体系与帧耗时门禁、端到端同步修复、品牌图等）；版本 `0.1.0` 与发版
  日期 `2026-09-26` 不变，仓库侧逐批明细仍留在 [Unreleased] 段，历史归档段落未改。
  （2026-11-15 起：发版日期已按用户要求改为 `2026-11-15`，[Unreleased] 清空，本条所述
  的「逐批明细留 [Unreleased]」不再是现状，明细已全部并入 0.1.0 归档段。）
- 验证：Rust `changelog` 单测、发版一致性护栏 vitest、`pnpm bump:check` 通过。

### 变更：全平台品牌图换为扁平「C 环 + 对勾 + 轨道」版（2026-11-11）

- **单一源图、一次产出**：新图入库为 `scripts/icon-asset-2026-11-11.png`（1080² 透明底），`scripts/generate_icons.py` 切到该源并按 alpha 动态裁紧框（不再硬编码旧图 bbox）；桌面 Tauri 全尺寸族 / ICO / ICNS / Windows Store 族 / `icon-transparent.png`、关于页 `app-icon.png`、Android 启动器 / 自适应前景 / 启动屏 / 通知小图标、Flutter `assets/app_icon.png`、设计母版全部重生成，两端仍是同一枚图标。
- **自检口径**：旧「环带十二点蓝色采样」绑死闭合圆环构图，改为「透明底 + 不透明/蓝色覆盖率」通用校验；小尺寸 alpha 陡化、短轴定标、2x 密度族等既有口径不变。
- **补齐品牌露出**：新增桌面 `favicon.ico` 并在 `index.html` 接线；桌面标题栏、解锁页、关于页与移动端解锁页、关于页、开源许可品牌卡均改为展示同源资产（关于页去掉圆角裁切与矩形阴影，完整显示透明图）；功能型图标（快捷方式、小组件、Lucide）不属品牌位，保持原样。
- **历史脚本**：`scripts/gen_orbit_icon.py` 标注废弃（误跑会用旧手绘图覆盖 `icon-transparent.png`），ADR 0004 补 v6 换版记录，v5 段落留作历史存档。

### 优化：同步开始即说明「本次为全量比对」（2026-11-11）

清掉 `sync_state.json` 后首轮走全量比对（实测 205 s），进度区此前只显示「准备同步…」，用户容易当成卡死直接取消。现由 core 在 `SyncProgress::Starting` 上回传 `full_compare`：push 侧判据 `rekey || last_pushed_clock_ms <= 0`（与 `scan_local_buckets` 的 `watermark <= 0` 同源），pull 侧判 `never_synced`（本机无桶指纹快照）。

- **文案单点**：`display_text` 在 `full_compare` 档产出「正在做全量比对（本机无同步账本，可能较慢）…」，移动端直接展示（该行改用强调色，免得被当成普通进度）；
- **桌面**：`syncProgressText` 同口径分支，`SyncProgressEvent` 的 `full_compare` 为可选字段（旧载荷/缺字段回落原文案）；
- **桥接**：FRB `SyncProgressDto` 与 Dart 镜像各加一列（`serde(default)` 保证旧壳反序列化不炸）。

验证：`cargo test -p orbit-core --lib cloud_sync::` 247 通过（新增「首轮 true / 幂等轮 false」与「旧载荷缺字段回落 false」用例）；`cargo check -p orbit-flutter` 通过；桌面 `sync-status.test.ts` 29 通过 + `tsc --noEmit` 通过；移动端 `flutter analyze` 无 issue、`sync_status_button_test.dart` 6 通过；codegen 重生成后产物只含该字段（3 文件 / +20 行），该批生成物需随本条目一并提交后 `pnpm frb` 自检才转绿。

### 修复：同步历史「耗时」恒为 0.0s、计数口径被读成行数（2026-11-11）

端到端测试在真机上发现：同步历史每行都显示「耗时 0.0s」，连 205s 的全量轮也不例外——`record_incremental_history` 的 `insert` 与 `update_status` 同传一个 `now_ms`，`started_at == finished_at`。同时 `pulled_count/pushed_count` 记的是「模块数 + 附件数」，UI 却写成「拉取 259」，被读成 259 行。

- **耗时**：`record_incremental_history` 增加 `started_at_ms` 入参，`sync_now` / `push_only` / `pull_then_push` 三处在进入 `*_inner` **之前**取时刻，`finished_at` 仍取写入时刻；取消/失败轮次同样得到真实耗时。新增断言「`finished_at - started_at ≥ 1.2s`」的用例锁住行为。
- **口径**：桌面 `sync-section` 与移动 `sync_settings_page` 的历史行改「拉取 N 项 / 推送 N 项」，卡片底部常驻「1 项 = 1 个数据模块或 1 个附件，不是行数」；`SyncHistory` 结构补文档注释（`0001_init.sql` 冻结基线里的「本次拉取行数」注释以代码注释为准）。
- **排障 toast**：双端「先拉后推完成」补报推送模块数（此前只报拉取，推上去的改动不可见），「仅推送完成」统一为「推送 N 个模块」。

验证：`cargo test -p orbit-core history_` 9 通过；`flutter test test/sync_settings_page_test.dart` 19 通过；`apps/desktop-tauri` `pnpm typecheck` 通过。

### 优化：同步历史/账本自动刷新、移动端日志级别回归 Info（2026-11-11）

- **两张同步诊断卡自动刷新（移动端）**：同步历史与同步账本此前只在「进入页面」和手动「刷新」时回读，刚同步完看到的还是上一轮的记录（桌面端早已订阅 `sync-finished`）。改为订阅 `syncProgressProvider` 的终态事件（`done` / `error`）自动重读，双端口径对齐；终态若落在某次回读的飞行窗口内（进页面那一下正好同步收尾），置位后在读完后补跑一次，不再要求手动点「刷新」。
- **移动端 logger 安装顺序**：`init_app` 里 `setup_default_user_utils()` 先装 FRB 自带 logger，全局 `log` logger 先到者胜，导致 `crates/orbit-flutter/src/logging.rs` 的 `with_tag("orbit")` + `Info` 级别静默失效——同步期间 logcat 里每条 SQL 都以 `D sqlx_core::logger` 逐条落盘。现改为先 `logging::install()` 再 `setup_default_user_utils()`，并补 `log::set_max_level(Info)` 兜底。

验证：`cargo check -p orbit-flutter` 通过；`flutter analyze lib/modules/settings/sync_settings_page.dart` 无 issue；`flutter test test/sync_settings_page_test.dart` 19 通过。（模拟器在本轮收尾时已离线，日志级别与自动刷新的真机观感未复测。）

### 修复：首次全量恢复丢失软删行、统计跨端不可比、冲突计数与留档不一致（2026-11-10）

端到端测试（`docs/同步功能{协议}端到端测试报告-2026-11-09.md`）实测三项，逐项修复：

- **P0 软删行换机消失**：墓碑原先只带 `uuid + deleted_at`，全新设备首次全量 pull 时本地没有行可「打标记」，799 条软删任务在另一端整行缺失（`todo_tasks` 40,000 vs 39,201、回收站 799 vs 0）。`TombstoneEntry` 增加可选 `payload`（软删行整行快照 + `_fk` 父行 uuid），push 侧 `load_table_tombstones` 写出、pull 侧 `apply_tombstones_in_tx` 在本地缺行时物化 `is_deleted=1` 行（`updated_at` 保留源端原值）；旧墓碑（无 payload）对「必填列全带默认值」的父表建最小占位行兜底，子表记 warn。顺带修复「数据桶存活行与本端墓碑同轮到达 → 墓碑被合并前快照跳过导致复活」的竞态（裁决移进 UPDATE 的 WHERE）。
- **P1 统计跨端不可比**：`stats_aggregate.by_project[].project_id` 透出本地自增 id，换机/重同步后项目 id 重排，同一份数据三端结果不同。改为 `project_uuid`（core `ProjectDistRow`、FRB DTO、桌面 `StatsProjectRow`、移动 `dto.dart` 与 mock 桥同步；桌面统计页 key / 未分组判据改 uuid）。
- **P2 冲突计数与留档不一致**：`SyncResult.conflicts` 旧口径把「他端顺延更新」和「删除 vs 编辑复活裁决」都计入，出现「toast 说 1 条冲突、`sync_conflicts` 表 0 行」。改为只统计**真并发**且败方副本成功落库的裁决，与 `sync_conflicts` 一一对应。
- **P2 新设备错密引导**：从未成功同步过的设备解不开云端清单时，旧实现返回 `KeyMismatch`（跳恢复页、引导「以本机为准覆盖云端」，会删掉云端正确数据）。现按密码错误归类（`password` tag，跳解锁页重输云端密码）；已同步过的设备仍返回 `KeyMismatch` 走恢复流程。

验证：`cargo test -p orbit-core --lib cloud_sync::` 241 通过（新增空库物化 / 最小占位 / 子表跳过 / 同轮竞态 / 错密分流 6 组用例）；`cargo test -p orbit-core --lib api::stats_api` 9 通过；桌面 `pnpm typecheck` + `pnpm test` 785 通过；`flutter analyze` 无 error；`pnpm frb` 生成物只含 `project_uuid` 字段变更；修复后 WebDAV 与 S3 两轮端到端重跑，阶段 4 六项判据全部通过（`all_pass=true`），S3 阶段 5 四项全部通过。

### 变更：移动端「今天」模块更名「视图」（2026-11-10）

底部首枚页签的页签根实际是快捷视图切换器（我的一天 / 今天 / 近7天 / 全部任务 …），旧名「今天」只覆盖默认档。功能模块配置页与底栏（读屏语义）/「更多」面板的展示名统一改为「视图」，图标由太阳换为层叠视图（`OrbitIcons.views` = `layers`），简介改为「在多个视图间切换任务列表。」；落盘 id（`today`）、路由 `/today` 与分支序保持不变，存量模块配置不失配。页头仍按当前选中视图显示档名（默认「今天」）。

### 修复：阿里云 OSS 条件 PUT 必失败，S3 整轮 push 不可用（2026-11-10）

S3 端到端实测：三端「测试连接」全绿，但「立即同步」必失败——`sync_history` 连续报 `HTTP 400 NotImplemented: A header you provided implies functionality that is not implemented.`。孤立请求头探针定位到 OSS 对 PUT 的 `If-Match` / `If-None-Match: *` 一律拒绝（基线 PUT 200，加这两个头 400；空 `x-amz-security-token`、`Expect` 均 200），而清单 CAS 正依赖这两个头，因此云端清单从未建立、`pulled/pushed` 恒为 0。

- `S3Adapter` 按 `infer_service` 识别 OSS 方言：`Absent` 改用 `x-oss-forbid-overwrite: true`（服务端原子判存在，409 `FileAlreadyExists` 折成 `PreconditionFailed`）；`Match(token)` 改用 HEAD 读 ETag 比对后普通 PUT，竞态窗口由 `push::verify_manifest_write` 写后回读 + CAS 重试兜底；`None` 普通 PUT。AWS S3 / MinIO / WebDAV 的条件写路径**未改动**；
- 新增 5 组回归用例：方言判定、Absent 不带 `If-*`、409 折叠、陈旧令牌只发 HEAD、有效令牌 PUT 不带 `If-Match`；
- **验证**：`cargo test -p orbit-core --lib` 952 通过；`sync_fault_matrix` + `sync_cancel` 14 通过（含 `cas_conditional_headers_reach_the_wire_s3/webdav`）；桌面壳 `cargo check` 通过；真实 OSS 活体探针走生产 `upload_conditional` 得 `absent_first=Ok / absent_second=PreconditionFailed / match_stale=PreconditionFailed / match_valid=Ok`。

### 优化：种子生成器补齐全量同步压测画像（2026-11-10）

旧 `seed_demo_db` 实测只有 85,247 行，且 `todo_task_relations` / `todo_saved_filters` / `todo_templates` 三表为空。新增 `--profile sync-e2e`（默认仍是 `demo` 轻量档）与 `--relations` / `--saved-filters` / `--templates` 参数，补 Markdown 描述、长文本/换行/emoji 评论、优先级 0–3、持续提醒。实测 11 张表合计 214,109 行：子任务 58,628、标签关联 78,287、评论 19,201、提醒 14,601、关系 3,000、筛选器/模板各 20、墓碑 799。

### 优化：自动同步确定性失败加指数退避（2026-11-10）

桌面 60s tick 在 `last_synced_at` 不推进的设计下，同因失败会每轮重跑（实测 33 分钟 25 条 `failed`）。改为按连续失败次数退避 60s→120s→240s→480s→900s 封顶；手动同步成功后账本时间戳推进即自动解除退避，不会把「用户修好配置」卡在长等待里。

### 修复：Endpoint 首字符带不可见字符导致「设置对了却连不上」（2026-11-10）

上一条把残缺 Endpoint 拦在配置期后，真机立刻暴露真凶：字段里看着完全正确的 `https://oss-cn-shenzhen.aliyuncs.com/` 仍被判「仅支持 http:// 或 https://，当前是 https://」——首字符其实是**肉眼不可见的 `U+FEFF`（BOM）**，从网页/文档粘贴时自带，`trim()` 去不掉（它不是 `char::is_whitespace`）。

- 新增 `s3::url::sanitize_endpoint()`：清掉 `U+FEFF` / `U+200B`~`U+200D` / `U+2060` / `U+00AD` 并裁首尾空白，作为 endpoint 进入 URL 拼接与校验的唯一入口；
- `normalize_endpoint` 与 `endpoint_problem` 都先过它，S3 的 `build_url` 与 **WebDAV 的 `build_url`**（此前自带一份 `starts_with` 判 scheme，同样被不可见前缀/大写 scheme 打歪）统一走同一规范化；
- 报错文案里的隐形字符不再出现（此前「当前是 ␁https://」看起来像在自相矛盾）；
- **验证**：`cargo test -p orbit-core --lib` 947 通过（新增不可见前缀的清洗、校验、S3/WebDAV URL 拼接回归用例）。

### 修复：移动端 STS 会话令牌未过桥、令牌状态提示恒「未设置」（2026-11-10）

盘查云同步连接页时发现两处桥接漏字段，双端表现不一致：

- **STS 令牌**：`rust_orbit_bridge` 的 `_toGenConfigInput` 未映射 `session_token`——页面 `_buildInput` 与 mock 桥都带着该键，真机链路却把它丢掉，配了 STS 临时凭据的 S3 会全量 403（F80 的令牌签名/请求头逻辑在 core 侧已就绪，只是值没进来）；
- **令牌状态**：`syncConfigGet` / `syncConfigSave` 未映射 `sessionTokenSet`，页面「已设置，留空沿用」提示永远不出现；
- **验证**：`flutter analyze`、`bridge_sync_methods_test` / `sync_settings_page_test` / `settings_sync_test` 全绿。

### 修复：残缺 Endpoint 报「网络错误」而非配置错误（2026-11-10）

移动端「云同步连接」实测：Endpoint 只填到 `https://`（或遗留 `https` / 大写 `HTTPS://`）时，virtual-hosted-style 拼接把残缺片段当主机名，实际请求 `https://wait-test.https/?list-type=2`，界面只报「网络错误: GET 请求失败: error sending request for url (…)」——用户对着一个正确的 OSS 地址却无从下手。

- **配置期拦截**：新增 `s3::url::endpoint_problem()`，`engine::validate_config` 与 `engine::create_adapter`（备份/GC 等不经校验的入口）双处调用，残缺输入直接回报「配置错误: endpoint - endpoint 无效：缺少主机名（应形如 https://oss-cn-shenzhen.aliyuncs.com）」；
- **scheme 大小写不敏感**：`normalize_endpoint` 不再把 `HTTPS://host` 当无 scheme 输入再补一层（此前会拼出 `https://HTTPS://host`，主机名解析成字面量 `https`），并统一小写化 scheme；
- **非 http(s) 协议**：`ftp://…` 这类显式协议直接按配置错误拒绝，不再被前缀改写后发到不相干的主机；
- **验证**：`cargo test -p orbit-core --lib` 943 通过（新增 `endpoint_problem` / 配置校验 / 构造层回归用例）。

### 优化：桌面更新日志改为列表 + 原地详情（2026-11-09）

「关于 → 更新日志」此前是 Accordion 手风琴（头部条目默认展开、摘要挤在触发行里），与刚重做的开源组件区版式割裂。本轮按开源组件页样式重建：

- **列表**：每个版本一行（`vX.Y.Z` 标题 + 摘要副标 + 发布日期 / 条目数徽标 + 右箭头），边框圆角容器 + 行间分隔线；
- **详情**：原地切换，返回入口 + 版本号 / 日期 / 条目数徽标 + 摘要 + 只读信息行（版本 / 发布日期 / 变更条目）+ 逐条变更（类别徽标 + 说明）；
- **复用**：只读信息行抽到 `pages/about/info-row.tsx`，开源组件详情同步改用同一实现；
- **验证**：`pnpm typecheck`、Playwright `e2e/changelog.spec.ts` + `e2e/release-ui.spec.ts` 通过。

### 优化：开源组件按端收窄来源（2026-11-09）

「关于 → 开源组件」不再把三类来源一股脑摊给两端：各端只列与本端技术栈相关的直接依赖，清单数据源仍是 `orbit-core` 同一份。

- **桌面**：来源筛选由下拉改 `Tabs`（全部 / 前端 / Rust），Flutter 条目在列表与计数中一并隐藏；
- **移动**：隐藏前端条目，来源档位收窄为 全部来源 / Rust / Flutter；
- **验证**：`pnpm typecheck`、`vitest oss-components-model`、`playwright oss-components.spec.ts`、`flutter analyze`、开源组件相关 `flutter test` 全绿。

### 新增：开源组件引用界面双端统一（2026-11-09）

「关于」页此前只有桌面端硬编码的组件清单（Tabs + Accordion），移动端仅系统许可证页。本轮按 wait-home 的开源组件引用界面重做，版式走 Orbit 自身组件：

- **数据同源**：清单收口到 `orbit-core` 的 `models::oss_components`（npm 24 + Rust 27 + Flutter 21 条直接依赖），桌面 Tauri `oss_components` 与移动 FRB 同名只读命令转发；补 `oss_components_api` 单测（名称唯一、三类来源齐全、字段/链接校验、默认顺序）；
- **桌面**：`/about`「开源组件」改为列表 + 来源筛选（全部/前端/Rust/Flutter）+ 排序（默认/名称 A→Z/名称 Z→A/按来源）+ 原地详情（信息行/仓库/主页外链），删除 `about-page.tsx` 硬编码 `OSS_FRONTEND`/`OSS_RUST` 与 Tabs/Accordion 双形态；筛选排序抽 `oss-components-model.ts` 纯函数并补 vitest，新增 Playwright 冒烟；
- **移动**：关于页「开源许可」分组新增「开源组件」入口，新增 `/about/oss-components` 列表与 `/about/oss-components/detail?name=…` 详情；来源筛选/排序用 `OrbitDropdownPreference` 就地玻璃菜单，列表 `OrbitCardSegment`，详情 `OrbitGroupCard` + `InfoTile` + `OrbitArrowTile` 外链；详情用查询参数避开 `@scope/pkg` 斜杠包名；补筛选排序纯函数单测、页面回归与返回链路用例；
- **移动端许可页**：「查看开源许可」不再进 Flutter 系统 `LicensePage`，改为自绘包名列表 + 许可全文详情（`LicenseRegistry` 聚合，分段卡/页头/空态与开源组件页同款）；补聚合纯函数与两级页面测试；
- **验证**：`cargo check -p orbit-flutter`、桌面 `cargo check`、`pnpm typecheck`、`pnpm test`（784 绿）、`flutter analyze`、开源组件相关 `flutter test`、`pnpm exec playwright test e2e/oss-components.spec.ts`、`bridge-parity` / `mobile-bridge-audit` 通过。

### 修复：移动端时停不再改写确认钮文案（2026-11-09）

冷静期此前把确认钮文案替换成「请阅读后果（Ns）」，半宽按钮里长文案换行把按钮撑高、归零又缩回。改为确认钮原文案后只接「（Ns）」括号秒数：整段同一个 Text、同一字体，不替换文案、不另起一行，不再显示「请阅读后果」；极窄屏整行等比缩小，不换行撑高按钮。`orbit_sheets_test` 补按钮文案/字体/尺寸恒定回归断言。桌面 `DangerousConfirmDialog` 按钮宽度不随文案变化，保持原口径。另按真机反馈补上回收站单条彻底删除（行内红钮 / 左滑 / 长按菜单三条入口）的一段 3 秒时停；桌面单条仍是「普通确认 + 5 秒撤销」口径。

### 优化：移动端危险删除/覆盖操作对齐桌面「时停」（2026-11-09）

移动端此前的冷静期（桌面 `DangerousConfirmDialog`：确认钮倒计时内禁用、文案「请阅读后果（Ns）」）只有测试数据两步确认在用，回收站清空、清理过期、恢复备份、重置云端等破坏性操作仍是点一下就执行。本轮按桌面清单逐项补齐：

- **回收站清空**：改为桌面同款两段式，每段 3 秒时停（`PURGE_HOLD_SECONDS`）——第一段读后果点「继续」，第二段独立再时停一次，第二击才执行（之后仍留 5 秒撤销窗口）；单条彻底删除本轮先按桌面「普通确认 + 5 秒撤销」口径未加时停，2026-11-09 真机反馈后已补齐（见上方修复条目）；
- **清理过期**（设置 → 数据与维护）：两段各 3 秒时停，文案与桌面回收站「清理过期」一致；
- **备份恢复**：预览确认 → 最后确认 → schema 强制确认三段，每段 5 秒时停（`DANGEROUS_HOLD_SECONDS`），与桌面两段式 + schema 段对齐；
- **云同步危险操作**：以本机为准重置云端、修改同步密码、升级密钥方案 v2、密钥包导入覆盖本机密钥、云端孤儿附件删除、孤儿数据分桶回收，统一 5 秒时停（改密/升级在密码抽屉确认后再走时停，对应桌面「输入 → 读后果 → 执行」顺序）；
- **本地未使用附件删除**：5 秒时停；
- **验证**：`trash_test` 新增回收站两段时停用例与单条彻底删除时停断言，`sync_settings_page_test` 三处按倒计时改断言；`flutter analyze` 0 issue、相关 `flutter test` 全绿。

### 优化：移动端常驻加载动画不再逐帧重录整页背景（2026-11-09）

修完视图弹窗后做全仓动画路径审计：捕获子树内的**无界逐帧重绘**走同一条内容层钩子，而滚动 / 键盘 / 弹层形变三档窗口都拦不住它——加载态没有滚动通知、没有键盘、没有弹层。40 帧探针实测骨架呼吸、常驻 `OrbitSpinner`、下拉刷新 refreshing 绕行点各 **40 次**整页快照；对照组静止页、底部弹层入场、toast 入场、页面树 ⋮ 菜单均为 **0 次**。

- **抽公共原语**：`orbit_capture_pause.dart` 收口全局计数 `orbitCapturePauses`（原 `orbitPopupCapturePauses` 改名，语义扩为「动画期暂停」）与 `OrbitCapturePause`，挂载/活动期持有令牌、释放时补录一次；计数变化只在渲染对象层改 bool，可在 build 阶段安全通知；
- **三处接入**：`OrbitSkeleton`、`OrbitSpinner`、`OrbitPullToRefresh`（整段非 idle 交互）分别持有令牌；全仓无限进度指示器只有 `OrbitSpinner` 一处源头，无漏网。加载态是静态占位，冻结零观感损失；
- **验证**：新增 `test/shared/orbit_ambient_capture_test.dart`（三场景修复前 40 → 修复后 0）；`flutter analyze` 0 issue、`flutter test` 1243 绿。未逐项探针化的短动画（视图切换 / 页面转场 / 进度线 / 删除线 / 拖拽 spring）仍无冻结，探针里的同类短动画为 0，收紧前需真机 profile。细则见 `docs/16` §5.3.4。

### 优化：移动端「今天 ▾」视图选择弹窗不再掉帧（2026-11-09）

真机反馈点页头标题切快捷视图时弹窗卡顿。逐帧探针实测 640ms 入场窗里整页背景快照重录 **40 次**：页头实时 `BackdropFilter` 位于 `OrbitScrollAwareBackdropCapture` 捕获树内，根 Overlay 弹层的形变帧与落定后的玻璃快照通知会带它逐帧重绘，内容层钩子随之每帧 `toImageSync` 整页；把弹层宿主挪到 Overlay 后仍是 40 次，确认根因在捕获树而非宿主位置。

- **第三档冻结窗**：`OrbitPopupGlassMotion` 开场/后续形变把 `orbitCapturePauses` +1（690ms 弹簧尾巴窗），`OrbitScrollAwareBackdropCapture` 在渲染对象层订阅计数、窗口内不录新快照，落定/收场/销毁 -1 并补录一次；与滚动期、键盘期冻结同口径，不触发 widget 重建；
- **视图菜单 Overlay 直挂**：`SubListScreen` 的「今天 ▾」从页面树 `OrbitGlassMenu` 改走 `showOrbitMenuPopup(transformAnchor, simplified: true)`，兼得 320ms 退场截断与宿主销毁清理；`showOrbitMenuPopup` 增 `contentPadding` 覆写避免双份内边距。`OrbitGlassMenu` 仍服务于需要堆叠二级面板的 ⋮ 菜单；
- **验证**：新增 `test/shared/orbit_view_menu_capture_test.dart`（修复前 40 次 → 修复后 2 次快照）；`flutter analyze` 0 issue、`flutter test` 1243 绿。细则见 `docs/16` §5.3.3。

### 优化：移动端点「新增待办」起输入法不再掉帧（2026-11-09）

真机反馈：点 FAB 弹出快速添加面板、输入法随之升起这段动画仍会卡。模拟器 x64 没有软键盘动画，`mobile-jank` 的 `sheet_open` 场景量不到这条路径；改用逐帧 `viewInsets` 的探针实测，10 帧键盘动画里**背景快照重录 10 次、玻璃表面/`MiuixGlassPanel` 各重建 10 次**（`toImageSync` 整页 + 每次通知所有玻璃消费方重建），是这笔开销的真身：

- **捕获树加键盘窗口**：`OrbitScrollAwareBackdropCapture` 此前只冻结滚动期，现同时盯 `viewInsets.bottom` 与可用高度（Android `adjustResize` 键盘动画会逐帧压缩窗口），动画期不录新快照、静默 120ms 后补录一次；键盘期弹层本就走形变窗实色档不采样背景，冻结零观感损失；
- **键盘避让只改叶子**：`OrbitGlassSheet` 把 `Padding(viewInsets)` 下沉到 `_KeyboardLift`，并按配置缓存整张卡面；`OrbitSheetGlassMotion` 的 builder 结果按 `solid` 缓存，键盘动画期每帧只重建一层 `Padding`；
- **route builder 返回稳定实例**：`showQuickAddSheet` / `showMoreActionsSheet` 的 `showModalBottomSheet` builder 在键盘动画期逐帧重跑，此前每帧 new 一棵 `_QuickAddSheet`，上层缓存全部失效；改为预构造一次、每帧返回同一 widget 实例；
- **复测与守卫**：同一探针 10 帧 → 快照重录 0 次（落定补录 1 次）、玻璃卡面重建 1 次（仅切入实色档的材质切换）、面板内容 0 次。新增 `test/shared/orbit_keyboard_glass_test.dart` 钉住「动画期零重录 / 落定补录一次」与「真实快速添加面板键盘期卡面零重建、输入法焦点一帧不丢、仍可输入」；`flutter analyze` 0 issue、`flutter test` 1239 绿。帧耗时基线未重录（模拟器无 IME 动画，数字不可比），口径见 `docs/09` §8.7。

### 优化：移动端动画性能专项——玻璃链路全场景零丢帧（2026-11-08）

以「每一个动画完全流畅」为目标对玻璃/动画链路做专项收口，优化后五场景帧耗时门禁（`mobile-jank`，模拟器 profile 档）build/raster 双侧零丢帧，`--record` 重校阈值收紧防回归护栏：

- **二级玻璃面板形变窗降实色**：二级面板堆叠展开/收回的 `motionToken` 形变此前「只解冻不降材质」，其 origin/size 逐帧变导致玻璃纹理缓存逐帧失效（每帧 3 次 `toImageSync`）。改为与开场同档实色窗口，窗口结束切回玻璃但不冻结（冻结会把二级面板停在屏幕上）。`menu_morph` 场景实测丢帧 2.33%→0%、P99 build 17.25ms→3.12ms（场景同时扩展为覆盖二级面板展开/收回，作防回归锚点）；
- **键盘窗捕获树静止**：键盘动画期 viewInsets 逐帧驱动底层 Scaffold 逐帧缩放，壳层捕获树逐帧重录整页快照——快速添加起键盘时正是此前实测唯一 raster 超预算场景（worst≈25ms）。壳层 + 8 个壳内分支页 Scaffold 关闭 `resizeToAvoidBottomInset`（壳内无输入流，键盘场景全在根 Overlay 弹层）。`sheet_open` 实测 missedRaster 1→0、worst raster 22.85ms→16.25ms 回到 16.7ms 预算内；
- **滚动期快照冻结**：新原语 `OrbitScrollAwareBackdropCapture`（与库内捕获件同机制 + 暂停档）——滚动活跃期不录新快照（玻璃内内容轻微滞后是玻璃拟态系统的标准权衡），settle 后静默 120ms 补录一次。壳层与 `OrbitGlassPage` 全部换用；
- **行级重绘边界**：壳层捕获件是页面内容唯一的重绘边界，单行动画（删除线/入场/退场）会让整页数百行 picture 每帧重录。主列表行包 `RepaintBoundary`（`ReorderableListView` 不像 `ListView` 默认挂），动画只重录本行；页头实时模糊不受影响（边界非其祖先）；
- **删除线动画布局缓存**：文本布局（`TextPainter.layout + computeLineMetrics`）与逐帧插值的颜色无关，结果缓存进 State，260ms 动画每帧只画矩形线不再重量文本；
- **视图切换退场树冻结**：`AnimatedSwitcher` 200ms 双树并存期内旧树 `TickerMode` 停摆（骨架呼吸/行入场 ticker 不再空转）；**toast 入场窗实色**：宿主 `SizeTransition` 期间 `BackdropFilter` 区域逐帧变，~360ms 入场窗走实色底、静止后切毛玻璃一次采样；**骨架屏共享呼吸**：全站骨架屏统一整屏单路 ticker（侧栏 28 块为此前最大一处 28 路 controller）；
- **门禁闭环**：`flutter-mobile` CI job 增 `mobile-jank --gate` 步骤（`continue-on-error`，托管 runner 无 KVM 常年 SKIP、自托管接设备即生效），发版清单（docs/08）补本地必跑；
- **经评估不改**：下拉刷新（逐帧 setState 只重建十余个轻组件，真实开销是「内容下移避让」的布局语义本身）；36 处非懒加载 `ListView`（长数据列表均已 builder 化，余为短列表/骨架/空态）。

### 新增：移动端帧耗时门禁 `mobile-jank`（2026-11-08）

移动端此前只有内存门禁（`mobile-mem.mjs`，PSS 口径），「卡不卡」长期靠手感判断。新增 `perf-metrics/mobile-jank.mjs` + `apps/mobile-flutter/integration_test/perf_jank_test.dart`（五个动画场景，`SchedulerBinding.addTimingsCallback` 采 `FrameTiming`），经 `flutter drive --profile` 落盘后按基线判阈值：

- **只卡 build 侧**（丢帧率与 P99 构建耗时），raster 只记录不拦——本仓只有 x64 模拟器，玻璃模糊的 raster 耗时与真机无可比性；
- 三退出码与 `mobile-mem.mjs` 同语义：**无设备 / drive 失败 / 阈值未校准一律 exit 2 SKIP，不得读成通过**；profile 之外整组 skip；
- 首轮实测（`--record`，模拟器口径、Mock 桥）：5 场景 build 侧 0 丢帧；raster 侧唯一超 16.7ms 预算的是底部玻璃弹层入场（44 帧里 2 帧、P99 23.6–25.2ms）。数字与口径见 `docs/09` §8.6。

### 优化：移动端动画路径掉帧收口——底部玻璃弹层形变降级等六处（2026-11-08）

上一轮只给**锚定弹层**做了形变期闸门，底部弹层那条路漏着：快速添加 / 更多操作面板入场 220ms 与键盘抬升期间，玻璃面板 `origin/size` 逐帧变化 → 纹理缓存逐帧失效 → 每帧重跑离屏模糊 + 两趟混色 + `toImageSync`。本轮补齐并顺带收掉几处动画期重计算：

- **底部弹层形变闸门**（新增 `orbit_sheet_glass_motion.dart`）：入场 320ms 窗口、键盘每次变化、路由反向（退场 150ms）都切实色卡面（`MiuixGlassPanel` 传 `backdrop: null`，保留阴影与形状），落定同帧切回真玻璃。与锚定弹层不同，**不冻结 ticker**——那会停住 `ModalBottomSheetRoute` 自身动画；
- **两档同类型树**：无采样器场景下实色档只改 `BackdropFilter` 的 sigma 与表面色，不换 widget 类型；换类型会重挂子树、`EditableText` 重建导致输入法收起（实红后定位，`quick_add_sheet_test` 的「工具栏不抢键盘」组就是哨兵）；
- **快速添加不再整面板重建**：删掉输入框 `onChanged: (_) => setState`，发送钮改 `ListenableBuilder(_titleController)`，敲字重建范围从「面板 + 玻璃壳 + 工具栏」收到 40px 圆钮（新增 `quick_add_send_button_test.dart` 防回退）；
- **骨架屏一路 ticker**：`OrbitSkeleton` 新增可选 `pulse`，主列表骨架由 24 路 controller 收到 1 路（`FadeTransition` 只求值不 tick）；
- **拖拽 proxy 固定阴影**：`elevation` 不再按进度插值，抬起即一张浮起卡，去掉每帧阴影重算；
- **农历换算查表**：年份定位改「前缀和 + 二分」、年长改相邻前缀和相减、加按日有界缓存（4096）。原来年视图一次 build 约 365 次换算、数十万次位运算；等价性由新增用例逐日（1900-01-31～2100-12-31）与旧算法对比锁定。月历日格同时把 `DateTime.now()` 与选中日 `ymd` 提到每页一次；`_manualReorderStream` 复用 build 已算好的逾期分组，不再把同一列表分两遍；
- **复测**：`sheet_open` 的 raster P99 23.6–25.2ms → 18.1–20.2ms（-21%），超预算帧 2 → 1（剩那一帧是切真玻璃的首次采样，一次性）；其余场景在噪声内。`flutter analyze` 0 issue、`flutter test` 1235 绿。

### 修复：移动端快速添加点菜单时输入法「先收回再弹出」（2026-11-07）

点快速添加工具栏任一档（日期／提醒／优先级／标签／项目／更多）时，输入法会先收起再升起。根因在库内弹层承载：`GlassPopupPresenter` 自带 `FocusScope(autofocus: true)`，弹层挂载首帧就抢走输入框焦点，`EditableText` 随即关闭输入连接、输入法开始收起；原实现靠测量落定后再等两帧归还焦点，视觉上就是这段抖动。

- **焦点护航**：`showOrbitMenuPopup` 在调用方传入 `restoreFocus`（且打开前**确实持有焦点**）时，把整棵弹层子树包进 `Focus(canRequestFocus: false, descendantsAreFocusable: false)`——库内 autofocus 在 `_Autofocus.applyIfValid` 里因 `canRequestFocus == false` 直接丢弃，焦点自始至终留在输入框上；行仍是点按交互，语义树不受影响。焦点归还（`_scheduleFocusRestore`）退为兜底，且只在真的丢了焦点时才执行，不会在菜单关闭后把键盘无端叫起来；
- **验证**：`quick_add_sheet_test.dart` 新增逐帧用例（连 pump 12 帧断言 `focusNode.hasFocus` 与 `testTextInput.isVisible` 全程为真；抽掉护航后该用例在第 1 帧即红）。

### 新增：移动端快速添加支持「提醒」档（2026-11-07）

快速添加面板此前只能设截止日期，提醒要进详情页/完整表单才能加。新增第六个快捷操作档「提醒」（默认排在工具栏「日期」之后；老配置由 `QuickActions.read()` 的缺档回填自动收进「更多」）：

- **菜单**：与日期档同款的锚定玻璃菜单，档位复用表单/详情同源的 `reminderPresets`——有截止日期给「截止当天 9:00 / 截止前 1 小时·30·15 分钟」，无截止给「今天 9:00 / 明天 9:00」，末项「自定义时间…」进日期+时分面板，已设时多一行「清除提醒」；已选值以「图标 + 具体时刻」胶囊直接可见（如「明天 09:00」）；
- **落库**：提醒是独立实体，提交仍走两段式（任务 `todo_task_create` 成功后 `todo_reminder_create`，与桌面 QuickAddBar、移动表单同口径；提醒失败不阻断任务本身）；`showTodoFormSheet` 新增 `initialRemindAt`，面板「全屏」展开时已选提醒随之带入表单；
- **验证**：`quick_add_sheet_test.dart` 覆盖相对档选中/清除与提交落提醒实体；`flutter analyze` 0 issue、`flutter test` 1221 绿。

### 优化：移动端弹窗菜单不再掉帧——形变期实色卡面 + 冻结弹簧尾巴 + 背景快照降采样（2026-11-07）

今天页头标题切换、清单/详情页 ⋮、快速添加五处、底栏「更多」这些锚定弹层点开时明显掉帧。开销全在库内形变承载上，收口到新的 `orbit_popup_glass.dart`（`OrbitPopupGlass` + `OrbitPopupGlassMotion`），所有锚定弹层共用：

- **形变期不采样背景**：库内玻璃纹理的缓存键含面板 `origin/size`，形变期间逐帧变化 → 每帧 3 次 `toImageSync`（离屏模糊 + 两趟混色）全量重跑。320ms 形变窗口内改走库内「无快照」分支的实色卡面（97% 白底 / 深色 `#2C2C2C`）+ 关描边，观感仍是同一张磨砂白卡；
- **同帧切玻璃 + 冻结弹簧尾巴**：库内弹簧按 `.0015` 容差要跑到 ~690ms，卡面 320ms 已到位（与退场截断 `_transformExitCutoff` 同一口径）。窗口结束时切回真玻璃并用 `TickerMode` 静音承载 ticker——卡面静止后玻璃纹理只准备一次、全程命中缓存，剩下 ~370ms 不再逐帧重绘。按下弹层任意位置即解冻（`TickerMode` 会连行按压弹簧一起静音，故走 `pointerRouter` 全局路由补回）；只冻结开场，二级面板的退场仍交给库内 ticker；
- **背景快照降采样**：`MiuixLayerBackdropCapture` 每次重绘都把整页 `toImageSync`（列表滚动是逐帧），按 DPR 录制 1080×2400 屏一次 2.6MP，而取样端只要 `dpr/4`。壳层与 `OrbitGlassPage` 改按半个 DPR 录制（`orbitBackdropPixelRatio`），快照面积降到 1/4，玻璃观感无差。
- **验证**：`flutter analyze` 0 issue、`flutter test` 1218 绿（`orbit_menu_popup_test` / `orbit_glass_menu_test` 逐例覆盖开合、翻转、二级面板与点外关闭）。细则见 `docs/16` §5.3.1。

### 修复：移动端确认弹层底部多出一截空白——安全区改包在卡片外（2026-11-07）

真机（含手势条 / 三键导航）下，确认类底部弹层按钮行下方多出一条与系统底部 inset 等高的空白带，卡片整体看着「多出一截」，与输入型抽屉的紧凑收尾不一致。根因是卡片由 `showConfirmBottomSheet` 自绘、骨架却仍按 `floatingCard: false` 在**卡内**消费 `SafeArea`：

- **骨架**：`OrbitSheetScaffold` 在 `floatingCard: true`（骨架自绘卡片）时才把 `SafeArea(top: false)` 包在卡片外；`floatingCard: false` 档交给卡片宿主消费，卡内不再让出 inset。
- **宿主**：`showConfirmBottomSheet` 与 `OrbitGlassSheet`（更多操作 / 快速添加等玻璃弹层）改为把 `SafeArea(top: false)` 包在卡片外——卡片整体浮在手势条/导航栏之上，卡内只留按钮行自身的 20 下边距。
- **验证**：`orbit_sheets_test.dart` 新增真机手势条几何用例（24dp inset 下按钮到卡面底恒为 20、卡面浮在安全区之上）；`flutter analyze` 0 issue、`flutter test` 1218 绿。

### 优化：移动端详情页历史区块限高——超出 9 条在区块内滑动、常显滚动条（2026-11-07）

历史条目多的任务同样把详情页尾部撑得很长，且触屏不给滚动提示「下面还有」。历史列表改为**预览上限 + 常显滑块**：

- **限高**：`ConstrainedBox(maxHeight: 9 × 28)` + `Scrollbar` + 内层 `SingleChildScrollView`（`primary: false`，避免与详情页 ListView 争 `PrimaryScrollController`）；滑块 `thumbVisibility` 只在条数超过 9 条时置 true（9 条最小篇幅已超限高，必然可滚；触屏无 hover 态，不常显就没有线索）。不足 9 条时列表自然收缩，与原先一致。
- **滑块让位**：滚动内容右侧留 8，避免常显滑块压在行尾文案上。
- **条数提示**：超出 9 条时列表上方常驻「共 N 条操作 · 上下滑动查看」（12sp 次要色，口径同评论区「共 N 条评论 · 上下滑动查看」），滚动时也看得见；N 跟随当前载入档（默认 30、展开后 100）。
- **档位提示外移**：「仅显示最近 30 条操作 + 显示更多」钉在滚动区外，列表内滚动时也常驻可见。
- **验证**：`test/task_activity_test.dart` 追加 2 例（>9 条限高 252、滑块常显且出条数提示；≤9 条随内容收缩、滑块与提示均不出现）；详情页五份定向用例与 `flutter analyze` 全绿。

### 重构：应用内更新日志收口到 Rust 核心——桌面/移动同一份（2026-11-06）

「关于 → 更新日志」原先是三处手写（根 `CHANGELOG.md`、桌面 `src/lib/changelog.ts`、移动 `about_page.dart` 内联常量），移动端头部还残留 `0.6.0` 脏数据。现按 wait-home 口径收口：

- **数据源**：`crates/orbit-core/src/models/changelog/data.rs` 内联 `ALL_VERSIONS` 作为应用内唯一源，`api/changelog_api.rs` 只读转发；仓库 `CHANGELOG.md` 仍是仓库/GitHub 面记录，发版时两份同一次提交写完。
- **桌面**：新增 `changelog_versions` 命令（`commands/changelog_cmd.rs` 薄转发），关于页改异步加载（加载/失败态），删除 `src/lib/changelog.ts` 常量。
- **移动**：`crates/orbit-flutter/src/api/changelog.rs` 本地 DTO 镜像 + `OrbitBridge.changelogVersions()`，关于页改读同一份数据源；丢弃不存在的 `0.6.0（2026-10-26）` 条目。
- **护栏**：Rust 单测锁「头部版本 = `CARGO_PKG_VERSION`」与条目结构；`release-consistency.test.ts` 改为解析 Rust 数据首条并校验 `CHANGELOG.md` 有当前版本归档段；`bridge-parity` 自动配对双端同名命令。
- **验证**：`cargo test --workspace --lib` 932 绿；core / 移动桥 / 桌面壳 `cargo check` 通过；`pnpm typecheck`、vitest 776、`pnpm e2e` 83 全绿；`flutter analyze` 0 issue、`flutter test` 1205 全绿；`bridge-parity` 与 `audit-unbounded --gate` 通过。

### 优化：移动端详情页评论最多预览 3 条——超出给条数提示、区块内滑动（2026-11-06）

评论多的任务会把详情页中部整段撑长，滚到输入框要翻很久。评论列表改为**预览上限**：

- **限高**：`ConstrainedBox(maxHeight: 3 × 84)` + 内层 `SingleChildScrollView`（`primary: false`，避免与详情页 ListView 争 `PrimaryScrollController`），最多露出 3 条篇幅，剩余就在区块内滑动查看；不足 3 条时列表自然收缩，与原先一致。
- **提示**：超出 3 条时列表上方常驻「共 N 条评论 · 上下滑动查看」（12sp 次要色），滚动时也看得见。
- **条目抽件**：单条评论（灰底圆角块 + 相对时间 + 删除）抽成 `_commentTile`，避免列表化后重复结构。
- **验证**：新增 `test/detail_comments_test.dart` 2 绿（>3 条出提示且预览区高 252、≤3 条无提示）；真实中文字体渲染确认 3 条完整可见 + 提示行在顶。

### 修复：移动端筛选器构建抽屉——条件行行距与尾随值对齐状态行、日期标题去 ≥/＜ 记号（2026-11-06）

新建 / 编辑筛选器抽屉里「截止≥ / 截止＜ / 创建≥ / 完成≥ / 项目 / 标签」六行有两处与上方「状态 / 优先级」不同档（2026-11-06 截图反馈「间距和上面的状态不一致」「这些个不限应该右对齐」）。根因是同一处——行尾动作槽按 48 触控宽占位：① 48 高加上 8×2 竖直内边距把行顶到 64，而偏好行被库内 `MiuixBasicComponent` 的 `minHeight: 56` 兜平；② 48 宽把「不限」挤到行右沿 56 之外，比状态行的「全部状态」左出一大截。

- **行高**：行尾动作槽收成 10 宽（= 双箭头绘制宽）× 18 高，`_FilterConditionRow` 的竖直内边距回到与偏好行一致的 8，行高交给库内 `minHeight: 56` 兜平——整表单十一行（状态 / 优先级 / 日期四行 / 项目 / 标签 / 三态三行）逐行等高，下方两个开关行本就在 56 节奏上。
- **尾随值右对齐**：值 + 动作槽按内在宽度收在行右沿（值右缘距行右沿 18 = 8 间隙 + 10 槽），「不限」与状态行的「全部状态」落在同一条竖线上；X 的 48 触控热区改由行右沿透明覆盖层承担（布局不占位，值不必让位），X 图标（18）经 `OverflowBox` 撑出 10 槽，中心仍与双箭头严格重合。
- **标题**：日期四行不再往标题里塞 ≥ / ＜ 这类尖括号样记号，改白话「截止晚于 / 截止早于 / 创建晚于 / 完成晚于」，用词对齐桌面构建器的「创建晚于 / 完成晚于」；条件摘要同一套文案。
- **验证**：`saved_filters_screen_test` 增行高几何契约（十一行同为 56）与 X 热区点击断言，并同步行标题断言；该文件 3 例 + `save_as_view_test` 全绿，`flutter analyze` 0 issue。

### 修复：移动端内联输入框占位叠在输入文字上——文本变化不重建（2026-11-06）

评论框里一输入字，占位提示就压在正文上（2026-11-06 反馈「评论输入时还是被提示挡住了」）。根因在 flutter_miuix 的 `MiuixTextField`：占位与输入正文同处一个 `Stack`，显隐由库内 `_showLabel` 读 controller 文本决定，而该组件**只在 label / 边框动画驱动时重建**——文本从空变非空既不播动画（`useLabelAsPlaceholder` 档 `_labelController` 始终为 0）也不 `setState`，占位显隐不重算；反过来清空后占位也回不来。

- **修复**（`OrbitTextField` 原语层，不改上游库）：用 `ValueListenableBuilder<TextEditingValue>` 监听 controller，随文本重建输入框子树（同类型同位置，State 与 IME 连接都保留），首字落下占位即隐藏、清空即回来。
- **影响面**：所有内联输入（详情标题原地编辑、子任务草稿、评论框、项目名行、重复间隔数值格）同源修复；filled 表单档不受影响（浮动标签本就有动画驱动重建）。
- **验证**：`test/orbit_text_field_test.dart` 补第 4 例（输入后占位消失、清空后回来，既有 3 例不动）；`flutter test` 全量 1201 绿；真实中文字体渲染确认输入态无残影。

### 优化：移动端任务详情页版式对齐设置页——卡外分组标题 + 行间分隔线（2026-11-06）

详情页各区块原是「卡内 13sp 蓝色标题 + 无行间分隔 + 16 页面水平留白」，与设置页（卡外 `MiuixSmallTitle` + 缩进分隔线 + 12 卡外距）并排看是两套页面。整页按设置页口径重排：

- **容器与标题**：`SectionCard`（描边卡 + 卡内 accent 标题）换成 `_groupCard`（左右 12 外距 + 零内边距 `MiuixCard`）+ 卡外 `_GroupTitle`（`MiuixSmallTitle` 同规格：14sp 加粗 / `onBackgroundVariant` / 支持副标题与 trailing）。左内边距 28 = 卡外距 12 + 行内距 16，卡外标题与卡内行标题天然同线；**trailing（编辑 / 添加提醒 / 图标）右内边距 16**，贴齐卡片内容右缘、不与标题同缩进（2026-11-06 反馈「这些应该靠右」）；标题区、描述、子任务、标签、提醒、关联、评论、附件、历史九个分组全部同款。
- **信息区**：九行 `OrbitDropdownPreference` 之间插 `MiuixHorizontalDivider`（左缩进 16 对齐行标题；设置页的 56 是因为其行首有 24 图标位），九行不再连成一片。
- **留白**：`_DetailView` 去掉水平 16 内边距（由分组卡 12 外距承担），加载骨架同步改 28 对齐；其余区块内容补回 16 水平内边距。
- **评论输入区**：内联档 `OrbitTextField` 是透明底（标签降级为占位符），原先直接贴在分隔线下，占位与上方「暂无评论」同色同字号，读不出是输入框（2026-11-06 反馈「输入文字看不清」）。补 `surfaceSecondary` 圆角底 + 水平 12 内边距 + 44 最小行高，发送钮与输入条间隔 8。
- **验证**：新增 `test/detail_sections_layout_test.dart` 3 绿（卡外标题与行标题同线、卡片左右外距 12、信息区 8 条分隔线与行标题同线）；`detail_screen_edit` / `detail_screen_inputs` / `subtask_section` / 冒烟与 a11y 全绿；`flutter analyze` 0 issue。

### 优化：移动端任务详情页 ⋮ 改为页头玻璃形变菜单——对齐「今天」页头 ⋮（2026-11-06）

详情页右上 `⋮` 原先从底部升起动作抽屉（任务名作标题 + 四行条目），与「今天」页头 ⋮ 的形态不同源：同一枚角落按钮，一处从按钮轮廓形变长出玻璃卡、一处从屏幕底部推上来。

- **承载换源**：`_showTaskActions`（`showMoreActionsSheet`）改为 `_taskActionGroups` + `OrbitGlassMenuButton`——OS4 玻璃形变菜单（`MiuixGlassTransformPopup`，材质 `puredThinGlass` + blur 32、行渲染 `MiuixGlassPopupItem`、宽度档 180–240 与全站弹出菜单一致）；四项动作（我的一天 / 收藏 / 复制任务 / 删除）与标签回显口径不变，旭日琥珀 / 星标黄 / 删除红的着色原样保留。
- **采样器**：详情页是根级推入页，采样器由路由侧的 `OrbitGlassPage` 自建，`backdrop` 取 `OrbitGlassScope.maybeOf(context)`（弹层经 `OverlayPortal` 挂在捕获树之外，不会自采样）。
- **验证**：`flutter analyze` 0 issue；`flutter test test/detail_header_actions_test.dart` 4 绿（条目定位改为按 `MiuixGlassPopupItem` 找，四动作落库与弹层开合语义不变）。

### 修复：移动端悬浮新建钮没有玻璃效果——玻璃档三态收口 + 缺描边/投影/折射档（2026-11-06）

`OrbitFab` 玻璃档原先只在「有采样器且快照已就绪」时走 `MiuixGlassPanel`，其余情况（首帧快照未就绪、裸页无采样器）直接回落成实心强调色圆片，且玻璃组件不监听采样器——快照就绪后也不会自己刷新，真机见到的就是一颗纯蓝钮。

- **三态收口**（与 `OrbitGlassSurface` 同口径）：采样器就绪 → `MiuixGlassPanel` + `puredThinGlass`；采样器存在但快照未就绪 → 实时 `BackdropFilter`（blur 18 + 表面色 66%）；无采样器 → 同一条实时模糊路径。**任一态都不再回落实心圆片**，快照就绪后经 `ListenableBuilder` 自动切 OS4 玻璃。
- **承载不变**：`MiuixPressable` 弹簧按压 + 外层 `GestureDetector` 长按（模板新建），玻璃面板本身不吃手势。
- **真机二次反馈（白底上仍是一坨白雾）三条根因**：① `MiuixPressable(borderRadius:)` 把 child 裁到圆形，而 `MiuixGlassPanel` 的 OS4 阴影画在面板矩形之外（`paintBounds` 外扩）→ 阴影被 100% 裁掉，钮没有厚度；现把投影挪到裁切层之外（外层 `DecoratedBox`，沿用库内 FAB 的 elevation 4 口径：黑 15%、blur 16、下移 6），面板本身 `shadow: null`。② 漏了底栏/菜单都挂的 `MiuixGlassStrokes.forTheme` 那圈高光，白卡上连轮廓都读不出来。③ 材质档跟着底栏取了 `shading: false`（**栏体档**，只做模糊 + 混色）——栏体横在底部、背后是与页面同色的连续内容，够用；小面积按钮四周全是白卡，只混色就是纯白圆片。按钮档改为 `shading: true`（`glass` shader 的边缘折射 + 内层白 + 光照反射），白底上能读出透镜边缘的高光；shader 缺席时库内自动退「模糊 + 混色」，不报错。
- **验证**：新增 `test/orbit_fab_test.dart` 4 绿（实心档仍是 `MiuixFloatingActionButton`；无采样器 / 快照未就绪两态均为 `BackdropFilter` 且无实心 FAB；玻璃档点击 + 长按生效）；`home_shell_test.dart` 12 绿；`flutter analyze` 0 issue；真机（x86_64 / Android 15）亮暗两色截图确认钮缘高光、投影与折射可见。

### 修复：移动端内容滚过底栏时没有模糊——栏体玻璃白色层撤档（2026-11-06）

悬浮底栏的采样链路一直是好的（诊断构建把白色混色层压到 `0x08` 后，栏体立刻透出背后整行内容；把第二层临时改成 `0xFFFF0000 + srcOver` 时整条栏体变红，也证明 `material` 确实传到了 `MiuixGlassPanel`），问题是库内 `puredThinGlass` 原档（blur 20 + `0x99` softLight + `0x66` hardLight）为**彩色背景**设计，放在本仓「白卡 + 深色文字」的页面上等于不透明——列表行滚到栏体背后直接整行消失，观感就是「栏体没有模糊、只是把内容挡住了」。

- **材质降档**（`OrbitBottomNav` 内缓存常量，不再逐帧新建）：保留 pured-thin 的三层结构与混合模式，白色层基本撤掉（`0x99→0x0A` / `0x66→0x05`），打底黑 `2%→6%`（栏体要比白卡深一档，背后的白底内容才以亮暗差显出来），模糊半径**维持 20**（试过 40，反而更看不出来：sigma 折到 18 后整行文字被糊成均匀灰，「糊掉」和「看得见在糊」是两件事）；暗色档同方向降。
- **观感**：滚动内容在栏体里留下明确的磨砂拖影（任务行的标题、彩色标签、截止文案都会以模糊色块划过），栏体仍是浅色玻璃、图标对比度与选中胶囊不受影响。
- **踩坑记录**：中间试过 `0x59/0x33`、`0x26/0x14` 两档白 + blur 40，真机上背后文字只被压到 232/255，肉眼几乎看不出——白卡页面上白层要撤到近乎为零才看得见磨砂。
- **验证**：真机（x86_64 / Android 15）亮暗两色截图确认「整行内容滚到栏体背后」时可见磨砂拖影；`flutter analyze` 无新增问题。

### 修复：移动端任务列表上下滑动误露侧滑面板——补侧滑方向锁（2026-11-06）

列表上下滚动时手指的横向抖动会被行内 `Slidable` 的横向识别器先抢过 `kTouchSlop`（竞技场里内层识别器先于外层 `ListView` 收到同帧事件），表现为「想滚一下，却把某行滑出了删除 / 完成」，上下快速滑动时尤甚。

- **方向锁**：新增原语 `shared/widgets/shadcn/orbit_swipe_guard.dart`（`OrbitSwipeGuard`）——在 `Slidable` 外侧用 `Listener` 旁听指针（不进竞技场，点击 / 长按 / 拖动排序不受影响）：首个 6px 内判定主轴，纵向占优（`dy > dx × 1.2`）即把 `Slidable.enabled` 置 false，横向识别器当场被摘出竞技场，该次手势完整交还列表滚动；横向占优则本次手势不再干预；抬手 / 取消后复位。
- **接入面**：`TodoTaskTile` 的侧滑整体包进 `OrbitSwipeGuard`，覆盖今天 / 计划 / 项目 / 我的一天 / 已完成等全部子列表（看板 / 表格 / 搜索本就不带侧滑）。
- **打断必回弹（真机二次反馈修正）**：斜向手势落在 45° 歧义区时方向锁尚未判定、横向识别器却已过 accept 阈值开始跟手；随后纵向占优触发摘手势，`onDragEnd` 永不到来，`SlidableController.ratio` 就停在半开——「快速斜滑卡一截」。守卫现与 `Slidable` 共享同一个 controller，判定纵向时若已带出位移即同步 `close()` 平滑收回；同时给 `OrbitSwipeGuard` 挂 `swipe-guard-<taskId>` key，列表复用换任务时连 controller 一起重建，避免上一行开合姿态残留到新行。
- **验证**：`flutter analyze` 0 issue；`flutter test test/slidable_test.dart` 7 绿——「纵向起手后的横向抖动不夺走手势」（`Offset(4,10)` 后接 `Offset(100,24)`，关闭方向锁时必红并露出「完成」）、「竖滑手势交还列表滚动」（断言 `ScrollPosition.pixels > 0`）、「截断跟手中的横滑不卡在半开」（`Offset(20,18)` 跟手后接 `Offset(2,20)`；去掉回弹兜底时行停在 94px、修好后回到 72px）与「横向为主时轻微纵向抖动仍能侧滑」；任务行相关 12 个测试文件与 `todo_screens_smoke_test` 共 51 用例全绿。

### 优化：移动端首页页头两侧图标去掉玻璃浮块（2026-11-06）

「循迹」页头 os4 形态的左端云同步图标与右端设置钮不再各垫一枚 44dp 圆形玻璃底，只留裸图标——白圆浮块压在栏体玻璃上观感过重，两侧本来也只是两个图标。

- **实现**：`OrbitPageHeader._glassSlot` 改为 `_iconSlot`，只保留 44dp 对称槽位 + 原控件居中叠放（`OrbitIconButton` 热区、状态栏避让、居中标题基准均不变），删除 `_Os4GlassCircle` 与对应注释；其余 27 页页头与栏体玻璃层零改动。
- **验证**：`flutter analyze` 0 issue；`flutter test test/orbit_page_header_test.dart test/home_shell_test.dart` 17 绿（页头 OS4 用例断言改为「页头内无 `MiuixGlassPanel` 浮块」）。

### 修复：移动端锚定菜单回收到最后一步停顿——卡面贴合触发件即收尾（2026-11-06）

库内 `MiuixGlassTransformPopup` 的逆形变是 `bounds(.8,.28)` 与 `center(.8,.4)` 两条弹簧取 max，按 0.0015 容差要跑到 **~690ms**；但探针实测卡面在 **320ms** 就已落到触发件矩形上，此后只剩 1–2px 的过冲回摆（肉眼不可见），而行内容副本最迟 130ms 就完全顶出来。那多出来的 ~370ms 里画面已经收好、弹层却还挂着一块玻璃壳，读起来就是「回收到最后一步卡一下」（云同步「引擎」行反馈）。

- **退场截断**：`OrbitMenuPopupBody` 的形变承载自己掐表（`_transformExitCutoff` = 320ms），到点**先放出锚点内容再撤层**——与库内 `_finish` 同序，否则 presenter 要等卸载后的帧末才恢复 `contentHidden`，中间会空出一帧「行内容消失」；幂等收尾（库内完成回调与截断只认先到的那个），dropdown 承载与路由承载行为不变。
- **覆盖面**：下拉偏好行、快速添加五处菜单、`showOrbitSelectMenu` 以及所有走 `showOrbitMenuPopup` 的锚定菜单。页头 ⋮ /「今天 ▾」与底栏「更多」仍由各自宿主直接驱动库内组件，本次不动。
- **验证**：`flutter analyze` 0 issue（仅剩并发会话 `saved_filters_screen_test.dart` 的既有 unused_import 告警）；`flutter test` **1188 绿**，`orbit_dropdown_preference_test` 新增「回收在卡面贴合本行时收尾（不等库内弹簧尾巴）」——300ms 时弹层仍在、本行内容仍由副本承担，332ms 时弹层已撤且本行内容同帧复位。

### 优化：全站锚定选择弹层统一玻璃卡与回收动画（2026-11-05）

把「设置项下拉偏好」与「路由版通用单选浮层」全部收口到共享锚定原语，弹层样式、进场/回收动画和行渲染只保留一套实现。

- **下拉偏好**：`OrbitDropdownPreference` 改调 `showOrbitSelectMenu`，删除手写弹层、材质缓存与条目列；保留行内当前值 + 双箭头 + 整行按压灰底。打开时由行矩形定位、关闭播逆形变；不采用形变模式，避免展开期间隐藏触发行；根部补 `PopScope`，返回键先关菜单。
- **路由单选（21 处）**：`showOrbitSelectPopup` 点选/取消先把面板 `show=false`，逆形变结束才 pop 路由；`onSelect` 仍立即回调，调用方写库/导航不等待。回调里 push 新页时只移除弹层路由，不误 pop 新页面。
- **共享组件**：`OrbitMenuPopupBody` 状态类型公开给路由承载调用 `dismiss()`；两种承载（Overlay / 路由）共用卡面、行、方向判定与回收动效。
- **根级推入页**：`pageSlideFromRight` 默认包 `OrbitGlassPage` 自建采样器，确保通知历史等设置子页的弹层能拿到 `OrbitGlassScope`；页签栈内子页显式 `glassPage: false` 复用 HomeShell 采样，外观页自带页壳则跳过包裹，避免嵌套捕获。实机采样确认：白卡/白底区域上，底栏「更多」与下拉偏好的像素同为纯白，玻璃只有在彩色内容上方才可见磨砂。
- **验证**：`flutter analyze` 0 issue；`flutter test` 全量 **1182 绿**（本批定向用例覆盖路由回收、点选导航保护、下拉偏好返回键/点选回收、玻璃快照、路由玻璃页壳断言；此前并发的详情页重构已随 `3275ea5` 合入并补齐断言）。

### 优化：移动端底部表单选择菜单首批迁移到 Overlay 原语（2026-11-05）

新增 `showOrbitSelectMenu<T>`（`orbit_select_popup.dart`）：`SelectItem` 数据直接映射到 `showOrbitMenuPopup`，保留「锚点 → 最近指针」回退与当前值打勾，返回 `OrbitMenuSession` 供调用方等待回收完成。

- **首批 6 处**：表单的项目 / 优先级 / 状态 / 提醒时间 / 预计时长，以及排程作息的六项选档；普通页面仍保留 `showOrbitSelectPopup` 路由版，避免逐页重做返回键与 `await` 时序。
- **焦点**：表单标题绑定显式 `FocusNode`，字段菜单落定后归还焦点，打开期间键盘不沉；仅在标题仍挂载时生效（滚出懒加载区域后自然不抢焦点）。
- **返回键**：表单与排程作息根部补 `PopScope`，菜单打开时先关菜单；抽屉退场时 `dispose()` 立即撤下根浮层，不在失效锚点上续播。
- **串联动作**：「自定义提醒 / 自定义时长」等待 `session.closed` 后再开下级面板，避免回收动画结束时的焦点归还抢走键盘。
- **收尾**：删除 `OrbitFloatCard` 过期注释引用；路由版存量计数更新为 21 处。
- **验证**：`flutter analyze` 0 issue；`flutter test` **1172 绿**（表单新增「字段菜单走 Overlay：保持标题焦点，返回键先关菜单」「提醒自定义：等菜单回收后再打开日期面板」，排程新增 `plan_prefs_sheet_test` 的返回键与点选回填用例）。

### 优化：移动端新增待办五档菜单统一为锚定玻璃菜单原语（2026-11-05）

新增 `shared/widgets/shadcn/orbit_menu_popup.dart`（`showOrbitMenuPopup` / `OrbitMenuSession` / `OrbitMenuPopupBody`）：把「底栏「更多」同款形变弹层」与「页头 ⋮ 菜单的玻璃卡 + `MiuixGlassPopupItem` 行」拼成一枚锚定选择菜单，作为 `showOrbitSelectPopup`（路由承载）之外第二个统一入口——**Overlay 直挂、不新建路由**，因此不抢输入框焦点、键盘全程不落，适配底部快速添加面板这类「边选边打字」的场景。

- **承载（完全复刻底栏「更多」）**：传触发按钮的 `MiuixGlassPopupAnchor` + `anchorContent` 时走 `MiuixGlassTransformPopup`——卡片从按钮轮廓连续形变长出（按钮内容由副本按按钮矩形承担），与底栏「更多」逐帧同款；只要矩形 `anchor` 时退 `MiuixGlassDropdownPopup`（下拉揭幕），并自动判定上下方向：向上时锚点取触发钮**上沿 - 8**，卡底停在按钮上方 8px（**展开不遮住触发钮**）。
- **回收动画与生命周期**：关闭统一切 `show=false` 播放同款逆形变，`onDismissFinished` 后才移除根 Overlay 条目并完成 `session.closed`；点选回调不等动画、仍立即回填。重复关闭幂等；面板路由开始退出或 State 销毁时改走 `session.dispose()` 立即清理，避免在已卸载锚点上续播或残留幽灵菜单。「选择日期…」等下级面板等待 `session.closed` 后再打开，避免退场焦点归还把键盘拽回背景输入框。
- **卡面/行**：材质与页头菜单/底栏「更多」同档（`puredThinGlass` + blur 32，静态缓存实例命中库内纹理缓存），行仍是 `OrbitDropdownPanelView`（44 最小行高、24 图标位、语义色文案、选中强调色 + 右端对勾、组间 0.5 分隔线），`scrollable: false` + 库内滚动承担滚动；宽度走库内菜单档 200–288（与底栏「更多」一致），标签长文案可传 `maxWidth: 300`。
- **能力**：单选即关、`closeOnTap: false` 多选常驻连选（行点击后组件内部重取 `groupsBuilder`，勾选态就地刷新）、分组、标题行 + 行内动作、就地展开二级项；新增待办五个菜单带「标题 + 编辑」标题行（编辑 = 快捷操作设置），与底栏「更多」面板版式一致。
- **焦点**：库内弹层的 `FocusScope(autofocus)` 会先抢焦点，组件在测量落定后再等两帧把焦点还给调用方传入的 `FocusNode`（幂等，只做一次）；快速添加面板因此从「日期档打开时键盘下沉、关闭后恢复」变为全程不掉键盘。
- **新增待办接入**：日期（保留今天 / 明天 / 下周 / 选择日期… / 清除日期与下级月历）、优先级六档、标签多选、项目单选、更多菜单五处全部改走新原语，工具栏按钮各包一枚 `MiuixGlassAnchor`（形变起点）；删除 `_openAnchoredCard` / `OverlayEntry` / `Completer` 样板，返回键改由 `_menuSession` + `PopScope` 拦截，面板路由开始退出或 dispose 时立即撤下菜单并释放锚点防泄漏。图片管理仍走底部 `showMoreActionsSheet`（本次不动）。
- **存量单选浮层（路由版）**：`showOrbitSelectPopup` 调用点与路由外壳零改动，内部改与 `showOrbitMenuPopup` 共用同一枚 `OrbitMenuPopupBody`（卡面/行/落位/动效单点），宽度仍 180–240、返回键仍走路由 `LocalHistoryEntry`。
- **清理**：手搓锚点卡片 `OrbitFloatCard` / `orbitFloatCardLayout` / `OrbitOverlayCard` / `orbitFloatCardWidth` / `orbitPanelWidthFactor` 已无调用点，全部删除；`orbit_dropdown_panel.dart` 只剩 `OrbitPanelItem` + `OrbitDropdownPanelView`（+ 两者共用的 `orbitSelectPopupKey`）。
- **验证**：`flutter analyze` 0 issue；`flutter test` **1169 绿**（新增 `test/orbit_menu_popup_test.dart` 10 例：承载/行、贴锚下方、空间不足翻上、点选关闭、多选常驻、点外关闭、无锚点兜底、形变关闭播回收动画并恢复锚点、首帧前关闭直接清理、回收动画中强制销毁；`quick_add_sheet_test` 的卡片断言改按 `orbitSelectPopupKey` 定位，并新增「菜单矩形不与工具栏按钮相交」「菜单点选立即回填并播放回收动画」「菜单展开时关闭面板不残留根浮层」「选择日期… 下级面板不被回收动画抢回键盘」用例，焦点用例改为「打开/点选期间焦点始终在输入框」）。

### 修复：移动端回收站页头补左上返回键——回退到进站前的页签（2026-11-05）

回收站通常经底栏「更多」面板 / 侧栏「功能入口」/ 设置页进入，本身不在底栏；而它作为 `StatefulShellRoute` 分支根页坐在自己导航栈的栈底，`Navigator.maybePop` 无处可退——页头左上角此前是空的，「回到刚才那一页」没有出口。新增壳层「上一页」记忆 `OrbitShellBack`：`HomeShell` 在分支切换时记下上一次停靠的模块（`didUpdateWidget`），经 InheritedWidget 下发给分支根页；返回键走 `StatefulNavigationShell.goBranch` 切回目标分支，该分支原有栈（含子列表/筛选态）一并恢复。**只有不在底栏的模块才出返回键**（在底栏时回退由页签承担，与日历等页签根同口径），冷启动直接落在该页且无历史时也不渲染。**验证**：`flutter analyze` 0 issue；`flutter test` 1154 绿 / 1 红——红的是 `desktop_parity_align_test` 的「保存筛选器」一例（并发会话正在重构筛选器页，与本次无关）；`home_shell_test` 新增「清单 → 更多 → 回收站 → 返回落在清单（而非启用序第一个今天）」用例。

### 优化：移动端全部弹出选择/菜单统一「今天」页头玻璃菜单样式（2026-11-05）

任务列表页头 ⋮ 菜单（`OrbitGlassMenu`）的玻璃菜单口径下沉为全项目弹出选择的唯一口径，四类组件同源：

- **设置项下拉**（云同步「引擎 / 定时同步」、设置「保留时间」、外观页四行）：`OrbitDropdownPreference` 不再转发库内 `MiuixWindowDropdownPreference`（白卡小圆角 + `MiuixDropdownImpl` 行），改为自持 `MiuixGlassDropdownPopup` + `MiuixGlassPopupItem`（24 圆角玻璃卡、44 最小行高、24 图标位、选中转强调色并打勾）；行本身仍是 `MiuixBasicComponent`（标题/摘要/行首开关/尾随当前值 + 双箭头、按压灰底横贯整卡）。`OrbitDropdownTile` 收敛为它的兼容别名，`orbitDropdownPopupKey` 与既有 import 路径不变。
- **外观页**四处直用的库内 window 变体改为 `OrbitDropdownPreference`（主题 / 字号 / 字重 / 强调色）；强调色的色点与语义图标位由原语按 `SelectItem` 渲染，页面侧删掉 `_accentLeading` / `_indexOf`。
- **通用单选浮层** `showOrbitSelectPopup`（约 15 页 / 49 处调用点零改动）：卡面圆角 16 → 24，条目行从 `MiuixDropdownImpl` 换成 `MiuixGlassPopupItem`，卡面上下补 8 呼吸位对齐玻璃菜单的 `contentPadding`。**卡面改为与确认弹层 / ⋮ 菜单同一枚 `MiuixGlassPanel`**（同 `puredThinGlass` + blur 32 材质档、同 `floating` 阴影）：有采样器走玻璃，没有快照（`showModalBottomSheet` 抽屉内、push 出来的设置子页都取不到 `OrbitGlassScope`）时库内退实色填充——正是 ⋮ 菜单的白卡观感；不再自绘实时模糊（那档叠在抽屉白底上会糊成灰白半透明，2026-11-05 模板页「优先级 / 截止偏移」截图反馈的根因）。
- **底栏「更多」面板** `OrbitDropdownPanelView`：条目行换 `MiuixGlassPopupItem`（行高 48→44、图标 22→24、勾 / 箭头取库内 24 / 16），组间分隔线对齐 0.5 厚 + 左右 20 缩进，上下内边距 6→8；就地展开与「其余条目置灰」语义不变。新增 `closeOnTap`（多选卡片常驻不关卡）。
- **更多操作菜单** `showMoreActionsSheet`：条目行同样换 `MiuixGlassPopupItem`（44 行高 / 24 图标位 / 破坏性红走 `contentColor`），卡面仍按底部弹层规则（`OrbitGlassSheet` + 28 圆角）。
- **快速添加的标签多选卡**：手搓的 `ListView` + `OrbitCheckbox` 行换成 `OrbitDropdownPanelView`（色点在 24 图标位、选中右端打勾、`closeOnTap: false` 连选），与优先级 / 项目 / 更多三张快捷卡同一套行渲染。
- **任务模板表单的「优先级 / 截止偏移」两行**：原来手搓「蓝色当前值 + 右箭头（跳转语义）」再调 `showSelectBottomSheet`，改为 `OrbitDropdownPreference<int?>`——行内当前值 + 上下双箭头、点行就地展开玻璃菜单，「不预填」作为显式选项常驻在列表首项（可回选），与外观页 / 云同步的设置项下拉完全同款。
- **弹出菜单宽度统一收窄**：库内 `MiuixGlassPopupSizing` 默认 200–288 在窄屏上会盖掉大半行文字（外观页「主题模式」菜单一行占掉 2/3 屏宽）。全站统一为 `orbitPanelMinWidth`(180) – `orbitPanelMaxWidth`(240)：`OrbitGlassMenu` 一级/二级、`OrbitDropdownPreference` 都显式传 `sizing`，`showOrbitSelectPopup` 的离屏测量约束也卡到 240（`MiuixListPopupColumn` 内宽随父约束收到 200–240），底栏「更多」/ 快加的 `OrbitFloatCard` 本就用同一上限。
- **验证**：`flutter analyze` 0 issue；`flutter test` **1148 绿**（测试助手 `dropdownPreferencePopupRows` / `selectedPopupLabels` 改按 `MiuixGlassPopupItem.selected` 判勾，面板展开项断言改为「不吃置灰色 + 选中转强调色」，单选框卡面断言改为「有 `MiuixGlassPanel`、无 `BackdropFilter`」）。

### 优化：移动端首页页头切换 HyperOS 4 折叠栏形态（2026-11-04）

清单首屏（「循迹」）页头按 flutter_miuix `MiuixGlassTopAppBar` 的 HyperOS 4 观感重排：标题与日期副标（`M月D日 周X`）两行**居中**，左端云同步图标与右端设置钮各套 **44dp 圆形玻璃底**（`MiuixGlassPanel` + `puredThinGlass` + small 描边，与 OS4 顶栏按钮同档）。实现为 `OrbitPageHeader` 新增的逐页开关 `os4` / `subtitle`（其余 27 页保留左对齐单行标题——它们的标题槽是月份导航、计数徽标等自定义内容，居中化会改版式）；行高 / 状态栏避让 / 进度线三条几何口径不变，各页内容区让位无需调整。**验证**：`flutter analyze` 0 issue；`flutter test` 1135 绿（页头用例补 OS4 形态几何断言：标题/副标落屏幕中轴、leading/actions 各一枚玻璃圆片、占高不变）。

### 优化：移动端下拉偏好面板直接改用库内 OS4 玻璃弹层（2026-11-04）

外观页四行的下拉面板不再自建「`showGeneralDialog` 路由 + 玻璃卡面 + 形变插值」，**直接取 flutter_miuix 的 `MiuixGlassDropdownPopup` + `MiuixGlassPopupItem`**（对齐库内 `example/lib/showcase/os4.dart` 的「弹层」示例——库里有现成的就用现成的，自建一套视觉必然长期漂移）：

- `OrbitDropdownTile` 内部改成声明式承载：面板由库内 `OverlayPortal` 挂到根 Overlay，进出场走库内 dropdown motion（圆角 4 → 24、从锚点右上角一片揭到整块、260ms 弹簧），点外部 / 返回键收起由库内负责；行是 `MiuixGlassPopupItem`（未选中正文色，选中主题色 + 右端对勾，色点 / 语义图标 / 副标题信息位全保留）。
- **锚点走 `anchorBounds` 而不是 `MiuixGlassAnchor`**：库内 dropdown motion 会隐藏锚点控件内容（当它是「长出来的触发钮」），而本行的当前值必须留在原处可见。改传一条**零高度矩形**（本行下沿 +8px）——库内落位是「y = 锚点 top、右沿对齐锚点右沿」，于是面板正好落在行下方且不吞掉行本身。
- 材质档取 `puredThinGlass` + `blurRadius 32`（与 `OrbitGlassMenu` 同档）：库默认 `popupViewGlass` 的 60 档在动画期 `origin/size` 逐帧变、纹理缓存逐帧失效，真机每帧重算 sigma≈27 的离屏模糊会掉帧。
- 新增页面级玻璃原语 `OrbitGlassPage`：根级推入页（`/settings/*` 等）挂在 Navigator 的 Overlay 上、与 `HomeShell` 平级，向下取不到壳层 `OrbitGlassScope`，页内弹层只能退实时模糊（叠在白底页面上就是一块灰白板）。本组件给这类页面自建 `MiuixLayerBackdrop` + `MiuixLayerBackdropCapture`，同一实例经 `OrbitGlassScope` 暴露；消费方（弹层）在捕获树之外，不会把自己拍进背景。
- **验证**：`flutter analyze` 0 issue；`flutter test` **1134 绿**（`appearance_page_test` 改用 `dropdownPopup()` / `selectedDropdownLabels()` 助手，按 `MiuixGlassPopupItem.selected` 判勾）。

### 优化：移动端单选浮层卡面升级为澎湃 OS4 玻璃（2026-11-04）

- 卡面从白色实色卡（`surfaceContainer` + e4 阴影）换成 OS4 玻璃，走项目原语 `OrbitGlassSurface`：**有采样器**时用 `MiuixGlassPanel` + `puredThinGlass` 的 shader 玻璃，**没有采样器/快照未就绪**时退实时 `BackdropFilter` 模糊 + 半透明表面色，两条路径观感同档。
- **不能**直接用 `miuixGlassSurface`：设置页这类 push 出来的路由挂在 Overlay 上、与 `HomeShell` 平级，调用方取不到 `OrbitGlassScope` → `backdrop` 为 null → 库内无快照分支会填成**实色白卡**（2026-11-04 用户截图「怎么没变玻璃」的根因）。
- 采样器仍在调用方 context 解析（与 `showMoreActionsSheet` 同一套路）；实时模糊路径补一圈 `e4` 浮层阴影 + `outline` 发丝边框（OS4 路径由玻璃面板自带描边/阴影，不叠）。描边必须画在玻璃**之上**（`DecorationPosition.foreground`）：画在下面会被 `BackdropFilter` 连同背景一起糊掉、再被半透明表面色洗一遍，浅色下白描边落在白卡上等于没画，弹层会糊成一块「脏斑」。
- **弹出动效换成 OS4 dropdown motion**：卡面矩形从**触发行矩形**插值到落位矩形（内容等比缩放 + 贴左上角裁切，锚点比卡面宽时只「揭开」不缩小），260ms `easeOutCubic`，前 35% 顺带淡入；退场沿同一曲线收回行内。原先的「260ms 内 0.96→1 微缩放 + 12% 压暗」几乎看不出形变，且压暗会把玻璃采样到的背景再蒙一层灰——遮罩改透明（点外部仍关闭）。
- 行几何、锚点定位、49 处存量调用点零变化；透明 `Material` 承担圆角裁切与黄线下划线回归防护。

### 优化：移动端外观设置页改版为 miuix 下拉偏好（2026-11-03）

外观页四行原为「右箭头跳页」形态（值 + `>`），强调色又走底部抽屉，与「就地选一个值」的语义不符。现按 flutter_miuix `DropdownPreference (Overlay)` 口径整体重做：

- 新原语 `shared/widgets/shadcn/orbit_dropdown_tile.dart`（`MiuixBasicComponent` + `MiuixDropdownArrowEndAction`）：标题 + 摘要 → 尾随当前值 + **上下双箭头**，点行即按行矩形锚点就地弹出单选浮层（`showOrbitSelectPopup` 的 `anchor` 显式传入，右沿对齐触发行）；展开期间 `holdDownState` 常亮，与库内下拉偏好的按压态一致。水平内边距只留卡片那 16（`insideMargin` 竖直 8，同模块配置页口径），避免「卡内 16 + 行内 16」挤断摘要。
- 单选浮层对齐库内列表浮层：圆角 24 → 16（`MiuixListPopupDefaults.cornerRadius`），行配色直接吃 `MiuixDropdownDefaults.dropdownColors`（未选中改正文色、副标题改 summary 色，此前是灰字 + 0.72 透明档）——49 处存量调用点同步受益，`orbit_sheets_test` 两条配色断言随改。
- 强调色行改下拉：当前色 → 10 色预设（行首 12px 色点）→ 自定义…（转 `showOrbitColorPickerSheet`，HSV 滑杆 + HEX 精确输入）；默认 `#4E8CFF` 不在预设板里，按需在首位注入「当前色」项，尾随值回显与弹层对勾才都落得下。删掉约 120 行手搓 `_AccentPickerSheet`。
- **验证**：`flutter analyze` 0 issue；`flutter test` **1132 绿**（`appearance_page_test` 4 例：三档回勾 + 四行尾随值 + 强调色回勾当前色/自定义入口）。

### 优化：移动端单选交互统一为页头菜单同源玻璃浮层（2026-11-03）

「从一组值里挑一个」原先是底部玻璃抽屉（`showSelectBottomSheet` → `showModalBottomSheet` + `OrbitGlassSheet`），与全量 Miuix 化的组件面观感割裂。现改为**直接复用页头 ⋮ 菜单的同一套面板**（另造一套视觉必然长期漂移）：

- 新原语 `shared/widgets/shadcn/orbit_select_popup.dart`：行渲染复用 `OrbitDropdownPanelView`（与菜单同一行：22px 图标列 / 15px 文案 / 行尾强调色对勾 / 44 行高 / 组间分隔线），表面走 `OrbitGlassSurface`（OS4 液态玻璃；设置页这类独立路由取不到壳层快照时退实时模糊，仍是透明玻璃而非实色白卡）；`SelectItem` 的色点/图标/副标题信息位全部保留。`showSelectBottomSheet` 保留为兼容名直接转发，**49 处存量调用点零改动**（任务详情 / 表单 / 快捷菜单 / 日历 / 分诊 / 批量操作 / 设置 / 同步 / 备份 / 节假日等）。
- 定位与页头菜单同坐标：右上角、页头下沿（宽 `orbitFloatCardWidth`，右留白 8），淡入 + 自右上 0.96→1 缩放；不铺遮罩、点面板外即关、**不画标题行**（菜单无标题），`title` 降为读屏语义。`anchor` 参数保留为「贴行弹出」的扩展点，当前未参与定位。`OrbitPanelItem` 另支持 `leading`（自定义行首，项目/优先级用 12px 语义色点）且 `icon` 可空（主题/字号这类无图标的纯文字档位）。
- 外观设置页四行（主题模式 / 字号 / 字重 / 强调色）换 `OrbitArrowTile`（`MiuixArrowPreference`），与设置页其余值行同构，点行即弹选择浮层；顺带修：三档选择的 `current` 误传中文标签（`themeLabel()`），与 `SelectItem.value` 永不相等、弹层一项都不打勾——改用 `themeValue` / `fontSizeValue` / `fontWeightValue` 原始键。
- 口径边界：多选（标签 / 云端文件）与色板仍是底部抽屉——勾选清单不是下拉选择；页头 ⋮ 的「列表操作」面板（含开关与就地展开子项）继续走玻璃下拉面板。
- **验证**：`flutter analyze` 0 issue、`flutter test` **1130 绿**（7 个测试文件的弹层定位从 `BottomSheet` 改为浮层 key，测试壳新增 `selectPopup()` / `selectedPopupLabels()` 助手，新增 `appearance_page_test` 覆盖当前档回勾）。

### 优化：移动端功能模块配置页逐件对齐 flutter_miuix 组件（2026-11-03）

按截图逐个核对页面元素在 flutter_miuix 1.3.0 中的对应组件，手搓控件一律换成库内原语：

- 列表行 → `MiuixBasicComponent`（标题 headline1 / 简介 body2 / 最小行高 56 / 槽位间距 8），并补 `MiuixHorizontalDivider` 行分隔线（缩进对齐标题文字起点，miuix 分组卡惯例）；
- 行首启停圆钮 → `MiuixIconButton(backgroundColor:)`：`OrbitIconButton` 新增 `backgroundColor` 参数（色圈钮），行内取 32 紧凑档整圆底，替换原手搓 `Container(circle)`；
- 底栏落位预览 → `MiuixCard`（经 `OrbitCard` 收口，squircle + 同形描边），不再裸 `Container` + `Border.all`；
- 页内全部文案（模块简介、空段提示、横滑底衬、页脚说明）→ `MiuixText`，随外观页字重档联动；
- 库内确无等价物的只有两处，保留自绘但取 miuix 几何与配色：底栏落位预览（`MiuixNavigationBar` 是交互栏且材质要采样页面背景，配置页无可采样内容）、右端拖拽手柄（无拖拽行组件，图标集也没有 drag 字形）。
- **验证**：`flutter analyze lib` 0 issue；`home_shell_test` 11 例全绿。

### 优化：移动端下拉刷新指示器改自绘——阈值拉长圆、松手收圆转点（2026-11-03）

miuix 版 `MiuixPullToRefresh` 的绘制锁死：阈值态是拉长圆但没有点，松手后直接跳成整圆 + 点，中间没有「收圆」过渡；且列表自身回弹会打断吸附。

- `OrbitPullToRefresh` 指示器改自绘：下拉按进度扫开一段细弧；越过阈值保持 miuix 同口径的**拉长圆**（上圆 + 下圆 + 两段竖线，长度随下拉继续增长）；松手后刷新任务立刻开始，同时用 220ms 固定时长把下拉量过渡回阈值、拉长圆**收缩成正常圆**，收圆完成即出现环内绕行点（不再等弹簧 ~1.1s 收敛），圆 + 点至少展示 300ms；成功后环上浮淡出。
- 几何与 `OrbitSpinner` 同源（描边 = 边长 8%、点半径 = 边长 10%、轨道内缩 2 倍点半径）；手势/弹簧口径沿用 miuix（阻尼多项式、临界阻尼弹簧、0.25 触发比例），`edgeOffset`/`displacement` 仍是绘制下移避让玻璃页头，四页调用点零改动。
- 顺带修：松手吸附期间忽略列表自身回弹产生的滚动通知（`_processingRelease` 守卫），否则吸附被打断、刷新不触发。
- **验证**：`flutter analyze` 0 issue；新增 `orbit_pull_to_refresh_test`（未过阈值回弹不触发 / 越过阈值松手触发一次并进入刷新态），截图核对阈值态为拉长圆、刷新态为「正常圆 + 环内点」；`stats_screen` / `trash` / `sidebar_calendar_card` / `todo_screens_smoke` 全绿。

### 优化：移动端快捷视图切换改走玻璃形变菜单（2026-11-03）

「今天」页签标题（今天 ▾）原先是底部单选抽屉，与页头右上角 ⋮ 的 OS4 玻璃形变菜单两套观感。现统一为同一承载：

- `orbit_glass_menu.dart` 抽通用触发件版本 `OrbitGlassMenu`（`triggerBuilder` + `anchorContent`），`OrbitGlassMenuButton` 收敛为它的图标按钮包装——形变/二级面板/材质档口径零改动。
- 「今天」页签根标题即触发件：点标题在原位长出菜单，八个快捷视图单选（当前档打勾），标题与列表同步切换；非页签根标题（项目/未分组）不变。
- `OrbitPanelItem` 新增 `iconColor`（行首图标语义色与文案色解耦，快捷视图八色图标保持原色）；`showOrbitDropdownPanel` 同口径消费。
- **验证**：`flutter analyze` 0 issue；新增「任意触发件开菜单」与「今天标题 → 近7天」两例，`orbit_glass_menu_test` / `home_shell_test` 全绿。

### 优化：移动端输入框全量收口到 MiuixTextField（2026-11-02）

设置/同步/待办各页的 36 处 `TextField` / `TextFormField` 是 Material 描边 + 浮动 label，与 OS4 观感脱节（云同步配置页最明显）。现统一走新原语 `OrbitTextField`（`MiuixTextField` 承载，HyperOS 灰底胶囊 + 聚焦描边）：

- **两种形态**：`filled` 标准表单（16 内边距/16 圆角/浮动标签）；`inline` 内联编辑器（详情页标题、子任务行、评论框、项目名行、周期数值格）——透明底、零内边距、hint 当占位。
- **补齐库缺口**：`maxLength`（库不暴露 `inputFormatters`，按 grapheme 截断，不画 Material 计数器）、`validator`（包 `FormField`，错误文案画在框下并把标签/描边染红）、`onTapOutside`（包 `TapRegion`）。
- **已知取舍**：miuix 输入框不暴露 `textAlign`，重复规则数值格从居中改左对齐；占位/标签色统一取 `secondaryText`（桥接的 `onSecondaryContainer` 是正文色，直接吃会偏黑）。
- **配套**：云同步页的「引擎 / 定时同步」选择行原用 `InputDecorator` 模拟 Material 输入框，随迁移改为与 miuix filled 同形的灰底胶囊（小号浮动标签 + 值 + 尾箭头），整张卡不再混两种输入观感。
- **验证**：`flutter analyze` 0 issue；`flutter test` 全绿（新增 `orbit_text_field_test` 三例锁定限长/校验/内联占位；表单校验用例由「错误态边框」改为断言框下错误文案）。docs/16 §5.4.1 同步记录迁移口径。

### 修复：底部抽屉铺满整屏（云同步「同步引擎」选择抽屉显示异常，2026-11-02）

`OrbitSheetScaffold` 为 #107 平板限宽 640 用了裸 `Align`，而 `showModalBottomSheet`（`isScrollControlled: true`）给的是「最大高度 = 屏高」的松约束——Align 没有 `heightFactor` 就会撑满整屏，抽屉背板变成一整页白、内容贴在屏底（云同步设置点「引擎」实测：整屏白 + 选项被屏底裁切）。补 `heightFactor: 1` 后抽屉按内容收缩、仍由底部弹层贴屏底锚定，且不影响平板 640 限宽居中。

- **影响面**：全部走该骨架的共享弹层——确认/单选/更多操作/密码/各表单抽屉（70+ 调用点）。
- **回归锁**：`orbit_sheets_test` 新增「弹层按内容收缩、贴屏底、末项不溢出」几何用例。
- **验证**：`flutter analyze` 0 issue、`flutter test` 1114 绿。

### 优化：移动端底栏改为 OS4 悬浮胶囊（2026-11-02）

换承载后底栏仍是通栏贴屏底的玻璃条，看着不像 HyperOS 4 的悬浮导航栏。现按 flutter_miuix `example/lib/showcase/os4.dart` 的接线复刻：

- **悬浮几何**：`OrbitBottomNav` 左右各留 12、底边距 12（另加系统手势区）、上方 8，平板/横屏宽度封顶 520 居中；栏体仍是纯图标 + 滑动胶囊指示器。
- **内容铺底**：壳层 `Scaffold.extendBody: true`，页面内容铺到屏幕底边，玻璃才采样得到背后的列表/卡片（此前栏体在 body 之外，采样落在快照外，玻璃退化成半透明色块）。
- **页尾净空**：新增 `OrbitBottomNav.clearanceOf(context)`（栏体 + 上下留白 + 手势区），壳内各页与子页的滚动尾部按它补留白；批量工具条抬到栏体上沿、筛选器页用等高空底栏托住自带 FAB，末行不再停在玻璃后面。
- **验证**：`flutter analyze` 0 issue、`flutter test` 全绿（新增「底栏悬浮：离屏边胶囊 + extendBody」几何用例）。

### 变更：移动端组件面全量 Miuix 化，shadcn 退为图标字体源（2026-11-01）

第二批组件收口：消灭全部残余 `sh.*` 组件用法（12 个文件 → 0），`ShadcnLayer` / `DrawerOverlay` / `buildShadcnTheme` 整层移除（`core/theme/shadcn_theme.dart` 删除），公共 API 全部保持，页面调用点只换按钮构造名：

- **Toast**：`WaitToast` 引擎从 shadcn `showToast` 换成 `MiuixSnackbarHostState` 队列（根部 `OrbitToastHost` 挂载，不依赖页面 `Scaffold`），单条策略/停留档位/四变体/action 钮语义不变；卡面换 squircle 毛玻璃（`BackdropFilter` σ=28 + 82% 表面 + 1px 描边），新增横滑关闭。
- **FAB**：`sh.Button.primary` 圆形变体 → `MiuixFloatingActionButton`（`containerColor` 直接填强调色），长按（模板新建）由外层手势保留。
- **取色器**：`sh.ColorPicker` → `MiuixColorPicker`（HSV 三滑杆 + 预览）+ `MiuixTextField`（HEX 精确输入，双向同步），`showOrbitColorPickerSheet` 门面不变。
- **按钮**：抽屉尾栏 `OrbitSheetActions`、日期面板清除/确认、分诊/周回顾/排程三页的全部 `sh.Button.*` → `OrbitButton`（`MiuixButton` 承载）。
- **提示**：月历翻月钮 `sh.Tooltip` → `OrbitIconButton.tooltip`（Material `Tooltip`；日期面板已回退 Material 根层弹层，Overlay 约束消失）。
- **下拉刷新**：4 个列表页 `RefreshIndicator` → 新增原语 `OrbitPullToRefresh`（`MiuixPullToRefresh` 承载，`isRefreshing` 内持、`edgeOffset`/`displacement` 映射 `contentPadding.top` 避让玻璃页头）。
- **时分滚轮**：`CupertinoPicker` → `MiuixNumberPicker`（每项 44 高、5 项视窗、逐项触感、弹簧吸附；边界不环绕，与 Cupertino 同语义），`wait_date_picker` 两条滚轮用例同步换 finder。
- **批量工具条**：手搓 `Container`（圆角+描边+e3）→ `MiuixFloatingToolbar`（squircle 胶囊 + 固定几何阴影 + 0.75dp 描边），占位常量与动作内容不变。
- **保留**（附理由见 `docs/16` §五）：底部抽屉容器、`TextField`/`ListTile`、Material `Tooltip`、`table_calendar` 月历、`MiuixBadge`（与 docs/04 像素规格冲突）、OS4 图标集（跨端 Lucide 一致）。
- **验证**：`flutter analyze` 0 issue、`flutter test` 1112 绿；修复 miuix 静态队列跨用例残留（宿主挂载时换新队列 + `drainToastTimers` 清理）。

### 新增：移动端接入 flutter_miuix（HyperOS 组件库）与 OS4 玻璃（2026-10-31）

移动端 UI 组件体系从「shadcn_flutter 单体系」扩为「shadcn_flutter + flutter_miuix 双体系并存」，按最小侵入原则**只换组件承载、不改页面几何与公共 API**：

- **依赖**：`flutter_miuix: 1.3.0`（pub.dev 精确锁版；OS4 玻璃自 1.2.0 起随包发布，1.3.0 带 shader 逐个降级与 `saveLayer` 模糊修复）。
- **主题桥接**（`core/theme/miuix_theme.dart`）：`MiuixColors` 54 个语义角色全部由既有 `AppColors`/`OrbitAccents` 派生，与 Material/shadcn 两套主题数值同源；`app.dart` 与测试壳同构装配，亮度按外观页三态解析（不读 `platformBrightness`）。
- **原语层换承载**：`OrbitCard`→`MiuixCard`（squircle 超椭圆，描边用同一路径自绘）、`OrbitCheckbox`→`MiuixCheckbox`（圆形描画对勾，保留弱化灰完成态与优先级圆环）、`OrbitSpinner`→`MiuixInfiniteProgressIndicator`；新增 `OrbitButton` / `OrbitIconButton` / `OrbitSwitch` / `OrbitProgressBar` / `OrbitFilterChip` / `OrbitDivider`，Material 参数兼容面（`tooltip`/`visualDensity`/`constraints`/`padding`/`iconSize`）全部保留。
- **OS4 玻璃**：页头换液态玻璃表面（`MiuixGlassPanel` 栏体材质，首帧快照未就绪时回落实时模糊）、底栏换 `MiuixGlassNavigationBar`（滑动指示器 + 弹簧回弹 + 拖动换页）、锚点浮层换 `miuixGlassSurface`；壳用 `MiuixLayerBackdropCapture` 只包页面内容、玻璃消费方在捕获树外共享同一 backdrop（避免自采样）。
- **全站控件替换**（150+ 调用点）：`FilledButton`/`OutlinedButton`/`TextButton`→`OrbitButton`，`IconButton`→`OrbitIconButton`，`Switch`→`OrbitSwitch`，`LinearProgressIndicator`→`OrbitProgressBar`，`Divider`→`OrbitDivider`，`ChoiceChip` 与手搓筛选容器→`OrbitFilterChip`。
- **保留**（附理由见 `docs/16`）：`showModalBottomSheet`（与 `OrbitSheetScaffold` 骨架深度耦合）、`TextField`（输入基建与 23 条测试依赖）、`ListTile`、`RefreshIndicator`、`Tooltip`（64 条 `find.byTooltip` 断言）。
- **验证**：`flutter analyze` 0 issue、`flutter test` 1112 绿；APK 确认 7 个 OS4 shader 打进 `packages/flutter_miuix/shaders/`；Pixel 9 Pro XL 模拟器逐页截图（首页/清单/列表/详情/抽屉/日历/四象限/统计/更多面板/暗色）主路径无回归；真机修复玻璃底栏手势区让位。
- 组件映射与取舍详见 `docs/16_移动端flutter_miuix组件接入-2026-10-31.md`。

### 优化：工具栏菜单选中标记统一贴行尾——勾/点三态归一（2026-10-30）

「···」菜单里「隐藏已完成」的勾在行尾，而状态筛选的勾、排序/优先级/视图的圆点仍留在原语左侧 32px 槽位，同一族菜单出现「右勾 / 左勾 / 左点」三种形态；带左侧标记的项文字还比普通项右缩 24px。现抽 `MenuRadioItem` / `MenuCheckboxItem` 两个本地包装，统一 `pl-2 + [&>span]:left-auto right-2`：所有项文本从同一 x 起、状态标记贴右缘（Win11 设置项同款）；符号语义保留——打勾 = 可独立开关，圆点 = 互斥单选。e2e 新增「标记中心落在菜单项右半区」回归锁，docs/04 工具栏段同步。

### 优化：视图切换从「···」菜单上提为工具栏单钮（2026-10-30）

列表/看板/日历/表格/矩阵五档视图此前藏在「···」更多菜单的顶部图标排里：切一次要点两下（点开菜单 → 点图标），且弹层遮住半列任务，切完还得再按一次 Esc。现改为工具栏独立「切换视图」单钮——钮面图标常驻当前视图（不开菜单也知道在哪个视图），左键循环下一档（与相邻主题钮同一手感，点一下就切、无弹层遮挡），右键才弹五档单选（当前档圆点、选中自动收菜单），tooltip 明示「切换视图 · 当前 → 下一档（右键选择）」；五档顺序收成 `shared/view-mode` 单一真源（命令面板意图与钮面共用，加档不再两处漂移，右键沦为不可发现手势的风险由 tooltip 兜住）；「···」菜单因此回归纯低频入口（隐藏已完成 + 存为视图 + 搜索或跳转 + 标签管理 + 周回顾/分诊未分组/规划今天）。未采用「五钮全平铺」：会把工具栏控件从 5 推到 10，与 2026-09-29 收拢的收敛目标相反。`prd/desktop-toolbar-dropdown` 与 docs/04 工具栏规格同步；e2e 的 `switchViewViaMenu` 改为 `switchView`（右键点钮 → `menuitemradio`，无需再按 Esc），并补左键循环断言。

### 新增：表格视图补「开始」日期列（2026-10-30）

表格视图此前只有「截止」列，开始日期只能进详情抽屉看。现补「开始」列（`start_date`，纯日期/本地零点语义）插在标签与截止之间：与截止列共用 `dateTextOf`（±15 天相对时间，否则 `MM-dd`）；开始列恒中性 muted、**不参与逾期红标**（逾期固定取 `due_date`，与日历「按开始日期」口径一致）；表头可点按开始时间排序（`COLUMN_SORT_KEY.start = "start"`，与工具栏「开始时间」同源），截止列排序 aria 同步为「按截止时间排序」。docs/04 §3.2 与 docs/07 #40 同步。

### 优化：表格视图行版式对齐列表——方角优先级完成框 + 列对齐 + 行尾动作（2026-10-30）

表格视图与列表视图视觉语言分叉：完成框是灰色圆钮（列表是 4px 方角 + 优先级描边）、表头「完成」被固定 `w-5` 挤成两行、标题被行内星标/日出图标顶出 40px 与表头错位、项目/截止等次要列 14px 抢标题层级、行左缘优先级竖条与优先级列重复、长标签溢出到截止列。现统一为列表口径：①完成框改 `h-5 w-5 rounded-[4px] border-2`，未完成描边取优先级色（P0 中性灰）；②行高 52→57、标题 14→15px、项目/标签/截止/时长回 12px muted；③星标/我的一天移到行尾 3rem 动作列（与列表行同位同序、hover/focus 显现），标题左沿与表头逐列对齐；④**撤掉独立优先级列**（完成框描边即优先级，不再重复上色），行左缘优先级竖条改仅多选态渲染（与列表同口径），而**「完成」表头承接优先级排序**（排序键 priority、箭头落在完成列，hover tooltip「按优先级排序」，与工具栏排序菜单同口径）；⑤标签列补 `min-w-0 overflow-hidden`、空值统一 `—` 占位，长标签不再压到截止列；⑥加载骨架改 Skeleton 行；顺手修批量「标记完成」`done_at: 0` → `Date.now()`（与列表批量同口径）。docs/04 §3.2 补表格视图行规格。

### 优化：全视图滚动卡顿——行内右键菜单改懒挂载，p95 帧间隔 33.3ms→16.7ms（2026-10-30）

列表/看板/表格/日历/四象限五档视图上下滚动均有掉帧。逐帧滚动探针（731 条任务、每帧推进 40px、CDP 指标）定位到根因：**每行都挂着一个关闭态的 Radix DropdownMenu**（`ContextMenuBase` 的哨兵 + Root + Trigger + Popper 上下文），虚拟化每帧重建可视窗 ~25 行时把它们连带重建——单次 2.6s 滚动里 `ScriptDuration` 2049ms（占 78%），p95 帧间隔 33.3ms、15 帧超 20ms。改动四层：①`ContextMenuBase` 改**打开时才挂载**菜单树，关闭态只剩一个 `display: contents` 事件壳（无 fixed 哨兵、无 Radix Root）；②行内 `TaskContextMenu` 的快捷日期档改按需构造、四个二级 Dialog 推迟到**首次右键打开后**才挂载（关闭态零 Radix Dialog 根，实测该层单独占 550ms）；③固定行高的虚拟行（列表 57/33、表格 52）去掉 `measureElement`，不再逐行挂 ResizeObserver；④提醒徽标 `displayReminder` 产物按任务 `useMemo` 缓存、四象限 `MatrixRow` 补忽略函数 props 的 memo 比较器，避免引用逐帧变化击穿行 memo。实测（同种子同口径）：列表 `ScriptDuration` 2049→842ms、p95 33.3→16.8ms、>20ms 帧 15→0；看板 1104→395ms；表格 1513→454ms；矩阵/日历本就 <90ms 且 0 掉帧，五档均稳定 16.7ms（≈60fps）。回归锚点：右键菜单开合/Esc/键盘焦点/二级 Dialog/e2e 全链路实测正常，`vitest` 769 绿，`audit-unbounded --gate` 0 命中，e2e 74 passed（另 3 项为 HEAD 既有失败，已对照确认）。

### 优化：看板卡片元信息贴右下缘——标签左截断、日期成竖列（2026-10-30）

元信息行原来 `flex-wrap`：标签多了截止会被挤到第二行，同一列卡片的日期位置上下跳、卡片高度也参差；星标还占内容列宽，收藏卡的截止比别的卡左缩 19px。现改为：标签 `min-w-0 flex-1` 截断不换行，右侧组 `ml-auto shrink-0`（进度 → 提醒 → 截止）固定贴卡片右下缘；截止/提醒统一 11px 胶囊盒式（逾期才加红底），星标改 `absolute right-3 top-3`（标题在有星标时 `pr-5` 让位）。实测同列卡高统一 71px、日期距右缘恒 13px。docs/04 §3.3 同步。

### 优化：看板截止条目对齐日历——逾期红胶囊 + 悬浮完整时刻（2026-10-30）

看板卡片的截止一直只有「日历图标 + 灰色 MM-dd」：逾期只靠整段染红、看不出具体时刻（卡片宽度也放不下），与日历视图行尾的截止处理不一致。现对齐日历口径：①逾期未完成渲染红色胶囊（`bg-destructive/10` 底 + 11px font-medium，与日历同款）；②截止条目挂 Tooltip——逾期「已逾期 · 截止 M月d日 HH:mm」，未逾期「截止 M月d日 HH:mm」（`zhCN` locale，随主题色底白字）。docs/04 §3.3 同步。

### 优化：看板拖拽卡顿——dnd 订阅拆薄壳，帧间隔 83ms→16.7ms（2026-10-30）

dnd-kit 的 internal context 在指针跨卡时更新，`useDraggable/useDroppable` 的每个消费者都会重渲染。此前 hook 直接挂在卡片与列本体上：卡片一体订阅 → 每次跨卡把整张卡的子树重建；列一体订阅 → 整列连带 `getVirtualItems()` 的 15 行树重建（实测一次拖拽整列重渲染 86 次），dev 下 60 张卡的看板单次拖拽生成上万 React 元素、p95 帧间隔 83ms、最长一次掉帧 483ms。现改为：①`SortableKanbanCard` 薄壳承载 dnd 两 hook 与 listeners，`KanbanCard` 本体只吃 `dragging/isOver/dragAttributes`；②`DroppableKanbanColumn`（isOver 边框 + droppable 注册）包 `KanbanColumnBody`（虚拟行树），列本体不再订阅拖拽上下文；③`dragging` 改由 `useDraggable().isDragging` 内聚，不再把 `draggingId` 提到列 props（一起手就击穿整板 memo）；④`onClearSelection` 改 `useCallback` 恒定引用、`displayReminder` 产物按任务 `useMemo` 缓存。实测同一场景（240 任务 / 4 列 × 60）：p95 83ms → 16.7ms、掉帧（>32ms）28 → 1、最长帧 483ms → 50ms、长任务 24 段 → 1 段。docs/04 §3.3 补「拖拽性能口径」防回退。

### 修复：看板列滚动条越拖越短——虚拟高度容器被 flex 压缩（2026-10-30）

卡片区是 `flex flex-col` 的滚动容器，虚拟化高度容器（`height: getTotalSize()`）作为 flex 子项默认 `flex-shrink: 1`，被压回视口高度（533px）；绝对定位卡片溢出该容器，滚动高度退化为「已渲染行下缘」——每往下滚一屏 `scrollHeight` 就长一屏（60 条列实测 1016 → 3392px），滚动条滑块随之越拖越短。给高度容器补 `shrink-0` 后 `height` 与 `scrollHeight` 一致（4440px 恒定），滑块稳定在 ~12%。顺带把看板拖拽源改为**任何排序档都挂**：此前用 `!sortable` 一并禁用，非「拖拽顺序」档整块拖不动，与「跨列改归属任何档位都可用」的既定口径矛盾；列内落位仍只在 manual 档生效，其他档位落位时提示「列内顺序由当前排序档决定」。docs/04 §3.3 同步（含 flex 陷阱）。回归锚点：`tsc` 零错误、同列/跨列/滚动后拖拽与 due 档提示实测、看板多选批量 e2e 绿、`vitest` 769 绿。

### 优化：看板卡片版式收敛——去顶部优先级孤线 + 元信息单行对齐（2026-10-30）

卡片原来自上而下是「顶部 2px 通栏优先级色条 → 勾选 + 标题 → 标签行 → 日期行」：色条悬在标题上方只剩一道孤线（P0 浅灰尤其像误画的分隔线），标签行与日期行又挂在卡片左内边距上、比标题少缩进 26px，整卡看着是歪的；多选态还常驻一个 `opacity-0` 的隐形勾选圈，把勾选框与标题整体右推。现改为：①**撤掉顶部色条**，优先级统一由勾选框描边承载（与列表行 2026-10-29 口径一致），多选态勾选框让位给多选框时改由左缘竖条续上，同时删掉隐形勾选圈、卡片左侧不再留空槽；②标签/截止/提醒/进度**合并为元信息单行并对齐标题左缘**（逾期未完成染 `text-destructive`——旧版只有灰色 MM-dd，逾期在看板上没有任何信号）；③单卡高度约 98→68px，同屏能多看约三成卡片。回归锚点：`tsc` 零错误、看板多选批量 e2e 绿、亮/暗两套截图目检。

### 优化：加载动画双端统一「环 + 绕行点」（2026-10-29）

移动端 45 处裸 `CircularProgressIndicator`（外加节假日补写弹层里 1 处不定态 `LinearProgressIndicator`——拿不到总数时走转圈，有确切比例才画进度条）与桌面端 26 处 `Loader2 + animate-spin`、3 处「让图标自己转」（同步状态云图标 / 诊断刷新 / 同步卡状态刷新）、7 处三块弹跳 `EqualizerLoader`（启动等待、退出同步遮罩、懒加载兜底、统计、回顾中心、规划今天、创建按钮），全部收敛到一个原语：静止细环 + 环内一个匀速绕行的实心点（几何按边长比例推导——描边 8%、点心轨道 42%、点半径 34%、轨道透明度 0.28，一圈 1200ms 线性；只表达「在动」，不画进度弧）。移动端新建 `shared/widgets/shadcn/orbit_spinner.dart`（`OrbitSpinner`，默认色取 `themeAccent`，深底显式传色，周期走 `AppMotion.spinnerOrbit`；自带方形占位，调用方不再套 `SizedBox`）；桌面新建 `components/ui/spinner.tsx`（`Spinner`，`currentColor` 继承按钮文字色，尺寸沿用原 `size-*` 类，动画走新增的 `--animate-orbit-spin` token），`components/EqualizerLoader.tsx` 无引用后删除。语义进度（带 `value` 的进度条 / 同步 checked-total）与骨架屏、下拉刷新（平台 `RefreshIndicator`，与蓝本同口径）保留不动。回归锚点：移动 `flutter analyze` 干净 + 新增 `orbit_spinner_test` 10 绿 + 节假日页 18 绿；桌面 `tsc --noEmit` 零错误 + `vitest` 769 绿（含新增 `spinner.test.ts` 5 例）+ `pnpm build` 产物确认生成 `.animate-orbit-spin` 与 `@keyframes orbit-spin`。

### 优化：保存筛选器弹层重排 + 入口更名「保存为筛选器」（2026-10-29）

弹层从 448px 窄栏单列改为 672px 分组构建器：名称即标题（无边框大标题输入，与任务创建抽屉同款，不随条件区滚走），条件按「状态 / 截止时间 / 范围 / 时间范围 / 属性」分区，项目/标签胶囊与日期控件不再挤成多行；头部与底部动作条常驻、仅中段滚动（`max-h-[88vh]` + `flex-1 overflow-y-auto`），条件再多也不会把「保存」按钮顶出视口——与项目编辑弹窗同为底部固定动作条口径（此前 14 键长表单整窗滚动，「保存」落在视口外）。语义统一：桌面「···」菜单与移动端列表 ⋮ 面板的「存为视图」一并更名「保存为筛选器」，与弹窗标题「保存筛选器 / 编辑筛选器」、侧栏分组「筛选器」同一口径（e2e 选择器与移动端 `save_as_view_test` 同步）。回归锚点：`tsc` 零错误、桌面 `vitest` 764 绿、e2e 筛选器构建器与更多菜单用例绿、移动 `save_as_view_test` 4 绿。

### 新增：列表排序档「开始时间」（2026-10-29）

「↑↓ → 排序」菜单在「截止时间」与「优先级」之间补「开始时间」档，口径与截止时间同构：无 `start_date` 的行恒沉底、默认升序、方向档只翻主键；同值回落创建时间降序。全链路同步：桌面 `TaskSortKey`/`BASE_SORT_DIR`/`sortTasks`/`loadSortKey`、移动 `TaskSortKey`/`baseSortDir`/`sortTasks`/⋮ 排序面板/`buildPagedQuery`；键集分页 core 侧新增 `TaskSortKey::Start`（parse/order_by/游标，NULL 沉底谓词抽成 `null_last_cursor` 与 due/done_at 共用），增量迁移 `0002_task_start_sort_index.sql` 建 `idx_todo_tasks_keyset_start`（表达式索引承载 NULL 尾段）；桌面 `ipc-mock` 与移动 mock 桥同语义复刻（排序、游标、换档作废）。回归锚点：core 分页档位矩阵含 start 升/降序逐页遍历 38 绿、桌面 `vitest` 91 绿（新增 start 升降序用例）、移动定向 147 绿、e2e 排序菜单用例绿、`tsc` 零错误、`pnpm frb` 生成物仅注释同步。

### 变更：撤回主列表日期分节，改回平铺（2026-10-29）

主列表的「今天 / 以后 / 无日期 / 已完成」四档分类头与左侧快捷视图完全重复，撤掉；列表回到「逾期处置条 + 平铺任务」两段——逾期集仍置顶（33px 处置条：折叠箭头 + 计数 + 「顺延」下拉，折叠态仍存 `todo_section_collapsed`），其余任务按当前排序档平铺，已完成整段沉尾（不夹在待办中间）。逾期行在元信息首位补一枚 `已逾期` 红色胶囊徽标——分节撤掉后长列表里只剩「标题/元信息染红 + 相对时间」两处弱信号，行级需要自报身份；**拖拽顺序档（manual）不再抽段**：逾期置顶会让整段行不给拖拽把手，251 条逾期时首屏无一行可拖——该档改为完全不抽段、不沉尾（顺序即 position 序），逾期行同样可拖，处置条降级为只读总览 + 顺延（计数取壳层全局逾期集，不随滚动漂移）；`groupByDueSection` / `DUE_SECTION_META` / `DUE_SECTION_ORDER` 与对应单测、e2e「节头计数 + 折叠/展开」用例一并移除；`docs/04` 骨架与 `docs/07 #118` 已标注撤回。回归锚点：`tsc` 零错误、桌面 `vitest` 762 绿、Playwright 77 绿。

### 优化：列表分页页长 500 + 进度收进标题行（2026-10-29）

839 条的视图按 200 条/页要翻 5 次，滚动中反复出现整行「向下滚动加载更多 · 已加载 X 条 / 共 Y 条」的提示。三处一起改：①**单页 200→500**（回到 docs/13 §七 P1 方案给的 500–1000 首屏档；core `limit` 钳制上限 1000，桌面 `TASK_PAGE_WINDOW` 与移动 `kTaskPageWindow` 同值同改），翻页次数压到 1/2.5；②**触底预取余量 5 行→20 行**（`TASK_PREFETCH_ROWS`，列表与表格同口径），500 条页长下触底前约两屏就开始拉下一页，滚到底不再停在转圈；③**原独立条幅收进标题行**——未加载完时标题旁显示「已加载 X / Y」，加载中转「正在加载更多…」，滚动口径进 Tooltip，末页到账回落为纯计数（列表/表格/Logbook 同口径）。e2e 用例改 1200 条逾期数据锚定 500 → 1000 → 消失。回归锚点：`tsc` 零错误、桌面 `vitest` 全绿、Playwright **78 绿**、移动 `flutter analyze` 干净 + 分页定向用例 35 绿。

### 修复：列表触底「加载更多」只推进一页就卡死（2026-10-29）

分节化后主列表滚到已加载窗口末尾不再继续翻页，增量条幅长期停在「已加载 200 条 / 共 1177 条」。根因在面板层预取锁：`useRef` 锁的释放依赖 `useEffect` 观察到 `isFetchingNextPage` 由 true 回 false，而本地 SQLite 查询快到该中间态被 React 批处理合并、从不提交渲染，effect 再也不重跑——锁置 true 后永久不再放行，之后的每次触底都被静默吞掉（首屏那一页是唯一能通过的，因为锁的初值就是 false）。改为直接用 React Query 的 `hasNextPage` / `isFetchingNextPage` 实时快照做守卫（同一次触底的重复调用仍由视图层的行数水位挡住），并补 e2e 用例「1200 条逾期任务 → 滚到底 500 → 1000 → 末页进度消失」锚定连续翻页。回归锚点：`tsc --noEmit` 零错误、`vitest` 766 绿、新增用例与既有「节头计数 + 点击折叠/展开」用例双绿。

### 优化：行勾选框二合一 + 多选态优先级竖条（2026-10-29）

多选态不再多出一个勾选框：列表视图与表格视图的行首**原完成框就地变多选框**（选中蓝底白勾、未选中空心灰描边），退出多选（清空选中）即恢复完成语义；shift 点击仍做区间选择。**默认态视觉不变**——列表行优先级仍在完成框描边上（同一信息不上两处颜色）；只有进入多选、完成框变多选框后，优先级才移到行最左缘竖条（`absolute inset-y-1.5 left-0 w-1 rounded-full`，六档全显含 P0 浅灰）承接，表格视图竖条本就常显。表格视图的 hover 多选框随之移除（不再额外占位），多选入口改为右键菜单「多选」+ x 键（与列表/看板一致），多选态下点击行 = 切换勾选而非打开详情。

### 功能：同步取消（N33，协作式分片取消）——双端（2026-10-28）

大附件分片上传可持续数十秒，此前双端都只有「转环」没有「停下」的出口。本批按 ADR 0010 的建议做**协作式取消**（边界检查，不做在途请求强杀）：最坏再等一片（~5MiB）。

- **core**：新增 `sync::cancel::SyncCancelToken`（`AtomicBool`）；`CloudSyncError::Cancelled` + `category_tag()` 新增 `cancelled`（主动取消不是故障，不并入网络错误）；`SyncAdapter` 增加 `attach_cancel`/`is_cancelled` 两个默认方法，`BasePathAdapter` 在**每次**远端调用前检查，S3/WebDAV 的分片循环**逐片**检查——S3 命中即 `AbortMultipartUpload` 清理会话，WebDAV 不写 `head.json`（完成信号缺席 → 下轮 prepare 判定不可续传并整体清理），下载半截的目标文件删除。
- **引擎**：`SyncEngine::request_cancel()` 只在运行中置位（空闲返回 false 且**不置位**，否则下一轮一开跑就自杀），取消标记只在 `acquire_lock` **成功之后**复位；`sync_now`/`push_only`/`pull_then_push` 在阶段边界（备份后 / pull 后 / push 后 / 附件拉取后）各查一次；退避等待改为 200ms 分段探测（限流档最长 120s，睡满再查等于让用户干等）；**取消不落 Error 进度帧**（否则双端指示器被染成红色故障态）；历史记 `cancelled`（不算失败率），`last_synced_at` **不推进**（回收站守卫线只认完整轮次）。
- **双端**：Tauri `cloud_sync_cancel` 与 FRB `cloud_sync_cancel` 同名同参（桥门禁自动配对）；桌面设置页同步卡运行中把「同步」换成「取消」，取消中保持「取消中」直到命令 reject 回到 finally；移动端设置页「立即同步」与同步面板主按钮同样在运行中换「取消同步」。取消回包按 `[cancelled]` tag 特判为中性提示（「已取消同步」），历史行用灰点 / 「已取消」，不再显示错误文本。
- **回归锚点**：core `sync_cancel` 集成 **3 绿**（已取消入口零请求；S3 中段取消发起 Abort 且不 Complete 不落对象；WebDAV 中段取消不传后续分片不写 head.json——用假服务 `slow_first_put_ms` 把「首片在途」做成确定窗口，不靠睡眠竞速）、引擎取消语义 **6 绿**、`cargo test -p orbit-core --lib` **930 绿**、`sync_fault_matrix` **14 绿**；桌面 `tsc` 零错误、`vitest` **766 绿**；`flutter analyze` 零问题、`flutter test` **1100 绿**；桥门禁 `bridge-parity`（桌面 184 / 移动 198）与无界审计双绿。
- **已知非本批问题**：`calendar_screen_test`「长按日格」一例在 HEAD 上即红（与本批无关）。

### 功能：桌面列表多状态筛选 + 日期状态分节折叠（2026-10-28，docs/07 #118）

对齐 TickTick 主列表的「多状态筛选 + 分节收起」心智，截图口径的五档状态按本仓模型落成。

- **状态筛选改多选**：工具栏「状态」从单选 radio 换成 checkbox 多选（待办 / 进行中 / 已完成任意并集，空集 = 全部状态，「未完成」= 待办 + 进行中两选）。谓词全链下推：壳层 `statusFilters` 集合 → `ListFilter.status_in`（单档且非 done 仍走原 `status` 等值，其余交集合；派生状态口径与看板 status 列同源，`done` 档兼容 `done=1` 老数据）。「存为视图」仅在恰好单档且非「未完成」时固化 status 等值键，多档丢弃（对话框提示）。
- **列表分节 + 点击收起**：任务按「已逾期 / 今天 / 以后 / 无日期 / 已完成」五节分组，节头 33px（箭头 + 语义色 + 计数），**整行点击折叠/展开**，折叠态持久化 `todo_section_collapsed`；空节不渲染，逾期节不给拖拽把手；节头与任务行合成同一条虚拟流（节头也过虚拟窗），j-k 键盘导航只走可见任务序列。逾期判定 = 截止早于 now（与行内红字同源），完成态优先入「已完成」不进逾期节。（2026-10-29 撤回日期分节，仅保留逾期处置条，见本文件顶部变更条目）
- **回归锚点**：`tsc --noEmit` 零错误、桌面 `vitest` **764 绿**（`task-filters` / `saved-filter-builder` 新增多选与分节用例）、Playwright **77 绿**（新增「节头计数 + 点击折叠/展开」用例，状态子菜单断言同步改多选）、core `cargo test -p orbit-core task_predicate` **14 绿**（`status_in` 派生状态 + done 兼容）。

### 功能：移动端同步进度流接通 + 桌面同步历史类型筛选（2026-10-28，docs/07 #117）

两处都是「桌面已有、移动端或反向缺失」的双端不对称，且都在同步域——最需要可观测性的地方。

- **移动 · 同步进度流**：移动端引擎此前用 `NoopProgressSender`（模块注释自陈「sync-progress 尚无 StreamSink 消费方」），同步期间只有一个不动的转环。大附件同步（分片上传可跑数十秒）时用户无法判断是在推进还是卡住。落地：FRB 新增 `FrboProgressSender`（`SyncProgress` → 有界 broadcast 通道，容量 64）+ `subscribe_sync_progress(sink)`；`SyncStatusButton` 信息面板在「立即同步」期间显示进度条 + 阶段文案。**core 侧零改动**——`ProgressSender` trait 本就是为「Tauri Event / FRB StreamSink」两种壳抽象的，桌面 `TauriProgressSender` 已实现前半。**按 origin 过滤只认 manual**：后台自动同步的进度不该在用户点开的面板里闪。
- **桌面 · 同步历史类型筛选**：`SyncHistoryCard` 此前固定 `cloudSyncHistory("all", 50)`，排障时想「只看失败的那几次即时推送」只能自己在上百行里翻；移动端早有四档筛选。补齐 all / 完整同步 / 即时推送 / 启动同步四档，切档先置空列表再拉取（否则切档瞬间仍显示上一个 scope 的行，像「筛选没生效」），副标题随档改口、空态点名当前档位。零协议改动——`scope` 入参与 `ipc-mock` 的过滤本就支持四档。
- **设计要点（同步进度）**：①**有界是硬约束**——进度按模块/附件条数产生，一次大附件同步可达数百条，无界通道在 UI 来不及消费时会累积；超出容量丢最旧事件（订阅方收 `Lagged`），正是「最新值有意义」该有的语义。②通道独立于 `SyncRuntime` 槽位：`send` 在同步主流程中同步调用，sender 反向去锁 `SYNC_RUNTIME` 会在持锁同步期间自锁。③DTO 压平成 `SyncProgressDto`（phase 判别 + 其余字段可空）而非 enum 家族——core 是内部标签 enum，FRB 不能镜像变体；压平后与桌面 `SyncProgressEvent` 逐字段同形。④**不引入 `serde_json::Value`**：进度是高频流，动态 JSON 只会让 UI 线程多做一次解析。⑤文案直接用 core `display_text` 单点产出，Dart 侧不另拼一套（双端各拼一份必然漂移）。
- **回归锚点**：`flutter analyze` 零问题、`flutter test` **1100 绿**（新增 2 例：推 manual 进度 → 进度条 value=0.3 且文案为 core 产出的「正在上传任务...」；推 background 进度 → 面板不显示）；桌面 `tsc --noEmit` 零错误、`vitest` **764 绿**、`e2e` **74 绿**（新增 `sync-history-scope.spec.ts` 3 例）；桥门禁与无界审计双绿（有界通道标记被正确识别）。
- **已知非本批问题**：`calendar_screen_test`「长按日格」一例、smoke 两例（读屏 j 键播报 / 更多菜单视图切换）在 HEAD 上即红——已分别 stash 掉本批改动复跑确认。

### 功能：「桥已就绪但 UI 零入口」收口三件——移动云端存储补孤儿数据桶、移动同步排障、桌面日志入口（2026-10-28，docs/07 #114）

全仓普查后确认「账面功能缺口已清空」，剩余真实缺口集中在「core/命令就绪、壳层零入口」。本批按三处补齐，另清两处已被替代的前端包装。

- **移动 · 孤儿数据桶回收**（#96 尾款）：`cloud_sync_api::cloud_orphan_chunks_gc` 与 Tauri 命令早已就绪，但 `crates/orbit-flutter` 零 `orphan` 命中，移动端完全不可达。新增 FRB `cloud_orphan_chunks_gc` + DTO 镜像 `OrphanChunkGcResult` + Rust/Mock 两实现（mock 恒 0，与桌面 `ipc-mock` 同口径）；设置页「云端清理」卡改名「云端存储」，两行并列——附件清 `assets/`、数据桶清 `tables/`，判据分别是云端引用集与清单索引，卡片说明写清两者目录互不相交。**不做二次确认**：删的桶按定义不可达，core 侧另有 24h 窗口 + 服务端不回 mtime 一律跳过两道兜底，桌面入口同样一键执行。
- **移动 · 单向同步排障**：桌面 #107 已有「仅推送 / 先拉后推」两钮，移动端只有同步历史里的类型文案而无触发入口。新增「同步排障」卡，两钮走既有 `cloudSyncPushOnly` / `cloudSyncPullThenPush`（零新协议）；文案写明只用于判断卡在哪一侧、连续点会让对端改动晚一轮可见——与桌面把它放在诊断分区而非同步主路径同口径。
- **桌面 · 日志文件入口**（`docs/02 §九` 的 M6+ 项）：插件自 2026-09-13 就把日志落到 `{app_log_dir}/app_log.log`，但用户侧无任何入口。新增只读命令 `log_overview`（目录绝对路径 + 文件清单名字/大小/mtime，按修改时间倒序上限 20 条，**不读日志内容**——日志可达数十 MB，整份读进前端只会让设置页变卡）+ 诊断页「日志文件」卡（打开目录 / 打开最新日志 / 逐文件可点），打开走既有 `plugin-shell` open 通道，零新插件零新权限。路径口径与 `lib.rs::log_dir_writable` 逐字一致（含用发布标识、不跟随 `data_dir_override.json`）——两处一旦分叉就会出现「显示 A、写 B」；目录不可读时如实回报 `readable:false` + 原因，不用空清单冒充「没有日志」。
- **清理**：删除 `tauri.ts` 两处已被替代的前端包装——`csvImportExecute`（旧阻塞入口，保留等于留一条回退到「大文件静默卡住」的路）与 `attachmentsGc`（附件回收现由 `db_maintenance` 三件套统一承载，单独调用会让账本/关联/缓存上限三步错拍）。其余 16 个零引用包装**有意保留**（`docs/10 §A-5` 已登记的桌面命令平价遗留，且部分被 `ipc-contract` 的 `MOCK_ALLOWLIST` 按命令名分类）。
- **回归锚点**：`flutter analyze` 零问题、`flutter test` 1098 绿（新增 4 例：仅推送/先拉后推的成功 toast 各报对应模块数、孤儿附件扫描空态、孤儿数据桶回收空态）；桌面 `tsc --noEmit` 零错误、`vitest` 753 绿（`ipc-contract` 新增 ⑤ 锁 `LogOverview` 字段与「按 mtime 倒序」这条 UI 契约）、`e2e` 73 绿；壳 `cargo check` 通过，新增文件 clippy 零告警。
- **已知非本批问题**：`calendar_screen_test`「长按日格」一例在 HEAD 上即红（已 stash 复跑确认）；壳 clippy 仍有 21 处 `doc_lazy_continuation`（`db_cmd` / `notification_scheduler` / `saved_filter_cmd` / `template_cmd` / `sync_scheduler` / `aumid_registry`），同样在 HEAD 上即存在。

### 文档：勘误四处——修 #90 重复行、重写一页结论、撤回倒数日待评估、更新强调色口径（2026-10-28，docs/07 #115）

- **`docs/07` #90 行尾粘连了一整段 #89 正文**（2072 字符），表格结构损坏、按行检索会重复命中；截断回状态列为止。
- **`docs/07 §六「一页结论」重写**：原文「最大的三个洞 = 捕捉效率 / 规模化渲染 / 工程护栏」是 2026-08-25 v0.1.0 快照，三项均已收口（#7/#32 NLP、#5/#105 虚拟化与键集分页、#6 CI + #19 e2e），「P0 六项一个迭代做完」的判断前提不复存在。新结论：账面已无功能缺口，剩余为同步域两个产品概念（N33 同步取消 / N15 设备注销）、桥已就绪但 UI 零入口的三处、以及真机/规模化验收欠账；性价比判断从「补功能」反转为「接线 + 补验收线」。
- **`docs/10` C-2 倒数日**仍写「待评估（低优先）」，与 `docs/07 #76` 的 ⛔ 撤回冲突（生活记录域；蓝本 wait-home 本就有更完整的 `important_events`）。改为已撤回并给出判据与出处。
- **`docs/05 §2.1` 强调色**仍写「自定义入口记 M6+」，实际 #112（2026-10-27）已落地外观页 10 色 + 自定义 HEX。更新为现状。
- **`docs/07 #81` 表述修正**：原记「移动端对称项待补」，核实 `sub_list_screen.dart` 早有完整实现（`_postponeOverdue` 18:00 归一、已过则越到明天、区块头入口、manual 档横幅卡、多选态不挂、反向补丁入撤销栈），改为已闭环并新增 #116 记录该核实结论。

### 构建：Android 发布签名固定化——禁止 debug 兜底，支持跨版本覆盖安装（2026-10-28）

- **Gradle 硬失败**：`apps/mobile-flutter/android/app/build.gradle.kts` 在 release 任务缺 `key.properties` 时抛 `GradleException`，不再回落 debug keystore。随机 debug 签名会让不同机器/不同 CI 运行产出不同签名的 APK，覆盖安装报 `INSTALL_FAILED_UPDATE_INCOMPATIBLE`；debug 构建不受影响。
- **CI 注入**：`release.yml` 的 audit job 校验 `ANDROID_KEYSTORE_BASE64` / `ANDROID_KEYSTORE_PASSWORD` / `ANDROID_KEY_ALIAS` / `ANDROID_KEY_PASSWORD` 四项 Secrets；android job 构建前还原 `android/app/ci-release.keystore` 并写 `key.properties`（`storeFile=app/ci-release.keystore`）。
- **生成工具**：新增 `pnpm keystore:android`（`scripts/generate-android-keystore.mjs`）与 `apps/mobile-flutter/android/key.properties.sample`；脚本在 `~/.orbit/orbit-release.keystore` 生成 RSA-2048 keystore、写 `key.properties`，并打印四个 Secrets 与 base64 命令。keystore 与密码必须离线备份——丢失后存量用户只能卸载重装。
- **文档**：ADR 0004 证书 TODO、`docs/08 §3.6/§6`、README 安装与更新口径同步。

### 功能：双端未完成缺口收口——筛选器下推 / 桌面零入口 / 移动存储与平板适配 / 检查更新（2026-10-27，docs/07 #107–#113）

审查口径：`docs/07` 的 #1–#106 与 `docs/12` 的 G1–G16 已全部收口，真实缺口集中在「桥已就绪但 UI 零入口」「双端不对称」「注释明写留后续」「分页条件未下推」四处；本批按三类逐项补齐。

- **共用 · 保存筛选器条件下推（#107，P0）**：桌面 `buildPagedFilter` 新增 `savedConditions`，选中保存筛选器不再回退万行全量；`mergeSavedFilterConditions` 纯函数按 14 键 AND 合并（区间取交、`done_from` 与未完成冲突→恒假集合、损坏 JSON 忽略），主列表与逾期段同口径（逾期段 `due_to` 取 min 防条件上界被放宽）。移动端补齐 `priority_min` 合并与「标签空交集→恒假」两处谓词丢失。
- **桌面 · 零入口接线（#108）**：保存筛选器可编辑（`saved_filter_update`）；同步恢复页「导入密钥包」（结构校验 + 已有本机密钥时二次确认 force）；设置页冲突数量角标；回收站「清理过期」；诊断页运行环境卡（云母 build/透明效果/DWM before→after/设备 ID）与「仅推送 / 先拉后推」排障入口。
- **桌面 · 零入口接线（#109）**：详情单字段编辑进 Ctrl+Z（8 字段白名单，文本类仅在 blur/Ctrl+Enter 入栈）；表格表头按标题/截止/优先级排序；看板列满「在列表中查看」出口；未缓存附件「立即同步」；桌面「有描述」投影（命令 + hook + 日历行图标）。
- **桌面 · 窄窗（#110）**：900–1023px 下表格 `min-w-[860px]` + 横向滚动（表头与数据行同容器），设置页导航/内边距收窄；日历窄窗本就上下堆叠、回顾中心本就单列，未改动。
- **移动 · 存储工具（#111）**：设置 → 存储清理（未使用附件清单 + 多选删除，确认抽屉列数量与体积）；详情附件「另存到指定目录」（core `export_task_attachment` 新增 FRB 包装，按块流式复制）；设置页回收站「立即清理过期」（如实提示因未同步被保留的条数）。
- **移动 · 强调色（#112）**：`OrbitAccents.themeAccent` 改为可配置静态（默认仍 `#4E8CFF`），外观页新增「强调色」行（10 色预设与桌面同源 + 自定义 `#RRGGBB`），启动首帧前恢复偏好；`todoAccent` 与优先级/状态色不跟随。
- **移动 · 平板/横屏与检查更新（#113）**：解除竖屏锁定，新增 `OrbitBreakpoints`（compact<600 / medium / expanded≥840）；expanded 下非清单页常驻 320dp 侧栏、详情限宽 760、子列表 720、抽屉 640、月历日格封顶 520（360dp 竖屏零变化）；补充无障碍字号锚点（360dp + `textScale` 2.0）后暴露并修复月历日格溢出：月历子树字号封顶 1.3（定宽定高网格，页面其余文本仍按系统档）、日号恒单行；宽屏**不做日历双栏**（整页单滚动 + 点圆点改期定位共用同一 Scrollable，拆栏会切断手势与定位）；关于页「检查更新」走 core `update_api`（仅点击时请求一次 GitHub Releases 清单，不轮询/不下载/不安装，失败降级发布页），版本比较纯函数 `isNewerVersion`；删除关于页过时的「Unreleased」日志条目。
- **评审修复（同批）**：①**宽屏重复侧栏**——壳层改为按「非清单模块」嵌常驻侧栏（清单页根页本身就是侧栏整页），常驻形态不再注册全局快捷方式处理器（`ShortcutReceiver` 单槽，双实例会在 dispose 时清空导致快捷方式静默失效）；②**保存筛选器语义同源**——本地回退通道（标题排序档）也把条件与当前项目/未分组/工具栏状态/优先级/hideDone 取交集，与分页通道一致，切排序不再改变列表内容；③**空 `project_ids`** 两端统一为恒空结果（与本地 `includes` 同口径，脏数据不再出现「列表空、表格全」）；④月历字号封顶只作用于网格（自绘页头仍按系统档），日号恒单行。
- **回归锚点**：core `cargo check --workspace --all-targets` 通过、`cargo clippy --workspace --all-targets -D warnings` 零告警、lib **914 绿**；桌面 `tsc --noEmit` 零错误、vitest **753 绿**、e2e **73 绿**；移动 `flutter analyze` 零问题、`flutter test` **1095 绿**（新增分页下推 9 + 6 例、断点 3 例、版本比较 3 例、大字号码点 1 例、宽屏侧栏 1 例）。
- **SKIP（本机无设备/环境，未实测，不伪造数值）**：50k 真机 UI 验收线（首屏/滚动 p95/heap/DOM）、移动端真机内存基线（`perf-metrics/mobile-baselines.json` 仍为空）、Linux runner RSS 阈值。

### 维护：代码收尾四件套——桌面启动轻维护 / 附件事务化 / 移动端附件路径入参 / 审计翻正（2026-10-27，docs/07 #106）

- **桌面启动轻维护**：新增 `spawn_idle_maintenance`（`db_maintenance_cmd`），启动 15s 后跑 core 的 `db_maintenance_routine`——WAL checkpoint → 附件 GC → 附件缓存上限 → 日志 TTL → 统计仅在缺失时。与移动端 `boot_gate` 同一函数、同一顺序；`VACUUM` 仍只走手动「立即维护」。补掉此前如实记账的「桌面不点维护就只涨不清」缺口（`CHANGELOG` 2026-10-25 条目）。
- **附件写入收进单事务**：`attachment_repo::upsert_in_tx` + `finish_add_attachment` 把账本 upsert 与任务关联 INSERT 放进同一事务，提交后才 emit / 清缓存 / 记历史。启动期附件 GC 判「无引用」只看 `todo_task_attachments`，原两个独立写事务之间窗口会把刚上传的文件当孤儿删掉。新增 `add_attachment_rolls_back_ledger_when_link_rejected`（上限拒绝 → 账本行随事务回滚、既有挂载不受影响）。
- **移动端附件改路径入参**（docs/07 #94 遗留）：FRB 新增 `task_attachment_add_path`、`OrbitBridge.taskAttachmentAddPath` 与 Rust/Mock 两实现；详情页文件来源传 file_picker 路径（core 按 256KiB 块流式读盘），不再 `readAsBytes` 整份过桥；拍照等内存内字节来源仍走字节版。契约用例补两条断言（磁盘字节数 = 挂载大小、源文件缺失抛错）。
- **`sql-fetch-all` 审计复核收口**：19 个文件 / 58 处逐个人工判定（按 task_id 等键查询、结果集 = 桶数/项目数/列数等天然小集、导出·GC·同步索引这类函数内临时集合），结论随源码 `bounded-by-data` / `bounded-by-lifecycle` 标记落地；提示级清零后规则由 `blocking:false` 翻正为拦停，`audit-unbounded --gate` 0 处 0 组。
- **a11y 地标层**：侧栏两态改 `<nav aria-label="侧栏导航">`，任务面板 / 回顾中心 / 回收站 / Logbook 补 `role="region"` + 区域标签；全量 `role` 语义化（`list`/`grid` 等）仍属持续项。
- **回归锚点**：core lib 914 绿、桌面 vitest 743 绿、flutter 1081 绿、`flutter analyze` 零问题。

### 修复：统计热力图年份切换时尺寸跳动 + 年份栏被裁（2026-10-27）

- **现象**：切到 2023 年时格阵整体缩小一点（格宽少 1px、格阵矮一截），下方分布卡跟着上下跳；年份按钮到第 4 个「2023」时被卡片下沿裁掉一半（滚动条按既定口径隐藏，看不出可滚）；窄窗口下格阵横滚还会把整列年份推出可视区。
- **根因**：① `layoutHeatmap` 的总列数用循环游标回报，末日恰为周日时会先 `++col` 再退出，多算一列——2023 全年报 54 列、2024 报 53 列，`floor` 后格宽差 1px、格阵高度差 7px；② 年份列原先 `maxHeight` = 月份标签 + 格阵高度，4 个按钮即溢出；③ 年份列与格阵同处一个横向滚动容器。
- **修法**：① 总列数改取末日实际所在列（回归用例锁定 2023=53、2012=54）；② 排版统一按 54 槽（闰年且 1/1 为周日的最坏情况）计算格宽与格阵宽高，所有年份几何完全一致，切年份不再引起页面回流；③ 年份列移出横向滚动容器并去掉限高，按钮压到 24px，4–5 个年份完整显示；④ 动态格宽改按滚动容器宽度计算。

### 功能：开发环境一键生成测试数据（2026-10-27）

- **入口**：设置 → 测试数据（仅 `pnpm tauri dev` 的 DEV 构建列出；分区内再自检一次，release 构建下不渲染）。三档规模（300 / 1,200 / 5,000 条任务）一键写入项目树、标签、任务、子任务、提醒、评论、标签关联与任务关联，并可一键清除。
- **两步确认**：生成与清除都走「说明范围 → 再次确认」两屏，每屏 3 秒冷静期（第二屏 `key` 强制重挂，冷静期从满格重计而不是继承已走完的倒计时）；第二屏标题固定「再次确认…」并复述后果，两屏都标明当前规模与「仅操作 `dev-seed-` 前缀行、手工数据不在范围内」。
- **core**：新增 `api/dev_seed_api.rs` —— 单事务批量 INSERT（不逐行走 `create_todo_*`，几千行一次提交后按表补发一条 db-change），重复生成先按 uuid 前缀 `dev-seed-` 物理清除上一批，标题统一 `【示例】` 前缀，手工数据不受影响。日期按本地时区日界铺开，覆盖已完成 / 逾期 / 今天到期 / 未来 30 天 / 无日期 / 回收站六档；**完成时间按「近密远疏」铺满近 3 年**（前 10 天每天一条保证连续天数与近 7 天卡片有数，其后 18% 落两周内、14% 落 30 天内、23% 落半年内，其余铺到 3 年前），热力图可切年份看往年，且 `created ≤ done ≤ updated` 保持自洽；约八成任务带开始日期（有截止的提前 1–4 天开工，每 13 条留一条「只有截止」；无截止的半数只有开始、半数完全未排期），完成行的截止日期跟随完成时间，不再出现「两年前完成、截止在下个月」；软删行先按活行插入再 UPDATE 成墓碑，避免混进 FTS 搜索结果；提交后置脏拼音索引，首查自动对账。
- **桌面壳**：新增 `commands/dev_cmd.rs` 薄转发，命令在 release 构建里直接返回不可用（`cfg!(debug_assertions)` 常量折叠）；前端 `lib/tauri.ts` 补 `devSeedDemoData` / `devSeedClear` 与 DTO 镜像，`ipc-contract` allowlist 登记「开发专用、冒烟不走」。
- **移动端**：FRB 桥新增 `api/dev_seed.rs`（`dev_seed_demo_data` / `dev_seed_clear`，release 下返回「不可用」），设置 → 测试数据入口按 `kDebugMode` 隐藏、页面内再自检一次；mock 桥按 core 的比例与 uuid 前缀在内存库铺样本；生成/清除与桌面同文案的两步确认（第 1 步说明范围 → 第 2 步「再次确认」，第二步取消不落库），每步确认钮带 3 秒冷静期（`showConfirmBottomSheet` 新增 `holdSeconds`，倒计时期间禁用并显示「请阅读后果（Ns）」，与桌面 `DangerousConfirmDialog` 同口径），写后由 db-change 失效链自动刷新列表与统计。
- **回归锚点**：`cargo test -p orbit-core --lib dev_seed_api` 5 例（各实体齐全 + 重复生成不叠数据、前缀齐全、读通道分布覆盖 + 软删行不进 FTS + 完成时间跨年与时间线自洽、完成时间分布的段内占比、清理只删示例行）；`test-data-confirm.test.ts` 2 例锁定「两个动作都是两步、第二步标题带『再次确认』且确认钮文案不同」；移动端 `test/test_data_page_test.dart` 2 例（mock 生成/清除按 uuid 前缀收敛且不动手工数据、页面确认后结果卡回显）。

### 功能：日历视图支持按开始/截止日期排布（2026-10-26）

- **日期口径切换**：日历工具栏新增「开始 / 截止」分段（与月/周/时间/年/议程同款分段，补 `aria-pressed` 选中态），格子圆点、右栏按日分组、议程列表统一按当前口径分桶并持久化到 `todo_calendar_date_field`（缺省 = 截止，存量行为不变）。口径缺失的任务不回落另一字段——两种日期语义混排会让用户判断不出拖拽改的是哪个字段。
- **范围取数**：按开始日期时改用 `start_from`/`start_to` 圈定可见窗口（并清掉快捷视图注入的 `due_to`），避免「今天开始、明天截止」的排期任务被截止区间挡掉；mock 桥补同名谓词。
- **拖拽与新增**：按开始日期看时拖拽改写 `start_date`（保留原时刻，零点不升级 18:00），右键日格新增预填开始日期；行尾时刻跟随口径，逾期红保持截止语义（按开始日期时不染红）。
- **空态文案**随口径切换（「没有带开始日期的任务」等），e2e 新增 `calendar-date-field.spec.ts` 覆盖默认口径、切换、补数据回流与切回截止。

### 性能：50k 规模档键集分页与列表窗口化（docs/07 #105，2026-10-26）

- **core 读通道**：新增 `list_todo_tasks_page`（键集游标 `ListCursor` = 排序键值 + 主键，`has_more` 靠多取一条判定，不逐页 `COUNT`）与 `todo_task_overview`（总数 + 按项目未完成计数，替代壳层万行数组内存分组）。`ListFilter` 新增 `sort_key`/`sort_dir`（manual/due/priority/created 四档下推）、`ungrouped`/`priority_eq`/`exclude_due_before` 三个谓词。
- **`title` 档显式拒绝分页**：前端按 `localeCompare("zh-Hans-CN")` 排中文拼音序，SQLite 的 BINARY collation 复刻不了（多音字/声调都会分叉）；强行下推会让翻页边界与视觉顺序不一致——该档继续走全量单页通道，core 侧返回可读错误而不是静默乱序。
- **索引**：新增 `0011_task_keyset_indexes.sql` —— priority/created/due 三档的 `(is_deleted, 排序键, id)` 索引（due 档用表达式索引把「无截止沉底」纳入排序），manual 档复用既有 `idx_todo_tasks_position`。
- **桥接双端同签名**：Tauri `todo_tasks_page`/`todo_task_overview`、FRB 同名函数与镜像 DTO、桌面 `ipc-mock` 同语义实现（含游标谓词与四档排序）。
- **桌面窗口化**：列表与表格改 `useInfiniteQuery`，200 条/页，虚拟列表在末尾 5 行内预取；逾期置顶段独立查询后按 id 去重（时间戳不进 queryKey——否则每分钟重拉首屏、滚动位置回跳）；条幅从「任务数超过单次加载上限」改为「已加载 X / 共 Y」；壳层全量通道按视图启停（列表视图不再拉 10k），周回顾/分诊打开时各自取全集；分页窗口下禁用容器尾部拖拽落位（跨窗口落点不可知）。
- **修复**：`query-patch`/`hideFromQueries` 原假设缓存是行数组——分页缓存是 `{pages:[{items,next_cursor}]}`，原实现会在 `old.some` 抛 `page.map is not a function`，且异常发生在 `todoTaskComplete` 之前，表现为「点勾选没反应、删除不提交」。现同时支持「页 = 行数组」与「页 = `{items}`」两种形态。
- **回归锚点**：`keyset_paging_tests`（四档 × 多页长逐页遍历必须等于单页全量、换档作废、总览口径）、`buildPagedFilter` 单测、`ipc-contract` 分页保真用例、`query-patch` 分页形态用例；桌面 vitest **730 绿**、e2e **73 绿**。
- **看板/四象限/日历/Logbook 接入窗口通道**：新增 `list_todo_tasks_board`（先 `GROUP BY` 拿每组总数，再逐组 `LIMIT 60` 取前 N 条；组键与前端 `kanbanColumnKey` 逐字一致）；看板列头报真实总数、列内注明「还有 N 条」；四象限的「已完成」筛选与 `groupEisenhower` 同口径（追加 `done = 0`，显式筛已完成时为空）；日历按月窗口 `due_from`/`due_to` 取数（月/周/议程/时间轴取前后各一月，年视图整年），范围查询首屏计入加载态；Logbook 新增 `done_at` 排序档 + `0012_task_done_at_index.sql` 表达式索引（`done_at` 为空的历史行沉底），滚到底部续拉。标签看板保留全量——列定义随任务标签动态变化，窗口内的标签会让空列消失。
- **移动端窗口化（同日补做）**：Dart `ListFilter` 补全 core 全量谓词，并新增 `start_from`/`start_to`（日历时间轴按块起点取数，NULL 不命中；桌面「按开始日期」日历复用同一谓词）。`buildPagedQuery` 纯函数承载「视图态 → ListFilter」下推矩阵（标签筛选与保存筛选器条件同样下推 `label_ids`/`has_reminder`/`has_attachment`/`has_open_subtask`/`created_from`/`done_from` 六谓词，与当前列表范围取交集；唯一回退项只剩标题排序的拼音序与标签看板列定义）；`TaskWindowNotifier`（family + autoDispose）持键集游标与续拉守卫，滚动距底 400px 预取；逾期置顶段独立查询后按 id 去重；列表完成行改独立 `done_at` 通道（前 20 条 + SQL 总数），主窗口只装未完成行；看板/矩阵走 `todo_tasks_board`，日历按可见范围（due ∪ start 两路并集）取数，Logbook 按 `done_at` 续拉。
- **移动端全量通道收敛**：侧栏/底栏角标、角标刷新与提醒快照改读 `todo_task_overview` 聚合或按需全量；移除 `listenManual(todoTasksProvider)`（它会让万行全量常驻）；周回顾打开时按需取全集；多选改选中即记对象快照（滚出窗口仍可批量撤销）、拖拽限定已加载窗口且 `has_more` 时禁止落位尾部、入场动画已知集只增、今日条改有界两路查询；看板/矩阵首帧渲染常显面板，不再闪整屏骨架。
- **回归锚点**：mock 桥分页/看板契约 8 例（done/项目集合/start 区间/`exclude_due_before`/游标续拉/看板组键与每列限额）+ 下推矩阵 22 例；flutter 全量 **1075 绿**、analyze 零问题。
- **修复**：移动端多选「已选 N 项」与批量动作实际落地数不一致——`_toggleSelect` 在拿不到行快照（窗口重建后 `_visibleById` 无该 id）时仍把 id 塞进选中集合，而 `_runBatch` 只处理有快照的行，导致选 3 条只写 2 条（2026-10-27 真机 3000 行库实测复现，批量设优先级 3 选 2 落地 + Toast「已调整 2 个任务」）；改为拿不到快照即不入集合，保证两个集合恒等；重装后同场景复验「已选 3 项 → 3 条 UPDATE」，Toast 文案同步为「已调整 3 个任务」。
- **新增**：`crates/orbit-core/examples/seed_demo_db.rs` 种子库生成器（明文、全类型关联、分布可调），配 `--rows` 一条命令产出真机/性能验收库；替换流程写在文件头（含原库备份回滚），本批真机验收用的 3000 行库即由此生成。
- **修复**：桌面 mock 的 `todo_tasks_page`/`todo_tasks_board` 漏了 keyword 谓词（core `build_task_where` 一直有），全量 e2e 表现为「搜索后不匹配的行仍在列表里」（单跑该用例因前序状态不同会假绿）；补 `filterByKeyword` 叠加并加契约用例 ④-4（标题命中/描述命中/看板组总数三断言）；e2e 复跑 **73 绿**。
- **未做（如实记账）**：50k 真机验收线（首屏 <1.5s、滚动 p95 <20ms、heap ≤120MB、DOM ≤1200、筛选 <300ms）未实测——目前只有搜索 p95 与单测/冒烟证据，按本仓口径「未实测不下结论」。

### 性能：维护改全量 ANALYZE，`PRAGMA optimize` 退场（docs/13 §七 P5，2026-10-25）

- **评估**（新增探针 `crates/orbit-core/examples/pragma_eval.rs`，50k 行、每口径 30 采样；同库同池，逐连接抓 `EXPLAIN QUERY PLAN` + `sqlite_stat1` 摘要 + `INDEXED BY` 强制计划比价）：
  - **统计有明确收益**：首屏列表 10～12ms → **0ms**（计划从 `idx_todo_tasks_trash` + 临时 B 树排序，变为 `idx_todo_tasks_updated_at` 有序扫 + `LIMIT 50` 提前终止）；按项目 9→0ms、未完成 10→0ms。
  - **不是缓存的功劳**：先把表与两个候选索引整扫一遍（15ms）再量，无统计仍是 10～11ms——排除了「ANALYZE 顺带预热页缓存」这一误判（首版探针差点据此得出反向结论）。
  - **必须全量，不能采样**：`analysis_limit=400` 把等值前缀的平均行数夹在采样规模上（`is_deleted=0` 写成 `50000 401`，真值 `50000 25000`，低估 60 倍），重开池后仍是排序计划 9/15ms——**等于没建**。全量 ANALYZE 50k 行 47～88ms，`stat1` 只多 25 行，VACUUM 后库反而更小。
  - **`PRAGMA optimize` 恒为空转**：从未分析过的库 0ms 且 `stat1` 0→0（默认掩码 `0xfffe` 不含 `0x1`）；10 倍膨胀导入（5k→50k、同一连接）后 3ms、`stat1` 摘要一字未变；新鲜态 0～1ms 幂等。
  - **导入后不需要 ANALYZE**：10 倍膨胀的陈旧统计下计划与时延都不变（0/0ms）——缩放的是绝对行数，选择率比例没变。
  - **生效范围是连接**：`ANALYZE` 后不重开池时 3 条连接只有 1 条换新计划，再 `VACUUM` 也只到 2 条（`VACUUM` 不刷新语句缓存）；要全量生效需重建连接池。
- **改动**：`db_maintenance_api` 的 `PRAGMA optimize` 换成全量 `ANALYZE`（新 `analyze_plan_stats`，注释带上述口径与「为什么不采样」），顺序仍在 `VACUUM` 之前（`VACUUM` 原样保留 `sqlite_stat1`，已单独实测）。
- **回归锚点**：`maintenance_builds_plan_stats` —— 维护跑完 `sqlite_stat1` 必须真实存在且覆盖 `idx_todo_tasks_updated_at`；旧实现（`PRAGMA optimize`）在从未分析过的库上跑完是**空的**，这条用例会翻红。lib **893 绿**（892 + 1）。
- **空闲引导（桌面已接线）**：`setup` 期 `db_maintenance_cmd::spawn_idle_plan_stats` —— 启动后 15s 在后台运行时调 core 的 `maybe_analyze_plan_stats`，只在「从未建过统计 + `todo_tasks` ≥ 5k 行」时真跑一次，跑过之后每次启动零成本空转；不压启动预算（全量 ANALYZE 50k 47～88ms、1M 行外推 1～2s，与 P1「首屏可交互 < 1.5s」互斥），失败只记日志。
- **启动路径不再 VACUUM（移动端已改）**：新增 `db_maintenance_routine`（WAL checkpoint → 附件 GC → 缓存上限 → 日志 TTL → 统计仅在缺失时），移动端 `boot_gate` 改调它。实测（`scenarioD_maintenanceCost`，50k / 21MB，两跑）：稳态整套维护 **435～499ms，其中 VACUUM 332～429ms 占 76%～86%，而空闲页为 0**——重写 20MB 换回 0 字节；只有「当次 TTL 删掉 2 万行日志」那一次才有 416 页 / 1.7MB 可收。改后这条路稳态 **5ms**，首次多一次 62～79ms 的 ANALYZE。手动「立即维护」保持无条件 VACUUM（`freelist_count` 看不见「页内半空」的内部碎片，只有整库重写能收）。
- **顺带否证一个想当然的理由**（`scenarioE_bootContention`）：维护与首屏列表并发跑，列表 p50 **0ms** / p95 0～1ms / max 1～2ms，与无维护基线一致（WAL 读者不被写者挡）。故这条改动的收益是**省 IO 与电量**（移动端每次冷启动一次整库重写 + flash 磨损），不是「VACUUM 卡首屏」。
- 桌面仍只做统计引导、不顺手加 GC/TTL：`gc_local_attachments` 判「无引用」= 无存活 `todo_task_attachments` 行，若账本行与关联行不同事务写入，空闲 GC 会撞进窗口误删；移动端该风险是既有的，桌面不新引入。桌面「不点维护就只涨不清」的日志缺口留待确认写入事务性后单独接。
- 连接池 3 与 `cache_size` 8MB 口径未动（实测差异全部来自计划选择与连接级语句缓存，与池大小无关）。

### 修复：拼音对账移出查询路径（docs/07 #104，2026-10-25）

- **问题**：`search_all` 在纯字母查询时每次调用都先跑 `search_pinyin::reconcile`——3 条 `DELETE ... NOT IN` + 3 条 `LEFT JOIN title 比对`，合计 6 次全表扫描，等于**在只读查询路径上挂写事务**。50k 行下单次对账 ≈316ms，把拼音通道 p95 拖到 374ms、四口径合计 p95 337ms，**未达 P1 的「50k 搜索 p95 < 150ms」验收线**；而检索本身只要 11ms。
- **修法（脏标记 / 事件驱动对账）**：新增 `0010_search_pinyin_state` 单行哨兵表（`dirty`/`gen`/`reconciled_at`，不同步不进备份，缺行等价「需对账」）。`search_all` 拼音分支改为 `ensure_fresh`——只读哨兵行 O(1) 判定，脏了才对账一次；对账结束按 `gen` 乐观锁清零，对账期间并发的置脏不会被误清。
- **置脏点（直写路径穷举，5 处）**：云同步 `pull_all`（`changed_tables` 命中三表）、全量备份恢复 v1/v2（无条件——DELETE + 裸 INSERT 后索引必失配）、批量导入 `bulk_import_records_from_values`、冲突副本 `restore_conflict`。
- **顺带补齐三处裸 INSERT 的索引缺口**（原先靠「每查必对账」掩盖，只置脏会变成长期漏命中）：子任务转出 `promote_todo_subtask`、重复任务下次实例、复制任务 `duplicate_todo_task` 提交后精确 `sync_row`。
- **复测（同口径 50k，每口径 30 采样，两跑）**：拼音首字母 316/374ms → **15/22ms 与 13/23ms（降 17 倍）**，四口径合计 p95 337ms → **77ms 与 72ms（达标）**；10k 档 p50 2 / p95 8ms（修前 6/14）、拼音首查 129ms，门禁三阈值 8/16/500ms 全绿。宽词/短词的小幅波动属跑间抖动（该路径未改）。
- 契约用例 3 例：直写未置脏→查不到、置脏→下一查补齐且清零；`gen` 单调 + 清零乐观锁 + 干净态幂等；两条裸 INSERT 路径提交即入索引。
- **新增直写路径的硬约定**：凡直接写 `todo_tasks`/`todo_projects`/`todo_comments` 的 `title`/`content` 且不经 generic_repo 钩子，提交后必须 `mark_dirty`（或 `sync_row` 补那一行）。
- **纪律的强制层**：新增集成测试 `tests/search_index_guard.rs` 扫描 `src/**/*.rs` 生产代码（剔除 `#[cfg(test)]`、注释不参与，字符串照常扫），把三表裸写按「文件 × 动词 × 表」计数，与人工审过的台账（13 组 / 21 处，逐组写明「已补索引」或「不碰检索列」）比对；新增一处裸写即失败并打印实际语句。已实测会翻红（临时塞一条 `UPDATE todo_tasks SET title = ?` 报「台账 1 处，实际 2 处」）。顺带把 `generic_repo` 软删里内联的三表 `matches!` 收敛为 `search_pinyin::is_indexed_table`，索引面向表清单只剩一处定义。

### 性能：搜索延迟基线 + 拼音对账批量化（docs/13 §七 P3，2026-10-24）

- 操作级探针新增 `global-search` 场景（10k 任务库）：中文 FTS 唯一 / 宽词、两字短词 LIKE 兜底、拼音首字母四口径各 30 次采样，报 p50/p95 与拼音首查耗时；`operation-baselines.json` 增 `overallP50Ms=8` / `overallP95Ms=16` / `pinyinFirstMs=500` 三项阈值（含 15% 缓冲，防对账路径被改回逐行）。
- 10k 实测：四口径合计 p50 6ms / p95 14ms（FTS 唯一 2/2、宽词 7/8、LIKE 短词 2/3、拼音 11/15），内存四指标照常登记（堆 +0MB）。
- 修复存量库首次拼音检索卡顿：`search_pinyin::reconcile` 逐行走 `sync_row` 的自动事务，per-row fsync 让 10k 行首次回填耗时 7.8s；改单事务批量写（WAL 一次提交）后 **133ms**。
- FTS `optimize`/`merge` 时机评估（`perf-metrics/fts-optimize-eval.py`，10k/50k 四状态各 30 采样）：导入后 optimize 只省 0.12ms 却要 0.5s，日常 10k 库零收益；仅「更新量 ≥30% 且库 ≥50k」时有效（p50 1.01→0.22ms），且 optimize **不缩体积**（需 VACUUM）。结论：不挂导入/启动路径，按段行数阈值在空闲窗口触发。
- 50k 全链路补测（探针三档同口径，每口径 30 采样）：FTS 唯一 1/1ms、宽词 46/65ms、短词 LIKE 16/19ms、拼音首字母 **316/374ms**，四口径合计 p50 36ms / **p95 337ms**——**未达 P1 的「50k 搜索 p95 < 150ms」，超 2.25 倍**。唯一超标且唯一超线性的是拼音通道（10k→50k 数据涨 5 倍、延迟涨 24 倍），FTS 主路径不受影响。
- 根因定位：`search_all` 在拼音查询时每次调用都先跑 `search_pinyin::reconcile`，3 条 `DELETE ... NOT IN` 加 3 条 `LEFT JOIN` 共 6 次全表扫描——只读查询路径上挂写事务（`perf-metrics/pinyin-reconcile-cost.py` 逐语句拆解：DELETE 34ms + LEFT JOIN 42ms + 命中 10ms）。已立项 `docs/07 #104`（脏标记 / 降频两方案），本轮只测量未改产品代码。
- 环境结论修正：探针 exe 并非「完全无写盘权限」——`target/` 与工作区其他目录内被拒（`OS Error 5`），复制到用户 `%TEMP%` 后写盘正常，Python 3.13.14 / Node 22.22.2 则不受限。此前记为「环境阻塞」的 50k 遗留由此解除。
- 详见 docs/13 §七 P3 记录。

### 新增：排程作息偏好编辑（docs/13 §五 F3 阶段三，2026-10-24）

- 「规划今天」的作息可编辑：工作开始/结束、午休两端（半小时档）、排程粒度（5–60 分钟）、无时长兜底（15–120 分钟）、逾期是否纳入——落 cfg_kv 单键 JSON（本机偏好不同步，与「每台设备可有自己的作息」口径一致）；core `set_day_plan_prefs` 逐字段校验钳制（工作窗倒挂整体回落默认、午休按回落后的工作窗校验无效清 0），损坏偏好读取回落默认不阻断。
- 双端编辑面：桌面弹窗头部「作息」钮展开内联编辑区；移动端排程抽屉头部「作息」入口逐项底部抽屉选档（选择类交互统一口径）。保存即按新作息重拉预览（queryKey 变化 / `_load` 重载）。
- 测试：core 偏好 3 例（roundtrip/非法回落钳制/损坏 JSON），day_planner 21 例全绿；桌面 e2e「改工作开始 → 预览随之变化 + 重开回显」（plan-day 5 例）；移动 widget 同款（全量 1045 绿）。

### 新增：排程应用——勾选写入开始时间与我的一天（docs/13 §五 F3 阶段二，2026-10-24）

- 「规划今天」从只读预览升级为一键落地：预览槽位逐条勾选（默认全选）→ 应用写入 `my_day_date`（今天零点）+ `start_date`（槽起点），**不修改截止日期**；core `apply_day_plan` 单事务批量写入，任一行失败整批回滚。
- 撤销闭环：core 返回每行的 prev 快照，双端经既有撤销通道写回——桌面 Ctrl+Z（通用撤销栈）、移动端 WaitToast 撤销钮（5 秒窗）。
- 应用语义自然闭环：候选谓词补「今日已有开始时间的任务不再入候选」，应用过的任务不重复建议；应用后预览即时重拉。
- 测试：core 应用 4 例（写值+截止不动/prev 写回/缺行整批回滚/空 noop）；桌面 e2e「勾选应用 + Ctrl+Z 撤销」（fake clock 固定 10:00 逐值断言，plan-day 4 例）；移动 widget 同款（全量 1044 绿）。

### 新增：拼音/首字母搜索（docs/13 §五 F5，2026-10-24）

- 「gzs → 工作总结」「gz → 工作」「gongzuo → 工作…」级别的中文检索：新增 `search_pinyin` 派生索引表（0009 迁移；任务/项目/评论三类的检索文本转无声调小写全拼 + 首字母，非汉字原样保留可直命中；多音字取首选音）。**不同步、不进备份白名单**——可随时整表重建的派生索引，白名单/模块计数零变更。
- 写路径双通道维护：任务/项目/评论的创建与更新在 generic_repo 实时重建单行索引（微秒级），软删即移除（无幽灵命中）、回收站恢复即重建；同步合并/CSV 导入等直写路径由搜索入口的幂等对账兜底（补缺失 / 清幽灵 / 按 title 不一致重建，通常 0 行改动，1 万行 < 5ms）。
- 搜索合并：纯字母查询在既有 FTS/LIKE 主路径之外额外命中拼音通道，结果按分类回源活跃行**追加在主路径之后去重**（中文精确命中优先于拼音猜测，排序不劣于现状）；双端搜索 UI 零改动自动受益。
- 依赖：`pinyin` 0.11（MIT、零依赖，spike 实测 10k 回填 2.7ms / 索引 165KB / 查询 p95 279μs，见 docs/07 #101）。
- 测试：core 纯函数 5 例 + 集成 8 例（含 migrate 种子行首次对账补索引、直写兜底、幂等零改动、幽灵清除、恢复重建、泛型软删覆盖），lib 882 绿；双端全量回归（vitest 716 / e2e 70 / flutter 1043）。

### 新增：规划今天——本地启发式日排程只读预览（docs/13 §五 F3 阶段一，2026-10-24）

- core 新增 `day_planner_api`（ADR 0013）：纯函数 `plan_day_slots` 完全在「相对今天零点的分钟」整数域运算（DST 安全、确定性输出）——排序五桶（逾期 → 今日带时刻截止 EDF → 纯日期截止 → 我的一天 → 未排期带时长，桶内短任务优先），放置硬约束（不排到过去、工作窗 09:00–18:00 挖午休、今日带时刻截止不越线），无时长任务兜底 30 分钟；每条建议带可解释理由（已逾期 N 天 / 截止 HH:mm / 紧急·高优先级 / 我的一天 / 填充空档 / 顺序安排），放不下的进未排入清单带原因，总量超容量只提示不阻断。候选四类谓词单条 SQL 收敛；零 DDL、不 emit、不进同步白名单。
- 桌面：「···」菜单新增「规划今天」——弹窗含容量头（剩余可排 / 候选分钟）、时间轴建议列表（HH:mm–HH:mm + 理由徽标分色：逾期红 / 截止琥珀 / 优先级主题色）、未排入区、超载警示条；显式标注只读预览，不写库。
- 移动端对称：子列表 ⋮ 面板「规划今天」底部抽屉（FRB 新域 planner.rs + mock 桥镜像 core 口径），同款容量头 / 时间轴 / 未排入 / 超载琥珀条。
- 阶段二（应用写入：写我的开始时间与我的一天、不改截止、快照撤销）与阶段三（作息偏好 cfg_kv 可编辑）另行立项。
- 测试：core 纯函数 11 例 + API 3 例（lib 869 绿）；桌面 e2e `plan-day.spec` 3 例（vitest 716 / e2e 全量 70 绿）；移动 widget 3 例（analyze 无问题 + 全量 1043 绿）。

### 新增：收件箱分诊——未分组任务逐条定归属（docs/13 §五 F2，2026-10-24）

- 对标 Things/OmniFocus Inbox 的「捕获→澄清」环节：未分组任务一次一张卡逐条决定归属，零 DDL、零协议（全部复用既有更新/删除/项目列表与撤销通道）。队列=未分组未完成任务（打开即快照，写库后的缓存失效不重算队列）；**归属动作**（归入项目 / 排今天 / 排明天 / 删除 / 跳过）完成即出队，**字段修正**（清日期 / 改优先级）不出队；排期落当日 18:00（与视图创建默认同口径）。
- 桌面：全屏分诊弹窗 + 键盘流——`1-9` 归入项目（色点快捷位 + 超出项目数走下拉）、`T/M` 今天明天、`N` 清日期、`P` 优先级循环（无→高→紧急）、`D` 软删（5 秒延迟提交撤销窗）、`Enter/S` 跳过、`Backspace` 撤销上一条字段动作并把卡片拉回队首；进度条与结束「收件箱已清空」正反馈 + 「已分诊 X · 跳过 Y · 删除 Z」汇总。入口三处：「···」菜单「分诊未分组」、侧栏未分组行 hover 分诊钮、以及经新增 `triageIntent` 意图计数器的跨层触发。
- 移动端对称：`/todo/triage` 全屏流程页（动作全落拇指区——归入项目底部抽屉色点选、今天/明天/清日期/优先级六档抽屉、删除确认抽屉 + WaitToast 撤销走回收站恢复、页头「撤销」回滚字段动作）；入口在子列表页头 ⋮ 面板「分诊未分组」；`TodoTask` 补 `copyWith`（可空字段配 clear 旗标）。
- 测试：桌面 shared 纯函数 7 例 + e2e `triage.spec` 5 例（vitest 716 / e2e 全量 67 绿）；移动纯逻辑 5 例 + widget 5 例（flutter analyze 无问题 + 全量 1040 绿）。

### 新增：项目回顾节奏与回顾中心（docs/13 §五 F1，2026-10-24）

- 每个项目可自带回顾周期（对标 OmniFocus Review，GTD 维护闭环的「按项目检查目标是否仍有效」）：`0008` 迁移给 todo_projects 加 `review_interval_days` / `review_last_at` / `review_snooze_until` 三列（NULL=未设置，不新增同步表，列随整行同步，白名单零变更）。
- core 新增 `project_review_api`：到期判定纯函数 `review_due_day_index`（本地日序号整数域——从未回顾立即到期、到期=上次回顾日+周期、暂缓只推迟不重置周期）+ 待回顾清单（逾期天数降序、未完成任务单遍聚合计数）+ 标记已回顾/设置周期/暂缓三个语义化写路径（开启时从未回顾过则从设定日起算，防刚开开关即被到期徽标轰炸；关闭清残留暂缓、保留历史）。
- 桌面：侧栏新增「回顾」入口（到期计数徽标，折叠窄条圆点变体）与项目行「待回顾」琥珀点徽标；回顾中心面板 `/todo/review` 列出到期项目（周期/上次回顾/未完成数/逾期徽标），「开始回顾」复用周回顾三步向导（任务集按项目过滤，走完自动标记已回顾），另给「稍后一周」暂缓与「已回顾」快捷收口；编辑项目弹窗新增「回顾周期」下拉（关闭/每天/每周/每两周/每月）。
- 移动端对称：`/todo/review-center` 回顾中心整页（同款三动作，复用周回顾底部弹层，中途退出不推进周期）、侧栏功能入口卡「回顾」行与项目行琥珀点、编辑项目页「回顾周期」段（底部抽屉挑档）；FRB 桥四命令 + codegen 产物入库，Mock 桥含 core 到期判定镜像。
- 缓存失效链：桌面 `["todo-project","review-due"]` 挂 todo_projects/todo_tasks 双表映射，移动 `db_invalidation` 补 reviewDue 目标（回顾行的未完成计数聚合自任务表）。
- 测试：Rust 纯函数 4 例（DST 安全的 noon 基点日算术）+ 内存库 API 5 例，lib 855 绿；桌面 shared 纯函数 13 例 + e2e `project-review.spec` 4 例，vitest 709 绿；移动纯函数 11 例 + mock 桥口径 7 例 + widget 5 例，flutter 1030 绿。

### 新增：NLP 快速输入补时刻/时长/重复（docs/13 §五 F4，2026-10-23）

- 双端快速输入解析器升级 v2（`parse-quick-input.ts` / `parse_quick_input.dart` 同口径）：新增**时刻**（`HH:mm` 含全角冒号、时段词+X点(半)——凌晨/清晨/早上/上午/中午/下午/傍晚/晚上，中午仅认 11/12/1/2 点口语窗口、裸 `X点半`/`X点钟`、组合词 `今晚/明晚X点`）、**时长**（`N小时`/`N分钟`/`Nh`/`N小时M分钟` 组合/`半小时` → `duration_minutes`）、**重复**（`每天`/`每周X`/`每周`/`每月X号`/`每月` → `repeat_mode/after/weekdays` 三列并给出锚点日）。歧义防护：裸 `X点`（「三点原因」枚举）、「一个半小时」「30分钟后」相对语、数字粘连（`比分2:10`）一律不识别保原文。
- 组合规则：显式日期 token 与时刻组合；无日期取重复锚点（每天=今天、每周X=未来最近该日、每月X号=顺延下一有该日号的月）；纯时刻已过顺延明天——重复为按天档同样顺延，周/月锚点保序列对齐不顺延；显式日期优先于重复锚点。NLP 显式时刻不再参与今日/本周视图的 18 点归一。
- 双端一致性验收：新增共享测试向量 `parse-quick-input-vectors.json`（54 组，期望值写本地时区日期串防 CI 时区漂移），TS vitest 与 Dart test 跑同一组输入/期望（双端各 71 例全绿，含既有 17 例零回归）。
- 接线四处置为同一优先级口径（NLP 显式值 > 手动选择 > 视图默认）：桌面 QuickAddBar 预览 chips 扩展时长/重复并支持**全维度逐项取消**（点 × 按解析值键控，token 改动自动复活）；移动快加面板与分享接收随任务一次落库；移动完整表单 chips 同步扩展并可在保存时逐项取消应用。
- e2e 新增「NLP 快速输入：时长/重复/显式时刻随快加一次落库」用例；既有「重复任务完成推进」用例标题避开新 token。附带修复：`ipc-mock` 补 `plugin:window|` 系 no-op（main.tsx 启动链 `window.show()` 未 mock 的报错此前污染 7 个 e2e 用例的 console errors 断言）。

### 新增：云端孤儿附件清理（T1.4，2026-10-23）

- 设置 → 诊断新增「云端存储」卡片（仅已配置云同步时显示）：「清理云端孤儿附件」扫描 `assets/` 与 `assets_parts/` 中无任何设备引用、且写入超过 30 天的对象，列明整包/分片形态、密文体积与最后写入时间，支持多选/全选/全部删除，破坏性操作走 `DangerousConfirmDialog` 五秒冷静期。移动端 UI 入口留第二批（FRB 桥接已就位）。
- core 新增 `cloud_sync::asset_gc`：判据为「云端对象集 − 云端引用集」，引用集取 `tables/todo_task_attachments` 云端分桶中 `is_deleted = 0` 行的 hash 并集——以云端表（跨设备并集）为权威，不看本机账本；服务端不提供 mtime 的对象一律跳过。删除前重读清单比对 `epoch`，扫描后他端 push 过即拒绝执行并要求重扫；分片形态先删 `head.json` 再逐 `.bin`，单对象失败只记 errors 不中断。
- 适配器新增 `list_assets_with_meta`（裸 hash + 密文体积 + mtime + 整包/分片形态）：WebDAV 用两次 Depth:1 PROPFIND 归并（递归列举等于每附件一次请求，不可用），S3 用前缀分页列举聚合；`BasePathAdapter` 显式转发，避免退化为全零元数据。
- 配套自愈（必做，非可选）：附件 pull 侧新增「活跃引用 + 云端无对象」对账——本地仍有明文的置 `is_uploaded = 0`，下一轮 push 以同一 hash 自动重传（封住清理竞态与用户手工误删网盘对象的历史静默缺附件）；本地也无副本的汇总一条错误让 UI 可见。
- 桥接四处同口径：Tauri `cloud_unused_attachments_scan` / `cloud_unused_attachments_delete`、`tauri.ts`、`ipc-mock`（账本模型模拟云端对象集）、FRB 镜像 + codegen 产物。
- 移动端：设置 → 云同步配置新增「云端清理」卡（清单底部抽屉、全选/多选、epoch 过期自动重扫），`OrbitBridge` / Rust / Mock 三实现同口径；mock 无云端后端，清单恒为空。
- 同卡新增「回收孤儿数据桶」（docs/07 #96 尾款）：`cloud_orphan_chunks_gc` 把手动入口接到 `collect_and_delete_orphan_chunks`，清的是同步清单已不再引用、且写入超过 24h 的 `tables/` 分桶，与附件对象无关。
- 测试补强：pull 置待传 → 下一轮 push 真重传的闭环用例；epoch 竞态改为真实改写云端清单后验证拒绝；删除零调用方的 `attachment_repo::delete_orphans`（第二套孤儿判定口径）。

### 新增：诊断页「清除未使用附件」（2026-10-23）

- 设置 → 诊断 → 本地存储卡片新增「清除未使用附件」入口：弹窗列出 `sys_attachments` 中无任何存活任务引用的账本行（文件名 / 大小 / 缓存状态，按体积降序），支持多选批量删除与一键全部删除，破坏性操作走 `DangerousConfirmDialog` 五秒冷静期。
- core 新增 `asset_api::list_unused_attachments` / `delete_unused_attachments`，口径与 `gc_local_attachments` 同源（存活引用集 = `todo_task_attachments.is_deleted = 0`）；删除执行时重查引用集复核，弹窗打开期间被重新挂载的 hash 跳过不删。只删本地文件与账本行，云端 `assets/` 对象保留（多设备安全）。
- 新增 shadcn 风格 `Checkbox` 原语（Radix 底座 + 语义 token）；桥接三处同口径：Tauri 命令 `attachments_unused_list` / `attachments_unused_delete`、`tauri.ts` 绑定、`ipc-mock` 内存实现（含复核语义）、FRB 镜像。

### 修复：回收站彻底删除补齐附件链行清理（2026-10-23）

- `trash_api` 三处物理删除路径（单任务彻底删除 / 清空回收站 / TTL 过期清理）此前漏清 `todo_task_attachments`，残留的 `is_deleted = 0` 链行会让已彻底删除任务的附件被永久判为「使用中」，本地文件与账本行无法回收（诊断页清理入口也列不出来）。现按 task_id 一并物理清除，并补 `purge_paths_clear_attachment_links` 用例锁定三条路径。

### 性能：冷启动脚本补 10 轮 p50/p95（T4.1 口径，2026-10-23）

- `cold-start.mjs` 改为 10 轮采样 + 最近秩 p50/p95，marker 落 `perf-metrics/.runs/`（工作区可写，避开 Low 完整性进程无法写用户 TEMP）；本机数值仍需在桌面会话人工跑。

### 同步：孤儿分桶物理回收（T1.3，2026-10-23）

- 新增 `cloud_sync::gc::scan_orphan_chunks` / `collect_and_delete_orphan_chunks`：遍历每张可同步表的 `tables/{table}/` 目录，回收「清单无引用 + mtime 早于 24h 保留窗口」的孤儿桶对象；`last_modified <= 0`（服务端不回时间）一律跳过，刚写入的桶留给下一轮，防删其他设备上传中的对象。
- 删除复用既有的 `delete_orphan_chunks`，单个失败只记 `errors` 不中断；顺序约束同墓碑回收（清单落定后执行）。
- 修正测试夹具 `FakeCloud` 的 S3 列表口径：此前 `prefix` 未 percent-decode、对象键未剥前导斜杠，导致 S3 列表恒空（假绿）；修正后 `sync_fault_matrix` 14 例仍全绿。
- 新增 `tests/orphan_chunk_gc.rs`（WebDAV / S3 各一）：孤儿（旧）被删、清单引用保留、孤儿（新）保留，断言 `deleted_buckets` 与云端对象数下降。
- 文档：`docs/07 #96`、`docs/03` 同步模型。

### 性能：50k 首同步与 200MB 级备份峰值实测（T0.2 + T1.2，2026-10-23）

- 操作探针新增两个验收场景：`backup-export-large`（50k 行 × 4KiB 描述，产物 222.9MB）与 `initial-sync`（50k 行、云端为空、丢弃型适配器只统计上传字节，真实走 `push_all` 的分桶扫描 → 逐桶装载 → 加密 → 上传）。
- 探针支持 `--description-kb` 放大字段体积、`--only` 定向调试；`--record` 改为**合并写回**，单场景调试不会清掉其他基线；`initial-sync.uploadedMB` 作为上下文指标单独记录。
- 实测（3 次中位）：大库备份导出堆 +7.8MB / RSS +14MB / 6.6s；50k 首同步堆 +9.1MB / RSS +31.5MB / 22.1s，65 桶、上传 2.3MB。两条 128MB 验收线（`docs/13 T1.2`、`docs/07 #91`）全部达标。
- `perf-metrics/operation-baselines.json` 新增 4 项阈值（大备份 20/30MB、首同步 24/60MB）与 2 条 targets（128MB）。
- 文档：`docs/07 #95`、`docs/09 §8.5`、`docs/14 §三`、`docs/13` M4/6.3 表格回写实测值。

### 性能：附件流式化与分块加密（M3/T1.1，2026-10-23）

- **本地写入改路径入参**：新增 `asset_api::add_task_attachment_from_path`——按 256KiB 块边读边算 SHA-256、写同目录临时文件、完成后原子 rename，峰值与文件大小解耦；`add_task_attachment(&[u8])` 保留给剪贴板/拖放。桌面文件选择器改调 `task_attachment_add_from_path`，不再把整份文件读成 JS 数组经 IPC 搬运。
- **预览/另存走流式导出**：新增 `export_task_attachment`（256KiB 块 copy → tmp+rename）与 Tauri 命令 `task_attachment_export`；非图片附件与大于 12MB 的图片改「导出缓存 + 系统默认程序打开」，不再把整份内容读进渲染进程。
- **云端附件换 `OSAC` 分块容器**（ADR 0012）：magic + version + 4MiB 定长帧 + 确定性 nonce（Data Key 与附件 hash 派生）+ 帧序号/总长进 AAD；逐帧加解密，峰值 ≈ 一帧明文 + 一帧密文。**存量 `OSZS` 对象读兼容**，内容寻址 hash 与对象键（`assets/{hash}.orsync`）不变。
- **适配器流式通道**：trait 新增 `upload_asset_file` / `download_asset_to_file` / `download_to_file`；WebDAV 分片协议改为从文件按块读 5MiB、下载支持流式 GET 与「分片拼装到文件」（逐片 append + 失败截回重试）；S3 新增 `multipart_upload_file`（逐片 5MiB 读盘）与流式 GET；`BasePathAdapter` 显式转发，避免默认实现把容器整包读回。
- **并发与背压**：附件推拉并发 4 → 2，叠加默认 64MiB 在途字节预算（`AttachmentTransferLimits`，push 按明文大小加权、单件超预算按上限放行）。
- **实测**（50MB 附件，`perf-metrics/operation-baselines.json`）：写入 +0.3MB 堆 / +0.4MB RSS、导出 +0.3MB / +0.3MB、推送 +12MB / 8–10MB、拉回 +8MB / +8.3MB——四条 32MB targets 全达；写入前值 +50.2MB / +50.1MB。thresholds 同步收紧（写入/导出 8MB、推送 24MB、拉回 20MB）。
- **桌面壳**：`asset_cmd` 增 `task_attachment_add_from_path` / `task_attachment_export` 并在 `invoke_handler` 注册；`tauri.ts` 与浏览器 mock 同步（mock 对路径导入/导出显式报「不支持」而非伪造成功）。
- **验证**：`cargo test -p orbit-core --lib` 837 绿、`sync_fault_matrix` 14 绿、新增 `asset_stream_transfer` 4 例（WebDAV 小/大附件分片拼装、S3 小/大附件 multipart，含对象键与请求链路断言）、`pnpm typecheck` / `pnpm test` 627 绿、`operation-probe --gate` 7 场景 14 项全过。
- **发布注意**：旧版本客户端读到 `OSAC` 对象会报「payload 格式不匹配」，需升级后再同步；旧客户端已上传的 `OSZS` 对象不受影响。

### 性能：操作级内存探针与桌面基线刷新（T0.1，2026-10-23）

- **新增操作级探针**（`perf-metrics/operation-probe.mjs` + `crates/orbit-core/examples/operation_probe.rs`）：备份导出/导入、CSV 导入、附件写入四场景各跑独立进程，自定义 `GlobalAlloc` 采净分配峰值 + 10ms 采样 RSS，三跑取中位写入 `perf-metrics/operation-baselines.json`；thresholds 拦回归、targets（docs/13 M1/M2/M3 验收线）只报不拦。
- **首轮数字**（10k 任务 / 20k CSV 行 / 50MB 附件）：备份导出 +5.8MB 堆 / +3.8MB RSS、备份导入 +0.1MB / +5.7MB、CSV 导入 +1.9MB / +4.6MB 均在本规模验收线内；**附件写入 +50.2MB / +50.1MB，未达 32MB 目标**——`add_task_attachment` 仍是整文件读入 + AES-GCM 整包加密，即 M3（T1.1）要消掉的 before 列。
- **修好真机口径 `memory3.mjs`**：B 段从已不存在的 `perf-snapshots/post/dist` 改到当前 `apps/desktop-tauri/dist`，路径改仓库相对，补 `--gate`/`--record` 与 `baselines.json#desktopExe`；缺 exe/dist 时 exit 2 而非假绿。首轮 Tauri release 稳态 385MB、Chromium 10k 空闲 335MB。
- **三门禁复跑全绿**：`audit-unbounded --gate`（拦停 0）、`growth-curve --gate`（11 项阈值全过，`--record` 刷新 measured 至 36.3MB used / 797 DOM / 351MB RSS）、`memory3 --gate`、`operation-probe --gate`（8 项阈值全过）。口径与缺口见 `docs/09 §八`。
- **验证**：`pnpm typecheck` 通过、vitest 627 绿、`cargo check --example operation_probe` 通过。

### 变更：桌面新增任务改详情形态（TaskCreateDrawer，2026-10-22）

- **新增与详情同一套字段语言**：新增抽屉宽度由 `max-w-md` 提到与详情一致的 `max-w-xl`，结构改为「固定标题行 + 属性网格 + 描述/子任务/标签区块」；`InfoRow` / `SectionBlock` / 开始日期 / 截止日期 / 重复五个部件从详情模块直接复用（它们只吃 `value + onChange`），两处不再各写一套控件。
- **空值可辨识**（本次核心诉求）：未填的开始/截止日期用虚线胶囊「+ 设置」替代与真值同权重的「设置」；标题改为常驻输入框（placeholder「准备做什么？」+ 打开自动聚焦），空标题点创建会聚焦并给出 `role=alert` 提示；描述/子任务/标签沿用详情既有「+ 添加描述」「添加标签」等空态。
- **提醒与持续提醒保留在新增态**：`+ 添加提醒` 展开日期时间选择器 + 「持续提醒（响到完成为止）」开关，确定后成行（`Bell + yyyy-MM-dd HH:mm`，持续态带「持续」chip 可点关闭），创建时随任务落库；关联/评论/附件/历史仍在创建后进详情补充。
- **语义仍是草稿 + 一次性创建**：全部字段只写本地 state，点「创建」才落库（`todoTaskCreate` → 标签/子任务/提醒挂载 → `status=done` 走完成引擎）；取消不产生任何行、不写活动历史。默认值链路保真：模板 > 日历右键 > 视图默认（#39）、开始日期默认今天、提交瞬间重算视图标记。预计时长在详情是只读，新增态补为可填（否则创建后无录入入口）。
- **旧表单链路下线**：删除 `task-form-sheet.tsx`、`entity-form-sheet.tsx`、`lib/form-types.ts`——编辑模式全仓无入口，通用表单组件的唯一消费方就是被删的任务表单（合计约 -1.6k 行）。
- **验证**：`tsc --noEmit` 通过、vitest 627 绿、Playwright 冒烟 50 绿（新建 / 视图标记 / 日历右键路径全绿；另有 7 条既有失败为 mock 缺 `plugin:window|show` 导致的 console-error 断言，与本批无关）。

### 修复：桌面端启动「窗口不显示 / 进程直接死」三层收口（2026-10-22）

> 两个独立故障叠加出「啥都没有：托盘没、页面也没弹出来」：
>
> 1. **进程级死亡**：`tauri-plugin-log` 的 LogDir 目标在 `Builder::build()` 阶段
>    打开日志文件，撞上瞬时「拒绝访问 (os error 5)」（本机复现一次：预探通过
>    后插件仍被拒——预探与初始化之间存在毫秒级窗口，杀软/扫描类瞬时锁挡不住），
>    壳入口 `.expect()` panic，窗口/托盘/守护全部不出现。
> 2. **窗口级隐藏**：`capabilities/default.json` 缺 `core:window:allow-show`
>    （`core:default` 内含的 `core:window:default` 只有只读查询权限），前端
>    `main.tsx` 的 `getCurrentWindow().show()` 一直被权限拒绝，又被
>    `.catch(() => {})` 吞掉——此前窗口能出来全靠 window-state 插件 Rust 侧的
>    `show()`；剔除 VISIBLE 标志后前端这条唯一路径的缺口暴露。
> 3. **闪现根因（前一轮已改）**：window-state 默认 `StateFlags::all()` 含
>    `VISIBLE`，在 `on_window_ready`（webview 无首帧）就 `show()+set_focus()`，
>    首启状态文件缺失走默认 `visible:true` 必闪空壳窗，也破坏 `--hidden` 静默驻留。

- **日志插件挪 setup 期运行时注册**（`AppHandle::plugin`）：从 Builder 主链摘下，初始化失败只丢日志、不再否决启动（stderr 打一行 `[log]` 提示）；`log_dir_writable` 预探保留为优雅降级（不可写 → 仅 stdout，不打错误）。
- **capability 补 `core:window:allow-show`**：前端 `show()` 是冷启动显隐的唯一正路；`main.tsx` 的 `.catch` 改为 `console.error` 留痕（吞错让本次排查多绕两圈），注释同步修正「core:default 含 show」的错误断言。
- **window-state 剔除 VISIBLE**（前一轮）：注册与窗口重建路径 `restore_state` 统一走 `window_state_flags()`（`all() & !VISIBLE`），只恢复几何状态，显隐一律归前端。
- **壳层 8s 兜底 show**：setup 起线程，8 秒后主窗仍不可见且非 `--hidden` 拉起时由壳层 `show()`——前端链路任何一环坏（权限/JS 异常/devUrl 不可达）窗口也能出来，「不出现」比「迟出现」严重得多。
- **验证**：`cargo build` + 实跑 debug exe（vite dev server 在线）：进程存活、窗口 6 秒内由前端 show 显示（早于 8s 兜底，stderr 无兜底行）、无 panic、托盘无报错；dev server 离线直跑 exe 时 8s 兜底接住（页面加载失败场景）。`pnpm typecheck` 通过。
- **托盘补充排查（同日）**：托盘「消失」的根因 = **本机对项目工作区目录的隔离策略**——`C:\Develop\project\...` 下的可执行文件被强制降为 Low 完整性级别，Windows 拒绝 Low IL 进程调 `Shell_NotifyIcon`（os error 5），托盘注册失败（tray-icon 库又把该失败**静默吞掉**，只等 explorer 重启重注册，故此前零报错）。三组对照实测定性：工作区内 `target\debug\orbit.exe` → IL=4096(Low)；同一 shell 起的 `notepad.exe` → 8192(Medium)；**同一 exe 复制到 `%TEMP%` 运行 → 8192(Medium) 且托盘正常**。结论：与 IDE/终端无关，**安装版与工作区外运行完全正常**；dev 需要托盘时可把 `CARGO_TARGET_DIR` 指向工作区外（如 `%USERPROFILE%\orbit-target`）再跑 `pnpm tauri dev`。setup 后延迟 2s 读回 rect 复核，未注册成功时打一行明确告警（`[tray] 托盘图标未注册成功…`），不再无声悬案。
- **无托盘环境的驻留降级（同日）**：托盘不可用时按「关窗驻留」处理会留下**没有唤起入口的幽灵进程**（只剩热键/任务管理器）。现在按托盘实际可用性分流：托盘可用 → 关窗隐藏驻留；托盘不可用 → 关窗直接退出（`mark_quitting` 放行 ExitRequested 拦截）；`--hidden` 自启 + 托盘不可用 → 复核后直接 `exit(0)`，不留不可见守护。实测（降权环境）：关窗 2s 内进程退出，不再残留。
- **遗留说明**：`.window-state.json`（LocalAppData 落点）仅在 `RunEvent::Exit` 保存——需托盘「退出」一次干净退出才会建立；`%APPDATA%\cn.wait.orbit\.window-state.json` 为 9-19 旧相对名时期的遗迹，不影响现行为。

### 修复：定时备份在同步密码未解锁时静默延后（2026-10-22）

> 全量备份的加密复用「已解锁态缓存的同步密码」，未解锁时 core 返回
> `InvalidState("执行全量备份前请先解锁同步密码")`。桌面守护把它当失败处理：
> 每个周期 `eprintln` + `emit auto-backup-finished{ok:false}`，设置页据此弹
> 「自动备份失败」。而未配置云同步时，启动根本不会恢复会话
> （`use-startup-sync` 仅在存在 `sync_config` 时调 `restore_session`）——
> 只开「本地定时备份」的用户会周期性收到一条永远无法自愈的失败提示。

- **未锁即延后**：tick 里先判 `svc.is_unlocked()`，未解锁就静默跳过且**不推进 `next_backup_at`**，不 emit、不弹提示；解锁后下一个 tick 立即补跑。
- **语义分层**：未解锁属「未就绪」，真正的失败（磁盘满 / 云端错误）仍走原失败路径（`last_backup_at` 保留「最近一次成功」语义）。
- **双端同口径**：`crates/orbit-flutter` 的 `tick_once` 同步改为「未解锁跳过且不推进 next」（原实现只推进 next，等于把本轮备份永久丢掉，解锁后还得再等一个完整周期）；`start_backup_scheduler` 文档随改，FRB 产物同步重生成。
- **设置页提示**：自动备份卡在「已到点但未执行」时显示一行警示，说明定时备份用同步密码加密、未解锁时静默延后、解锁后 1 分钟内自动补跑——替代被移除的失败 toast。
- **验证**：`pnpm typecheck` / `pnpm test`（621 绿）/ `cargo check -p orbit-flutter` 通过；本机（未配置云同步、会话未解锁）启动后 stderr 不再出现 `[backup-scheduler] 定时备份失败` 行。

### 修复：通知身份注册改为只读比对，消除受限环境假告警（2026-10-22）

> AUMID 身份（`HKCU\Software\Classes\AppUserModelId\cn.wait.orbit` 的
> DisplayName / IconUri）此前每次启动都无条件覆盖写。当进程被降为 Low
> 完整性（受限沙箱 / 工作区内核）而注册表仍是 Medium 时，写入必被拒，
> 于是每次启动都打一行 `[aumid] AUMID 身份注册失败…拒绝访问`——即便注册表
> 里的值本来就完全正确。

- **先读后写**：先以只读方式打开比对两个值，都已对齐则直接返回（读权限不受完整性上限限制）；不一致才申请写权限并覆盖写。
- **效果**：值正确时零写入、零告警；真实需要更新时行为与原来一致。
- **验证**：注册表值已正确的前提下启动，stderr 不再出现 `[aumid]` 告警行。

### 修复：日志目录不可写不再阻断启动（2026-10-22）

> `tauri-plugin-log` 的 `LogDir` 目标打不开日志文件时会让 `Builder::build()`
> 返回 `PluginInitialization("log", "拒绝访问。(os error 5)")`，壳入口的
> `.expect()` 随即 panic——日志这种旁路观测能力握有否决启动的权力。

- **可写性预探**：启动时按 Tauri 口径（`data_local_dir()/<bundle identifier>/logs`）先建目录并追加打开 `app_log.log`，成功才挂 `LogDir` 目标。
- **退化行为**：不可写（只读 AppData / 企业策略 / 受限沙箱 / 磁盘满）时仅保留 stdout 目标，stderr 打一行提示，应用照常启动。
- **验证**：受限沙箱下 `orbit.exe` 由「必崩」变为正常驻留，stderr 输出 `[log] 日志目录不可写，本次仅输出到 stdout: …`。

### 性能：同步装载逐桶流式化（M4，2026-10-21）

> `load_table_items` 此前把整表行物化成 `Vec<Value>` 常驻，直到全部桶上传完毕才
> 释放——峰值与表大小线性相关，10 万行表首同步可吃掉数百 MB。这正是
> docs/13 §6.2 M4 要解的「整表驻留」。

- **逐桶装载**：先建 uuid→桶索引（只读 `uuid` 一列，几百 KB 级），再逐桶取行 → 建块 → 上传 → 释放。任一时刻内存只有一个桶的行（10k 行 / 64 桶 ≈ 160 行/桶），与表大小解耦。
- **`FkResolver`**：缓存父表 `id→uuid` 映射并跨桶复用——否则 64 个桶会各扫一次父表。
- **自检语义保留**：N52 的「逐桶行数必须与扫描值相符」改为装载一桶判一桶（不符立刻退回全量），不再先攒齐全部 chunk 再比对——那样等于把整表重新物化回来。
- **审计分类**：新增 `docs/14_大表读路径清单.md`，把 18 组 `sql-fetch-all` 归入「合法全表 / 可加 LIMIT / 天然有界 / 只读聚合」四档，并规定新增 `fetch_all` 必须登记数据上界。
- **未做**：审计提示数量未下降（`sql-fetch-all` 是静态规则，看不见逐桶调用的运行时语义）；50k 首同步的实测峰值未验证（需大数据集）。
- **测试**：Rust +5（uuid 索引分桶正确 / 逐桶装载与整表装载**逐行等价**（含 `_fk`）/ 索引规模与行数成正比 / 空清单不查库 / 非白名单表拒绝），`cargo test --lib` 823 绿。

### 性能：移动端内存门禁与代码侧护栏（M5，2026-10-21）

> 移动端内存长期是盲区：只有一个 RSS 读数，无基线、无门禁、无回归可见性。
> 同时 M1/M2 刚把备份与导入改成流式，但新代码随时可能再把整份文件读成
> `List<int>` 过桥——这类回归不会让任何测试变红，只会让内存悄悄翻倍。

- **门禁脚本** `perf-metrics/mobile-mem.mjs` + `mobile-baselines.json`：六场景（冷启动 / 1 万行列表 / 月历 / 时间轴 / 备份往返 / 搜索）阈值与目标，与桌面 `baselines.json` 同构；三次采样取中位。
- **SKIP 语义是关键**：无设备时以 **exit 2** 退出并打印原因，绝不被读成「通过」——若「没设备」算绿灯，盲区会永远不被看见。
- **诊断页增强**：补「本页峰值 RSS」+ 六场景标注下拉 + 手动「采样」钮；**不做后台常驻采样器**（避免诊断本身成为负担），采样不上报、不持久化。
- **代码侧门禁入 CI** `perf-metrics/mobile-bridge-audit.mjs`：静态断言桥接口不得新增「整文件 `List<int>` 跨桥」API，白名单每条必须写明「为什么整块合理」（附件上传/读取因 50MB 上限与内容寻址是协议决定的；备份字节版入口因 v1 是整包 ZIP）。已做正向控制验证（注入违规方法 → exit 1 并点名；移除 → 通过）。
- **未做**：真机实测数值（本机 `adb devices` 为空，`measured` 保持空对象，阈值是估算初值）、六场景自动化驱动（除冷启动外需点击/滚动，硬编码坐标在分辨率与语言变化下失效，故未自动准备的场景计入 SKIP 而非伪造数值）。

### 性能：移动端备份按路径过桥（M1 移动端层，2026-10-21）

> 移动端恢复此前把整份备份读成 `List<int>` 再过桥：Dart 侧一份、FRB 序列化一份、
> Rust 侧一份，三份同时驻留——v2 降低的是 Rust 侧峰值，跨桥字节数一份没少。

- **core 按路径入口**：`import_full_sync_backup_from_path` / `peek_backup_preview_from_path` / `peek_full_sync_manifest_from_path`。v2 全程 `BufReader` 逐帧读（峰值 = 一帧明文 + 一帧密文，与体积无关）；v1 因格式所限仍整份读入，但**在 core 内部完成、不过桥**。
- **v2 按路径 API**：`import_v2_from_path` / `peek_v2_meta_from_path` / `peek_v2_tables_from_path` / `is_v2_backup_path`（只读前 4 字节判 magic）。
- **单一写库口径**：bytes 与 path 两条导入入口共用同一 `import_frames_into_pool`，避免两套逻辑漂移。
- **双端桥**：FRB `full_backup_import_path` / `full_backup_peek_path`，Dart 桥与 mock 同口径镜像；移动端恢复页改 `withData:false` + 传路径。
- **字节版入口保留**（小文件或已持有字节的场景）。
- **测试**：Rust +3（按路径与按字节导入结果一致 / 按路径 peek / `is_v2_backup_path` 只读 magic），`backup_v2_streaming` 14 绿；移动端桥契约 +5。

### 性能：云端备份上传流式化（M1 云端层，2026-10-21）

> 接续 v2 流式化。本地路径已解耦，但云端上传仍要 `std::fs::read` 整包再交给适配器
> （接口是 `&[u8]`）——等于把流式化的成果又打回整包驻留。

- **`SyncAdapter::upload_file`**：适配器按块从文件读（64KiB），内存峰值与文件大小无关。默认实现退回「整包读 + `upload_owned`」，未覆盖的适配器与测试桩行为不变。
- **`HttpClient::put_file_with_retry`**：`Body::wrap_stream(ReaderStream)` 按块送；每次重试重新 `open` 文件（流不可重放）；**必须显式 `Content-Length`**——`wrap_stream` 无长度时走 chunked，而不少 WebDAV/S3 兼容实现不接受 chunked PUT（实测会被直接断开）。
- **WebDAV**：目录预建与 409 AncestorNotFound 重建重试语义与 `put_object_bytes` 完全一致。
- **S3**：SigV4 要求载荷哈希，故**先流式算 SHA-256 再流式上传**——两遍顺序读换取完整性背书，不选 `UNSIGNED-PAYLOAD`（备份是丢了就恢复不了的数据）；≥ multipart 阈值仍走分片。
- **依赖**：reqwest 加 `stream` feature、tokio-util 加 `io` feature。
- **测试**：5 例独立 target（零依赖假服务）——WebDAV 1 MiB 逐字节一致 / S3 带载荷哈希 / 空文件 / 缺失文件不发 PUT / 默认实现回退仍传完整内容。

### 性能：全量备份 v2 帧式流式化（M1，本地路径，2026-10-21）

> docs/13 §6.2 M1（`docs/07 #89`，格式见 `docs/adr/0011-backup-streaming-format.md`）。
> v1 把每张表全量序列化成 String 汇总后整包 ZIP + AES-GCM 加密，峰值 ≈ 库 JSON +
> ZIP + 密文三份叠加，与数据总量线性相关——而备份正是最不能失败的路径。

- **新容器 v2**（magic `OFS2`）：magic + 36B header（salt / nonce_base / iterations / frame_max）+ 重复帧（seq 8B + ct_len 4B + 密文）。帧 nonce 由基础 nonce 与帧序号异或派生（序号唯一即 nonce 唯一），**帧序号进 AAD** 防重排/截断/拼接，读侧另强制序号严格递增。
- **帧上限 4 MiB**：读侧先按 header 声明校验密文长度上限再分配缓冲，防伪造超大长度打爆内存。
- **导出**：逐表 COUNT → 按 rowid 分页（每页 500 行）读 → 逐条写帧 → 落 `.staged` → 原子 rename。本地备份峰值由「一页 + 一帧」决定，与库大小无关；失败路径删临时文件。
- **导入**：逐帧解密 → 逐条写库，同一事务先 DELETE 再 INSERT；单条失败记账不中断；缺结束标记（截断）直接拒绝且事务不提交。
- **peek 分层**：`peek_v2_meta` 只读 header + 首帧；`peek_v2_tables` 只解预览需要的两张表。
- **v1 读兼容完整保留**：生产入口按 magic 分流（`is_v2_backup`），不看扩展名；v1 备份照常恢复，有独立回归用例。
- **口径修正**：导出只取 `is_deleted = 0` 的存活行，与 v1 一致——这条是与 v1 对拍时发现的真实偏差（墓碑进备份会让恢复把已删行带回来）。
- **未做**：云端三协议流式上传（适配器接口是 `&[u8]`，仍需读回整包）、移动端按路径过桥（仍搬运整份字节）。格式升级不可逆，发布说明需标注「旧版无法恢复新备份」。
- **测试**：容器层 9 例 + 集成 target 11 例（往返 / 截断 / 错密码 / v1 兼容 / 超大记录跨帧 / 空库 / 导出失败不留 tmp），`cargo test -p orbit-core --lib` 818 绿。

### 性能：导入进度与取消（M2 后半，2026-10-21）

> 接续同日的导入限额与流式解析（`docs/07 #88`），补齐 docs/13 §6.2 M2 的第 3、5 点。
> 此前大批量导入是一个不可观测的黑盒：没有进度、不能中止，用户只能等或强杀。

- **core 新增可取消任务三件套**：`start_csv_import_job` 返回 `job_id`，`csv_import_job_status` 轮询进度，`csv_import_job_cancel` 请求取消（另有 `drop` 释放条目，避免任务表滞留）。
- **启动前同步预检**：行数与字节限额在 start 阶段就数清并校验——超限立即同步拒绝，不会「跑了一会儿才失败」；副作用是 `total` 一开始就精确，UI 能显示真实百分比。
- **取消在行边界生效**：已写入的行保留（增量导入不做整批回滚），因此不会留下半行；`processed` 恒等于实际写入行数。
- **双端 UI**：桌面与移动端都改为轮询 200ms 显示「已处理 / 总数 + 进度条」，并带「取消导入」钮；终态区分「完成 / 已取消 / 失败」三档文案。
- **任务表有界**：已结束任务最多保留 8 条，超出按结束时间淘汰；运行中的不淘汰。
- **测试**：Rust +4 例（跑完带统计 / 取消停在中途且无半行 / 超限启动前拒绝 / 未知 id），`cargo test -p orbit-core --lib` 807 绿；移动端桥契约 +3 例；`flutter analyze` 零告警、桌面 `tsc` 通过、`cargo clippy -D warnings` 零错误。

### 性能：导入硬上限 + 流式解析（M2，2026-10-21）

> docs/13 §6.2 M2 落地（`docs/07 #88`）。CSV/ICS 导入此前把整份文本读进 core、
> 物化成行列矩阵、再物化成全部映射行——三份常驻叠加，文件多大内存就多大，且没有
> 任何大小/行数上限，误选一个几百 MB 的数据库 dump 就能把应用打爆。

- **硬上限单一口径在 core**：20 MB / 20 万行 / 预览 200 行；超限整体拒绝并给可读文案（报实际值与上限、建议拆分），不做截断——截断会让用户以为导入完整却丢数据。
- **解析改迭代器**：`CsvRows` 逐行产出，内存只与单行宽度相关；`parse_csv` 退化为其便利入口，解析口径逐字不变（引号转义 / 逗号内换行 / CRLF / 孤立 CR / 无换行尾行 / 空行跳过，5 组样本对拍）。
- **预览只留前 N 行**：统计仍全量流式扫描，载荷按 200 行封顶（传 `usize::MAX` 也不会无界）。
- **执行改交错流式**：逐行产出即写库，不再先物化全量映射行；ICS 与 CSV 两条具体迭代器分别驱动（不装箱，避免破坏 FRB 的 Send 约束）。
- **双端读前预检**：桌面选文件后先 `stat` 比对大小再读（超限不读，补 `fs:allow-stat`），移动改 `withData:false` + `File.length()`（不再整份 `List<int>` 过桥）；限额经 `csv_import_limits` 命令 / FRB 桥下发，mock 同口径镜像。
- **测试**：Rust +7 例（字节边界 / 行数超限报实际值 / 预览截断但统计全量 / limit 封顶 / 迭代器与物化对拍 / 空文件 / 行号 1 基），`cargo test -p orbit-core --lib` 803 绿。

### 功能：双端功能对齐（第三批六项 G11–G16，2026-10-18）

> 双端功能对齐专项第三批（清单、逐项比对与完成报告见 `docs/12`）：再次全量核对桌面
> 模块/交互/流程后，锁定 6 处残余差距；移动端为纯 Dart，桌面仅补表单完成态编排
> （零 Rust / 零 DDL / 零协议）。

- **状态切「已完成」接回完成引擎（G11，P0）**：详情信息区、编辑表单与新建表单此前把 `status=done` 走普通 `todoTaskUpdate`/`todoTaskCreate`，绕过重复规则——重复任务完成后不生成下一期，新建即完成还会留下 `status=done / done=0` 的不一致行。移动端三入口改调 `todoTaskComplete`（编辑表单先写普通字段、跨完成边界再走完成入口；新建先落非完成态、挂载子任务/标签/提醒后再完成），桌面编辑/新建表单同步收口；撤销完成沿用 `buildDoneTogglePatch`。完成失败时明确提示「字段已保存，完成未生效」，不再误报整单失败；重复任务完成后 toast 提示下一期日期。
- **保存筛选器对齐桌面构建器（G12）**：状态档补「进行中」；项目/标签条件从裸 ID 文本框改为名称+色点多选抽屉，条件 JSON 仍落 `project_ids`/`label_ids` 白名单。
- **预计时长支持自定义分钟（G13）**：常用档位之外新增「自定义分钟数…」（1–10080 校验），对齐桌面数字输入；输入 controller 由表单态持有，修子抽屉关闭动画期间的 dispose 崩溃。
- **明文导出加「排除已删除条目」开关（G14）**：导出确认抽屉默认勾选（不导出墓碑），透传 `excludeDeleted` 到 JSON/CSV 导出桥，对齐桌面导出弹窗。
- **持续提醒恒显可点 + 月重复文案（G15）**：详情提醒区「持续」chip 不再只在已开启时出现（未激活弱化灰、可点开关；桌面为编辑面板内 Switch，移动端为行内 chip 的等价形态）；补 48dp 热区与 tooltip；重复徽标透传月模式/第 N 周，显示对应文案。
- **关闭加密先验主密码 + 维护结果补日志清理 + 标签就地新建（G16）**：关闭加密增加主密码校验（错误即中止，不迁移库）；维护卡补「日志清理 N」；新建表单标签抽屉顶部可直接输入创建并选中（对齐桌面 TagsField），新标签随任务挂载。
- **测试与文档**：`desktop_parity_align_test` 扩到 10 例（完成引擎三入口含新建即完成 / 已完成→进行中 / 筛选器项目+标签 / 自定义时长 / JSON+CSV 导出开关 / 持续 chip 双向 / 关闭加密密码错误中止），`form_labels_subtasks_test` 扩 1 例（就地建标签）；flutter 全量 932→943 绿 + analyze 零告警；桌面 `tsc --noEmit` 通过、vitest 621 绿。`docs/12` 补第三批清单、调整内容与测试/兼容性报告；`docs/07 #87` 立项收口。

### 功能：移动端对齐桌面端（第二批五项 G6–G10 + 行布局回归修复，2026-10-17）

> 双端功能对齐专项第二批（清单与差距见 `docs/12`）：严格复查推翻此前
> 「形态差异不算缺口」的误判，锁定 5 处残余缺口，全部纯 Dart（零 Rust / 零 DDL / 零协议）。
> 编号 G6–G10 为 `docs/12` 对齐清单口径（与下方品类对标批次的 G 编号互不相关）。

- **看板/表格补多选批量（G6）**：两视图补 `selectedIds`/`onToggleSelect`——选择态点卡/点行切选、勾选位换装选区指示、选中卡强调色描边，批量条/页头「已选 N 项」沿用列表档既有选区链（此前误注释「桌面看板无多选」，实则 `kanban-view.tsx:583` 有完整实现）。
- **长按菜单补「标记完成/未完成」（G7）**：共享任务操作抽屉补状态快捷项，列表档经覆写保留 ghost 退场 + 撤销本地语义。
- **行内星标/我的一天改恒显可点开关（G8）**：新原语 `OrbitRowToggle`（32dp 热区、tooltip 随态），对齐桌面 hover 开关钮的触控常驻化——未激活弱化灰、激活语义色；表格/矩阵同步（矩阵仅星标，桌面同口径）；切换 patch 纯函数 `buildFavoriteTogglePatch`/`buildMyDayTogglePatch`。
- **日历任务行长按菜单（G9）**：长按菜单从列表页私有实现重构为共享层 `logic/task_menu.dart`（13 项 + 日期/优先级/改项目/提醒/评论/标签各抽屉），五视图共用，删除走 destructive 确认抽屉；日历五类任务行全部接线。
- **日历补「周」档（G10）**：`CalendarViewMode` 四档（月历/周/议程/时间）——周档 = 周条（`CalendarFormat.week`）+ 本周 7 天按日分组列表（周一起始、跨月天不受月页裁剪），对齐桌面 `CalendarSubMode.week`。
- **行布局回归修复（G8 TDD 红→绿）**：恒显开关 +70px 曾把 360dp 窄屏任务行标题挤塌（横 Row 溢出、标题 0 宽）；对齐桌面结构将被动元信息归位标题列副标题 Wrap、右列只留截止日期 + 开关对，标题恢复 172px 零溢出；`docs/05 §4.5` 行规格随代码修订。
- **测试与文档**：`kanban_table_multiselect_test`/`row_star_myday_toggle_test` 新增、`task_menu_entry_shortcuts_test`/`calendar_screen_test` 扩展（TDD 先红后绿）；flutter 全量 899→906 绿 + analyze 零告警。`docs/12` 补第二批记录与回归修复留痕。

### 功能：待办品类对标空白点批次（G1/G2+G4/G5，2026-10-17）

> 依据《待办产品功能对标分析报告（2026-Q4）》识别的品类普遍空白点，
> 桌面端先行落地三项高价值能力（移动端对称项留后续批次，见 `docs/07` #81–#83）。

- **逾期一键顺延（G1）**：列表逾期置顶区块头加「顺延」下拉（顺延到今天/明天）——免逐条手动改期。共享纯函数 `rollover-overdue.ts` 只挑「逾期且未完成」行，目标日按本地日历日推进（跨月/年非固定 24h），时间语义沿用 `rescheduleDue`（保时刻/零点归 18:00）；写路径 `rolloverOverdueTasks` 乐观 patch + 失败精确回滚 + Ctrl+Z 撤销。纯函数 7 例 + 写路径 3 例。
- **今日上下文条（G2 情绪减负 + G4 容量规划）**：列表工具栏下新增「今日已达成 N 项」（把今天做成了什么前置为正向反馈）+「今日已排 X / 预算 Y」（超载/偏紧档色调提示，My Day 类功能普遍只回答「做什么」不回答「做得完吗」）。共享纯函数 `capacity.ts`（今日截止未完成时长合计、逾期不计归 G1 面；≥100% 归 over 警示档；`capacityHint` 双端统一措辞）；每日预算落 localStorage，未设只报已排量。capacity 13 例。
- **引导式周回顾向导（G5）**：「···」菜单加「周回顾」入口，三步引导（逾期处置→无日期排期→停滞唤醒）——每步列待处置任务 + 一键处理快捷动作（逾期档复用 G1 顺延；无日期档排今天/明天/下周；停滞档「动一动」唤醒），免逐清单翻找（GTD 周回顾产品化，OmniFocus Review 之外品类首个）。共享纯函数 `weekly-review.ts`（三组清单口径：逾期以今天零点为界/无日期/停滞阈值 7 天，可重叠去重）。weekly-review 6 例。
- **G6 提醒送达确认/升级链——有意不跟进**：经评估暂不立项（现有持续提醒已覆盖「响到完成」核心；升级链/跨端接管复杂度高且与本地优先低打扰定位有张力），见 `docs/07` #84。
- **移动端对称补齐（`docs/07` #86）**：G2+G4 今日上下文条（`logic/capacity.dart` 纯函数镜像 + `today_strip.dart` 挂列表页头下，预算落 LocalPrefs）+ G5 周回顾向导（`logic/weekly_review.dart` 纯函数镜像 + `weekly_review_sheet.dart` 三步弹层，页头 ⋮ 加「周回顾」入口）+ 预算编辑抽屉——全部纯 Dart（零 Rust / 零 DDL / 零协议），写路径走既有 `todoTaskUpdate`。flutter 全量 906→932 绿。
- 桌面 vitest 621 全绿；浏览器目检 G1 顺延入口/弹出/改期、G2+G4 渲染与数值、G5 向导全链（打开→顺延→步进→排期→完成关闭）均通过。

### 功能：移动端对齐桌面端（五项差距补齐，2026-10-16）

> 双端功能对齐专项（清单与差距见 `docs/12`）：逐项核对桌面已实现功能后，
> 补齐 5 处真实缺口，全部纯 Dart（零 Rust / 零 DDL / 零协议）。

- **列表面板补「存为视图」**：把面板当前筛选一键固化为保存的筛选器——面板「筛选」下方新增入口，映射 `filterToSavedConditions`（镜像桌面 `toolbarToForm`：状态丢 `undone` 伪档、优先级落 `priority_min`、标签落 `label_ids`、收藏视图落 `favorite_only`）→ 跳筛选器页自动开构建抽屉预填 → 命名创建落库；条件 JSON 白名单与桌面 `buildConditions` 同口径。
- **长按菜单补「设置提醒」**：相对档抽屉（`reminderPresets` 锚定截止/开始/时长，含「结束时」档）+「自定义时间…」→ 绝对时刻落库；对齐桌面任务菜单「设置提醒」，免进详情往返。
- **长按菜单补「添加评论」**：输入型底部抽屉（`onChanged` 取值，无 controller 生命周期负担）→ 评论落库；对齐桌面右键「添加评论」Dialog。
- **长按菜单补「修改标签」**：多选抽屉（勾选即建关联、取消即删，抽屉不关可连选）→ 刷新标签投影与详情；对齐桌面右键「修改标签 ▸」。
- **新建表单补「标签」「子任务」字段**：仅新建态出（桌面 `!task` 同口径）——标签勾选集 ∪ NLP 命中集去重挂载、子任务逐条建立（含模板预填合并），均「部分成功口径」单条失败不阻断保存。
- **测试与文档**：`save_as_view_test` / `task_menu_entry_shortcuts_test` / `form_labels_subtasks_test` 三组新增（10 例，TDD 先红后绿）；修 3 处测试夹具坑（表单主滚动容器定位 `Scrollable.last` 被输入框内层 EditableText 顶替、`scrollUntilVisible` 单向滚找不到已卸载目标、面板加长后条目需 `ensureVisible`）；flutter 全量 889→899 绿 + analyze 零告警。`docs/12` 新建清单与完成报告随代码落地。

### 功能：移动端对齐桌面端（九项，2026-10-16）

- **详情页截止编辑对齐桌面 `DueDateEditor`**：截止行点击由直接日期面板改为快捷档抽屉（一小时后 HH:mm / 今天晚些时候 22:00 / 明天 09:00 / 下周＝下周一 09:00，行尾时刻提示）+「选择日期和时间」含时分；自定义档选中**原样回填**毫秒、不再归一化零点——修掉「明天 09:00」被编辑成当天零点；`dueQuickIcon` 上收 `icon_map` 供详情与长按菜单共用。
- **详情页提醒删除加二次确认抽屉**：点叉先出确认（文案点名提醒时刻并说明后果），确认才删——对齐桌面提醒行 `ConfirmPopover`。
- **详情页页头补 `⋮` 任务操作弹层**：四动作对齐桌面详情标题行——我的一天（按当前态回显「加入/移出」）/ 收藏 / 复制任务（克隆后 toast 并原页替换到副本详情）/ 删除（二次确认，确认后返回列表；恢复走回收站）。
- **详情信息区补「进度」「完成时间」两行**：行序补全为 优先级/状态/项目/截止日期/开始日期/预计时长/进度/完成时间/重复；进度 `percent_done > 0` 显 `N%`（`Math.round` 同口径），完成时间取 `done_at` 口语化、空显「无」，均只读。
- **列表行元信息补「我的一天」**：`sunrise` 12px 旭日橙 `#F59E0B`（`OrbitAccents.myDayAmber`，与桌面 `MY_DAY_COLOR` 同源），仅 `my_day_date == 本地今天` 才亮、隔日自动退出；只读展示（写入口在详情页头与长按菜单，桌面同为展示位）。
- **看板/表格/四象限补提醒徽标与子任务进度**：`remindersByTask` 数据口三视图接通（`displayReminder` 同口径：未来取最近一条 / 全过期取最早一条，完成实例不警示）；看板卡脚注「铃铛 + HH:mm + N%」，表格标题列只读指示（星标/我的一天/进度）+ 截止格尾补铃铛，四象限行日期行尾铃铛 + 进度；进度统一 `0 < pct < 100` 才显示（并入列表/日历 0、100 均不显示的既有惯例）。
- **时间轴跨度档 1/3 扩至 1/3/7/14**：档名与档序收口模块常量 `timelineSpans`/`timelineSpanLabel`（日/三日/周/两周），空态主文案随档补「这一周」「这两周」——对齐桌面 `TIMELINE_SPANS`。
- **筛选抽屉语义对齐桌面**：优先级由「下限 ≥」五档下限改**等值七档**（无/低/中/高/紧急/立即处理，`t.priority === filters.priority` 同桌面 `task-filters.ts`）；状态档补「未完成」（完成位 `!done`，跨 pending/doing 的筛选伪档）、完成档双来源（done 位或 `status === 'done'`）；`TaskListFilters.priorityMin` 改名 `priority`；注：保存筛选器的 `priority_min` 下限语义不动（桌面 `saved-filter.ts` 本就是下限，两处是不同功能）。
- **长按菜单补「更换项目」**：四视图共用长按菜单在「复制任务」后新增入口，抽屉 = 未分组 + 各项目色点、当前项打勾（对齐桌面右键「更换项目 ▸」）；看板头部注释同步收正（原写「改项目/改状态」但菜单无此入口）。
- **测试与文档**：`detail_header_actions_test` 新增，菜单/筛选/时间轴/三视图卡面/列表元信息各补用例；修 `MockOrbitBridge.todoTaskList` 排序（`position` 是 REAL，按 num 比较）；flutter 全量 872→889 绿 + analyze 无问题。`docs/07 #79` 立项行、`docs/05 §4.2/§4.3/§4.5`、`docs/10 §A-4/A-5/B-2/§六/§七` 随代码修正。

### 功能：移动端对齐桌面端（三项，2026-10-16）

- **排序方向档**：`sortTasks` 增 `dir` 可选参（只翻转主键比较方向，回落键方向不变；due 档无截止恒沉底；manual 拖拽档忽略），缺省走 `baseSortDir` 各档默认方向表（due asc / priority desc / title asc / created desc，与桌面 `BASE_SORT_DIR` 同表）；页头 ⋮ 面板「排序方式」下新增「排序方向」行（手动拖拽档整行隐藏，行尾回显生效方向，就地展开升序/降序打勾；会话内存态与排序档同进退）。
- **长按菜单日期/优先级快捷行**：菜单顶部两行对齐桌面任务菜单顶部图标行——日期 = 快捷档抽屉（一小时后 HH:mm / 今天晚些时候 22:00 / 明天 09:00 / 下周＝下周一 09:00，行尾时刻提示）+ 选择日期和时间 + 清除截止（已有截止时）；快捷档为绝对时刻直接落库（`quickDateTimeOptions` 镜像桌面 `buildQuickDateTimeOptions`，不做保时刻换算；过 22:00 隐藏「今天晚些时候」）；优先级 = 六档色点单选，当前档回勾选态。`SelectItem` 补 `hint` 行尾灰字信息位。
- **表单/快捷新增「下周」语义修复**：表单快捷胶囊与快捷添加面板日期档由「今天 +7 天」改为「下周一 00:00」（`nextMondayMidnightMs`）——修掉周内错位（周四点「下周」原落到下周四），现与桌面 `buildQuickDateOptions.nextWeek`、批量改期、日历圆点改期、NLP 解析入口全部同口径。
- **测试与文档**：`task_logic_test` 三组扩展（排序方向 / 快捷日期档 / 下周口径）、`sort_direction_test` 与 `task_menu_quick_actions_test` 新增、`orbit_sheets_test` hint 渲染用例、form/quick_add「下周」落库用例；flutter 全量 851→872 绿 + analyze 无问题。`docs/07 #78` 立项行、`docs/05 §4.2/§4.5`（面板排序方向行 + 长按菜单行序）随代码修正。

### 功能：移动端对齐桌面端（七项，2026-10-15）

- **批量动作补全（对齐桌面动作全集）**：批量工具条动作集扩三项——**状态推进**（移入进行中/移回待办）、**我的一天**（加入/移除）、**收藏**（收藏/取消），达九项；一级动作横滑承载。双向动作的目标值一律由选中集当前态派生（4 个纯函数），已完成任务不因「移入进行中」被取消完成；撤销走反向补丁（`inversePatchOf` 按方向分措辞）。
- **详情页提醒补相对档快捷**：详情页「添加/编辑提醒」从直接日期面板改为两段式——先出相对档快捷（截止当天 9:00 / 截止前 1 小时·30·15 分钟 / 「结束时 HH:mm」，锚定上下文 dueDate/startDate/durationMinutes 经区块透传），末项「自定义时间…」进日期+时分单面板；与表单和桌面详情抽屉同口径，产物仍是绝对 `remind_at`（收口 `docs/07 #69`「移动端详情页仍走直接日期面板」）。
- **关联任务显示层对齐桌面**：关联行补对方任务标题（逐行单查、按 id 缓存、只补查缺行、失败不弹错——标题是增强信息）+ 类型中文标签与桌面 `RELATION_TYPE_LABEL` 同口径；桌面同步补 `related` 别名（2026-10 前移动端旧写入值）。
- **侧栏快捷视图补「未完成」**：8 键（枚举序在「全部」之后「已完成」之前，与桌面侧栏一致）；筛选 = 排除已完成，计数 badge/空态文案/图标（CircleDot）/语义色全套接上。
- **标签色板 8→10**：`labelPaletteHexes` 追加橙（#F97316）/靛（#6366F1）两色，逐色对齐桌面 `PRESET_10`。
- **表格视图补「时长」列**：七列概览（未设置显「—」占位右对齐保持列对齐）；表头首格改按 `OrbitCheckbox.minHitExtent` 布局盒占位，修掉表头与数据行列错位约 20px 的既有缺陷。
- **月历圆点改期 + 圆点溢出计数**：点按事件圆点选目标日（今天/明天/下周＝下周一/任意日）——桌面「拖拽圆点改期」的移动端形态（4dp 圆点触屏拖不精确，改为点按）；时间语义走 `rescheduleDueMs` 镜像桌面：原截止带时刻保留 H:M、零点/无截止归目标日 18:00、同日不写库。圆点 ≤4 +「+N」溢出计数；4dp 圆点外扩 10×16 隐形热区（不拦日格点按）。
- **测试与文档**：detail 提醒两用例改走新面板、`table_view_test`/`reschedule_due_test` 新增、`task_logic_test` 三组扩展；flutter 全量 851 绿 + analyze 无问题。`docs/07 #77` 立项行 + #53/#69 状态回写，docs/10 B-5/M2/一页结论、docs/05 §4.1/§4.3、docs/11 表格/月视图行随代码修正。

### 性能：下载链路零拷贝（内存专项 A13 第二拍，2026-10-14）

- **请求体/响应体统一 `Bytes`**：`HttpClient::get_with_retry` / `get_with_token` 与适配器 trait 的 `download` / `download_asset` / `download_with_token` 一律返回 `bytes::Bytes`——reqwest 的 `resp.bytes()` 本就是 `Bytes`，此前 `to_vec()` 为**每个**下载对象（数据分桶 / 清单 / 附件）多复制一份整包；附件是数十 MB 级，分桶与清单是小对象但每轮都要过一遍。
- **不复制的地方**：WebDAV 分片拼装由 `append(&mut part)` 改 `extend_from_slice` + 末尾 `Bytes::from(assembled)`（拼装是分片协议固有的复制，不再是额外的一次）；`push::read_remote_manifest_opt` 的回滚点原始密文改 `Option<Bytes>` 透传；`BasePathAdapter` 三个下载方法同步透传。
- **唯一的边界复制并注明**：`full_sync_backup_api::download_cloud_backup` 仍返回 `Vec<u8>`——备份字节要交给双端壳（Tauri 序列化 / FRB 传输）继续持有，属既有 API 契约，其中的 `to_vec()` 是边界转换而非链路内复制（已在代码注释写明）。
- **测试**：core lib 796 例、`sync_fault_matrix` 14 例（真 WebDAV / S3 适配器 + 零依赖假服务，覆盖条件写、分片通道与下载路径）全绿；桌面壳与 orbit-flutter 各自 `cargo check` 通过。

### 性能：push 行级增量装载（N52 第一拍，2026-10-14）

- **背景**：F41 把每轮 push 的代价降到「只重算脏桶」，但那只是省掉了重算与序列化——**装载没省**：每轮仍把整表存活行全量物化成 JSON 再逐桶比对，万级库每次同步都要为此产生数 MB 的行对象与 JSON。
- **落地**：桶扫描（`scan_local_buckets`）在脏桶集合之外**留存脏桶的全部存活行 uuid**（干净桶一份不留——整库 uuid 常驻会吃掉优化省下的内存）；`push::load_items_for_round` 以「脏桶 ∪ 与远端行数不一致的桶」为装载范围，经新增的 `db_loader::load_table_items_of`（分批 `IN`，每批 500 变量，兼容 999 变量上限的 SQLite 编译档）定向取行。**干净桶一行不取；无变化轮零装载**（`pushed_chunks`/`skipped_chunks` 语义不变：后者仍表示「与远端一致而未重算的分桶数」，只是判据前移到装载之前）。
- **保守分支**：force（rekey）轮、扫描不可用（水位线 ≤ 0 / 首次同步 / 扫描报错）、以及「行数已变但无脏行」的桶（回收站 purge 的物理删除或他端清理，此时手里没有该桶 uuid 清单）一律退回全量装载——宁可多加载一次，不可猜。
- **自检兜底**：装载后逐桶行数必须与扫描时的存活行数相符（`bucket_counts_match`），任一桶少行/多行/冒出意外桶即退回全量装载并告警。分桶载荷是**桶级快照**，少一行等于把他端行覆盖成子集，这是本优化唯一不可妥协的性质，故用自检把「省」与「对」绑在一起。
- **不做（结论修正）**：第六轮报告原先设想「换 change-log 表 / 加应用维护的 `bucket` 列」——本轮实测后修正：uuid 清单 + 定向 `IN` 已达成行级装载且零 schema 改动，不再需要 `bucket` 列；change-log 表只省下那次两列扫描（主成本已消），收益降为二阶，须与「每张表三条触发器」的漂移守卫同批，无排期。N39 的空桶候选集取 `live_counts`，本次判据不动，故不受影响。
- **测试**：`load_items_for_round_takes_only_needed_buckets`（装载范围精确到桶 + 两个保守分支 + force 轮）、`incremental_load_payload_matches_full_load`（**增量载荷与全量装载逐字节一致**，且脏桶内时间戳未变的行必须同载）、`dirty_uuids_retains_whole_dirty_bucket_only`、`load_table_items_of_takes_exactly_listed_live_rows`；`sync_fault_matrix` 14 例与 core lib 全量回归通过。

### 功能：应用内诊断分区（内存专项，双端，2026-10-14）

- **只读聚合 API**：新增 `orbit-core/src/api/diagnostics_api.rs`——库体积（`PRAGMA page_count × page_size`）、各表活行数（`is_deleted = 0`，顺序 = 同步白名单）、墓碑行数合计、附件本地缓存体积/文件数；**不 emit db-change、不进同步白名单**（AGENTS「只读聚合不进同步白名单」），附件目录取不到时降级为不统计（诊断页不该因权限问题打不开）。4 例单测（表清单对齐白名单 / 活行与墓碑分列且按增量断言 / 附件只数常规文件 / 目录缺失不报错）。
- **桌面**：新增 Tauri 薄命令 `diagnostics_cmd::diagnostics_snapshot`（附件目录与 `asset_cmd` 同源）+ `lib/tauri.ts` 包装 + 「设置 → 诊断」分区（本地存储与 WebView 运行时两类读数分栏，`performance.memory` 不可用时明写「当前环境不支持」而不是显 0；`diagnostics-format.ts` 纯函数 5 例单测）。
- **移动**：FRB `api/diagnostics.rs` + `DiagnosticsSnapshot` 本地镜像 + `OrbitBridge.diagnosticsSnapshot()`（Rust/Mock 双实现，mock 行数真算、体积给固定假值）+ `/settings/diagnostics` 整页（`OrbitPageHeader` + 整页 ListView，运行时档取 `ProcessInfo.currentRss`）+ 设置入口；widget 测试 2 例 + 格式化 1 例。
- **两端同口径**：读数来源与单位一致（字节/行数，格式化在 UI 层），均按需「刷新」重采而非常驻轮询——诊断分区自身不引入新的常驻开销。

### 性能：上传请求体零拷贝（内存专项 A13，2026-10-14）

- **请求体改 `Bytes`**（`sync_adapters/http_client.rs`）：`put_with_retry` / `put_conditional` 的 body 由 `Vec<u8>` 改 `bytes::Bytes`——每次尝试的 `.body(body.clone())` 从「整包复制」退化为「引用计数自增」。此前一次大附件单 PUT 在 4 次尝试下最多复制 4 份载荷。
- **所有权移交通道**：trait 新增 `upload_owned(path, Vec<u8>)`（默认退回借用版本，未覆盖的适配器行为与成本不变），`upload_asset` 入参由 `&[u8]` 改 `Vec<u8>`；WebDAV / S3 覆盖 `upload_owned`，用 `Bytes::from(Vec)` **零拷贝**接管调用方刚加密出来的缓冲区（借用的 `upload` 路径仍是「复制一次换 Bytes + 重试零复制」）。`BasePathAdapter` 同步透传所有权；两适配器的单 PUT 逻辑各自抽为 `put_object_bytes`，避免借用/移交两份拷贝漂移。
- **附件路径及时释放缓冲**（`cloud_sync/attachments.rs`）：上传的明文在加密后**立刻 drop**（原本跟着密文横跨整段网络上传），下载的密文在解密后**立刻 drop**（原本与明文一同活到 sha256 校验 + 落盘）。大附件峰值驻留由「明文 + 密文 + 请求体副本」降到「密文一份」。
- **明确不做（及理由）**：N40 原方案的「reqwest `stream` 流式下载到文件」对本项目无收益——附件是 AES-256-GCM 整包 AEAD，解密必须持有完整密文，真流式解密要手搓 GHASH（宁可不做）；真正的剩余项是 `download` 系列返回类型改 `Bytes`（省掉 `resp.bytes().to_vec()`），涉及 12 处实现 + 12 处调用，属独立批次。ADR 0010 §四对 A10/A13「指纹相等、零上传」归因信号的要求在本批不冲突：本轮只减内存复制，不改云端对象格式与上传判定。
- **依赖与测试**：新增直接依赖 `bytes`（1.12.1，本就随 reqwest 在依赖树内，无新下载）；`cargo test -p orbit-core --lib` 787 例、`sync_fault_matrix` 14 例（真适配器 + 零依赖假 WebDAV/S3，覆盖条件写与分片通道）全绿。

### 云同步：空桶清单收口（N39，2026-10-14）

- **问题**：push 的表索引以远端清单为底（防他端数据被孤儿化），本地把某桶的行全删光后条目**仍留在清单里**——他端（尤其新设备首同步）每轮都要下载这批陈旧行再靠墓碑删掉，云端对象也永久留着。
- **判据（逐行核对，不猜行数）**：新增 `push::bucket_fully_deleted_locally`——对「本机已无存活行」的分桶，下载并解密远端该桶（0x01/0x02 均兼容），要求桶内**每个 uuid 在本机都有 `is_deleted = 1` 的行**才剔除条目。行数比对不安全：远端 chunk 只记 `count/fp` 不知道 uuid，「本机该桶存活 0 行」既可能是本机删光，也可能是「他端刚推、本机还没拉到」，剔除即把他端存活行变成孤儿（该桶行全在墓碑索引里，所以全部核对通过时不可能丢存活数据）。
- **顺序约束与清单一致性**：对象删除放在**清单落定之后**（`gc::delete_orphan_chunks`，与墓碑回收同一模式）；剔除同样计入 `changed_any`，否则会出现「对象已删 + 清单仍引用」的他端 404。
- **成本上界**：每轮最多核对 `MAX_EMPTY_BUCKET_CHECKS = 8` 个桶；核对不通过的桶把当时远端指纹记入本地账本 `SyncState::undeletable_chunks`，指纹未变不再重复下载（`sync_state.json` 新增字段，`#[serde(default)]` 兼容旧账本）。
- **测试**：`push.rs` 新增 2 例（空桶剔除+对象删除，含「同桶仍有活行必须保留」对照段；他端未拉到行 → 保留 + 备忘不重复核对）+ 3 例测试助手复用；`cargo test -p orbit-core --lib` 787 例、`sync_fault_matrix` 14 例全绿。docs/03 §八 Push 步骤与账本字段、第六轮报告 N39 行同步更新。

### 文档：云同步观察项复核（N50 划线 / N39、N52 维持不做，2026-10-14）

- **N50 划线**：`manifest.prev.orsync` 存上一版旧 Key 密文的问题已随 F64（2026-10-01 第五批）收口——force 轮改写为**本版新 Key 密文**，回滚点有效性成立，用例 `force_push_tolerates_undecryptable_manifest_and_reencrypts_prev` 与 `rekey_overwrites_old_key_cloud_and_cleans_legacy_config` 锁定。第六轮报告表内此前未同步划线（同文「本轮未做」段落的「N36/N50 已随 F80/F64 顺带收口」即同一结论）。
- **N39「桶变空不清理云端活行桶对象」**：复核结论曾判「维持不做（判据必须与墓碑 GC 一并设计）」，同日改为**已落地**——判据取「逐行核对桶内 uuid 是否本机全已软删」，绕开了必须依赖 GC 的那条路（见上一条「云同步：空桶清单收口（N39）」）。
- **N52「行级增量 / change-log 表」维持不做，但已探明落地路径与两处坑**（写入第六轮报告表内，下次立项直接照此设计）：①用 SQLite 触发器逐表写变更表可自动覆盖全部写路径（含 merge 与回收站 purge 的物理删除），不必手工埋点；写入侧时钟契约已由 `generic_repo` 的 update 构造器集中保证（本轮实测确认）。②单落变更表**不消除主成本**——分桶载荷必须整桶重建，且 SQL 侧无法按「uuid 哈希桶」过滤（SQLite 无 sha256 内建），真正的行级增量需要一个应用维护的 `bucket` 列。③与 N39 咬合：N39 的空桶候选集取自 `scan_local_buckets` 的 `live_counts`，改用变更表推导时必须同步改写，否则该特性静默失效。故三处改动应作同一批设计，不挤进零散提交。

### 内存清账批：A7 去重集合有界化 + A11 墓碑水位线复核 + A12 V8 参数收口（2026-10-14）

- **A7 常驻集合有界化**（最后一组 `knownUnbounded` 登记）：双端提醒轮询各持一份「已通知去重集合」`(reminder.id, remind_at)`，只插不删、长驻会话单调增长。新增 core 纯函数 `orbit-core/src/bounded.rs::insert_bounded`（插入后收敛回上界，超限丢**最小**键——键有序，最小即最旧、其提醒行早被 `advance_fired_reminder` 处置；上界钳到 ≥1 保去重语义）＋ 5 例单测；移动 `crates/orbit-flutter/src/api/events.rs`、桌面 `notification_scheduler.rs` 改 `BTreeSet` + 常量 `NOTIFIED_REMINDERS_MAX = 5000`，双端共用同一份实现。去重口径不变（键带 `remind_at`，持续提醒顺延后再弹，docs/03 §五）。`perf-metrics/baselines.json` 的 `knownUnbounded` 据此清空（棘轮只降不升），`audit-unbounded --gate` 拦停违例 0 组、登记 0 组。
- **A11 墓碑水位线复核收口**（无代码缺口，结论入库）：判据已由 F52（第六轮）改为「所有设备 `last_pulled_at` 的最小值」，四条不变量各有用例钉住——设备数 < 2 归零、取最小值、`push_only` 不抬高水位线、任一设备从未 pull（含存量清单缺字段）归零；GC 的「先上传剔除过期条目的新清单、再删云端墓碑对象」顺序约束与「上一版清单已存在的桶才可回收」豁免都在 `cloud_sync/gc.rs` 模块文档内。剩余是**红线不是缺口**：设备注销（N15）会移出低水位线设备从而抬高水位线，ADR 0010 明示动它前必须先复核本判据。
- **A12 清掉残留 V8 堆上限参数**：`apps/desktop-tauri/src-tauri/src/lib.rs` 的 WebView2 附加参数删掉 `--js-flags=--max-old-space-size=512`，只留 `--disk-cache-size=52428800`（磁盘缓存 50MB 封顶）。依据：V8 老生代限额「治标且可能把 OOM 变成用户可见崩溃」，ADR 0006 §五已否决、ADR 0007 §四把「清存量参数」列为 A12 的全部职责；当初设它的动因（万级任务下堆只增不减）已由 A14 从源头消除，并有 `growth-curve.mjs` 门禁拦回退。
- **顺带登记当时仍不做的两项**（后续同批落地，见上「A13 附件缓冲零拷贝」与「应用内诊断分区」两条）：A13（附件零拷贝）当时维持第五轮 N40 结论；应用内诊断分区当时缺仓内规格。docs/09 的「未做且已知在下一波」清单随两批工作收敛。

### 性能：任务列表通道瘦行 DTO 收口（内存治理 A2，2026-10-14）

- **裁列**：`todo_tasks` 列表通道由 `TodoTask`（29 列）改独立瘦行 `TodoTaskListItem`（19 列），整体去掉 10 个「列表零消费」列——`uuid`、`repeat_after`、六个更细的 `repeat_*`（weekdays / end_type / end_param / from_done / month_mode / nth_week）、`deleted_at`、`version`。占位表达式只省值、省不掉键名（`"repeat_end_type":0,` 一行 20 字节），故走独立 DTO 而非 `NULL AS ...`（docs/09 §4.3 的既定路径）；桌面 IPC 与 FRB 桥两端的解码/对象分配同步变薄。
- **消费边界（全仓复核，修正文档旧口径）**：保留 `start_date`（桌面右键菜单提醒档、移动时间轴）、`repeat_mode`（移动列表/日历重复徽标判 `> 0`）、`created_at`（桌面 `sortTasks` 排序与 Logbook 分组、保存筛选器 `created_from`）、`description`（桌面搜索通道的本地收敛分支）——docs/09 §4.3 原「9 列零消费」把 `start_date` 误计入，本轮实测它有列表消费。被裁 10 列只在单行全列路径消费：`todo_tasks_get` / `todo_tasks_get_detail` / 回收站 / 同步 push-pull / 活动日志 / 事件载荷。
- **贯通**：core `business_api::list_todo_tasks` 换返回类型、`LIST_COLUMNS_TASKS` 列清单与 DTO 逐列对齐（keyword 通道走 `description` 真值分支——保住「按描述搜索」，服务端 LIKE 与本地下沉都要读原文）；桌面 Tauri `todo_tasks_list` 与 FRB `todo_tasks_list` 同名同口径；桌面新增 `TodoTaskListItem = Omit<TodoTask, 10 列>` 并把列表路径的共享纯函数与视图 props 全部收到该类型（读被裁列当场 tsc 报错，不再有「字段静默 undefined」的窗口）；移动端 `TodoTask.listRow` 统一回落被裁列默认值 + `_mapTaskRow` 直映 FRB DTO，mock 桥摘键同口径。
- **实测收益**（口径同 `perf-metrics/column-prune.mjs`：万行夹具走 mock 真实命令面 `JSON.stringify`）：瘦行 **3.41MB** vs 上一版形状（29 键）**5.22MB**，**每行省 181 字节、万行省 1.81MB（34.7%）**——10 列键名开销 ≈18 字节/列，与 docs/09 §4.3「值不要钱、键名要钱」的判断一致。
- **测试**：core 新增列清单漂移守卫 + 两档列清单差分（5 例）；桌面 `ipc-contract` ③ 改判「10 列不在行里」；移动新增瘦行契约例（列表回落默认值 vs 单条全列真值）；4 处原从列表行读 repeat 细节的旧用例改走单条通道。桌面 vitest 587 + e2e 57 + `cargo test --workspace --lib` 780 + 移动 826 全绿。

### 待办：子任务多层嵌套（M10 / B-4，2026-10-12）

- **数据层**：`0007` 迁移追加 `todo_subtasks.parent_uuid`（先例 0003 项目文件夹——树形父引用用**同步键 uuid** 而非 `parent_id`：自引用整数外键会死锁同步「父行先落库」定序，uuid 列随 `SELECT *` 载荷同步，零同步引擎改动）。限定**同任务内嵌套**（跨任务移动要牵动整棵子树 task_id 与 `_fk` 重解析，v1 明确拒绝）。
- **core 语义**：`validate_subtask_parent` 四类非法引用（自引用/跨任务/父不存在或已删/成环）一致拒绝；删除带走**整棵子树**（BFS 软删 + 逐行事件与历史）；promote 子孙**整棵随迁**（task_id 改挂新任务、直接子女提顶层）+ 新任务 percent 重算；重复任务的子任务树**拓扑序克隆 + parent_uuid 重映射**（树形随实例延续）；percent_done 口径不变（所有子孙同带 task_id，现有 COUNT 即全树聚合）。
- **双端 UI**：详情「子任务」区改树渲染（depth 缩进，容错与 project-tree 同源：悬空父/自引用/成环保底回落顶层）；每行「添加子级」内联输入、嵌套行「提到顶层」出口；删除确认带子树规模。新增双端纯函数层 `subtask-tree.ts` / `subtask_tree.dart` 各 14 例。
- **测试**：core +10 例（守卫 6/删除子树 1/promote 随迁 1/克隆保树 2，另 `subtasks_to_clone` 悬空父 1）、0007 迁移回填 1 例、桌面 vitest 587 例、移动 816 例，全绿。

### 桌面提醒 toast 登记表补手动划掉清理路径（2026-10-12）

- **修复残留**：`reminderToastIds` 原只在 snoozed/completed 事件与「完成」按钮删除条目，用户手动划掉常驻 toast 时不触发 delete，每划掉一个残留一项。补 sonner `onDismiss` 回调覆盖该路径（按钮关闭同样经 onDismiss 回调，幂等），并标 `bounded-by-data`。
- **登记表收口**：`activity-format.ts` 的 `TARGET_ACTIONS` 字面量枚举 Set 补 `bounded-by-data` 标记；两件均从 `perf-metrics/baselines.json` 的 `knownUnbounded` 摘除（棘轮只降不升），`audit-unbounded` 门禁维持 0 违例。

### 云同步：附件 hash 格式纵深防御（N51 收口，2026-10-12）

- **两个入口先拦 hash 格式**：附件 hash 是内容寻址的本地文件名（`{attachments_dir}/{hash}`）与云端对象键，异常值意味着内容寻址假设被破坏或对端数据被篡改。新增 `is_sha256_hex`（64 位小写 hex）纯函数校验，落点两处：`sync_attachments_pull` 下载前（单件记错不阻塞本轮，沿用错误隔离）、`read_task_attachment` 入口（壳层入参）。
- **口径不变**：内容正确性仍由既有 `sha256(decrypted) == hash` 背书校验兜底，本轮只补格式层纵深防御（N51，P3）。
- **测试**：新增 4 例回归——pull 拒绝云端列出的非法 hash（路径分隔符注入形态，有活跃引用也不得进入下载/落盘）、读取入口拒绝非法 hash、`is_sha256_hex` 正反 2 例。

### 修复：移动端测试种子任务 due 回归纯日期（2026-10-11）

- **CI 唯一失败**：时间轴空态用例随跑测时刻漂移——种子任务 due 原用 `now() + N 天`，而时间轴档按
  「块起点日」分桶，明天截止 −90 分钟的倒推块在 00:00–01:30 窗口会落回今天，把空态用例挤成有数据。
- **改法**：`apps/mobile-flutter/lib/data/api/mock_store.dart` 新增 `int dueIn(int offsetDays)`，按
  `DateTime(n.year, n.month, n.day + offsetDays).millisecondsSinceEpoch` 生成**纯日期**截止，
  与跑测时刻无关。
- **守卫**：`apps/mobile-flutter/test/calendar_screen_test.dart` 补「seed 任务 due 均为纯日期」断言，
  防止再退回「时刻参与分桶」。

### 桌面侧栏：小窗高度下整栏统一滚动（2026-10-10）

- **修复小屏幕侧栏内容被裁切且看不到滚动条**：旧结构快捷入口区（约 380px）不可收缩，
  小窗高度下会把项目区挤到 0 高（723×378 实测项目列表 viewport 0px、30 个项目行
  全部不可达），且项目列表的 Radix ScrollArea 滚动条是 hover 才渲染的悬浮条——
  用户感知「没有滑动条」。
- **整栏统一滚动**：侧栏根列改单滚动列（快捷入口 + 筛选器 + 项目列表一起滚），
  原生滚动条走全局滚动条标准常显可见；折叠窄条（w-12）同口径补滚动。
  取舍：「项目 +」标题与顶部「视图」头随内容滚走，不再钉住（docs/04 §7-⑥）。
- **回归测试**：新增 `e2e/sidebar-scroll.spec.ts` 三用例（小窗展开态末行可达 /
  滚动条全局标准不隐藏 / 折叠窄条末项可达）。

### 农历与节气表按天文历校准（2026-10-10）

- **农历月长修正**：lunarInfo 压缩表修正 1933 / 1996 / 2057 / 2060 四年的月长
  错位（原表闰月大小与相邻平月天数颠倒），典型症状如 1933 闰五月被算成 29 天、
  其后整月偏移一天。
- **节气表校准 + 越界修复**：sTermInfo 全表按天文历逐项校准（1900–2096，共
  197 项），修正 57 项节气日期（如 2013 立春误为 2/3）；1975 年行曾被抄短，
  解析时 `substring` 越界直接崩溃，已随校准修复；`termDay` 上界从硬编码年份
  改为按表长判定，2097–2100 查节气返回 null 而不再崩。
- **双端同源**：桌面 `lunar.ts` / `almanac.ts` 与移动 `lunar_calendar.dart` /
  `chinese_almanac.dart` 逐项一致（脚本比对 197 / 201 项全等）。
- **测试**：双端各补回归用例（1933 闰五月月长、1975 节气可解析、2013 立春、
  超表年份返回 null），桌面 573 例、移动 801 例全绿。

### 备份调度：`schedule_time` 改按本地时区解释（F89 修复，2026-10-10）

- **修复 F89（备份调度把用户填的钟点当 UTC 解释）**：`scheduler.rs` 目标时刻
  构造从 `Utc` 换成 `Local`，对齐 AGENTS.md「时间运算按本地时区」约定——
  「每天 03:00」现在落在本地 03:00（修复前 UTC+8 机器上实际 11:00 触发），
  「每月 15 日」不再漂到本地 14 日。跨日推进改为**日历日 +1**（naive 日期
  推进后再解析回绝对瞬间），DST 跳变当天挂钟不漂移 1 小时。
- **DST 口径**：春季跳变（用户填的时刻当天不存在，如 02:30 落在 02:00→03:00
  空隙里）→ 顺延到跳变后首个存在时刻，不漏备份；秋季回拨（同一挂钟时刻
  出现两次）→ 取第一次。
- **测试**：20 个既有用例的 `ts()` 构造函数改为按本地挂钟构造（输入与期望
  同口径，任何时区机器上结果一致）；新增 6 个用例——F89 复现 2 个 + DST 边界
  4 个（dev-dep `chrono-tz` 注入 America/New_York，脱离本机时区，替代原先
  「需实跑验证」的口径）。

### 维护：e2e 稳定性与搜索白名单卫生批（2026-10-06）

- **e2e 并发钉死**：Playwright 钉 `workers=3`（CI 用 2），消除并行度随机器核数漂移导致的假红。
- **恢复预览 spec 加 `test.slow()`**：该用例真走备份解包，默认 30s 超时在慢盘上不够。
- **搜索白名单只留实际建表的 `todo_*`**：删掉生活记录域 13 个永不建表的死分支——白名单是拼音索引
  台账守卫的输入，留着死分支会让守卫误以为「有表可索引」。
- **去蓝本化**：测试夹具与文档举例里的蓝本专名替换为本仓语义；`perf-metrics/baselines.json` 的豁免
  说明从「挂账」改为直接写明判据。
- 本批均为 chore / test，不改业务逻辑。

### 云同步：S3 / WebDAV 稳定性修复（2026-10-05，第七轮探查）

本轮在既有六轮探查（S1–S12 / P0–P1 / F22–F80）基础上做了一次针对性复查，
修掉 6 处功能/性能缺陷、1 处安全问题分类丢失、1 处凭据副本分叉、3 处数据
正确性缺口（其中 1 处为本轮新代码自查抓出的回归），另留痕 1 处需实跑验证才能
修的调度时区缺陷（F89），全部补了回归用例。
加密原语与 KDF 下限挂点复查后确认无缺口（4 处不可信来源入口全部已挂
`ensure_kdf_strength`），未做改动。

- **分片清理发散式删除（P0，性能）**：`delete_parts_dir` 的「首个 404 即停」
  分支**从未生效**——`delete` 走 `check_delete_status`，它把 404 当幂等成功转成
  `Ok(())`。结果一次清单不匹配的清理会真发约 10000 次 DELETE（3 片目录 =
  3 次成功 + 9997 次 404）。触发面是任一 ≥8MiB 附件的 rekey；坚果云这类
  约 1 req/s 限流的服务上会把同步挂住数小时，且全程持有同步互斥锁（后续入口
  一律 skipped）。上界改为由「云端旧清单片数 vs 本轮片数」推导，404 改为跳过
  而非收工（编号有洞不再留残片），10000 魔数删除。
- **控制面请求无总超时（P1，可用性）**：客户端只有 `read_timeout`，只覆盖
  响应体读取；「等响应头」这段不受约束。HEAD / DELETE / PROPFIND / MKCOL 与
  multipart 的 Create/Complete/Abort 全部裸 `.send()`，服务端接受连接后不回
  字节即永久挂起并一直持锁（后续同步全 skipped）。新增
  `HttpClient::control_timeout` + `send_idempotent`（幂等动词顺带获得
  瞬断重试；CreateMultipartUpload 刻意**不**重试，重发会多出孤儿分片）。
- **时钟偏差错误被降级（P1，误诊）**：`SyncError::ClockSkew`（S3
  `RequestTimeTooSkewed`，403）漏在 `From<SyncError>` 之外，落进兜底
  `Adapter`——于是「校时」被当网络抖动白等 2/4/8s×3，tag 报 network 引导
  重试，而正确处置是校系统时间。补变体 + `is_clock_skew` + `clock_skew` tag，
  `with_retry` 显式排除。
- **rekey 后回收站永久冻结（P1，数据）**：`mark_all_unuploaded` 无 WHERE，把
  已被 LRU 逐出（本地无文件）的行也置 `is_uploaded=0`；push 读不到文件即每轮
  产出一条常驻错误，`is_uploaded` 永不回 1，`advances_ledger()` 恒假 →
  `sync_configs.last_synced_at` 冻结 → 回收站物理清理（守卫线）永久失效。
  清理范围限定 `is_local_cached = 1`，`get_unuploaded` 同步加同一条件兜底。
- **WebDAV 列举与 S3 语义不等价（P1，兼容性）**：`list_all_files` 此前
  `Depth:1` 单层且 `name` 取 basename，与 S3 的递归 + 相对路径两维不等；
  引入二级嵌套即静默漏项（返回一份看起来正常的短列表）。改为逐层
  `Depth:1` 广度优先（`Depth: infinity` 被 Nextcloud 等默认禁用），`name`
  归一为相对路径；空 prefix 仍是单层探测（对着分享根递归会遍历用户整个网盘）。
  深度/条目数越限**报错而非截断**，与 S3 侧 F73 同口径。
- **S3 连接测试列举全桶（P2，性能）**：双壳连接测试传空 prefix，S3 侧会
  递归扫完整个桶并按 1000/页翻页才数出一个数字（1 万对象 = 10 次往返）。
  空 prefix 改为一页探测并如实记录「计数已截断」；非空 prefix（备份目录）
  仍翻完所有页，避免备份列表静默少文件。
- **备份调度把用户填的钟点当 UTC 解释（F89，已留痕未修）**：`scheduler.rs`
  全部用 `chrono::Utc` 构造目标时刻，`schedule_time`（"HH:mm"）被直接当作
  UTC 小时。触发侧比对的是绝对时间戳，所以**触发瞬间是准的**，错的只是钟点
  落在哪个时区：UTC+8 下「每天 03:00」实际 **11:00** 本地触发；UTC-5 下落到
  **前一天 22:00**，「每月 15 日」落到**本地 14 日**。这与 AGENTS.md 既有
  约定（本地时区日界）相悖——同步侧统计/日历都守这条，备份调度是仅存例外。
  **本轮只留痕不修**：正确修法要换 `Local` 并处理 DST 的「不存在/出现两次」
  两个分支，而该模块 20 个既有用例全部按 `Utc` 构造输入并断言精确时间戳，
  改语义须一并重写为时区无关且会引入非 UTC 机器上的偶发 DST 失败——需要实跑
  验证，不宜盲改。（已于 2026-10-10 修复，见上方「备份调度：`schedule_time`
  改按本地时区解释（F89 修复）」。）
- **全量恢复可被残包静默清空整表（F88，数据）**：恢复流程的 DELETE 阶段遍历
  `manifest.table_counts`，INSERT 阶段遍历 `decoded.table_data` —— 两个
  **互相独立**的来源。二者不一致时（包被截断损坏，或被人为构造）：
  - **清单有、JSON 没有**：该表被物理 `DELETE` 清空、一条都没插回去。而这条
    路径**不产生任何 error**（表存在、只是 JSON 缺失，既不进 `total_errors`
    也不影响 `success_count`），恢复照样报「成功」——**整表数据无声消失**。
  - **JSON 有、清单没有**：该表不会被清空，新数据叠加在旧数据上；撞上
    `UNIQUE(uuid)` 才报错，没撞就是重复行。

  新增自洽性闸门 `ensure_backup_self_consistent`，**在 `pool.begin()` 之前**
  判定（开事务再判就晚了，DELETE 已落库）。刻意不做「取交集」——那会让残包
  静默恢复成一份不完整的数据，用户无从察觉；宁可中止。只校验白名单内的表
  （非白名单名在两阶段都会被跳过，不构成数据风险）。合法备份必然自洽：导出侧
  在同一个 `Ok` 分支同时写入 `table_counts` 与 `table_data`，且表读取失败时
  直接**中止导出**而非产出残包。
- **递归列举遇到带空格/中文的目录名会整轮硬报错（F87，回归）**：本轮新加的
  WebDAV 递归里，「排除 Depth:1 响应中的目录自身条目」判定拿**未编码**的
  `self_href` 去比对服务端**百分号编码**回传的 `href`。目录名含空格或非 ASCII
  时两者对不上（`sub dir` vs `sub%20dir`），后果不是「多查一次」——自身条目
  被当成子目录排队，而 `visited` 每层多出一段就失效，一路撞穿深度上限变成
  整轮报错。顺带同源问题：`entry_basename` 的 href 兜底分支也该吃解码值，
  否则从 href 取到 `sub%20dir` 再拼 URL 会二次编码成 `sub%2520dir`，请求打到
  不存在的路径。抽出纯函数 `is_self_entry` 收敛判定并解码，两处共用一次解码
  （**不串联**：串联会把目录名字面量 `%20` 解成空格，href 原形是 `%2520`）。
- **行级合并失败会造成陈旧覆盖云端 + 坏记录永不重试（F86，数据）**：merge 的
  行级失败（单条 UPDATE 失败 / 冲突副本留档失败 / 记录非 JSON 对象 / 缺 uuid）
  只进 `merge.errors` 而**不**返回 Err，因此此前既进了 errors 又没进
  `failed_modules`。这会同时坏掉两条防线：
  - **push 侧**：`failed_modules` 是「跳过本表、防陈旧快照覆盖云端」的判据
    （P0-6）。某条远端更新的 UPDATE 失败 → 该行本地仍是旧版本 → 该表不在
    failed_modules → push 照常跑 → 整桶上传 → **云端新版本被旧行覆盖**。
    行级失败反而比整表失败更危险（整表失败至少被 push 挡住并下轮重试）。
  - **pull 重试侧**：函数末尾「按 failed_modules 回滚桶指纹 + epoch 不推进」
    这套强制重试机制**只对 failed_modules 生效**。行级失败不登记 → 桶指纹被
    记成已消费 → 下轮 `remote_chunk_fp == chunk.fp` 命中跳过 → **那批坏记录
    永远不会被重新拉取**，静默空洞且无任何重试。
  改为行级失败一并登记 `failed_modules`，两条防线同时恢复。
- 另有三处一致性收口：`put_part_once` 的 120s 魔数改由体量预算函数产出
  （原与单 PUT 的档位只是**碰巧相等**）；PUT 预算加 1.25× 显式余量（原按
  350kbps 假设取整，余量趋近 0，一次重传即可掐断健康传输，最坏挂起时间已在
  注释中写明）；`list_all_files` 的 trait 默认实现由「静默返回空列表」改为
  报错（2026-09-07 报告 P1-9，「未实现」伪装成「云端为空」是一条无声的
  数据覆盖路径）。
- **凭据两份副本在编辑路径上无声分叉（F84）**：桌面「保存同步配置」把口令
  回填进 DB（编辑既有配置时输入框为空，真值来自 DB），却让
  `write_config_file` 仍从原始输入取值写 `sync_config.json` —— 于是每次编辑
  都会把文件里的凭据清空而 DB 那份完好。移动端不写该文件，故仅桌面受影响。
  改为写入解析后的凭据/令牌。顺带说明：`sync_config.json` 的明文降级是
  ADR 0001 已裁决、PRIVACY.md 已披露的设计（Android 无钥匙串 CEK），本轮
  **不动**；文件侧目前只被读 `device_name`，不读凭据。
- 内存门禁：`dir_cache` 补 `bounded` 标记并改为 512 条 FIFO 淘汰（条目数随
  「≥8MiB 附件个数」单调增长且进程生命周期内永不回收），同步从
  `baselines.json` 的 `knownUnbounded` 摘除。
- 测试：`sync_fault_matrix.rs` 增三条网络级钉子（DELETE 放大、递归列举、
  连接测试只发一次 PROPFIND），单元侧覆盖错误分类透传、附件账本两态、
  黑洞服务器超时、CAS 重试、目录缓存有界性、分片清理上界、「空 prefix
  不下探」、F86 行级失败必须登记 `failed_modules`、F87 自身条目判定在
  百分号编码/非 ASCII/字面 `%20` 三类 href 下均成立且不误伤合法子目录、
  F88 自洽性闸门 5 例（自洽/空包放行、缺 JSON 拒、多余 JSON 拒、非白名单
  不误伤）。另修正 `tests/common` 夹具一处根列举 bug（`prefix="/"` 被拼成
  `"//"`，导致根目录一条子项都反推不出来）。

### 移动端时间轴：长按拾起拖拽时段（2026-10-05）

- **长按 500ms 拾起后纵向拖动改时刻**：与列表重排同款手势仲裁，长按获胜前
  整页滚动/横滑翻月照常，拾起后接管位移，滚动手感零变化；15 分钟吸附，
  落点夹在当日内（块完整落进这一天）。
- **落库口径与桌面逐字一致**：显式排程块改 `start_date`；由截止倒推的块
  **只改 `due_date`**（起点 + 时长），不种 `start_date`（否则任务从「截止收拢」
  漂移成「显式排程」）；半格内位移吸回原格则不写库。
- **刻意不做横向跨天与底边 resize**：移动端日维度是竖向堆叠，跨天需拖过整日
  高（手指出屏）且跨天属月历/议程档职责；改时长走表单既有 8 档抽屉。
- 拖拽中实时回显吸附后的新起点。纯 Flutter 手势 + 镜像纯函数，零 DDL、
  零同步面。收口 docs/07 #74「拖拽手势留独立批次」。

### 移动端时间轴：页内第三档「时间」（2026-10-05）

- **页内视图档由两档扩为三档**：月历 / 议程 / 时间，入口改为**档位抽屉**
  （三选一无法用二元切换钮表达，按交互约定走底部抽屉）。
- **24 小时时段网格**（新增原语 `orbit_timeline_day.dart`）：整点刻度列 +
  网格线 + 时段色块（项目色竖条、重叠自动分车道）+ 当前时刻红线，
  点按进详情；带时长的任务按「显式开始优先 / 截止倒推」起算，纯日期任务
  不出块（属日格不属时段）。
- **跨度 日 / 三日**；数据源按**时段起点日**分桶，显式排程块不会被截止日期
  过滤掉。
- 时长已有字段直接消费，零 DDL、零同步面。**拖拽手势见上一条**
  （已独立落地）。

### 时间轴时段拖拽 + 多日/多周跨度档（2026-10-05）

- **拖拽改排程**：按住时段块竖移改起点、横向跨列改日、拖底边改时长；
  15 分钟吸附，跨列落点夹在面板边界内（不产生跨周落点）。
- **落库口径分三种块来源**：显式排程写 `start_date` + `duration_minutes`；
  由截止倒推的块**只改 `due_date`**（起点 + 时长），不种 `start_date`；
  纯日期任务不渲染块，也不会被拖拽臆造出时刻字段。
- **多日 / 多周**：时间档新增跨度档 **日 / 三日 / 周 / 两周**
  （一维覆盖 TickTick 日/三日/周视图），列头、标题区间、初始滚动与空态文案随跨度自适应。
- 纯前端 + 既有写库路径，零 DDL、零同步面。移动端时间轴同日闭环
  （页内第三档 #74 + 拖拽手势 #75，见上）。

### 重复规则月高级语义：每月第 N 个星期 X（2026-10-05）

- **新增两列**（`0006_repeat_monthly_nth.sql`，`NOT NULL DEFAULT 0` 存量零迁移）：
  `repeat_month_mode`（0=日号 / 1=第N个星期X）+ `repeat_nth_week`（1-5 / 6=末）。
  星期几复用 `repeat_weekdays` 单 bit（月档多选无意义，引擎取最低位）。
- **引擎分支**：第 N 个不存在时**跳过该月**而非截断（截断会把「第 5 个」
  偷换成「末个」）；时刻沿用锚点本地时刻；非法配置回落日号语义，序列不断。
- **双端 UI**：月档加「日号 / 第几个星期X」二选一 + 序数 chips + 单选星期
  chips（桌面表单/详情抽屉、移动重复编辑抽屉）；徽标、「下次具体日期」预览、
  活动轨迹规则快照同步渲染。收口 docs/07 #34「月末高级规则留后续」。

### 筛选器维度扩展：十四键（2026-10-04）

- **白名单 7→14**：截止区间 `due_from/due_until`（绝对毫秒，左闭右开）+
  创建/完成下限 `created_from/done_from`（未完成恒不命中 done 维）+
  存在三态 `has_reminder/has_attachment/has_open_subtask`
 （true 仅有 / false 仅无）。
- **只读存在旗标投影**（零 DDL、零同步面）：core 新增
  `task_attachment_flags` / `task_open_subtask_flags`，桌面两命令 +
  移动 FRB 双桥 + 双端缓存（写事件精确失效）。
- **双端构建器**：桌面日期区间 + 创建/完成下限 + 存在三态 chips
  （区间与窗口/逾期互斥）；移动端日期行 + 三态单选 + 条件摘要短语。
  顺手收敛移动端 `label_ids` 静默忽略的双端口径漂移。

### 看板自定义分组：对标 TickTick 看板多维度分组（2026-10-04）

- **分组由两档扩为五档**：项目 / 状态 / 优先级（P5→P0 固定六列）/
  标签（有任务标签各一列 + 未贴标签，多标签按最小 id 单归属）/
  截止日期（逾期 · 今天 · 本周 · 以后 · 无截止日期五桶）。
- **桌面跨列拖拽改归属**：优先级档改 priority；标签档换主标签
  （删源挂目，其余标签不动）；截止档改期到桶代表时刻
  （昨天/今天/+3 天/+14 天 18:00，恒落自家桶）。
- **移动端展示性分组**（看板本就不支持跨列拖拽，改归属走长按菜单）；
  非项目分组卡片补项目名。纯双端 UI + 共享纯函数，零 DDL、零同步面。

### 结束时间提醒预设：对标 TickTick end-time notification（2026-10-04）

- **提醒相对档组首新增「结束时 HH:mm」一键项**：`start_date` 带时刻 +
  `duration_minutes > 0` → `start + 时长`；否则 `due_date` 带时刻 → `due`
  本身；否则无此项。**不套用默认 30 分钟**——通知是动作时刻，不能按
  时间轴渲染占位凭空捏一个结束点。
- **双端口径逐字一致**：桌面 `reminderEndMs`（`lib/quick-dates.ts`）/
  移动 `reminderEndMs`（`task_logic.dart`）；带时刻判定收敛
  `lib/date-utils.ts` 单一出口 `hasTimePart`。
- **桌面四入口**：详情抽屉提醒区、任务表单编辑态（打开时快照）、右键
  设置提醒（顺手补其缺失的相对截止档）、快捷新增；**移动端表单**
  `_pickReminder`（编辑态保留真实时刻则出现）。产物仍是绝对 `remind_at`，
  走既有提醒到期通道，零 DDL、零同步面。

### 日历时间轴档：M9 时间轴阶段二（2026-10-03）

- **日历新增第五档「时间」**：整幅 7 列（周一→周日）× 24 小时网格，任务渲染为时段色块，
  对标 TickTick Timeline。时段起算口径：任务 `start_date` 带时刻 → 直接作块起点；
  否则 `due_date` 带时刻 → 按截止**倒推 due − 时长**；纯日期任务不出块
  （仍归月/周档日格）。未设时长的带时刻任务给默认 30 分钟最小可视块。
- **重叠分车道**：同列同时段任务贪心分栏并排（`assignLanes` 纯函数），不再互相遮挡；
  跨零点倒推贴顶渲染、跨午夜截断，完整时段走悬停提示。
- **今天列**：主色日期徽标 + 浅底 + 当前时刻红线（60s 步进）；初始滚动锚定当前时刻
  上一小时半（无今天列落 7:00）。块色取项目色（16% 底 + 左边条），点击块进详情抽屉，
  完成态弱化划线。
- 布局口径全部纯函数化（`shared/time-block.ts`，14 用例）；移动端时间轴与
  时段拖拽均已同日补齐（见上，docs/07 #74/#75）。

### 任务预计时长：M9 时间轴阶段一（2026-10-03）

- **任务可记录预计耗时（分钟）**：`0005_task_duration.sql` 给 `todo_tasks` 加可空列
  `duration_minutes`（NULL = 未设置；可空而非 NOT NULL DEFAULT 0——云同步 merge 是列驱动，
  对老版本设备载荷缺失字段绑 NULL，NULL 与「清空时长」语义一致无回填歧义；
  `todo_tasks` 已在同步白名单，新列随行同步、零同步引擎改动）。
- **双端编辑**：桌面任务表单新增「预计时长（分钟）」数字字段（空 = 不设置）；移动端表单
  新增「预计时长」行 → 常用档位单选抽屉（15/30/45 分钟、1/1.5/2/3 小时、不设置，
  对标 TickTick）。详情页（桌面属性网格 / 移动信息区）同步展示。
- **双端行内徽标**：列表行元信息与移动任务行右侧图标列新增时长徽标（时钟图标 +
  紧凑文案）；时长格式化双端同口径纯函数（`45m` / `1h30m` / `2h`，未设置不显示）；
  桌面表格视图扩为七列（截止与优先级间插「时长」列）。
- **克隆/复制语义**：重复任务生成下一实例与「复制任务」均透传时长；「子任务转任务」
  有意不带时长（子任务无时长概念）。
- **存量库零影响**：增量迁移原地完成，老任务行回填 NULL，语义零变化
  （`migration_incremental_upgrade` 新增回填守护用例）。
- 时间轴/时间块视图（周/日档 + 拖拽时段）为 M9 阶段二，待启动
  （docs/07 #67 / docs/10 B-2 / docs/11 M9）。

### 云同步：第六轮卫生批落地与 typecheck 回绿（2026-10-02）

- **F80 十四分项落地**（40 文件）：正文口径见下条「云同步第六轮盘查：剩余 9 项全部收口
  （2026-10-01）」的卫生批次条目；本批是把该清单真正落到代码——新增
  `crates/orbit-core/src/db/migrations/0004_sync_session_token.sql`，`crypto/mod.rs` 删掉
  legacy 确定性 nonce 附件路径（−116 行），`s3_adapter.rs` / `webdav_adapter.rs` /
  `sync/engine.rs` 随 STS 令牌与附件列举去重同步改动。
- **S3 STS 会话令牌贯通**：`sync_configs.session_token` 新列 + SigV4 canonical / signed headers
  与请求头三处携带 + 双端配置契约字段，留空沿用已存值（临时凭据过期不再整轮 403）。
- **处置记录**：`docs(sync)` 补第六轮第五批处置记录（F56 / F64 / F66 / F75 / F76 / F77 / F78 /
  F80 / F81）。
- **typecheck 回绿**：桌面拖拽回调补 `DragEndEvent` 显式标注，`tsc --noEmit` 恢复绿。

### 云同步第六轮盘查：剩余 9 项全部收口（2026-10-01）

至此第六轮报告 P1/P2/P3 全部编号清零。

- **条件写先补齐父目录（P2/F56）**：WebDAV `upload_conditional` 与普通 `upload` 同口径先
  `ensure_directory`。此前父目录链缺失时服务端回 409 AncestorsNotFound，被「带前置条件的
  409 → 前置条件不满足」折叠分支折成 CAS 失败，调用方反复重读重试直至报「并发冲突重试 N 次」，
  真实成因（目录缺失，可自愈）被掩盖，清单永不落盘。
- **rekey「以本机为准」真正可达，旧 Key 密文残留清除（P2/F64）**：处置时以临时探针实证
  「云端非空时 rekey 第一步读清单即报 KeyMismatch」——v2 改密 / v1→v2 迁移 / KeyMismatch
  恢复三场景的覆盖此前根本不可达。现 force 轮容忍清单解不开（按空清单起步、并发令牌保留供
  条件写覆盖）；force 轮索引不再以远端清单为底（「远端有、本机无」的桶条目指向 rekey 不重加密
  的旧 Key 密文，保留即混合态）；`manifest.prev` 改存本版新 Key 密文（原样另存上一版 = 旧 Key
  残留 + 无效回滚点）；rekey 后清理老版本遗留的根目录 `crypto/config`。
- **密钥材料换手前 zeroize 原地覆写（P2/F66）**：引入 `zeroize`，`SyncCryptoService` 的
  Data Key 与缓存密码在锁定/替换前显式擦除——直接 drop 只把内存标记回收，密钥字节仍留在
  已释放内存里（堆复用 / core dump / swap 可旁观）。
- **asset 三方法收口为 trait 默认实现（P3/F75）**：S3 与 WebDAV 各自一份逐字相同的拷贝删除，
  `BasePathAdapter` 的覆盖保留（base_path 语义唯一落点）并补注。
- **退出同步的外层超时随空闲窗走（P3/F76，移动端）**：`waitForIdleMs=15000` 的空闲等待窗此前
  永远被恒 6s 超时截断，且超时路径直接跳过业务缓存失效——本轮已拉到的数据不刷新 UI。
- **两端契约与 mock 口径对齐 core（P3/F77）**：`SyncResultJson` 两端补 `conflicts`（S28 冲突
  裁决数，core 一直下发、两端壳都未解析）；mock 桥与 core 同口径填 `changedTables`；mock 同步
  历史 `scope='all'` 对齐 core（三种增量类型并集而非「不过滤」），sync_type 真值修正（此前移动端
  标签映射与 mock 种子用的都是臆测字符串，真数据永远落不到标签上）；桥层默认值双端对齐；移动端
  on-change 推送遇密钥失配不再静默，弹恢复引导（对齐桌面端行为）。
- **403 时钟偏差不再误导为密钥错（P3/F78）**：S3/OSS 的 `RequestTimeTooSkewed` /
  `RequestExpired` 与真签名错共用 403，现按协议错误码分流为独立 `ClockSkew` 变体——文案直接
  给出处置方向（校准系统时间），不再引导用户乱改 AccessKey / 重新解锁同步密钥。
- **卫生批次 14 分项（P3/F80）**：DB Key hex 不再穿过 webview（Rust 进程内暂存，解锁/初始化/
  迁移三命令改编排式调用）；`MasterAuthMeta` 去掉 `Debug` 派生（防包装密钥进日志与 core dump）；
  数据库加密迁移失败清理半成品明文 tmp；备份删除前校验命名规范（防误传路径删任意文件）；
  `download_crypto_bundle` 404 语义对齐同族 API；配置加密存储去掉无条件二次写；删除无调用方的
  legacy 确定性 nonce 附件路径；分片清单头加版本字段（防新客户端头被旧客户端静默误解析）；附件
  列举并集去重去掉 O(n²) 探测；确定性 nonce 有效熵文档口径修正（48-bit，非 96-bit）；
  `validate_config` 拒全空白 endpoint；**S3 STS 会话令牌贯通**（新增 0004 迁移
  `sync_configs.session_token`，SigV4 canonical/signed headers 与请求头三处同步携带，两端配置
  表单与契约字段齐备，留空沿用已存）。
- **移动端日志落地（P3/F81）**：`orbit-flutter` 经 `#[frb(init)]` 钩子在库加载时安装
  `android_logger`（logcat，级别对齐桌面端 Info）——此前 core 侧全部 `log::*`（含 F35/F37
  「失败改 `log::warn!`」的成果）在移动端静默丢弃，排障只能靠 stderr。F71 保留的一处
  `eprintln!` 顺势改回 `log::error!`，两端日志口径一致。
- 回归：`cargo test --workspace` 全绿；F56/F64/F77/F78/F80（空白拒绝）均以「临时回退修复点 →
  用例立即红 → 恢复」验证过用例有效（F64 处置中的前置阻断以临时探针用例实证后转为正式回归）；
  F66 的 zeroize 效果在 Rust 语义内不可观测，以行为钉子用例保锁定语义；FRB codegen + fmt 复跑
  diff 为空；flutter analyze 零问题；桌面 vitest 487 全绿。详细清单与逐项证据见
  `docs/同步功能第六轮全面盘查报告-2026-09-30.md` §八。

### 云同步第六轮盘查：三条 P1 + 十条 P2/P3 收口（2026-09-30）

- **失败轮次不再推进增量水位线（P1）**：`push_all_impl` 引入 `round_clean =
  failed_modules == 0`，仅干净轮次才写 `last_pushed_clock_ms`（「无变化」早退分支同样只
  在干净轮次落盘）。此前单次限流/瞬断后，**行数不变的编辑**（改标题、勾选完成等）会
  因为水位线被推进而永久漏传云端，且后续轮次一路报「成功」——静默数据丢失且不可自愈。
- **rekey 不再产出密钥混合态（P1）**：`push_all_force_full` 新增
  `require_all_tables_ok`，任一分桶上传失败即**在写清单之前**中断。此前部分表失败仍会写入
  「已换成新 Key」的清单，导致云端出现「新 Key 清单指向旧 Key 分桶」，全体设备（含本机）
  一律 `KeyMismatch`。
- **清单 CAS 在弱 ETag 服务端可用（P1）**：`get_with_token` 改走与列举侧同源的
  `normalize_etag`——剥掉 `W/` 弱校验前缀、空 ETag 归 `None`。此前弱 ETag 的 WebDAV
  服务端上 `If-Match` 恒不匹配，合并重试耗尽后**清单永不落盘**。
- **S3 签名与请求 URL 统一按 AWS UriEncode 编码（P2/F51）**：`s3/url.rs` 新增
  `uri_encode`，`build_url` 成为唯一编码点。此前路径裸拼进 URL 由 `Url::parse` 按 WHATWG
  规则归一：`base_path` 含 `#`/`?` 时路径被**截断到另一个对象**，含 `+`/`=`/`[` 时
  canonical URI 与 AWS 重算结果不符 → 整包 403 `SignatureDoesNotMatch`。
- **墓碑回收水位线改用「已拉取位置」（P2/F52）**：`DeviceCheckpoint` 拆出
  `last_pulled_at`（水位线只取它），pull 成功路径回写；只推送不拉取的设备不再抬高水位线。
  同时修掉「本轮刚写入的墓碑分桶在同轮被回收」的窗口（`prune_expired_tombstones` 增
  `already_known` 过滤 + 按 `(table, bucket)` 精确回收）。
- **合法清空全部数据可以上云了（P2/F53）**：空数据覆盖守卫前置「本地留有软删墓碑 ⇒ 合法
  删除」判据。此前「逐条软删清空」被误判为删库重装而阻断 Push，删除永远传不到云端，下一轮
  pull 又把远端活行拉回来——用户看到的是「删了还会自己回来」。
- **全量备份导入后失效同步账本（P2/F54）**：导入提交后清 `sync_state.json` 并重置激活配置
  的 `last_synced_at`，与「断开同步」同口径。此前恢复出的行 `updated_at` 早于旧水位线、
  桶内行数又与远端一致时被判「干净」而漏推；陈旧守卫线还会让恢复出的软删行被提前物理清理。
- **部分失败不再谎报「同步完成」（P2/F55）**：表级错误隔离产生的 `Ok` 但 `errors` 非空的
  轮次，在 `Done` 帧之后补发一帧带摘要的 `Error`（最多列 3 条）。此前 UI 说「同步完成」、
  历史表说 `failed`，而后台调度路径不把返回值交给 UI，用户唯一可见信号就是进度帧。
- **两处 KDF 迭代下限补挂（P2/F62、F63）**：`rotate_key` 与 `unlock_master_auth` 补
  `ensure_kdf_strength`。本地 meta 文件属不可信来源，此前被篡改降迭代即可解锁 / 把整套云端
  密文重新包到降级强度的密钥下。
- **错误信息与提示方向修正（P2/F67、F68）**：MKCOL 深度超限 arm 改走脱敏（credentials 不再
  进错误串，F34 收口）；附件上传读文件改 `match`，区分「读取失败（带 IO 原因与路径）」与
  「内容为空」——IO 故障不再被吞成「文件为空」把用户引向错误排查方向。
- **明确可重试的状态码不再放弃（P3/F79）**：`from_http_status` 增 `408` / `425` 可重试 arm。
- **WebDAV 存在性判定改按状态码（P2/F57）**：新增 `remote_exists`（只看 HEAD 状态码），
  `exists` 两处判据改走它。此前复用 `remote_file_size`，服务端对 HEAD 不回 `Content-Length`
  （部分实现如此）时返回 `None` → 存在的对象被判「不存在」，后果不是报错而是**静默走错分支**：
  附件差集每轮空跑重传、首传三分叉探测误放行、pull 活跃引用判定失真。
- **分片目录清理不再「清一半就继续」（P2/F59）**：`delete_parts_dir` 改为**先删清单**再尽力删
  分片，清单删除失败即上抛；逐片「大小相等即跳过」的续传判定加 `reusable` 前置（只在清单已
  证明目录同源时启用）。此前 rekey 后（同一明文跨 Data Key 的密文长度必然相同）陈旧分片会被
  整片跳过，写出「清单声明本轮密文、目录里却是旧密文」的对象 → 读侧拼装 sha256 校验永久失败，
  每轮重试都被同一判据（`retryable: false`）拒掉。
- **普通 PUT 发送阶段首次有超时（P2/F60）**：按请求体大小给 per-request 总超时（每 5MiB 给
  120s，小体量下限 120s，8MiB 单 PUT 为 240s）。此前只配了 `read_timeout`（仅覆盖响应体读取），
  服务端接受连接后停止读取时 socket 写阻塞、PUT 永不返回——整轮同步挂死并一直持着同步互斥锁。
- **WebDAV 路径按 RFC 3986 编码（P2/F61）**：`build_url` 对路径做百分号编码，复用 S3 的
  `uri_encode`（同一实现，避免两协议在「哪些字符必须 `%XX`」上漂移）。此前路径裸拼进 URL，
  `#` / `?` 处截断成 fragment / query → 请求打到**另一个路径**上且状态码看着正常。
- **全量备份导出不再静默丢掉整张表（P3/F71）**：导出循环区分「表不存在（迁移前旧库）→ 跳过
  并记 warn」与「表在但读取失败 → `log::error!` + 中止导出」。此前一律 `eprintln!` 后
  `continue`，出口仍是一份「成功」的备份：文件名、大小、云端上传、`sync_history` 全部正常，
  唯独缺一整张表的数据——用户要等到用这份备份恢复时才发现，而 `keep_latest` 很可能已把上一份
  好备份删掉。同步域壳层残留 `eprintln!` 一并收口（桌面改 `log::*`；移动端一条**刻意保留**，
  因为 `orbit-flutter` 未安装任何 logger，改为 `log::*` 等于删掉该端唯一输出通道，另记 F81）。
- **备份导入不再信任文件自述长度（P2/F65）**：`decoder` 新增 `MAX_ENTRY_BYTES`(512 MiB) /
  `MAX_TOTAL_BYTES`(2 GiB) 与 `read_entry_bounded`，去掉 `String::with_capacity(file.size())`。
  ZIP 中央目录里的 `size` 是随文件进来的元数据：伪造成 8 GiB 时旧代码第一行就发起 8 GiB 分配
  （分配失败即进程中止），即便报得小也会无上限读到内存耗尽；总量上限另防「每条都不越界但条数
  极多」的 ZIP 炸弹。越界判定按「多读 1 字节」实现，等长条目不受误伤。
- **撤销主密码元数据不再可能写出半截文件（P2/F69）**：`save_master_auth` 改走
  `fs_util::write_atomic`（同目录 tmp + rename）；`load_master_auth` 解析失败（含非法 UTF-8）
  先留证 `.corrupt-*` 再上抛明确错误。留证用**复制**而非既有 `quarantine_corrupt_file` 的改名：
  `master_auth.json` 的存在性本身就是状态机输入（`has_master_auth()` 决定是否显示解锁页、
  `master_auth_init` 是否拒绝重复初始化），改名会把「损坏」读成「未设置主密码」，从而放过
  重新初始化——那会生成全新 DB Key，旧加密库再也打不开。
- **同步合并不再把类型漂移静默写成 NULL（P2/F58）**：`merge` 批量 INSERT 的
  `normalize_value` 失败由「折成 `Value::Null`」改为上抛（与同文件 UPDATE 路径同口径）。
  此前「对端把 `deleted_at` 序列化成本地化日期串」这类漂移会把可空列静默写成 NULL——不报错、
  不进 `sync_conflicts`，而 version 已随本轮合并推进，用户只看到「字段同步后凭空被清空」
  且查无线索。
- **桶指纹不再把嵌套同名业务字段当同步元数据（P3/F70）**：`canonicalize_value` 增 `top_level`
  形参，`updated_at`/`id` 白名单与 `_fk` 外键排除**只在顶层记录生效**（递归分支传 `false`）。
  嵌套对象（JSON 列里存的 `{"id":…,"updated_at":…}` 快照）里的同名字段此前被静默摘掉，后果是
  **少算而非多算**：嵌套内容怎么改桶指纹都不变，下一轮 `bucket_is_unchanged` 判「干净」直接跳过，
  那部分编辑永远传不上云端且每轮报成功。原实现把排除写在递归分支内，与本函数文档「仅作用于顶层
  Object」自相矛盾。
- **分片 ETag 不再被当成并发令牌归一化（P3/F72）**：`put_part_once` 改 `trim()`（只去首尾空白、
  保留引号），`complete_multipart_body` doc 明确入参必须是 UploadPart 响应头原文。协议要求
  CompleteMultipartUpload 清单里的 Part ETag 与 UploadPart 回传值**逐字节一致**，剥引号会被
  严格校验的服务端以 `InvalidPart` / `MalformedXML` 拒绝整份清单——而分片此时已全部传完，
  重试代价是整文件重传。归一化那套（剥 `W/` 与引号）服务的是**并发令牌比较**，与「回传服务端
  回执原文」是两件事。
- **S3 列举不再把半页当成完整列举（P3/F73）**：`parse_list_objects_xml` 解析 `<IsTruncated>` 并
  落到 `ListPage.truncated`；空 `<NextContinuationToken/>` 归 `None`（空游标不是游标）；
  `IsTruncated=true` 却拿不到游标时**直接报错**。此前 `IsTruncated` 从不解析，适配器在 `None`
  分支 `return Ok(entries)` 把半页当完整列举（pull 拉不到第 1001 个附件、push 按「云端缺文件」
  误判）；空游标则让服务端按「无游标」重发第一页，条目重复堆积直到 1000 页上限才报错。
- **WebDAV 列举不再丢掉「存在但属性取不到」的资源（P3/F74）**：`propfind` 支持 RFC 4918 的
  `(href, status)` 形态（`<status>` 直属 `<response>`，无 propstat 包装）。此前只在 `in_propstat`
  时记录 status，该形态下 `merged` 恒 false → **整条被丢**，存在的资源从列举结果里消失
  （`url_exists` 判「不存在」、`list_assets` 少对象）。资源级非 2xx 仍按「不存在」剔除，
  F31 口径不回退。
- 回归：`cargo test --workspace` 全绿（orbit-core 新增用例含 F48/F49/F50/F51/F52/F53/F57/F59/F60/F61
  与 F58/F65/F69/F71、F70/F72/F73/F74 的定向用例；F59 因附件差集会「看见」分片目录而无法在集成级构造，改用适配器内的最小内存
  WebDAV 假服务直测 `upload_asset_parts`；F58/F65/F71/F70/F72/F73/F74 八项均以「临时回退修复点 → 用例立即红 →
  恢复」验证过用例有效；期间修掉测试夹具 `spawn_header_server` 的请求体竞态——它读完请求头就回响应并关连接，
  换成带请求体的 PUT 用例后会撞 RST 报 `error sending request`，属与被测逻辑无关的时红时绿，F72 的先红证据
  因此另跑一次取得）；详细清单与逐项证据见
  `docs/同步功能第六轮全面盘查报告-2026-09-30.md` §八。

### 节假日记账展示收口 + 旧口径文档复原（2026-09-30）

- **记账文案单一出口**：桌面新增 `features/todo/shared/holiday-meta.ts`（配 9 例单测）——
  同一份 `holiday_meta` 要喂设置页概览与日历页两处 tooltip，此前各自拼字符串，于是「每日固定
  时刻 → 每月一次」口径一动就漏三处；现在口径短句 / 时间戳 / 失败态判定集中一处，文案改一次
  即全端生效。
- **失败态从「一个数字」变成可诊断**：`failure_count > 0` 时同时亮出「上次尝试：…」并把
  「连续失败 N 次（旧缓存保留可用）」提为警示色（双端同口径）。原来只有计数，用户分不清调度器
  还在重试还是早已放弃；正常态两行都不出现，不占版面。
- **时间戳口径统一**：桌面设置页由 `toLocaleString()`（「2026/9/29 15:04:00」）改为与日历页
  tooltip 同款「9月29日 15:04」，**跨年自动补 `YYYY年`**——`last_update_ms` 只在自动更新范围内的
  年份成功后才推进，跨年才开机的用户看到「12月31日」无法判断是哪一年。
- **日历页 tooltip 补失败后缀**：失败态追加「，连续失败 N 次」，正常态不出现。
- **旧口径文档复原**（`docs/07 #24`、`docs/10 §A-5`、`docs/11 §G3`）：三处仍在用「每天固定
  时刻（0–23 可配）」当现行口径或当先例引用，已划线并注明 2026-09-29 随 `docs/07 #66` 改「每月一次」。
- **补上节假日零浏览器级覆盖**：新增 `e2e/calendar-settings.spec.ts`（2 例）——正常态只出
  「上次成功更新」、失败态补出「上次尝试」并用警示色亮出计数（`var(--warning)` 探针取色）；
  造态经 `ipc-mock` 的 `__orbitMock.setHolidayFailure` 写 localStorage（mock 是页面模块，
  内存态跨 `goto` 会丢，而用例需要「先设态 → 再进设置页」两步导航）。
- 回归：桌面 vitest 487 全绿（新增 `holiday-meta` 9 例）、`pnpm typecheck` 干净、
  e2e `calendar-settings.spec.ts` 2 例全绿；移动端本地分析器 0 issue（沙箱内 `flutter test`
  不可用，`holiday_cache_page_test` 新增 1 例失败态 + 正常态两条反向断言未在沙箱内执行）。

### 桌面端持续提醒补齐 UI 入口（2026-09-30）

- **详情抽屉提醒区补写入路径**：Rust 侧 `todo_reminders.is_constant` 与迁移
  `0002_reminder_constant.sql` 早已落地，桌面端却一直没有入口——调度层按「响到完成为止」
  在跑、UI 上却无处开启或关闭，等于功能对用户不可达。新增两处：新建 / 编辑提醒时的
  「持续提醒（响到完成为止）」开关（随行落库 `is_constant`），以及已开启行上的「持续」
  徽标（点按即翻）。
- 徽标翻转走「删旧建新、时刻不变」：提醒面只有 create / delete 两个命令，为翻转单加
  一条 Rust update 分支不划算；`remind_at` 原样带回，用户「下一次响铃」的感知不变。

### 移动端日历页/年视图按竞品版式打磨（2026-09-30）

- **月历去卡片化**：月历不再包白卡（描边 / 圆角 / 内衬），直接铺页面底色，左右 space12
  与页头上方 space8 留白保留（周条收起态同口径）。
- **页头改「月份大字 + 相对天数小字」**：小字锚定**选中日**距今天（点日格即变），翻月
  未重新选中时回落当月 1 号——竞品小字表达的是月份口径（「10月 5天后」），锚今天会在
  翻月浏览时产出「10月 今天」的错位文案。
- **横滑翻月的页码回调原样接回**：周档收到的是 ±7 天的逐字日期，中途归一化到 1 号会把
  周条拽回月初周，表现为「网格已经翻页、标题还停在旧月份」。
- **年视图收紧版式**：日格高 30 → 24（原值 12 个月挤不出一屏）、页边距 8 → 16、年份块
  上收进页头行并改为点击返回（省掉整行返回栏）。
- 测试：`test/orbit_month_calendar_test.dart`（新增）、`test/calendar_screen_test.dart`
  （重写）、`test/year_overview_page_test.dart`（新增）；本地分析器 212 文件 0 issue
  （沙箱内 Dart VM 无法 spawn 带管道的子进程，`flutter test` 不可用，未在沙箱内跑单测）。

### 同步故障矩阵入 CI + 夹具 absolute-form 容错（2026-09-30）

- **`sync_fault_matrix` 单独点名进 CI**：rust-core job 原口径 `cargo test --workspace --lib`
  只跑库内单测，`tests/` 整份不执行——这套 10 例是 F22（清单乐观锁条件头真的上过线）与
  F23（≥8MiB 附件真的走分片协议）的**唯一网络级证据**，长期只在本地跑，回归会静默溜过。
  它自带零依赖假服务（`tests/common`，std `TcpListener` 内存假 WebDAV/S3），干净机器可全绿，
  故与「要真 WebDAV 的 `m4_sync_e2e`」区别对待：新增步骤 `cargo test -p orbit-core --test
  sync_fault_matrix`（本机约 4.5 分钟，耗时来自用例自身的重试退避）。
- **夹具容忍 absolute-form 请求行**（`tests/common/mod.rs` `normalize_target`）：本机常驻
  `HTTP_PROXY` 时 reqwest 按代理约定发 `PUT http://127.0.0.1:PORT/base/... HTTP/1.1`，
  夹具此前把请求行 target 原样当对象键，键带上 `scheme://host:port` 前缀，导致
  `webdav_large_asset_uses_chunked_parts_protocol` 与 `truncated_and_stalled_bodies_are_not_accepted`
  在**本机红、CI/无代理机器绿**（一度被误判为既有仓库缺陷——换 worktree 复现只证明既有，
  环境变量会跟着一起复现）。真服务端必须容忍两种形态（RFC 7230 §5.3.2），故修夹具而非断言；
  断言路径口径与生产实现均未改动。
- 同批修正该模块头部过期描述（原写「短连接（响应恒带 `Connection: close`）」，实现早已是
  keep-alive）。

### 清单层级补齐：拖拽跨层级改父 + 父清单聚合子清单任务（对标 TickTick List Folder，2026-09-30）

- **父清单聚合子清单任务**（选中父清单时，任务列表含其全部后代的**直接**任务）：
  - 核心侧新增**集合谓词** `ListFilter.project_ids: Option<Vec<i64>>`（`build_task_predicate_clause`
    拼 ` AND project_id IN (?, ?, …)`）。三条口径显式写死，写错会静默出错：① 空集合 = 「该视图不覆盖
    任何项目」→ ` AND 1 = 0`，**不能退化成「不加子句」**（那会把全库任务当成聚合结果）；② 集合非空时
    **优先于** `project_id`（二者不叠加）；③ 归档排除（`archived_exclude_clause`）在 `project_id`
    **与** `project_ids` 皆空时才生效——集合是用户主动指定的视图范围，含归档子清单时须放行。
  - 前端单一口径源 `projectIdsWithDescendants(projects, id)`（= 自身 + `collectDescendantIds`），
    桌面 `features/todo/shared/project-tree.ts`、移动 `modules/todo/logic/project_tree.dart` 各一份。
    桌面由壳层算好后**同时**喂给查询谓词（`todo-shell.tsx::taskPredicate`）与面板本地过滤
    （`task-panel.tsx::filterTasks`）——两层必须同源，只改一层会表现成「聚合不生效」。移动端数据层是
    「全量拉取 + 客户端过滤」，故只落 `TaskFilterInput.projectIds` 一路；`sub_list_screen._listQuery`
    刻意与入口语义分开——页头标题 / 空态 / 新建落点仍按被点中的**单个**清单解释。
- **拖拽跨层级改父**（桌面 + 移动同手势语义）：横向位移即意图——右拖 ≥ 20px **内嵌**为落点行的最后
  一个子项、左拖 ≥ 20px **提升一级**（挂到当前父的父下、紧跟原父之后）、位移不足阈值 **同级重排**。
  - 判定与落库顺序全在纯函数 `planProjectDrop`（双端逐字同口径，各带 12 例单测）：改层级必须在**树上
    做手术**（从原兄弟数组摘除 → 插入目标兄弟数组），再把手术后的树按前序展平取 id 序列。反例说明为何
    不能在旧展平序列上做下标算术：把节点插到某子树之后时，兄弟组落位由**父节点自身 `sort_order`**
    决定，下标算术会让被拖项漂到同层末位。单测用 `displayAfter()`（模拟落库后重拉：按新 `sort_order`
    排序 → 按新 `parent_uuid` 构树 → DFS）断言真实消费路径，而非只断言返回值。
  - 成环拒绝：落点落在被拖项子树的 DFS 连续区间内即视为成环 → 回落同级重排；空 uuid 的项目不当父。
  - 落库顺序口径改为**未折叠全量 DFS 序**（折叠只是浏览态，不该影响编号），缓存只覆盖 `sort_order`
    与被拖项的 `parent_uuid`（列表含折叠隐藏项，整表替换会把它们从缓存抹掉导致展开后闪空）。
  - **桌面**：dnd-kit `DragEndEvent.delta.x` 作横向信号；行 transform 由 `translateY` 改 `translate3d`
    让横向位移有可见反馈；把手加 `title` 承担可发现性（Lucide 图标不接 `title`，故挂在外层 `span`）。
  - **移动**：`ReorderableListView` 只支持纵向，横向层级由行体 `GestureDetector.onHorizontalDrag*`
    表达（手势竞技场按轴分流，不夺 `InkWell` 点击/长按与纵向重排），右移落点取「上一个可见行」
    （DFS 序里必不在自身子树内，天然不成环）；另给长按菜单加「移入上一项 / 移出上一层」——拖动无提示、
    无障碍不可达，这两条是显式可达路径（图标取 `OrbitIcons.indentIncrease/Decrease`，仍单口取图标）。
- **FRB 镜像同步**（`crates/orbit-flutter/src/api/dto.rs::ListFilter` 加 `project_ids`）并用
  `flutter_rust_bridge_codegen`（2.12.0，与依赖锁定同版本）重生成 `frb_generated.rs` /
  `frb_generated{,.io}.dart`：镜像结构变更**必须与生成物同批**，否则 Dart 侧 `SseEncode` 与 Rust 侧
  `SseDecode` 字段错位——`todo_projects_list` / `todo_tasks_list` 等 8 个入口共用该结构，错位即全线崩。
  生成后按仓库惯例 `cargo fmt --all` 并做**二次生成幂等校验**（改动文件 md5 零差异）。
- **mock IPC 边界修正**（`apps/desktop-tauri/src/test/ipc-mock.ts`，本批 e2e 的前置）：`todo_projects_update_sort_order`
  长期只在 `ipc-contract.test.ts` 的 `MOCK_ALLOWLIST` 占位、**从未实现**——拖拽在 mock 下第一条落库调用
  即 reject，`handleDragEnd` 整个中断（改层级因此永远走不到）。现补实现并移出 allowlist；同时
  `todo_projects_list` 补 `ORDER BY sort_order ASC, id ASC`（此前返回插入序，与真实链路排序不一致，
  重排结果在 e2e 里根本看不见）；`todo_tasks_list` 补 `project_ids` 集合谓词（含归档放行口径）。
- 验证：Rust `cargo test --lib` **663 passed / 0 failed**；桌面 `vitest` **478 passed / 48 files**
  （基线 457 → +21）；新增 `e2e/project-drag-reparent.spec.ts`（内嵌 / 提升 / 位移不足阈值不改层级）
  与 `e2e/project-aggregation.spec.ts`（父清单聚合）**共 4 passed**，并回归
  `e2e/project-folder.spec.ts` **3 passed**；移动端新增 `task_logic_test.dart` 的 `projectIds`
  集合过滤 4 例（与桌面 `task-filters.test.ts` 同口径）+ `project_tree_test.dart` 的
  `planProjectDrop` 12 例；移动端进程内 analyzer `ANALYZED_FILES=212 ISSUES=0`
  （沙箱内 `flutter analyze` / `flutter test` 不可用，新增用例留 CI 执行）。
  **提交范围**：桌面 `task-filters.ts` / `task-panel.tsx` / `task-filters.test.ts` 与并发会话的
  「工具栏排序方向档 + 收拢双菜单」改动同处 hunk，按「冲突文件不提交」约定留在工作树——故面板
  **客户端**过滤层的聚合（`filterTasks` 的 `projectIds` 分支）与其 UI 层 e2e 一并随该批落库；
  服务端谓词（`ListFilter.project_ids`）、侧栏拖拽与移动端聚合已随本批生效。

### 清单文件夹分组（对标 TickTick List Folder，2026-09-30）

- **`todo_projects` 新增 `parent_uuid`**（`0003_project_parent.sql`，`TEXT DEFAULT NULL`，行尾中文注释）：
  指向父项目的**同步主键 uuid**，NULL = 顶层。刻意不用 `parent_id INTEGER`——云同步对整数外键走
  `SYNC_FK_COLUMNS` → `_fk: {列: 父行 uuid}` 标记翻译，其正确性依赖两条前提：「父表先于子表定序」
  （`fk_parent_order_ok()`，**仅表间成立**）与「落库时从本端已落库行建 uuid→id 映射」。**自引用同表
  会同时破坏两者**：父行未到 → `resolve_foreign_keys` 整表 `Err` → 事务回滚 → 父行永不落库 →
  永久死锁。改存 uuid 后父行悬空只是「回落顶层」，双端树构建按顶层渲染；父从回收站恢复后层级自动
  复现，无需级联改写子行。也不声明自引用外键——父行软删不牵连子行。加列零 `sync_registry` 改动
  （`todo_projects` 已在 `SYNCABLE_TABLES`，白名单为行级同步、天然覆盖新列）。
- **写入侧三类守卫**（`business_api::validate_project_parent`，create / update 两路径统一前置）：
  拒自引用、拒指向不存在或已软删的父、拒成环（沿父链上溯，上限 64 跳防异常数据）；守卫通过后
  再委托 `generic_repo`，DTO 三态（缺键 = 不改 / `null` = 移到顶层）沿用既有 `nullable` 反序列化口径。
- **双端侧栏层级树**：项目按 `parent_uuid` 构成层级树后展平渲染（父在前、子紧随其后），逐层缩进
  14px，有子项者带折叠箭头（折叠收起整棵子树）。纯函数层双端各一份、口径完全一致——桌面
  `features/todo/shared/project-tree.ts`、移动 `modules/todo/logic/project_tree.dart`：
  **孤儿（父不存在 / 父已软删）回落顶层**，自引用与成环整体回落顶层（保证递归终止且行不丢），
  同层沿用 `sort_order` 顺序。
- **双端编辑入口提供「上级文件夹」选择**：候选**排除自身与全部后代**（否则成环，Rust 侧必拒），
  文案带祖先路径（"父 / 子"）避免不同层级同名歧义；移动端为当前层级行 + 候选面板，桌面端为 Select。
- **拖拽排序语义**（本批）：拖拽仍只改同级 `sort_order`、**不改层级**（跨层级改父留后续批次）；
  折叠隐藏的后代不在可见序列内、保留原编号——它们只与自身兄弟集比较，不受影响。
  **后续批次已扩展**：横向位移可改父，见上节「清单层级补齐」。
- **mock IPC 边界修正**（`src/test/ipc-mock.ts`）：浏览器 / e2e mock 的 invoke 参数此前直传对象，
  与真实 Tauri IPC 的 **JSON 序列化边界**不一致——值为 `undefined` 的键在真实链路会被丢弃，在 mock 里
  却会让 `Object.assign(entity, input)` 把字段覆盖成 `undefined`（实测：编辑项目只改颜色 → 项目标题
  被清空）。现于命令分发入口统一做一次 JSON round-trip，与真实链路字段语义对齐。
- **未做**（本批）：拖拽跨层级改父、父清单聚合子清单任务。**均已补齐**（2026-09-30），见上节
  「清单层级补齐」。

### 日历周视图（对标 TickTick Week View，2026-09-30）

- **桌面日历新增第四档「周」**（月 / 周 / 年 / 议程）：月历组件
  `components/business/month-calendar.tsx` 新增 `mode="week"`，日期网格由 6×7 月网格
  换为**锚点周 7 格（周一→周日）**，其余全部沿用月档同一套实现——今天/休息日/选中态色块、
  休班徽标、农历副标签、任务圆点行、右键快捷新增、**圆点拖拽改期**（落点 id 仍是
  `day:<ms>`，`rescheduleDue` 原样复用），零交互分叉。
- **周档锚点 = 选中日**，翻周即选中日 ±7 天（头部前后按钮与周条滚轮走同一回调），
  不新增视图态——与月档「右栏跟随视图月、选中日高亮定位」同一心智模型，档位来回切换不丢选中日。
- **右栏口径换为「本周任务」**：复用月档的虚拟化分组列表，区间按 ymd 字典序过滤
  （周一 00:00 ~ 周日 24:00 闭区间）；空态与加载骨架同月/年档口径。
- **「回到今天」在周档保留档位**（语义为「回到本周」），月档/议程档维持原有「回今天并切回月档」。
- **周档视觉独立于 fillHeight 拉伸**：7 格拉伸到整屏高度会退化成细长条，故周条恒为
  单行自然高度 + 在左栏内垂直居中（`cellWeek` / `gridWeek` / `numberWeek` / `titleWeek`
  四组尺寸令牌，与 42 格网格分开调校）。
- **日期工具收敛**：新增 `lib/date-utils.ts` 作为本地时区日期计算的单一出口
  （`startOfDay` / `addDays` / `startOfWeek` / `formatYmd` / `dayKey` / `relativeLabel` /
  `dayLabel` / `weekRangeLabel`），替换原先散落在月历、日历视图、快捷日期、NLP 解析的
  4 份 `startOfDay` 与 2 份 `formatYmd`；网格构造抽为 `lib/calendar-grid.ts`
  （`buildMonthGrid` / `buildWeekGrid`）使纯日期计算可被单测直接覆盖。
- **移动端无需改动**：`table_calendar` 的周档（`CalendarFormat.week`，上滑月历收成单行周条）
  已随日历页老版本落地并带专项测试（收展对齐选中日所在周 / 跨月周补位不弱化 / 横滑翻周 ±7 天），
  本次仅核验确认，未改并发会话正在重构的日历页。
- 测试：新增 `lib/date-utils.test.ts`（17 例）+ `lib/calendar-grid.test.ts`（10 例，含
  周日锚点归属本周、跨年周不裁剪、逐格递增无空洞等边界）；新增 e2e `e2e/calendar-week.spec.ts`
  （7 列网格 / 周区间标题 / 翻周 ±7 天 / 回到今天留档 / 切回月档 42 格）。桌面单测 430 passed。

### 每日摘要提醒（对标 TickTick Daily Reminder，2026-09-30）

- **新增每日摘要提醒**：每天固定时刻一条汇总通知「今日 N 项 · 逾期 M 项（· 已完成 K 项）」。
  core 新增 `digest_api`，**无新增表 / 无新增迁移**——计数是 `todo_tasks` 上的只读聚合
  （今日截止 / 逾期 / 今日完成三档，本地时区日界，与 `stats_api::local_day_index` 同口径）。
- **配置落 `cfg_kv` 三键**（本机偏好，不随云同步）：`digest_enabled`（默认 **0=关**，
  打扰型功能需显式开启）、`digest_time`（`"HH:mm"`，默认 `08:00`，小时 0–23 / 分钟 0–59
  校验与备份调度同源）、`digest_last_day`（上次**已处置**的本地日，防同一天重复判定）。
- **每日一次判定**（`take_due_digest`）：开关开 + 当天目标时刻已过 + 当天未处置才返回；
  同一天内迟到超过 12 小时补弹窗口（`CATCHUP_WINDOW_MS`）则静默跳过当天并照样记账，
  避免「目标 08:00、21:00 才开机」时深夜补弹当日摘要。
- **文案单一真相源**：`summary_body` 在 Rust 侧生成（今日与逾期皆 0 给鼓励语、今日有完成
  追加尾巴），桌面系统通知与移动系统闹钟取同一份实现，避免双端措辞漂移。
- **桌面**：`digest_scheduler` 60s tick 调 `take_due_digest` → `notify-rust` 系统通知
  （无 action、默认超时；正文点击唤起主窗）+ 写 `notification_log`（kind `digest`，
  通知历史页新增「每日摘要」标签与图标）；设置页「待办」分区新增开关 + 时刻选择器 +
  当前口径预览（`digest_prefs` / `digest_set_prefs` / `digest_summary` 三个命令）。
- **移动**：不走 Rust tick（手机进程会被杀）而走**系统闹钟每日重复**本地通知——
  `NotificationService.syncDailyDigest` 用 `zonedSchedule` + `matchDateTimeComponents:
  DateTimeComponents.time`（AlarmManager 持有，应用被杀/Doze 均准时；独立渠道
  `todo_digest`、独立 id `2000000000`，与提醒三域互不覆盖）；新增 `DigestScheduler`
  在启动与 `dbChanges`（任务表）后防抖重排，让正文跟上最新计数；设置页新增卡片
  （开关 + 时刻选择 + 当前口径预览）。
- FRB 新增 `crates/orbit-flutter/src/api/digest.rs` 桥（`digest_prefs` /
  `digest_set_prefs` / `digest_summary` / `digest_body`），DTO 镜像 + codegen 产物已重生；
  `stats_api::local_day_index` 提升为 `pub(crate)` 供 digest 复用（同口径不漂移）。

### 持续提醒（对标 TickTick Constant Reminder，2026-09-30）

- **新增持续提醒**：`todo_reminders.is_constant`（迁移 `0002_reminder_constant.sql`）——
  到期触发后任务仍未完成时，**同一行原地顺延 5 分钟**（`CONSTANT_REARM_INTERVAL_MS`）
  再次提醒，直至完成或提醒被删：「响到完成为止」。不软删、不克隆，天然无雪球；
  锚点取 `now + 间隔` 而非「原时刻 + 间隔」，应用离线数小时补扫时不会连发。
- **完成即停**：完成命令软删存活提醒行 + `list_due_reminders` 的 `done` 过滤双重收口；
  重复任务的持续标记随实例平移（`complete_todo_task` 克隆提醒行时继承），
  下一实例继续「响到完成为止」。
- **双端轮询去重键改 `(id, remind_at)`**（桌面 `notification_scheduler` / 移动 `events.rs`）：
  按 id 去重会把顺延后的后续几轮全部挡掉。
- **桌面系统通知新增「完成」action**（仅持续提醒挂载，排在三档推迟之前）→ 直调
  `complete_todo_task` + emit `todo_reminder:completed`，前端关闭常驻 in-app toast 并
  失效任务列表/计数/详情缓存；正文标注「持续提醒 · 完成后停止」。
- **移动端**：闹钟通知标题/正文标注持续语义；推迟落地（`landSnoozeInDb`）额外替换
  已顺延的持续链并继承标记——否则「顺延链 + 推迟行」会双份提醒。
- **双端编辑入口**：桌面表单/详情抽屉给开关（勾选即持续），行内显示可点击「持续」徽标；
  移动表单给开关行（仅在已设提醒时出现）、详情页给「持续」徽标。
- 提醒 CRUD 的 `is_constant` 带 `#[serde(default)]`（老壳传旧 JSON 按一次性落地），
  加列零 `sync_registry` 改动；FRB DTO 镜像与 codegen 产物已同步重生。

### 桌面端工具栏收拢为「↑↓」+「···」双菜单（2026-09-30）

- **12 控件收拢为 5**（TickTick Web 同款，prd/desktop-toolbar-dropdown）：工具栏右侧保留
  搜索框 / 新增 / 模板下拉，原状态 Select、优先级 Select、视图切换五联钮、看板分组
  Select、标签管理钮、存为视图、Ctrl+P 等低频入口全部并入两枚图标菜单——
  **「↑↓」排序与筛选菜单**：分组（仅看板显示）/ 排序五档 / 顺序（升降）+ 状态/优先级
  筛选 Sub 就地展开，段尾回显当前档；**「···」更多菜单**：顶部视图图标排（点按即切不关
  菜单、当前档高亮）+ 隐藏已完成开关 + 存为视图 / 搜索或跳转（Ctrl+P）/ 标签管理。
- **新增排序方向档**：`todo_sort_dir` localStorage 键（`asc`/`desc`，未存过 = 各档
  现状默认方向，存量顺序零变化）；方向只翻转主键比较，回落键不翻、due 档无截止恒
  沉底、manual 档忽略方向。`sortTasks(tasks, sortKey, dir?)` 第三参为可选——所有既有
  调用点语义不变。
- 回归：vitest 新增 6 用例（各档方向翻转 / manual 忽略 / 默认方向快照，64 用例全绿）；
  e2e 新增 2 用例（排序菜单升降序切换 + 视图图标排点按即切菜单不关）并把日历/看板/
  存为视图/标签管理 4 处入口断言平移到菜单路径；全量 smoke 28 用例绿。
  `docs/04 §二骨架图 / §四排序语义 / §七 localStorage 键全集` 规格同步。

### 标签管理弹窗整体高度钉死（2026-09-30）

- **LabelManager Dialog 固定 `h-[380px]`**（≈3 张标签卡 + 底部新建行，对齐参考图）：
  标签多于 3 条时列表区内部滚动（`flex-1 min-h-0 overflow-y-auto`），弹窗不再随内容
  无限长高；0 条时高度不变，新建行 `shrink-0` 钉底。
  `overflow-hidden` 覆盖 Dialog 原语非交互路径的 `overflow-y-auto`（弹窗自身不滚，
  滚动手势全交列表区）。
- 回归：e2e 新增「标签管理弹窗整体高度钉死」——真实创建链路灌 5 个标签，断言
  弹窗高度=380±2px、列表区 `scrollHeight > clientHeight`、新建输入框仍钉底可见；
  旧代码（无钉高）跑同用例判红。`docs/04 §3.8` 规格同步。

### 桌面端完成态勾选框灰化（对齐移动端，2026-09-30）

- **完成 checkbox 去蓝**：列表行 / 看板卡 / 表格行 / 矩阵行 / 详情标题行 / 子任务共 6 处，
  完成态由 `border-primary bg-primary`（待办蓝）改为 `muted-foreground` 弱化灰实底
  （白勾保留），与已完成行的灰色划线标题同调；移动端 `OrbitCheckbox` 早已走
  `deactivatedText` 弱化灰，本次为跨端同源收口。
- 回归：e2e 新增「完成态勾选框灰化」——以 `var()` 探针读同名 token 解析值作基准，
  断言完成态底色等于 `--muted-foreground` 且不等于 `--primary`（oklch 计算值序列化
  不稳定，故不做字符串硬比）；`docs/04 §3.2` 完成 checkbox 规格行同步。

### 桌面端评论输入改为「点击占位框就地展开」（2026-09-30）

- **详情抽屉评论区**：常显的单行输入框换成「添加评论」占位框，点击才就地展开
  固定高度输入区（160px）；内容超出时走内部滚动条，不再随输入无限增高。
  `Ctrl+Enter` 发送、`Esc` 或取消钮收起（Esc 拦在 Radix DismissableLayer 之前，
  只收输入区、不连带关闭抽屉）。
- **右键「添加评论」弹窗**：Textarea 由 `field-sizing` 自适应增高改为固定高度 +
  超出内部滚动，与抽屉同口径。
- 回归：e2e 新增「详情评论：点击占位框就地展开固定高度输入区」（折叠态无输入控件 /
  展开即聚焦 / 灌 20 行后 `scrollHeight > clientHeight` 且控件高度不变 / 发送后收起并落库）；
  `docs/04 §3.4-8` 评论区块描述同步。

### 节假日更新能力对齐 PiggyCount（每月口径 + 自动开关 + 按年补写，2026-09-29）

- **自动更新口径改月度**：原「每日固定时刻（`fixed_hour` 0–23 可配）」下线，改为
  `should_update_now` 月度判定——从未成功即更、上次成功所在自然月 ≠ 当前月即更；
  跨月后下次启动首轮 tick 即补更。随之移除 `holiday_set_fixed_hour` 桥位
  （core / Tauri command / FRB / `tauri.ts` / 移动 `OrbitBridge` 四实现）、
  `HolidayMeta.fixed_hour` 字段与双端「每日更新时刻」UI 及其测试。
- **新增自动更新总开关** `holiday_auto_enabled`（缺省开启，`cfg_kv` 无键按 1 处理）：
  关闭后 Rust 调度器不再联网，仅保留手动更新与按年补写；双端设置页给出开关行。
  **无 DDL 迁移**——全部新状态落 `cfg_kv`（`0001_init.sql` 保持冻结、未新增迁移文件），
  `sync_registry.rs` 白名单与同步表计数断言不动。
- **新增按年 / 按年范围联网补写**：`holiday_fetch_year(year)` 单年整年替换（可选
  2013 ~ 明年，`HOLIDAY_FETCH_YEAR_MIN = 2013`）；`holiday_fetch_range(start, end)`
  两阶段补写——阶段 1 分片并发（`RANGE_CONCURRENCY = 4`，保序 yield）纯网络拉取，
  阶段 2 串行落库（`sqlx` 事务不可并发），连续失败 3 次熔断（`RANGE_ABORT_AFTER`），
  整次操作 `failure_count` 只 +1；取消走 `AtomicBool` 单会话守卫（`RANGE_ACTIVE` CAS）
  + RAII `RangeGuard` 在 Drop 复位，支持并发拒绝与 panic 安全。
- **逐年进度跨端管线**：core 新建独立 `tokio::sync::broadcast` 通道（**刻意不复用
  `EVENT_BUS`**——节假日是只读缓存表，铁律要求不 emit `DbEvent`）；桌面侧
  `holiday_scheduler.rs` 新增一次性进度泵 `app.emit("holiday-progress", ..)`，前端
  `useHolidayProgress()`（`listen` + `useEffect` 清理）驱动设置页进度条与取消；移动侧
  FRB `subscribe_holiday_progress(StreamSink)` → Dart 单个 `StreamProvider` 收口
  （避免重复订阅产生多份监听），承载为可取消的进度弹层。
- **读取按年合并兜底**：`list_holidays` 以 DB 已覆盖年份为准、预置表只追加未覆盖
  年份；`is_holiday_on` 在该年已被 DB 覆盖时严格以 DB 为准（无行即 `None`，不回落预置）。
  修掉「补写任一历史年份 → 2026 预置徽标整体消失」的旧整表回落缺陷。
- **记账正确性 AC-E6 / AC-E7**：历史年份补写只写 `last_attempt_ms`、不动
  `last_update_ms`（否则会静默抑制当月自动更新，属隐性新鲜度 bug）；空响应按成功
  处理并清空该年，UI 明确提示「该年无数据」而非静默当作已更新。
- **双端设置页/缓存页**：桌面「日历与节假日」重构为概览 + 每月自动更新开关 +
  立即更新 + 按年份范围获取（两个 Select，`start <= end` 校验）+ 进度区（内联 bar，
  桌面无 `ui/progress.tsx`）+ 年份分组「更新该年」；移动设置页同款开关，缓存页新增
  范围入口（两次 `showSelectBottomSheet`）、单年「更新该年」与进度弹层（含取消）。
- 回归：`cargo test --workspace --lib` 636 全绿（节假日 29 例：月度三分支 / 按年合并 /
  覆盖年不回落 / `fetch_year` 三分支 / AC-E6 记账差异 / 熔断 / 取消恢复记账 /
  进度广播序列 / 并发范围被拒）；桌面 `pnpm typecheck` + vitest 398 全绿（新增
  `use-holiday-progress` 6 例）；移动端本地分析器 208 文件 0 issue。文档同步：
  `docs/02 §五` 查询键与进度流、`docs/07 §五` backlog、`docs/10` 桥表与 M11、
  `PRIVACY.md`、`docs/adr/0005`。

### 移动端清单侧栏与日历卡片化对齐今天列表（2026-09-26）

- **清单侧栏整卡化**（今天任务列表同款 `OrbitCardSegment` 口径）：
  快捷视图 7 行一卡、搜索/筛选器/回收站三行一卡、项目行 + 「新建项目」
  行一卡、已归档组一卡、「未分组」独立单段卡；卡外缘左右各让 12，
  卡间 `cardGap`。项目行按压水波盖在卡面上（行内自带圆角摘掉，
  外缘圆角归卡片）；重排把手与长按菜单行为不变。
- **日历月历整卡**：整张月历是一张单段卡（外缘 12、卡内垫 8），
  月 ⇄ 周收展只改变卡内高度；选中日描边/今天实心块口径不变。
- **议程档分组卡**：每组日期头作卡内首段（选中日高亮底保留，
  只取上圆角与卡片同弧）+ 任务行作续段；任务行去掉自带灰底圆角
  （卡面由段统一铺 `surface`），行高收敛到 `touchTarget` 不随内容跳动。
- **选中日列表去缝**：卡片/时间线两档段间 2px 间隙取消（整卡不断开，
  与今天列表同口径），外缘 16 收至 12；「当天没有任务」与议程档空态
  改为单段卡。
- 回归：新增 `sidebar_calendar_card_test`（侧栏裸行兜底 + 月历单段 +
  选中日空态卡 + 议程组卡首段）；既有日历/侧栏/冒烟用例全绿。

### 移动端任务行勾选框收至 20px（2026-09-26）

- **任务行 checkbox 由 24 下调到 20**（列表/看板/表格/矩阵/日历卡行统一，
  与桌面端任务行 `h-5 w-5` 跨端同源；相对 15px 标题更协调，热区仍外扩到
  44 不变）。看板/表格改用 `taskCheckboxSize` 口径（原误用子任务档）。
- 详情标题 28 / 子任务 22 不动；`orbit_checkbox_test` 锁定默认 20。

### 移动端快加面板工具栏不抢键盘（2026-09-26）

- **锚点小卡片改 Overlay 直挂**（优先级/项目/标签/「更多」）：原来走
  `showGeneralDialog` 路由，弹出即抢走输入框焦点致输入法下沉；直挂后焦点
  全程留在输入框，可边选边打字。定位/动效与路由版同源（`orbitFloatCardLayout`
  + `OrbitOverlayCard`），卡外点按关闭；卡片开着时返回键先关卡片（PopScope
  保住输入草稿）。
- **共享层**：定位计算抽取 `orbitFloatCardLayout`（路由/Overlay 同值防错位）；
  下拉面板内容公开为 `OrbitDropdownPanelView`（`onClose` 覆写关闭动作，默认
  路由 pop，既有调用方行为不变）；底部大抽屉（截止日期/图片管理）仍走路由，
  关闭后显式恢复焦点。
- 回归：`quick_add_sheet_test` 新增「工具栏不抢键盘」3 例（优先级/更多菜单
  打开时输入法不消失、截止抽屉点选后焦点回来，修前两例变红）；
  `orbit_dropdown_panel_test` 跟进公开类名定位。

### 移动端底部抽屉统一走根路由（2026-09-26）

- **全项目 `showModalBottomSheet` 补 `useRootNavigator: true`**：页签分支各持
  Navigator 后，落在分支路由的抽屉会被壳的悬浮钮/底栏盖住（FAB 与底栏是
  Scaffold 兄弟层，抽屉困在 body 内）——走根路由抽屉才盖住底栏全屏可点。
  共 15 处（确认/单选/更多动作三共享弹层 + 快加/表单/模板/日期/颜色/密码/
  标签/筛选器/详情区/侧栏/同步状态/子列表面板）。
- **单选弹层行首语义图标位**（`SelectItem` 新增 `icon` + `iconColor`，与色点
  二选一）：快捷视图切换等行语义来自图标而非颜色的场景（与清单页快捷行
  图标同源），`orbit_sheets_test` 锁图标色值与尺寸。
- 回归：`quick_add_sheet_test` 新增「抽屉盖住导航」用例——分支 Navigator 内
  开快加面板，壳 FAB 点位点不透、面板经遮罩可正常关闭。

### 移动端列表显示详细与显示设置（2026-09-26）

- **页头 ⋮ 面板补两项**（「这个列表」组由六项扩为八项）：「显示详细」开关（关 =
  行内只剩标题 + 右列时刻的紧凑形态）与「显示设置」入口（底部抽屉：显示详细 +
  所属清单 + 标签三开关，写即落盘；主关关闭时另两位开关置灰禁用）。
- **三位显示偏好**（`logic/display_prefs.dart`，本机 `LocalPrefs` 键
  `todo_show_detail` / `todo_show_project` / `todo_show_tags`，缺省全开、零 DDL、
  不进同步）：分别门控任务行副标题整行 / 其中的所属清单名 / 标签段；搜索等未接
  偏好入口的复用面保持原渲染。
- 测试：新增 `test/display_prefs_test.dart`（控制器默认与落盘 2 例 + 行渲染门控
  4 例 + 卡片段位 1 例）；`flutter analyze` 零告警。

### 移动端日历页头收敛与选中日双样式（2026-09-26）

- **页头收敛**：移除「日历」文字标题——月份导航（`< 年月 >`，点标题进年视图）与
  回到今天 / 议程切换 / 节假日更新三个动作直接落在页头（标题槽 + 动作槽）；
  窄屏下标题等比缩字不断行（既有 FittedBox 口径），图标保持 48 热区不压缩。
- **选中日列表双样式**（月档，竞品同款切换钮在日期语义头右侧）：卡片（默认，
  勾选 + 标题 + 右列时刻/元信息）⇄ 时间线（`HH:mm` 左置列 + 右侧卡片行，
  无时刻留空对齐）；档位落本机偏好 `todo_calendar_day_compact`（缺省卡片，
  零 DDL、不进同步），议程档分组列表不受影响。
- 测试：`calendar_screen_test` 页头断言跟进（`日历` 文字 → 年月标题，翻页改
  tooltip 定位）+ 新增样式切换用例（卡片 ⇄ 时间线往返 + 时刻左置）。

### 移动端底栏去文字与功能模块页顶预览（2026-09-26）

- **底栏纯图标**：移除五枚页签文字（竞品同款），选中态只剩主题强调色图标；
  读屏文案走语义标签（button + selected），角标与「更多」锚点面板不变。
- **功能模块页顶加底栏预览**（编辑操作页顶部预览同口径）：启用序前 4 个模块 +
  固定「更多」位，与真实底栏同形（56 高 + 表面 + 描边 + 均分 + 22 图标），
  只读、启停/重排实时跟随；底部说明补「上方为底栏预览」。


### 移动端功能模块配置页横滑换段与跨段拖拽（2026-09-26）

- **行左右滑动在两段间移动**（与行首圆形加/减钮同语义的快捷路径）：滑动方向
  不区分左右、归属只看所在卡片；`Dismissible.onUpdate` 手势进度驱动预览图标
  跟手位移（滑出段淡出让位、滑入段幽灵图标淡入占位），过阈值一次触感确认，
  取消回弹沿原路跟回。
- **手柄拖拽跨段直移**（`NavModulesController.move`，槽位越界钳制、同段退化为
  区内重排、最后一个启用模块不可停用）：手指可在两张卡片之间直拖，悬停段/
  槽位按列表高度比例折算实时映射（行内带简介高度不一，不用整除口径），预览
  按落位结果预演、跨段翻越触感确认、松手提交即落盘，落位行播一次入场动画。
- 行内启停走 tooltip 按钮（横滑底衬加减图标不再承担定位）；`home_shell_test`
  跟进 tooltip 定位 + 懒构建段滚动断言；`nav_modules_test` 新增跨段移动 6 例
  （槽位插入/越界钳制/末模块保护/同段退化/落盘）。

### 移动端今天页签快捷视图切换（2026-09-26）

- **今天页签根标题即切换器**（点标题开单选抽屉）：在我的一天 / 今天 / 明天 /
  全部任务 / 已完成 / 收藏 / 无日期之间切换，切到哪标题就叫哪（行首语义图标
  与清单页快捷行同源、当前档打勾）；列表/空态/分隔行/Logbook 分组/新建落点
  同步跟随，切回今天即清覆写；会话态不持久化（下次进页签回到今天本位）。
- 页签栈内入栈的今天视图与项目/未分组列表不挂切换器（标题即入口语义）；
  覆写到别的视图时日期副标同步消失。
- 单选弹层图标位用例进 `orbit_sheets_test`（图标色值与尺寸断言）。

### 移动端已完成行整行置灰（2026-09-26）

- **完成态统一走弱化灰**（`deactivatedText`）：标题划线色、日期短标签、标签
  色点与文字、项目名、重复/提醒/进度/关联/星标图标全部置灰，不再保留主题蓝、
  逾期红、星标黄、优先级色环与标签原色（已完成实例不再警示）；未完成态渲染
  口径不变。勾选框填充同步置灰（`OrbitCheckbox.activeColor` 改弱化灰，
  完成态描边不再传优先级色环）。
- 回归：新增 `done_gray_test.dart`（标题/日期/星标/勾选框/四元信息图标统一
  置灰）；`orbit_checkbox_test` 跟进填充色断言。

### 双端节假日数据缓存查看（2026-09-26）

- **移动端新增缓存页**（`/settings/holidays`，设置页日历区「节假日数据缓存」
  入口）：缓存概览卡（总数放假/补班拆分 + 覆盖年份 + 更新记账 + 立即更新，
  走既有 `holidayUpdate` 桥位）+ 按年分组行（日期 + 休/班徽标 + 假日名，
  徽标配色与日历页同源）；只读聚合、不进同步白名单。
- **桌面端日历分区加数据缓存卡**：同源汇总与按年分组（`details` 折叠，最新年
  默认展开）+ 立即更新按钮；纯函数 `calendar-cache-format.ts`（汇总/分组/
  日期标签）与单测共置。
- 测试：移动 `holiday_cache_page_test` + 桌面 `calendar-cache-format.test.ts`。

### 移动端设置页视觉收敛（2026-09-26）

- **关于/外观/通知历史三页改 SectionCard 分组**（与缓存页同口径）：裸
  ListTile/SwitchListTile 改分组卡 + 值行/开关行；列表顶距统一按状态栏 +
  页头行高 + 16 计算、水平内边距统一 `pageInline`、底垫手势区 + 32。
- 统计页与其骨架屏同补 `pageInline` 水平内边距（原 16 硬编码）。

### 移动端拖拽浮层底面随抬起实色化（2026-09-26）

- **侧栏项目行 proxyDecorator 补实色渐变**：扁平行本身透明，常驻透明会透出
  页面底色变成灰块——底面随抬起 `elevated` 从透明渐变为实色 surface（与任务
  列表 manual 档 / 编辑操作页同口径，`Clip.antiAlias` + medium 圆角 + 6 高度
  阴影不变）。
- 口径入库：AGENTS.md 新增拖拽浮层统一口径条（scale + 实色底 + 起止触感，
  `elevated` 取 `AppMotion.standard.transform`）。

### 移动端 UI 对标优化批次二：竞品版式收编（2026-09-25）

- **逾期区一键「顺延」**：今天/列表视图逾期区块头行（manual 档为列表上方横幅卡）新增
  「顺延」——整组逾期任务一键改期到今天 18:00 收工时刻（18:00 已过则到明天 18:00，保证
  任务真的离开逾期桶）；走批量写库单次收敛刷新，可撤销。
- **日历月档下方列表改选中日口径**：点日格即看当天任务——头行为日期语义头（今天 /
  M月D日 周X + N天后/前 + 农历节日副标签 + 休/班徽标），任务列同一张卡（勾选框优先级
  描边环 + 标题 + 右列时刻与重复/提醒/描述图标，可直接勾选完成）；当天无任务居中提示。
  议程档保持整月按日分组不变（整月浏览走议程档或翻月点选）。
- **四象限更名对齐竞品（双端）**：象限名由行动短语（立即做/计划做/抽空做/可延后）改为
  「重要且紧急 / 重要不紧急 / 不重要但紧急 / 不重要不紧急」，格头 = 罗马徽标Ⅰ-Ⅳ彩底
  圆标 + 象限色名称；桌面端补齐罗马徽标与色名（原「名称 + 轴副标」去重）、第四象限
  识别色由中性灰改绿（与移动端/竞品同源：红/琥珀/蓝/绿）。
- **完成按钮方角化对齐 TickTick（双端）**：任务勾选框由圆形改 4px 圆角方框
  （移动端 `CircleCheckbox` 更名 `OrbitCheckbox`，全应用 7 处列表/看板/表格/
  四象限/详情/日历统一；桌面端列表/看板/四象限/详情抽屉四处完成钮同改）；
  **桌面端紧急度改为以完成按钮颜色为准**——未完成描边 = 优先级色（P0「无」
  回落中性灰），与移动端既有口径同源，列表/四象限的优先级左缘竖条随之移除
  （日历右栏行无勾选框、竖条保留）；完成态保持主题色实底白勾不变。
- **日历选中日任务卡行内元信息图标补全**：描述图标此前的数据位因列表通道
  列裁剪恒为空（`description` 在 list 投影置 NULL，万级列表省 47% IPC 体积）
  而永不渲染——新增「有描述」行元信息投影（`task_description_flags`，只出
  description 非空的存活行 id，不回传原文不破裁剪）贯通 core → FRB 桥 →
  移动镜像，B7 表级失效链挂 `todo_tasks`（描述编辑即时点亮/熄灭）；重复与
  提醒图标沿用既有口径（提醒走 A4 投影），无元信息的行不出图标列。
- **日历月档上滑收成单行周条**：月历网格上滑收成一周条（选中日所在周，列表随之上顶）、
  下滑展开回整月——周条内横滑翻周（跨月周日期不弱化、标题跟随焦点月）、点格切换选中日
  任务卡，农历副标签/休班徽标/事件圆点在周条同渲染；「回到今天」在周档跳回本周。
  `OrbitMonthCalendar` 新增受控档位参数（calendarFormat/availableCalendarFormats/
  onFormatChange/focusedDay/dimOutsideMonth），单档调用方（日期选择面板等）手势与
  原行为不变；周档 focusedDay 须回传 onPageChanged 原样日期（归一化到月初会拽回
  月初那一周）。
- **底部导航可配置（功能模块）**：对齐竞品「功能模块」——「更多」面板标题行新增「编辑」入口，
  进全屏配置页管理八个模块（今天/清单/日历/四象限/统计/搜索/回收站/设置）：红圈减号停用、
  绿圈加号启用、段内拖拽手柄重排（触感与抬起动效同任务列表口径），最后一个启用模块不可停用；
  底栏 = 启用序前 4 个模块 + 固定「更多」位，其余启用模块收进「更多」面板，配置即写即落盘
  （`LocalPrefs`，键 `bottom_nav_modules`）并实时跟随重建。路由从 4 分支扩为 8 分支（统计/搜索/
  回收站/设置改为页签分支：面板/侧栏/设置页入口改 `go` 切分支，底栏常驻、切页不丢栈；冷启动
  落点随配置落到启用序第一个模块），默认配置与改造前导航完全一致。
- **底部导航重构**：四页签 + 中央添加钮改五页签均分 + 右下悬浮新建钮（今天 / 清单 / 日历 /
  四象限 / 更多）；「更多」动作位不切页——就地弹出锚在页签上方的次级目的地面板（统计 /
  搜索 / 回收站 / 设置），点面板外关闭、下层照旧可读。
- **四象限升级主导航页签**：新增 `/todo/matrix` 页签分支（全量任务落桶，桶内截止升序）；
  统计页退出页签改「更多」面板推入（补返回键），页面内新建入口统一右下悬浮钮（落点仍随
  `QuickAddContext` 预填，长按直达模板新建）。
- **四象限改版**：弃「概览 2×2 计数 → 点格下钻」两态，改为整幅 2×2 恒在——四象限卡同屏
  等分、任务行直接列在格内（标题 + 截止日期纵排两行）、超出格高格内自滚，空象限居中
  「没有任务」；象限识别色改罗马数字徽标口径（Ⅰ 红 / Ⅱ 琥珀 / Ⅲ 蓝 / Ⅳ 绿）。
- **批量选择入口收敛到列表档**：选区行只在列表档渲染，看板/表格/矩阵档的「批量选择」
  面板入口隐藏（此前进入后无视觉落点）。

### 移动端 UI 全面优化批次：语义收敛与几何收正（2026-09-25）

- **语义色单一来源**：逾期红统一 `OrbitAccents.overdueRed`（任务行 / 看板 / 表格 / 多选行 /
  逾期段头，此前与 `colors.destructive` 两套红并存）；计数角标统一红；星标统一星标黄。
- **几何收正**：看板 / 矩阵视图补左右 12 页边（列卡此前贴死屏幕边缘）；批量工具条收到页尾
  8px、选择态列表底部动态让位（末行不再被遮）；页签分支内各屏页尾 80px 手势兜底让位收敛为
  16px（底栏页签接管手势区后的遗留口径）。
- **触控与完成态**：`CircleCheckbox` 布局盒外扩到 `max(size, 44)`、图形居中（视觉直径不变）；
  完成态标题全视图统一「划线 + 置灰一档」。
- **视觉收敛**：看板卡 / 表格行优先级改由勾选框描边环承载（五种优先级形态收敛为两族）；
  侧栏功能行图标改次要文字色、计数徽标底色回归 token；共享段头原语 `OrbitSectionHeader`
  上收（侧栏 / 搜索单一来源）；项目拖拽把手热区补足 48。
- **搜索结果行重排**：与主列表任务行同一信息层级（状态图标描边承载优先级 / 项目名按色着字 /
  口语化日期右列 / 完成态划线置灰），日期由裸 `YYYY-MM-DD` 改口语化；搜索初始态补引导空态。
- **空态与加载**：回收站初次加载补骨架（不再闪「回收站是空的」）；日历空月文案改口（新建
  入口已上移底部导航中央添加钮）；日历月份标题回归字阶（w800→w600）、工具条按钮热区回 48、
  任务卡补水波反馈。
- **件杂**：关于页补右滑入转场；筛选器优先级档补全 P5；快速添加胶囊 / NLP chip 内边距回
  4pt 网格；统计总览卡栅格间距统一 `cardGap`。
- **文档**：docs/10 重命名为《移动端对标差距分析》并全文竞品名中性化（对齐批次文档口径）；
  docs/05 §4.5 完成态口径、§七常量（热区下限 44）、§十热区条目同步。

### 视图命名收尾：e2e 定位与规格文档同步（2026-09-25）

- e2e 冒烟 #39 用例的侧栏入口定位改「今天」（exact 匹配防任务行子串误中）；
  docs/04 / docs/05 规格中「今天截止 / 本周截止」视图名同步为「今天 / 近7天」。


### 重排档渲染流逾期置顶（2026-09-25）

- 拖拽重排（manual 档）此前按数据原序平铺，今天/近7天视图纳入逾期后逾期行
  会混在流中：渲染流改为逾期置顶平铺（`_manualReorderStream`，与标准分支的
  逾期置顶段同序），重排落库 `_reorderTasks` 消费同一流保证槽位索引一致；
  头行/分隔行不进流（会打破 ReorderableListView 槽位数学），无逾期时与旧
  口径逐字节一致。


### 日期展示口语化——列表/看板/表格/详情/表单全链（2026-09-25）

- **新增共享格式化**（`task_logic`）：`formatDueShort`（相对日期，带非零时刻时补
  `HH:mm`；本地零点纯日期不带时刻——时刻判定取本地字段，UTC+8 下
  `ms % 86400000` 恒非零的坑）与 `formatStampLabel`（历史/提醒戳：今天 / 昨天 /
  M月D日 / 跨年带年份，恒带时刻）。
- **消费面**：任务行右列（「今天 18:00」替代裸「今天」丢时刻）、看板卡与表格
  截止列（原 ISO `2026-09-24` → 「昨天」，表格列宽 64→76 容纳时刻）、详情属性行
  截止/开始日期、详情提醒行与历史时间戳（原 `2026-09-25 07:18` → 「今天 07:18」，
  历史行同步去掉 monospace）、新建表单日期/提醒值行与 NLP 解析 chip。
- `formatDueShort` / `formatStampLabel` 纯函数单测注入固定时钟覆盖边界。


### 项目视图行内去重项目名（2026-09-25）

- 列表 / 矩阵 / 多选行与看板「按状态」分组的卡片在**项目视图内**不再重复显示
  项目名（页头已是该项目，行内重述是噪音）；快捷视图、未分组、搜索等跨项目
  语境保留项目名着色段。表格视图保留「项目」列（结构化网格列位恒定）。


### 今天/近7天视图纳入逾期任务（2026-09-25）

- **视图窗口口径**：今天 / 近7天两个聚合视图改为「截止 < 窗口上界即命中」——逾期
  未完成任务进入「今天」页签与「近7天」视图，由既有逾期置顶段自然承接渲染
  （此前逾期任务只出现在项目列表，主聚合视图反而看不到）；与图标角标
  「今天截止或已逾期」计数口径统一，双端（移动 filterTasks / 桌面 task-filters）
  同步同口径。
- **命名随语义**：「今天截止」→「今天」、「本周截止」→「近7天」（视图已含逾期，
  原名不再准确）；逾期区下的分隔行按视图语境显示「今天 / 近7天」，项目等
  其余入口维持「其余任务」。
- 移动 603 项 flutter test、桌面 381 项 vitest 全绿（today/week 边界用例随新
  口径更新：昨日截止命中、明日零点起不命中）。

### 移动端底部页签主导航（2026-09-25）

- **底部导航栏落地**（`OrbitBottomNav` 原语 + `HomeShell` 壳式主导航）：今天 / 清单 /
  日历 / 统计四个一级页签经 `StatefulShellRoute.indexedStack` 各自持栈，切页签互不丢栈、
  页签内入栈（任务列表 / 搜索 / 回收站等）底栏常驻；任务详情、设置等根级路由覆盖
  全屏、底栏随之隐藏。页签选中态主题色高亮 + 切换触感反馈。
- **中央凸起添加钮承担全局新建**：48px 主题色圆钮（`OrbitFab` 新增 dimension 小档），
  新建落点跟随当前列表（`QuickAddContext` 登记页面筛选入参，预填项目 / 视图标记），
  长按直达模板新建；各一级页右下 FAB 统一上收，页面不再另设悬浮钮。
- **「今天」页签**：`/today` 成为启动默认落点，页头「今天 + M月D日 周X」日期副标
  （无返回键），完整复用今日截止视图的逾期置顶 / 完成进度线 / 已完成折叠卡能力；
  页签图标挂今日未完成计数角标（>99 折叠 99+）。
- **清单页信息架构收敛**：日历 / 统计升级页签后移除清单页对应入口行；快捷方式
  「今天」直达 `/today` 页签根。
- 全量 601 项 flutter test 通过（新增底部导航壳 4 用例：页签切换 / 中央添加 /
  角标计数）；模拟器目检页签切换、新建落库、详情全屏隐藏底栏、暗色模式。

### 桌面端四象限视图与完成进度线（两端对齐）（2026-09-25）

- **桌面视图档增至五档**（`ViewMode` 新增 `matrix`，工具栏第五钮 + localStorage 白名单 +
  内容区分支）：2×2 恒定四象限（宽屏无下钻态），每格色带/计数 + 格内独立 `useVirtualizer`
  虚拟化列表；行复用 TaskRow 信息层级（优先级竖条/勾选/标签/项目/提醒/截止/子任务进度），
  交互收敛为勾选完成 + 开详情 + 收藏（拖拽/多选在象限分桶下语义不成立）。`groupEisenhower`
  纯函数与单测同移动端逐字对齐；视图循环快捷键顺带修掉漏 table 档的既有缺陷。
- **任务面板完成进度线**（对齐移动页头）：工具栏底缘 2px 主题色通栏线，宽度 = 完成占比
  （width 过渡补间），Tooltip「已完成 x / y」；仅在既有未完成又有已完成时出现。
- **内存口径两端确认**：桌面 React Query 默认 gcTime 10min + 大列表 key 10s 收敛 +
  `perf-metrics` 双门禁（audit-unbounded 0 违例、growth-curve 阈值在 CI），与移动端
  autoDispose 改造对等，无需改码。
- 桌面 380 项 vitest + 37 项 Playwright e2e 全绿；浏览器目检（mock 四象限数据）验证
  矩阵渲染、进度线出现与勾选联动（20%→30%）。

### 移动端内存收口（2026-09-25）

- **五个 family provider 改 autoDispose**（`taskDetailProvider` / `taskActivityProvider` /
  `searchProvider` / `statsProvider` / `todoTasksSearchProvider`）：riverpod 3 的 family
  默认不自动回收，浏览过的每个任务详情/活动轨迹、搜过的每个关键词（含结果快照）、
  翻过的每个统计年份（含 365 天聚合）都常驻到进程结束；改后仅当前在看的实例驻留，
  离开即释放。
- **图片解码缓存封顶**：`imageCache` 从默认 1000 张/100MB 收到 300 张/60MB
  （`main.dart`，解码侧本有 cacheWidth 降采样，此处补缓存总量上限）。
- 全量 597 项 flutter test 通过——无用例依赖跨页缓存常驻语义。

### 移动端列表页头完成进度线与未完成计数（2026-09-25）

- **页头新增完成进度线**（`OrbitPageHeader.progress` 可选槽）：
  页头底缘 2px 主题色线通栏覆盖在 1px 描边之上，完成占比变化走隐式补间；只在
  「既有未完成又有已完成」时出现（看板/表格档隐藏完成行、Logbook 恒为完成集，不出线）。
- **标题旁未完成计数**：列表页标题右侧灰字小计数（Logbook 态不渲染），长标题与
  计数同行 `Flexible` 防溢出。
- 页头结构微调：水平内边距从 Container 移到标题行，进度线通栏；状态栏避让几何
  不变（既有几何测试全绿）。

### 移动端四象限视图（Eisenhower Matrix）（2026-09-25）

- **视图档新增第四档「矩阵」**（`TaskViewMode.matrix`；纯视图层实现，
  不动 Rust、不进同步）：页头 ⋮ 面板「视图」就地展开选档，编辑项目页视图示意图同步补齐。
- **轴口径**：重要 = 优先级 ≥ 高(3)，紧急 = 截止 ≤ 今天末（含逾期，本地日界）；
  已完成不入桶（`groupEisenhower` 纯函数 + 单测）。
- **概览 + 下钻两态**：概览 2×2 象限格（象限色带 + 行动短语 + 轴文案 + 计数 +
  前三条标题预览），点格下钻该象限全量任务列表，行复用列表档 `TodoTaskTile`
  （勾选/侧滑/提醒徽标全功能），返回行回概览。
- 象限识别色全部取既有 token（逾期红/待办蓝/琥珀/次要文本灰），零新增色值。

### 首批能力（2026-09-24 起，与上段同属 0.1.0 条目）

### 移动端快速添加面板档位改锚点卡片（2026-09-24）

- **共享浮层卡片原语** `OrbitFloatCard` / `showOrbitFloatCard`（`orbit_dropdown_panel.dart`）：
  锚点上方 / 页头下方双形态，页头下拉面板改走同一壳（不再各包一层边框）；右沿钳制修掉
  左置按钮右对齐时 240 宽卡片滑出左屏的"窄条"假象；宽度统一走 `orbitFloatCardWidth`
  （屏宽 - 32 钳制）。
- **档位交互改锚点卡片**：优先级 / 项目为锚在触发钮上方的单选卡片（点选即回填关闭），
  标签为锚点多选卡片（点行即选中/取消，无确认尾栏）；日期改快捷抽屉
  （今天 / 明天 / 下周 / 选择日期…/ 清除日期，与桌面 `QuickDateMenu` 同口径）。
- **选中态只落底部图标**：已选档位展开为「图标 + 具体值」文字胶囊（日期/项目/标签/张数
  直接可见，优先级只旗子变该档色），输入框上方的 chips 行删除；术语「清单」改「项目」。
- **触感只给勾选确认**：勾选框与左滑完成只在未选→已选时震（docs/05 §9.1），滑回来恢复/
  取消完成不震。
- 测试：`quick_add_sheet_test` 档位交互改新口径（含卡片落屏内断言）+ `calendar_screen_test`
  长按预填跟进为图标态；全量 590 例绿 + `flutter analyze` 零告警。

### 移动端密码输入抽屉与 AlertDialog 清零（2026-09-24）

- **新增密码输入共享口径** `orbit_password_sheet.dart`（`OrbitSheetScaffold` 骨架，1–3 个
  obscure 字段 + 可选说明，长度下限与两次一致校验原样保留）。
- **设置页 3 处**（改主密码 / 开启加密 / 指纹密码确认）与**同步页 3 处**（改同步密码 /
  升 v2 / 密钥包密码）改走该抽屉。
- **`AlertDialog` 全量清零**（仅剩附件图片预览用透明 `Dialog`，非选择/确认/输入不算违规）；
  `AGENTS.md` 与 `orbit_sheets` 分工注释同步终态：选择走底部抽屉（页头列表操作例外走
  下拉面板）、确认走确认抽屉、输入走输入型抽屉。

### 移动端编辑操作页直拖换段与实时预览（2026-09-24）

- **跨段直拖**：手柄行可跨卡片直接拖过「更多」标题换段（标题行不可拖起但会被实时挤开），
  落点槽位即插入位并提交；拖拽中顶部预览实时预演（插入撑开 / 闭合），跨段翻越给触感确认。
- **横滑跟手**：行左右滑动由 `Dismissible.onUpdate` 进度归一驱动预览让位与幽灵占位；
  跟手期间时长切 `AppMotion.instant`（图标与手指 1:1 零拖尾），松手后切回常规时长收尾；
  顺带修掉落位入场动画从未播过的问题（只播换段落位行）。
- 双卡片加滑动换段动画：行滑动与加/减圆钮同语义换段，段内手柄拖只调顺序不换段；
  纯逻辑 `reorderQuickActions` 单测覆盖。

### 移动端新建统一入口与输入型底部抽屉（2026-09-24）

- **新建统一走列表页快速添加面板**：侧栏 FAB、桌面快捷方式、日历 FAB、日格长按改调
  `showQuickAddSheet`（同一入口）；面板新增 `initialDueDate` 预填（日历长按口径）；
  完整表单仅留编辑态 / 全屏展开 / 模板套用三条路。
- **新建项目 / 新建编辑标签改输入型底部抽屉**（名称输入 + 色板 + 固定尾栏，与模板/
  筛选器表单同口径；空名屉内拦截 toast，控制器交抽屉子树释放）。
- 测试口径跟进（侧栏 FAB 断言改面板、`todo_screens_smoke_test` 同步）。

### 重复任务完成推进提示（2026-09-23）

- **完成桥返回下一实例**：移动 `todoTaskComplete` 改返回手写镜像 `CompleteTaskResult`
  （task + nextInstance，Rust / Mock 同口径）；详情页 / 列表页勾选与通知「完成」动作弹
  「已完成，已生成下一期：M月d日（周X）」（后台静默）；批量完成单槽汇总，
  「已为 N 条重复任务生成下一期」并入撤销浮层副文案。
- **桌面同口径**：单条 toast + 批量汇总（`formatCnDate` 由 `repeat.ts` 导出复用）。
  背景：单实例链模型下完成即克隆下一实例，无提示用户会对列表多出的一条感到茫然。
- 测试：`todo_complete_test` 补 nextInstance 契约断言。

### 移动端底部快速添加面板 + 「编辑操作」设置页（2026-09-23）

- **底部快速添加面板**（新文件 `apps/mobile-flutter/lib/modules/todo/quick_add_sheet.dart`）：任务子列表右下加号
  点击即弹（空态「新建任务」同一入口）——输入框「准备做什么？」+ 已选条件 chips（日期/优先级/清单/标签/图片数，
  点 x 单项清除）+ 快捷操作图标行 +「...」更多 + 发送圆钮。Modal 抽屉承载（`OrbitSheetScaffold` 骨架，
  键盘避让 + 0.7 屏高上限），**不做常驻输入栏**（窄屏会吃掉列表可视区，docs/05 §八）。
- **七档快捷操作**（`logic/quick_actions.dart`）：日期 / 优先级 / 标签 / 清单 / 图片 / 模板 / 全屏。
  默认工具栏四档，图片·模板·全屏收在「...」菜单（尾部固定「设置」入口）。**语音输入与「转换为笔记」不做**：
  本仓无语音插件、无笔记实体，不摆无后端支撑的假功能。图片走「先建任务再挂附件」（单张失败不阻断任务本身）；
  模板复用既有「模板选择 → 表单预填」链（与长按加号同源，`showTemplateCreateFlow` 抽出共用）；
  全屏=携当前草稿打开完整新建表单；标签为多选抽屉（本地勾选态 + 底部确定，任务未创建不能勾选即落库）。
- **提交口径与桌面 `QuickAddBar` 一致**：NLP 解析（`parseQuickInput`）显式值 > 面板手动选择 >
  当前快捷视图默认值（#39 视图标记；今日/本周截止归一 18:00）；标签取 NLP ∪ 手动选择的并集。
- **「编辑操作」设置页** `/settings/quick-actions`（设置 → 组织 → 编辑操作）：面板形态预览（只读）+
  **一张连续可拖列表**——段标题「更多」之上 = 工具栏直显档、之下 = 收进「...」菜单的档，
  **拖拽越过标题行即换段**（标题行不可拖起，但会被拖拽项实时挤开，分界线随落点移动；
  重排切段抽成纯逻辑 `reorderQuickActions` 可单测），同段内拖拽只调顺序；行内圆形加/减按钮
  是跨段移动的快捷路径。落本机偏好键 `todo_quick_actions`（未知名忽略、缺档补「更多」，
  跨版本新增档不丢）。零 DDL、不进同步。
- **本页动效**：预览行图标用 `AnimatedPositioned` 按槽位定位——换序/换段时**平滑滑到新槽位**；
  拖拽抬起走项目既有口径（1.02 放大 + elevation 6 + surface 底 + 起止轻触反馈），
  行内加/减圆钮底色与图标随归属渐变，抬起中的档位在预览里着强调色。
- 文档：docs/05 新增 §十二 规格 + §4.2 FAB 描述与 §八 不对称条目；docs/01 §3.2「快速输入栏」由
  「桌面专属」改为两端。
- 测试：新增 `test/quick_add_sheet_test.dart`（档位读写 3 例 + 跨段重排 4 例 + 面板交互 5 例 +
  设置页 2 例）；全量 575 例绿 + `flutter analyze` 零告警。

### 移动端页头下拉面板 + 「编辑项目」整页（2026-09-23）

- **页头 ⋮ 改为顶部下拉面板**（新原语 `shared/widgets/shadcn/orbit_dropdown_panel.dart`）：锚在页头下沿、
  不铺遮罩、条目成组带 1px 分隔线；带子项的条目**就地展开**（子项缩进到文案列、当前档打勾），
  展开期间其余顶层条目置灰且不可点（点它们只收起子菜单）；点面板外关闭。六项两组——「这个列表」：
  编辑项目（仅项目视图，push 编辑页）/ 视图（就地展开列表·看板·表格）/ 看板分组（仅看板档）/
  隐藏已完成（开关项，与已完成卡头行同源同态）；「怎么操作」：筛选（行尾回显已启用档数）/
  排序方式（就地展开五档）/ 批量选择（进多选并预选首条未完成任务）。
- **「编辑项目」由对话框升级为整页**（`apps/mobile-flutter/lib/modules/todo/project_edit_page.dart`，路由
  `/todo/projects/:id/edit`）：页头 `X` + 标题 + `✓`（无改动置灰、保存中转圈）+ `⋮` 更多；
  主体 = 名称行（文件夹图标按当前色染色 + 无边框输入）/「清单颜色」（无颜色 + 10 色预设 + 自定义取色）/
  「视图类型」（列表·看板·表格三张灰底线框预览卡，选中 accent 描边 + 右上打勾）。删除 / 归档与侧栏
  长按菜单**共用** `logic/project_actions.dart`（写路径不再两处各写一份，色板同理上收
  `logic/project_palette.dart`）。
- **自定义取色**（新原语 `orbit_color_picker.dart` 的 `showOrbitColorPickerSheet`）：shadcn `ColorPicker`
  承载（默认 HEX 档、alpha 关掉），新增 `hex_color.colorToHex` 落库；「无颜色」写空串——下游本就回落
  中性表现（侧栏项目图标取强调色、列表行项目名回落次要文本色）。
- **每项目视图档**：进某个项目按「该项目上次用的档位」渲染（本地键 `todo_view_mode_project_<id>`，
  未设过回落全局档 `todo_view_mode`），在项目上下文切档只写项目档；桌面视图档仍为全局单键（docs/05 §八）。
- **约定同步**：`AGENTS.md`「选择类交互统一底部抽屉」补例外条款——页头「当前列表操作」入口走下拉面板，
  面板内单选集就地展开、不再二次弹层；只有表单类入口（筛选）仍开底部抽屉。
- 测试：新增 `orbit_dropdown_panel_test`（6 例）与 `project_edit_page_test`（7 例），a11y 的色板热区例
  改挂整页；全量 560 例绿 + `flutter analyze` 零告警。

### 移动端任务列表版式重排（2026-09-23）

- **任务行改左右两列**：右列 = 截止日期（相对化：今天 / 明天 / 昨天 / `M月D日` / 跨年带年份；未来与今天主题蓝、
  逾期红）+ 元信息图标行（重复 / 提醒 `HH:mm` / 子任务进度 / 关联 / 星标），左列只留标题 + 标签 + 项目名——
  纯标题行不再被空白副标题撑高，行高统一 `minHeight: 48`。
- **优先级移到勾选框描边**（P1–P5 六档语义色，P0「无」回落中性灰），副标题里的 8px 色点退役：同一信息不再两处呈现。
- **任务区卡片化**：新增原语 `shared/widgets/shadcn/orbit_list_card.dart`（`OrbitCardSegment` 按段画描边与段间分隔线
  ——列表是懒加载 `ListView.builder` / `ReorderableListView`，整卡包裹会把万行任务一次性实例化，且非均匀 `Border`
  与 `borderRadius` 不能共存），整列未完成任务拼一张圆角白卡；逾期区块头与「其余任务」分隔行同为卡内段，
  标准列表条目由「按下标反算 od/rest」改为显式条目表（顺带消掉 od 为空时 `rest[-1]` 的越界隐患）。
- **列表尾部「已完成 N ⌄」折叠卡**取代页头 eye 开关：完成时刻倒序、直显上限 20 条 + 「查看全部」进 Logbook，
  manual 重排档挂 `footer` 不与可拖行混排；展开态落本机偏好新键 `todo_done_section_open`
  （旧键 `todo_hide_done` 只作一次性回落：老用户上次把已完成显出来过，首次进入即展开）。
- **页头收敛成 返回 + 标题 + ⋮**：视图模式 / 筛选 / 排序三档进底部抽屉，菜单项回显当前档位，筛选生效时 ⋮ 挂角标；
  多选态标题栏（已选 N 项 + 全选 / 退出）不变。
- **有意边界**：卡片与已完成卡只覆盖列表两档（标准列表 / manual 重排档）——看板与表格没有承接位，维持
  「隐藏已完成」口径；Logbook（done 快捷视图）本身即完成集，不再叠一层折叠卡。
  测试：新增 `orbit_list_card_test` / `done_section_test` 与日期相对化、优先级描边、勾选框描边覆写用例；
  全量 547 例绿 + `flutter analyze` 零告警（自绘描边另用一次性 golden 目检后删除）。

### 移动端长按拖拽修复（2026-09-23）

- **长按拖动后不再误弹操作菜单**：manual 档（拖拽顺序，默认档）整行长按拾起后，只要手指移动过
  （`Listener` 原始指针位移 > `kTouchSlop`）就只落位排序、松手不弹菜单。此前位移标记挂在
  `onReorderItem` 上，而它只在真换过槽位时才触发（拖开一圈又落回原槽位全程无回调），拖动后松手
  会凭空弹出操作菜单；原地纹丝未动仍是长按，菜单入口不变。

### 小而实用批次（2026-09-23，A 类四项）

- **移动端附件图片缩略图（docs/09 A9 落地）**：详情附件区图片行显示 32px 行内缩略图（新增原语
  `shared/widgets/shadcn/orbit_image_thumb.dart`），只对「已在本机落地且 ≤ 2MB」的图片读字节，
  解码按 `size × dpr` 降采样；字节缓存 12 条 / 16MB 双上限 + 插入序 FIFO 淘汰 + 区块 dispose
  整体清空。全屏预览加双指缩放（内置 `InteractiveViewer`）。此前只能靠文件名分辨截图。
- **Android 长按图标静态快捷方式**：新建任务 / 今天 / 搜索三档（`res/xml/shortcuts.xml` +
  三个自绘矢量图标 + Manifest `android.app.shortcuts`），原生只暂存动作 id、Dart 侧
  `ShortcutReceiver` 统一落点（侧栏处理器承接，冷启动动作先暂存后补发），语义不跨端重写。
- **列表行「关联」徽标（A4 投影的 C7 消费）**：双端列表行在任务有关联时渲染链环徽标（桌面
  `use-task-dependencies` + `task-list-view` 元信息行、移动 `taskDependencyFlagsProvider` +
  `TodoTaskTile`），关联行写事件经 db-invalidation 精确失效该投影。「被阻塞」档不做——双端详情
  抽屉的「添加关联」固定写 `relates_to`，没有入口写 `blocks` / `blocked_by`。
- **同步状态可视化（双端接 `cloud_sync_get_state`）**：设置页新增「同步账本」卡——各表各桶的
  指纹前 8 位、push / pull 水位线、远端清单 epoch、本机设备标识；桌面展开才拉取并随同步完成
  刷新，移动端进入页面 + 刷新按钮回读。移动抽象桥补 `cloudSyncGetState` + `SyncStateView`
  镜像 DTO（JSON 串解析），`ipc-mock` 的 `cloud_sync_get_state` 修正为 SyncState 结构。

### 桌面端补齐批次（2026-09-23，docs/07 #60–#63）

- **桌面两处对称（#60）**：①设置页新增「日历」分类，值行读 `holiday_meta.fixed_hour` → 0-23
  整点下拉写 `holiday_set_fixed_hour`，日历页两处更新按钮 tooltip 带上当前固定时刻（与移动端
  #59 同口径）；②`tauri.ts` 补 `fullBackupDeviceInfo` 包装，备份卡导出区显示「本机设备标识」
  （与备份清单 `device_id` 同源，恢复预览的「来源设备」即此值），`ipc-mock` 补同名命令。
- **桌面提醒相对档（#61）**：移动端 #53 的对称项。`lib/quick-dates.ts` 新增
  `buildReminderDueOptions`（截止当天 09:00 / 前推 1 小时·30·15 分钟；同刻去重、过期不过滤），
  `QuickDateMenu` 加可选 `dueDateMs` 前置「相对截止」组、`DateTimePicker` 透传；三处提醒入口全覆盖
  ——快速输入栏、详情抽屉提醒区、任务表单（经 `FieldDef.relativeDateField` 从同表单截止值实时取锚点）。
  产物仍是绝对毫秒 `remind_at`，零 schema 变更。
- **应用内更新兜底出口（#62，`docs/07 #50` 残余收口）**：新增 `lib/update-fallback.ts`
  纯函数 `resolveReleaseFallbackUrl`；检查/下载安装两条失败路径的 toast 加「复制下载链接」action。
  **安装方式识别（MSI/NSIS/便携/dmg）有意不做**：`bundle.targets="all"` 但 `latest.json` 只发布
  nsis/mac-app/appimage/deb 键、不发布便携产物，可靠区分 MSI/NSIS 需注册表查询或真机安装器验证，
  启发式误判会挡住本可升级的用户——故只交付可验证的兜底出口。
- **内存治理三连（#63，docs/09 A6/A8/A2 首步）**：①回收站列表加 `LIMIT 1000`，并把
  `purge_all_trashed_tasks` 改走独立 id/uuid 投影查询（原本复用列表函数推事件，加限后会静默漏发
  db-change；新用例锁边界）；②连接池上限提为常量 `MAX_CONNECTIONS = 3`（同步已串行化，池上限即
  内存下界）；③瘦行首步：列表通道裁剪列清单加 `'' AS uuid`（约 450KB/万行，必须空串不能 NULL——
  DTO 非空 String；消费方核实后双端零依赖），双端 mock 同口径，契约测试与桥一致性用例同步加断言。

> 本轮环境限制：JS 侧门禁（`pnpm typecheck`/`test`/`build`、Playwright）在本机不可用
> （node_modules 的 pnpm 重解析点无法穿透，离线无法重建），桌面 TS 改动以 IDE 类型诊断 + 人工复核
> 验证，最终以 CI 为准；**`docs/09` 的 cold-start 基线取数（P3）因此未执行**（需先 `pnpm build`）。
> Rust 侧 `cargo test --workspace --lib` 617 全绿、移动端 `flutter analyze` 零问题 + 516 全绿。

### 移动端日历节假日更新时刻可配（2026-09-23，docs/07 #59）

- 桥位 `holiday_set_fixed_hour` **双端早就绪**（移动 FRB 生成物 `holidaySetFixedHour` + Rust
  `api/holiday.rs`；桌面 `holiday_cmd.rs` 已注册命令），但两端 UI 均零消费、`HolidayMeta.fixedHour`
  也无处展示——每日自动更新时刻只能吃 core 缺省 08:00。本轮移动端接线：抽象桥暴露该方法（Rust 侧
  转发 FRB 既有函数，**零 codegen**）+ Rust/Mock 两实现（mock 落 `MockStore.holidayFixedHour`，
  clamp 0-23）；设置页新增「日历与节假日」卡（值行读记账 → 0-23 整点单选抽屉 → 落库 + toast），
  日历页更新按钮 tooltip 带上当前固定时刻（与设置页同一份 `holidayMetaProvider` 记账）；新增
  `_valueRow` 值行原语（形制同回收站「保留时间」行）。测试 2 例。桌面侧接线留后续。

### 移动端体验对齐批次 P1（2026-09-23，docs/07 #55–#57）

- **同步密钥治理三入口（#55）**：桥位 `sync_crypto_meta_version` / `sync_crypto_upgrade_v2` /
  `cloud_sync_rekey` 早已存在且桌面 `sync-recovery-page` 有入口，移动端此前**零调用**——v1 老用户
  无法在移动端升级密钥方案、「以本机为准重置云端」不可达、也看不到自己是 v1 还是 v2。本轮在同步
  密码卡补「本机密钥方案」版本行 + v1 设备才出现的「升级密钥方案到 v2」（密码对话框）+「以本机为准
  重置云端」（destructive 二次确认，解析 `result_to_json` 后给出推送模块/附件数）。Mock 桥三方法由
  「Mock 未实现」补齐同口径实现（store 新增 `syncKeyVersion`）。测试 4 例。
- **日历议程档（#56）**：桌面 `CalendarSubMode` 有 `month|year|agenda` 三档，移动端只有「月历网格 +
  当月按日列表」一屏。本轮补工具栏月/列表切换：议程档隐藏网格、整页让给按日分组列表、切入时一次性
  定位今天、日期头带休/班徽标（月档不带，对齐桌面 `showHolidayMark`），提示与空态文案随档位改口；
  「班」徽标底色抽为 `ChineseCalendarColors.workdayBadge` 单一来源。测试 2 例。
- **备份导出区本机设备标识（#57）**：`full_backup_device_info` 桥位双端均零消费；恢复预览已有「来源
  设备」，导出侧却无从知道本机标识。本轮在导出卡补一行「本机设备标识：<id>」（读取失败静默不渲染、
  不阻断备份链路），与恢复预览「来源设备」同值可直接对号。桌面侧同步接线留后续。

### 移动端「修改后立即同步」生效（2026-09-23，docs/07 #58 / docs/10 §A-2）

- **写路径触发 `push_only`**：新增 `services/sync_on_change_scheduler.dart`（进程级单例），由
  BootGate 唯一的 dbChanges 订阅转发——业务写路径落库 → **5s 滑动防抖**（对齐桌面
  `sync_scheduler.rs` 的 `ON_CHANGE_DEBOUNCE_SECS`）→ 门控（已配置云同步 && `sync_on_change`
  && `is_auto_sync` && 有同步密码且已解锁 && 引擎空闲）→ `cloudSyncPushOnly(origin: background)`。
  不做表过滤（引擎增量指纹未变时秒级跳过，无放大效应），配置每轮现读，开关改动下一轮即生效。
- **两处有意差异（移动端无后台调度器所致）**：①桌面 60s tick 兜底在移动端不存在，故推送
  进行中收到的写入在出窗后**补排一轮**，避免漏推只能等下一次编辑或切前台；②移动端无
  sync-progress 事件流，后台推送不占用标题栏「同步中」指示，仅成功后失效
  `syncConfigProvider` 刷新「上次同步」。
- **耗电/流量口径**：触发只来自用户真实编辑，每窗口至多一次推送，引擎忙 / 指纹未变时零上传，
  不做后台轮询（进入 / 退出前台的 `cloudSyncForce` 兜底保持原状）。设置页开关文案改口（标注
  移动端已生效 + 依赖「定时同步」总开关）。测试 10 例（调度器 9 例 + BootGate 接线 1 例），
  flutter 514 全绿。

### 移动端体验对齐批次 P0（2026-09-23，docs/07 #52–#54）

- **ICS 日历导入打通（#52）**：`ics` 预设此前只有 orbit-core（`CsvImportPreset::Ics` + `map_ics_rows`）
  与桌面导入卡接通，移动端预设停在 orbit/todoist/ticktick、文件选择器只放行 `csv/txt`——本轮补
  「ICS 日历」档、按档位放行 `.ics`、导入卡标题改口为「导入文件（迁移）」并补 ICS 文案；文件读取由
  `String.fromCharCodes`（Latin-1 逐字节转码，中文标题必乱码）改为 `utf8.decode(allowMalformed)`。
  Mock 桥按 core 口径补 VTODO 解析（unfold / TEXT 反转义 / PRIORITY 逆表 / DUE 三种形态 /
  VEVENT 忽略 / 块级跳过），`csv_import_test` 新增 5 例。
- **提醒相对档快捷（#53）**：提醒字段由「点行直进日期时间面板」改两段式——先给相对档（有截止：
  截止当天 9:00 / 前推 1 小时·30·15 分钟；无截止：今天·明天 9:00），末项「自定义时间…」进原面板。
  产物仍是绝对毫秒时刻（`remind_at`），**零 schema 变更**；同刻档位去重、过期档位不过滤（与日期
  面板允许选过去同口径）。纯函数 `reminderPresets` + 单测 4 例，表单交互回归 2 例。
- **任务行元信息补齐（#54，对齐桌面）**：列表行副标题原本只有「优先级色点 + 项目名 + 截止」，本轮补
  标签段（6px 色点 + 名，超 3 折叠 `+N`）、提醒段（铃铛 + `HH:mm`；未来取最近一条 / 全过期取最早一条、
  已完成实例不警示、到期未完转逾期红）、子任务进度段（`listChecks` + `N%`，0/100 不显示）。新增
  `displayReminder` 纯函数镜像桌面 `reminder-meta.ts`；桥位 `taskRemindersProjection` 由「零调用」
  转为接线，并在 `db_invalidation.dart` 为 `todo_reminders` 补提醒投影失效目标（增删提醒后徽标立即跟随）。
  `docs/05 §4.5` 任务行规格随之同步。

### 移动端 UI 批次（2026-09-22）

- **字号档（全局 TextScaler）**：外观字号档从逐处覆写 `fontSize` 改为全局 `TextScaler`，
  硬宽度列（表格 / 看板列 / 热力图）加保护，放大后不再挤断。
- **空态引导**：`EmptyState` 支持主行动按钮，接通任务列表与筛选器的空态出口。
- **下拉刷新**：主列表 / 侧栏 / 统计 / 回收站接 `RefreshIndicator`（本地重读 + 已配置时跑一轮
  云同步）；看板（横滑）与表格（定表头横滚）**有意不接**——与横向拖拽抢同一手势。
- **骨架屏**：自绘 `OrbitSkeleton` 原语（`surfaceSecondary` + `skeletonPulse` 呼吸），只铺首屏
  四处初次加载（详情 / 统计 / 主列表 / 侧栏），**有旧值可守时不出现**；二级页与按钮内 loading
  保留 spinner。
- **视图切换过渡**：列表 / 看板 / 表格三态切换加淡入 + 上滑 3%（200ms），key 只跟视图走——
  任务增删、骨架落定、下拉刷新不重播整列表。
- **卡片去阴影**：卡片统一收口 `OrbitCard`，去掉 v2 阴影，回到「1px 描边 + 表面分层」口径。
- **行退场动画**：标准列表的删除 / 离场型完成播 300ms 高度收起 + 淡出；写库仍立即落库
  （ADR 0005），只延迟主列表那次失效，其余缓存即时刷新；边界与取舍见 docs/05 §9.2。
- **无障碍**：操作按钮补读屏标签（`IconButton.tooltip`），色点热区统一补到 48（`touchTarget`）
  且视觉直径不变——口径见 docs/05 §十，回归 `test/a11y_test.dart`（顺带修掉标签色板抽屉的
  色点仍是 40 裸点、未补热区）。
- **动效 token 收口**：路由转场与滚动定位的硬编码时长 / 曲线收进 `AppMotion` 别名
  （`pageInCubic` / `pageOutCubic` / `scrollSettle*`，数值零变化，`app_motion_test` 锁值）；
  删除零引用的 `pageIn` / `pageOut`。
- **依赖瘦身**：删除热力图副本与三个零引用依赖。
- **底部抽屉口径收口（`OrbitSheetScaffold` / `OrbitSheetActions`）**：新增抽屉骨架原语——手柄 +
  标题 + **可滚内容区** + **固定底部按钮行**，确认/取消类按钮一律钉在抽屉底部且标签居中
  （shadcn 按钮内标签盒子与按钮同宽，默认 `TextAlign.start` 会贴左，观感"字不在按钮中间"；
  圆角/高度未动，仍为 `AppShapes.medium`／shadcn `radiusMd` = 14）。已迁移：确认弹层、
  日期时间选择器、描述编辑、筛选器新建、模板新建/编辑、云同步面板、重复规则「确定」、
  列表过滤「清除全部筛选」（后两者原先在滚动区内，会随内容滚走）；口径与回归见 docs/05 §十一。
- **任务行样式收敛 + 拖动排序改整行长按**：任务行去卡底 / 去阴影 / 去描边，仅保留下沿 1px
  分隔线（与多选态行同形制，整列不再是一摞白卡），行尾拖拽把手图标移除；manual 档（拖拽顺序，
  默认档）拖动排序由「行尾把手」改为**长按 500ms 拾起整行**（不再与上滑滚动 / 左右滑抢手势），
  **拾起后原地松手仍弹操作菜单**——菜单入口与功能零损失（其余排序档 / 看板 / 表格长按照旧）。
  口径见 docs/05 §4.5 / §9.2。
- **破坏性按钮实心化**：`sh.Button.destructive` 常态填充原是 shadcn 默认的 50% 透明
  `destructive`（白字淡粉，被用户读成「按钮不可点」）→ 全局覆盖为 token 实色
  （`shadcn_theme.buildDestructiveButtonTheme`：悬停/按下混白 10% 变浅、禁用回落中性表面），
  与桌面 `bg-destructive text-white hover:bg-destructive/90` 同口径。

### 移动端 UI 基座迁移与弹层口径收口（2026-09-21）

- **UI 基座迁 shadcn_flutter**：`app.dart` / `app_dimens.dart` / `app_shapes.dart` /
  `app_theme.dart` / `orbit_accents.dart` / `main.dart` 与六个设置页统一到新基座，新增
  `core/theme/shadcn_theme.dart`（+159 行）承载组件主题，`icon_map.dart` 同步扩到 +175 行。
- **图标收口 `OrbitIcons`**：全站 20+ 页面不再各取各的图标常量，`icon_map.dart` 108 行改为一处映射。
- **底部抽屉统一承载**：`orbit_sheets.dart`（135 行改）收敛抽屉入口与几何，
  `orbit_page_header.dart`（36 行）同步页头；顺带修掉月历翻月错位（`orbit_month_calendar.dart`
  18 行）。
- **时分选择恢复滚轮下拉**：日期面板的步进器行改回下拉 + `CupertinoPicker`
  （`orbit_date_picker.dart` 266 行改）——步进点击在真机上过慢。
- **v3 迁移遗留收口**：日期面板 / 月历 / 热力图（+95/−33）与根部 `DrawerOverlay`（+24/−8）补齐；
  同时修「弹层确认值丢失」——确认后原输入被清空。
- **toast 浮层卡片溢出**：`orbit_toast.dart`（+50/−41）修长文案撑破卡面，并写清「不自动收」的
  入口口径。
- **测试壳对齐**：12 个测试文件补 `DrawerOverlay` 与 v3 弹层 / 懒列表 / 计时器口径（+193/−111），
  避免用例与新承载脱节。
- **文档**：`AGENTS.md` 同步 v3 规格，并补 shadcn 弹层三坑与测试计时器口径。

### 移动端撤销浮层常驻修复（2026-09-20）

- **症状**：批量改优先级等操作后，「已调整 N 个任务的优先级 / 撤销」浮层一直不消失。
- **根因**：`WaitToast` 对带动作按钮的条目特意不启动自动收起定时器（原意是等用户
  处置），而撤销浮层本就只在 5s 窗口内有效——窗口过后仍长驻挡住内容。
- **修复**：`WaitToast` 新增 `autoDismissAfter` 参数与 `defaultDwell`（2.6s）/
  `undoDwell`（5s）常量；撤销类调用点（任务列表 `_offerUndo`、回收站彻底删除）
  显式传窗口时长到期自动收。顺带修掉撤销浮层描述写死「已移入回收站的任务可在
  回收站恢复」——非删除类操作的撤销不再显示该指引。
- **回归**：新增 `test/wait_toast_test.dart` 4 例（撤销条自动收 / 纯提示自动收 /
  提醒条与错误引导条按设计保持常驻）。

### 移动端提醒「推迟」丢失修复（2026-09-20）

- **症状**：通知上点「推迟 10 分钟」后，任务里的提醒直接消失、且到点不再提醒。
- **根因**：引擎到期处置（`todo_api::advance_fired_reminder`）会把非重复任务的
  提醒行软删，而移动端推迟通道只重排系统闹钟**不写 DB**（后台 isolate 无法重入
  FRB 的历史约束）——于是提醒行被引擎清掉，紧随其后的 db-change 重排
  （`cancelAllPendingNotifications` + 按 DB 排）又把刚排上的推迟闹钟一并取消。
- **修复**：推迟落成 DB 事实（软删旧时刻行 + 新建推迟时刻行，与桌面
  `reminder-snooze.ts` 删旧建新同语义），新增 `lib/services/reminder_snooze.dart`：
  ① 前台（主 isolate）经 `NotificationService.onSnoozeAction`（BootGate 注入）
  点即落库；② App 不在前台时 action 由独立后台 isolate 回调（主 isolate 注入的
  静态回调与 FRB 在隔离区都不可见），意图写入 `dart:io` 暂存文件
  （`SnoozeSpool`），回前台（resumed）/冷启动时 drain 写回；③ **孤儿闹钟落地**
  为主通道（真机复验后调整）：Android 上后台 isolate 的 `Directory.systemTemp`
  实际不可写、且 DB 旧行多已被引擎清理，故改为重排前与回前台时读系统 pending，
  对「任务存活未完成 + 无提醒行 + 时刻在 (now, now+24h]」的闹钟补建提醒行；
  配套 `NotificationService.cancelAlarmFor`——用户手动删提醒时同步撤闹钟，
  避免残留闹钟被误判为推迟产物而复活。
  另修正推迟起算点为 `max(现在, 原时刻)`（补扫场景不再把新时刻排到过去），
  过期意图丢弃不补建（避免闹钟响过之后再弹一次）。
- **回归**：`test/reminder_snooze_test.dart` 20 例（计划纯函数各分支含孤儿四态、
  前台落库删旧建新/幂等/不误删其他时刻行/过期丢弃、暂存文件往返与脏行容错、
  补齐执行）；ADR 0002 §决策语义变化同步修订「后台不写 DB」旧口径。

### 移动端多选崩屏修复（2026-09-20）

- **多选进入即红屏**：`sub_list_screen` 非重排列表分支（选择态强制回落、切出
  「拖拽顺序」档后即走该分支）的逾期置顶 item 索引，在**无逾期任务**时算成
  `rest[-1]` → `RangeError (length)` 整屏红；改为逾期区为空时直接映射
  `rest[index]`，并修正逾期区偏移（旧实现把 `od[0]` 渲染两次、丢掉最后一条逾期行）。
- **回归守卫**：`todo_screens_smoke_test` 新增两例——无逾期任务进多选不崩、
  非重排档下逾期区每行只渲染一次（旧实现在 ≥2 条逾期时重复首行）。

### 移动端确认类交互统一底部抽屉（2026-09-20）

- **新增确认抽屉原语** `shared/widgets/confirm_bottom_sheet.dart`：`showConfirmBottomSheet` =
  拖拽手柄 + 标题/说明（长预览体走 `content`）+「取消 / 确认」按钮行，破坏性操作 `destructive`
  红底；返回 `bool`——确认 `true`，取消 / 点遮罩 / 下滑一律 `false`，纯告知场景 `cancelLabel: null`
  只留一个按钮。
- **确认类 `AlertDialog` 全量迁移到抽屉**：回收站彻底删除与清空、任务单条与批量删除、
  项目删除与删除保护提示、保存筛选器/模板/标签删除、子任务/评论/附件删除、
  同步冲突恢复与清空、备份恢复/版本不一致/删除、通知历史清空、关闭加密（二次确认）
  与清除主密码、明文导出与 CSV 导入确认、断开云同步与清除同步密码缓存。
- **`AlertDialog` 仅保留带 `TextField` 的输入表单**（新建/编辑项目与标签、改主密码/
  改同步密码/输密钥包密码）；口径写入 `AGENTS.md` 移动端约定与 `docs/05 §4.1`，
  `sync_settings_page_test` 的确认定位随形态由 `AlertDialog` 改为 `BottomSheet`。

### 移动端动效对齐微软 To-Do（2026-09-20，仅动效层）

- **动效 token 单一来源**：新增 `core/theme/app_motion.dart`（时长/曲线/缩放档）；
  `AppDimens` 移除旧时长常量，`wait_toast` / `sync_status_button` 迁移至新 token。
- **勾选反馈**：`CircleCheckbox` 加底色渐入 + 对号缩放淡入（构造签名不变，7 处调用点零改动）
  + 点按触感反馈。
- **完成态标题**：新增 `AnimatedStrikethrough`——保留真实 `Text` 节点，其上按行度量自左向右
  绘制删除线并过渡文字色，控制器初值即终态故滚动入场不重播；接入列表行/选区行/详情标题/
  子任务/看板/表格/日历/搜索/筛选预览共 9 处。
- **行入场与拖拽**：标准列表分支新行高度展开 + 淡入（只播"新出现"的任务，不整表重播）；
  任务行与侧栏项目拖拽加抬起放大 + elevation 与起止触感。
- **底部抽屉**：选择类/更多操作/表单三类统一 `sheetAnimationStyle` 轻快入场（入 250ms / 退 150ms）；
  日期选择器视图切换时长收口 `AppMotion.viewSwitch`。
- **零视觉漂移**：布局/间距/字阶/色值/圆角/直径/信息架构/路由全部未动，桌面端与 Rust 侧零改动。
  动效清单与五条有意边界记 `docs/05 §九`，竞品口径同步 `docs/07 §2.1/§2.3`。

### 移动端补齐（对照桌面命令 + 新页面，2026-09-20）

- **FRB 桥补齐 10 函数缺口**：`todo_labels_get` / `todo_task_labels_get` /
  `todo_tasks_recalc_percent` / `business_count` / `todo_projects_get_by_uuid` /
  `todo_tasks_get_by_uuid` / `cloud_sync_force`（进入/退出应用专用）/
  `ping` / `crypto_sha256` / `crypto_random_hex`；Dart 侧 OrbitBridge 抽象、
  Rust/Mock 两实现、mock_store 同口径，BootGate 生命周期改走 `cloudSyncForce`。
- **保存筛选器七键可视化构建抽屉**：状态/最低优先级/天内截止/项目/标签/
  仅逾期/仅收藏七键，替代手写条件文本框；行内编辑钮支持更新已有筛选器。
- **详情页**：关联任务搜索增删（全局搜索选人 + 跳详情 + 解除）、子任务完成
  进度条、附件拍照（相机）与文件双来源（分享文本建任务仍由 ShareReceiver 覆盖）。
- **外观设置页**：主题三态（跟随系统/浅色/深色）+ 字号/字重三档，全走
  LocalPrefs 字符串读写，写后即时重建主题；app_theme 注释口径同步。
- **通知历史页**：类型过滤/分页（50 步进，上限 200）/清空 + 提醒总开关
 （`reminder_enabled`，关后仅记历史不弹窗）；开机经 `db_maintenance`
  清理过期通知日志（30 天 TTL）。
- **关于页**：package_info_plus 真实构建版本 + 更新日志分区 + 开源许可入口；
  设置页关于卡版本号同源；组织卡新增外观/通知历史入口；安全卡新增清除主密码
  入口（二次确认后路由到关闭加密库迁移流程）。

### 产品与平台

- **本地优先、零遥测、端到端加密**的跨平台任务管理应用：桌面 Tauri 2（Windows /
  macOS / Linux）+ 移动 Flutter（Android / iOS，ADR 0003），无账号、无订阅；应用显示名
  「循迹」（进程名 `orbit`）。
- **业务逻辑全量下沉 Rust 核心**（`crates/orbit-core`）：CRUD、重复规则引擎、提醒到期
  处置、回收站 TTL、统计聚合、CSV/ICS 导入导出、附件内容寻址、节假日；双端壳只保留
  薄 UI 与桥接（桌面 Tauri command + `src/lib/tauri.ts`；移动 `OrbitBridge` 抽象 →
  FRB `RustOrbitBridge` / `MockOrbitBridge`），桥接签名双端同名同参、mock 同口径。
- **事件总线**：db-change 单播双端壳（桌面 Tauri event / 移动 FRB event stream），
  前端缓存失效链统一依赖；桌面事件泵只传 `table` + `op` 精简载荷，广播溢出（`Lagged`）
  时补发全量失效哨兵而非终止转发。
- **monorepo 重组**（omnipass 模式）：根 Cargo workspace 只管 `crates/*`，
  `apps/desktop-tauri/src-tauri` 为嵌套独立 workspace，移动端经 cargokit 复用 core；包名统一
  `orbit-core` / `orbit-flutter`，pnpm lockfile 上收仓库根；Rust 工具链与 FRB codegen
  版本双双锁定（1.96 / 2.12.0）。
- **品牌资产管线**：`scripts/generate_icons.py` 一次产出桌面 PNG/ICO/ICNS（手写 ICNS
  容器，无 iconutil 依赖）+ Android 五密度图标 + 通知剪影；图标定标改**短轴撑满**
  （主体放大约 21%，任务栏小图标不再显小），v5 透明底「圆环轨道」全族重生成——ICO
  十槽结构与首帧 256px（任务栏取用位）不变。

### 任务核心

- 任务 / 子任务 / 项目 / 标签 / 评论 / 任务关联（6 类关系）/ 六档优先级（含「无」档
  全程着色）/ 多提醒 / 开始日期 / 完成进度 / 收藏。
- **重复任务**：规则编辑器（每周几掩码、结束条件、when done、完成后推进锚点）+
  「下次 M月d日（周X）」具体日预览（Things 口径）+ 推进引擎下沉 core 单事务（完成后
  自动生成下一实例，三端同一入口）；滚周期双轨迹——原实例记「已滚动下一周期」、新实例
  记 `create(from=repeat, parent_id)` 使自身历史可溯源，幂等再完成不重复记。
- **子任务转独立任务**（承接父任务项目 / 优先级 / 日期，完成事实保留）+ **一键复制任务**
  （克隆字段与子任务，副本紧邻原位）+ **项目归档**与项目颜色（侧栏圆点 + 全展示位按色渲染）。
- **任务模板**（同步表第 11 张：周报 / 报销单 / 差旅清单免从零搭）；**保存的筛选器** +
  可视化构建器（裸 JSON 手填退役，工具栏「存为视图」一键固化）。
- **回收站**：软删墓碑 → 列表 / 恢复 / 彻底删除 / TTL 守护，双端同语义；彻底删除与清空
  支持延迟提交 + 5s 撤销窗口（ADR 0005）。
- **通用撤销**（Ctrl+Z 全局栈，完成切换 / 批量操作 / 删除全接入）；删除类操作统一确认与反馈。
- **活动轨迹三段可读**：任务活动日志（对标 Todoist Activity log）——update 轨迹追加前后值
  变更集 `changes`（日期→本地日串、项目 id→项目名、长文本 60 字截断；重复规则六字段合并
  为单条 `repeat_rule` 快照），子任务 / 评论 / 关联 / 提醒 / 附件从属对象新增独立轨迹
  （附件按 hash 幂等挂接、子任务提升双埋点），老行无 changes 自动回退字段名清单；双端历史
  区块固定取最近 30 条，满档显「仅显示最近 30 条」+「显示更多」一次展到 core clamp 上限
  100；移动端详情页新增「十、历史」区块（FRB 只读桥 `task_activity_list`，格式化纯函数
  镜像桌面 `activity-format.ts`）。
- **列表逾期置顶分组**（未完成逾期任务永远先被看见，双端）+ 行内子任务进度百分比 +
  行内提醒徽标四视图贯通。

### 视图与交互

- 五套桌面视图：**列表**（全量虚拟化 / 拖拽排序 / 固定 57px 行高 / NLP 快速输入）、
  **看板**（列内虚拟化 + 卡片多选批量 + 键盘可达）、**日历**（月 / 议程 / 年三档，农历
  副标签、节假日徽标、圆点拖拽改期、右键新增预填日期）、**表格**（第四态，六列概览 +
  多选 + 键盘导航）、**Logbook**（完成历史按完成日分组回看，默认隐藏已完成）。
- **「我的一天」**置顶快捷视图（数据层 `my_day_date` + 四入口 + 视图内新增自动带视图标记；
  今日 / 本周视图内创建的截止时刻统一归一 18:00）。
- **全局搜索**（Ctrl+K，跨任务 / 项目 / 评论；后升级 FTS5 短语级全文检索）+ 命令面板
  （新建任务 / 切主题 / 切视图）+ 全局快速捕捉热键 `Alt+Shift+O` + 快捷键帮助面板
  （`?` 呼出 + 设置页常驻入口）。
- **多选批量**：shift 区间选 + 底部工具条（批量改期 / 优先级 / 项目 / 删除，图标按钮
  紧凑形态即点即执行）+ 键盘批量（x 选中 / Esc 退选）。
- **日期选择器与日历视图统一（双端）**：日期弹层与日历视图共用同一套日格（农历 / 节日 /
  节气副标签、休班徽标、周末蓝字、今天实心强调块、选中描边）与同一份节假日缓存，失效后
  两处同步刷新；桌面新增 `PickerCalendar`（复用 `MonthCalendar` md 档，`DatePicker` /
  `DateTimePicker` / 详情抽屉三处内联日历与快捷新增条两处全部替换，删除 react-day-picker
  封装与依赖）；移动端 `WaitDatePicker` 日视图由 mini 圆格改 `AppMonthCalendar` medium
  档并整面板可滚。
- **日历滚轮步进**：日期弹层整体滚轮切月、日历视图月历滚轮翻月、工具栏年 / 月分段各滚各、
  年视图滚轮切年；阈值 24px + 前后沿节流（单击零延迟、连滑零丢步），下拉展开时滚轮只滚
  列表，Ctrl+滚轮仍是浏览器缩放；同批修掉月份下拉 10~12 月「月」字截断与日格数字垂直偏移。
- 交互口径统一：tooltip 主题色底白字、滚动条全项目标准、空状态垂直居中、弹层飞入与
  行高 / 溢出的全库排查。

### 提醒与通知

- 提醒到期处置**下沉引擎**（已完成实例不再提醒、僵尸行清理）+ 详情页 / 快加栏 / 表单 /
  移动端全入口接线；新增任务不再默认填「一小时后」提醒。
- 桌面：三平台系统通知（右下角弹窗）+ **推迟 10/30/60 分钟**按钮 + 点击通知直达任务
  详情 + **Windows 计划通知**（托盘退出后提醒仍可达）+ AUMID 身份注册（DisplayName=Orbit）。
- 移动：**后台闹钟托管**（精确闹钟授权引导、AOT 可达性修复）+ 通知**推迟 / 完成**双
  action + 灵动岛类别 + 双通道去重。
- **通知历史中心**：提醒呈现轨迹可回看。
- Android 存在感链条补全：**桌面小组件** + **快捷设置磁贴** + **图标角标**（今日 +
  逾期未完成数，双口刷新）。

### 加密与安全

- **SQLCipher 本地库** + 主密码体系（设置 / 解锁 / 修改 / 清除）；Android 明文降级
  平台边界记入 ADR 0001 与 `PRIVACY.md`；`PRAGMA` 逐连接注入 + 每连接 `cache_size` 封顶
  （修复 SQLCipher 多连接读出密文的数据损坏级隐患）。
- 移动端**生物识别解锁**：指纹代替主密码解锁加密库。
- **云同步端到端加密**：AES-256-GCM + zstd 压缩、PBKDF2 600k 单调不降级；客户端密文
  上行、密钥不出本机；`crypto/config`（明文 JSON，存储端可改写）、本地 meta、
  `.orfullsync` 文件头三入口统一走 `ensure_kdf_strength` 下限 guard（下限取历史最小值
  200k，避免挡存量），关闭「存储端把迭代降到 1 次」的降级路径。
- **同步密钥方案 v2**：Data Key 由密码确定性派生，结构性消灭 KeyMismatch 分叉态；
  配套双向 rekey / 迁移命令与恢复页（含「以本机为准重置云端」5s 冷静期确认）。
- **错误串脱敏** `brief()`：截 200 字符并丢弃含 `Authorization` / `Credential` /
  `<StringToSign>` 的行，S3 原始响应体回显与用户输入 endpoint 的 userinfo 不再落
  `sync_history.error_message`、`app_log.log` 与 UI tooltip。

### 云同步

- **三协议适配器**：WebDAV / S3（含阿里云 OSS 兼容）+ 传输层条件写（ETag `If-Match` /
  `If-None-Match` 与 HEAD 存在性探测，S3 / WebDAV 各自实现，不支持条件写的服务端由写后
  回读校验兜底）；不再为判断「远端有没有数据」而下载整个模块文件。
- **存储结构：表级分桶差量 + 单一清单 CAS**。云端布局为 `manifest.orsync`（唯一真相源：
  epoch + 表分桶索引 + 墓碑水位线）+ `tables/{表}/{桶}.orsync` + `tombstones/{表}/{YYYY-MM}.orsync`；
  数据按 uuid 稳定哈希分 64 桶，**单行编辑只重传 1 个分桶**；清单写入带前置条件 + 写后
  回读校验，多设备并发写从「静默覆盖」变为「可检测冲突并自动收敛」；Push 采用「远端清单
  拷贝 + 本地变化桶覆盖」，不再删除他端桶条目，消除「后写者抹掉前写者新增行」的窗口。
- **墓碑水位线回收**：墓碑按本地时区月份分桶，按所有设备同步检查点最小值安全回收（只删
  已确定被全部设备看到的墓碑，设备数 < 2 时不回收），清单不再无限膨胀。
- **增量同步 + 账本持久化**：模块指纹 + 单模块失败隔离，启动 / 定时 / 修改后立即 / 手动
  四路触发；重启不再每启必全量；**增量同步历史**（成败 / 耗时 / 冲突数）可回看。
- **大附件传输**：内容寻址 + S3 原生 multipart 分片 + WebDAV 自造分片协议（>8MiB 起分片、
  断点续传）；确定性 nonce 派生（同明文同密文，续传前提）；HTTP 超时语义由「总超时」改
  「读超时」——慢而在动的大传输不再被 30s 线掐断。
- **进入 / 退出应用强制同步**（桌面 + 移动）：只要「已配置云同步 + 已解锁」即执行，
  忽略自动同步开关 / 同步间隔 / 修改后立即同步设置；桌面进入延迟 1.5s 触发，托盘退出与
  系统真退出路径在退出前阻塞同步（上限 15s，超时放行并留日志），前端显示退出遮罩；
  移动端 `resumed` 进入同步、`paused` 尽力同步（6s 超时，被系统冻结则放弃）。
- **逻辑时钟（HLC）裁决**：业务写路径时间戳改为单调逻辑时钟（推进 `max(wall, last+1)`、
  合并时按远端时间戳推进、`cfg_kv` 持久化跨重启不回退），LWW 比较键由裸墙上时钟换成逻辑
  时钟——同毫秒写入不再平局、时钟回拨不倒退，设备间时钟漂移造成的**系统性**偏置在首次
  同步后即被消除；实现**折叠进既有 `updated_at` / `deleted_at` 列**，零 schema 变更、
  向后兼容旧行（决策见 `docs/03` §八）。
- **冲突败方副本 + 查看 / 恢复 UI**：LWW 裁决丢掉的败方整行快照不再静默消失，落本地表
  `sync_conflicts`（与合并同一事务、容量上限 500 条）；只留档**真并发**冲突（双方记录都晚于
  上次同步基线）；双端设置页新增「冲突记录」：字段级差异对照、一键恢复为败方版本（发起新的
  本地写入，下一轮同步胜出）、忽略与清空。该表为纯本地表，不随同步、不进备份。
- **左上角云同步状态图标**（桌面 TitleBar 左端 + 移动首页标题栏左端）：同步中主题色旋转环、
  成功后对勾回弹（约 1.8s 回落待命）、失败红点常驻并可查看原因；桌面悬浮提示显示「当前状态 /
  上次同步 / 下次自动同步（估算）」，点击立即同步；未配置云同步或密码未解锁时点击直达设置页
  引导。原右下角「后台同步中」悬浮指示条移除，同步状态与进度统一由云图标承载。
- **完成提示与失效链诚实化**：无任何推拉且无错误时显示「已是最新，无需同步」（此前显示
  「推送 0 模块」，易被误读为失败），并修复清单 CAS 并发重试耗尽时模块计数丢失；pull 回报
  `changed_tables`，双端按真正写入的表精确失效缓存（未知表回退全量），修掉「只拉附件」那轮
  `pulled_modules == 0` 导致界面不刷新。
- **失败可见性**：后台自动同步与「修改后立即同步」失败改走 `log::warn!`（此前 `eprintln!`
  在打包 GUI 丢失，`app_log.log` 无痕）；多表失败合并入同步历史单条；进度事件的模块名取
  真实模块定义。
- **推送性能（docs/09 A10）**：新增 push 专用水位线 `SyncState.last_pushed_clock_ms`（与
  pull 的冲突判据基线刻意分离——后者在 pull 结束推进到本轮结束时刻，复用会把「本轮开始前的
  本地编辑」判成非脏而漏传），配合「存活行数与远端清单条目比对」检出 merge 应用墓碑造成的
  软删这类时间戳早于水位线的集合变化；非脏桶零指纹重算、零序列化、零载荷构造——10k 行库
  「改一行后同步」的本地序列化从万级行降到 1 个桶（~156 行）；同一轮同步内 raw / 包装适配器
  共享同一底层实例（一 run 一 Client，phase 间复用热连接）。
- **五轮系统性探查收口**：① 前三轮（09-07 / 09-13 / 09-14）——附件首传空列表三分叉（解
  死锁）、pull 漏拉窗口封堵、附件 GC↔pull 打架循环终结、rekey 中断一致性、push 模块级错误
  隔离、WebDAV PUT 409 自愈、附件存在性探测错误分类（403/5xx 不再被当「不存在」）、冲突裁决
  计数全链透传；② 第四轮（09-18）——push 组装清单时整体替换远端索引致他端同轮桶条目被孤立
  （改桶级合并）、换密 rekey 后桶指纹密钥无关致增量全跳与云端停留旧 Key 密文（新增强制全量
  重传）、pull 存在失败表时不再推进清单 epoch、merge 表级失败回滚事务并向上抛错、push_only
  与 rekey 补业务级网络重试、S3 错误体中文截断 panic；③ 第五轮（09-19）——清单乐观锁
  （ETag CAS）**在生产链路从未发出过条件请求**（`BasePathAdapter` 漏转发
  `download_with_token` / `upload_conditional` / `exists` 三个 trait 方法，落到 mock 友好
  退化默认而单测 mock 恰实现了真方法，长期假绿；已补转发并以契约测试钉住「包装器与两适配器
  覆写同一组方法」）、WebDAV 大附件分片协议（>8MiB）自落地起从未执行（包装器先拼 `base_path`
  而分片判定要求 `path.starts_with("assets/")`；改按「上一段目录名 == assets」判定并把分片根
  随路径推导，分片落在 `{base_path}/assets_parts/`）、回收站物理清理守卫线被非干净轮次推进
  （记账收口到引擎唯一回写点 `advances_ledger()` = 非跳过且无错误，删除四处壳层回写）；
  ④ 减熵——删除死代码 `AdapterType`、`SyncAdapter::list_files` 及全部实现、
  `gc::collect_garbage` / `missing_tombstone_buckets`、恒 0 的 `RemoteFile.lamport_version`、
  空目录 `src/manifest/` 与 `src/sync_bundle/`。
- **协议合规小修**：S3 列举补 `Size` / `LastModified`（云端备份列表「最新在前」此前在 S3 上
  退化为最旧在前）、multipart 失败补 `AbortMultipartUpload`（孤儿分片不再长期占桶）、Complete
  请求体转义服务端 ETag；WebDAV href 百分号解码（中文 / 空格备份名不再乱码）、PROPFIND 207
  按 propstat 状态码取舍、补申请 `<getetag/>`（列举侧并发令牌与条件写同源）；适配器错误判定改
  typed variant（不再按错误串嗅探 409 / AncestorsNotFound）；跨设备整数外键改由父行 uuid
  承载、桶指纹排除本端 id。
- **ADR 0010 第一拍**（AAD 绑定两拍发布的前置拍）：布局版本门禁 `!=` → 大小判定（可区分
  「未来版本」与「上古版本」）；新错误码 `PayloadVersionMismatch`（tag `payload_version`，
  双端归类为「升级应用」提示，不跳密钥恢复页）；`DeviceCheckpoint.app_version` 能力协商位
  （清单为加密 JSON + serde default，零迁移）；AAD 绑定代码入库（`PAYLOAD_VERSION=0x02`，
  只绑表桶对象路径、附件永不做），写侧由「清单内全部已登记设备 ≥ 0.2.0」门控、本版默认关闭
  ——第二拍发布后自动打开，门禁代码无需再改。
- **两个上线阻塞修复**：首同步补传 `crypto/config`（第二台设备入环 KeyMismatch）与 Android
  release 构建补 `INTERNET` 权限（真机云同步 / 云端备份全线静默失败）。
- **合并事务原子化**：单表「数据合并 + 墓碑应用」收敛为同一事务，消除半合并窗口。
- **故障注入假服务 + 稳定性矩阵**：零依赖 `TcpListener` 假服务（7 种故障注入：5xx / 限流 /
  半截体 / 停滞 / 列举截断 / 412 冲突 / 忽略条件头）与 `tests/sync_fault_matrix.rs`（四类
  操作 × 故障矩阵，含 9MiB 分片双用例）替代本机真 WebDAV 依赖；`cargo test --workspace` 在
  干净机器全绿，原活体用例降级为 `#[ignore]` 的真服务端方言专用。

### 备份与恢复

- 本地全量备份（定时 / 手动）+ 云端全量备份（上传 / 列表 / 取回）**融合为单入口**（云端为
  默认，本地显式导出）；备份包 AES-256-GCM（`.orsync`，与同步载荷格式区分；历史 `.waitsync`
  全链路迁移）。
- **恢复安全确认**：五秒时停、恢复预览（自预览解密落定起算）、危险操作分级与两段式确认；
  备份列表云端 / 本地视觉区分与缺失元数据兜底。
- 备份文件名消毒（URL 危险字符）、失败不再「假成功」（本地写失败不推进账本并如实上报）、
  附件图片预览 blob 泄漏修复。
- **密钥派生强度对齐**：`.orfullsync` 的 PBKDF2 迭代由硬编码 200k 改为引用同步链路常量
  （600k，单一来源，旧包按容器头 iterations 解密仍兼容）；**同步前自动备份默认开启**（本地
  安全副本，可在设置关闭），push 前另存上一版清单作为回滚点辅助。

### 附件

- **内容寻址 + E2E 同步**：附件二进制走 `assets/{hash}.orsync` 加密通道；关联表入同步
  白名单，账本表保持本地（pull 侧按缓存标志差集重拉）。
- 守卫与治理：单任务 20 × 50MB 上限、本地 GC（无引用清理文件与账本）、**磁盘缓存 2GB
  上限 + LRU 逐出**（`is_uploaded=0` 的 pending 源绝不逐出）。
- 交互：桌面拖放文件直添、`Ctrl+V` 粘贴截图、行内 32px 缩略图、应用内 lightbox 预览；
  移动降采样解码预览与描述区 Markdown 渲染。

### 数据迁移与导出

- **CSV 导入**（orbit / Todoist / TickTick 三档预设）；**CSV/JSON 导出**（UTF-8 BOM，
  Excel 双击打开中文不乱码）。
- **ICS 日历导出**（VTODO，供日历软件导入 / 订阅）与 **ICS 文件导入**（VTODO 迁移入轨）。
- **明文数据导出**（JSON 结构化全量 + CSV 任务主视图，本地优先的「数据主权」路径）。

### 统计与分析

- 统计仪表盘：**完成热力图**（按年视图 + 年份切换 + 比例分档色阶，对齐 wait-home）、
  连续完成天数、分布条（项目自选色 / 优先级语义色，未完成段同色弱化）。
- **节假日数据层** `cfg_holidays` + 自动更新守护（60s tick）+ 日历徽标与手动更新。

### 桌面端（Tauri 2）

- 窗口：自绘标题栏 + 窗口控制三键（移植 Win11 规范，macOS 原生红绿灯 / Linux 材质回退）
  + **Mica 云母材质** + 启动白屏消除（`visible:false` → 前端就绪后 `show()`）+ 启动
  动画节奏调优。
- **托盘 + 关窗驻留**（守护不中断，托盘真退出放行；托盘图标独立按 shell 尺寸下采样并紧致
  裁剪撑满方格）+ **窄窗侧栏自适应折叠**（断点自动折叠 + 手动覆盖持久化）。
- **开机自启动（07 backlog #51）**：设置页「通用」分类读写系统启动项（Windows
  `HKCU\...\Run` / macOS LaunchAgent / Linux XDG `.desktop`，由 `tauri-plugin-autostart`
  承担），**不做本地状态副本**——开关状态以系统为准；自启进程带 `--hidden` 照常启动
  （托盘 + 四个后台守护齐全）但**不弹主窗**，壳层接上隐藏回收链（WebView2 降档 + 超时销毁），
  常驻内存回落宿主档（~330MB → ~40MB）。已知口径：安装路径含空格时 Windows 注册项会被系统
  解析坏（插件底层拼注册值不加引号），卸载前建议先关闭本开关。
- 设置面：安全 / 主题 / 待办 / 同步与备份 / 快捷键 / 任务模板 / 通知历史 / 冲突记录 /
  通用 / **关于与更新**（手动检查更新 → 下载 → 安装重启三步，不自动轮询）。
- 主题：六套 OKLCH 配色（含自定义强调色）+ 字号字重档位 + 双强调色 token 体系
  （`TODO_ACCENT` / `themeAccent`）。
- 关于页四分区：应用信息 / 更新日志 / 开源许可 / 开源组件。
- 壳层健壮性：双层错误边界保壳层监听与标题栏存活、虚拟列表焦点项无障碍播报、详情抽屉历史
  区块实时刷新（轨迹落库后自发 `todo_activity_log` Insert 事件并按表精确失效）。

### 移动端（Flutter）

- Flutter + flutter_rust_bridge 2.12（**显式 DTO 镜像**，core 类型不外泄）+ cargokit
  真机构建链路（NDK / SQLCipher 攻坚结论入 ADR）。
- 复刻 wait-home/mobile 观感：LiquidGlassTitleBar、玻璃 FAB、物理动画 Spinner、
  snap-spring 底部表单、toast/alert 皮肤、整页滚动布局。
- 功能对齐桌面：任务列表 / 子列表 / 详情 / 表单 / 日历 / 回收站 / 统计 / 全局搜索 /
  排序选项 / 长按拖拽重排 / 侧滑完成删除 / NLP 快速输入（实时解析 + 预览 chips）/
  描述 Markdown / Android 分享接收 / 云同步设置与密钥包导入恢复 / 冲突记录页 /
  详情页历史区块。

### 性能与内存

- 渲染：双端**全量虚拟化** + 路由级懒加载 + vite vendor 分包 + Material Symbols 子集化
  （首屏 chunk 985KB → 63KB；图标字体 5.1MB → 7KB）；**逾期置顶段并入任务列表同一条
  `useVirtualizer` 流**——万级驻留 76MB → **37MB**、DOM 节点 9980 → **863**（三档恒定）、
  切视图峰值 267MB → **61MB**、勾选峰值 327MB → **83MB**、进程树 RSS 433MB → **354MB**，
  置顶段外观不变但键盘 j/k 与 Enter 首次可达（旧实现既不能拖拽也不能键盘导航），顺带修掉
  按 `tasks` 取索引而行来自 `rest` 的焦点错位。
- 数据：谓词下推 SQL + 列表通道列裁剪（万级 IPC 体积 **-47%**）+ FTS5 全文索引 + 三条
  软删前缀组合索引 + db-change 表级失效（双端）+ **缓存驻留收敛**（主列表与两条全表投影
  `gcTime` 10min → 10s 并摘掉 `placeholderData`，换来「按谓词分叉的万行缓存不再长期挂着」，
  换视图 / 换项目首帧改短暂骨架）+ 纯字段写路径缓存 patch 提前 paint（真值仍由 db-change
  失效链收敛，且不从 TS 复刻引擎规则）。
- 投影与取数：列表标签 / 提醒改 **core 侧一次往返瘦投影**（`task_labels_projection` /
  `task_reminders_projection` / `task_dependency_flags`）；移动端任务列表收成**单份万行缓存
  + 派生过滤**，关键词单开服务端通道保住「按描述搜索」（`todo_tasks` 工具栏关键词下沉服务端，
  修复列裁剪后搜描述静默无结果）；万行列表命中单次加载上限时显式提示「列表不完整」。
- 资源：桌面**驻留内存优化**（隐藏降档 Low + 超时回收主窗，ADR 0006）+ release profile
  （LTO / strip / codegen-units，嵌套 workspace 补齐）+ devtools 摘除 + 连接池收紧。
- 治理：日志表 30 天 TTL + 附件缓存上限 + **数据库维护一键化**（WAL checkpoint /
  附件 GC / PRAGMA optimize / VACUUM，双端设置页可触发）。
- 度量口径入库并接 CI（`perf-metrics/`）：`growth-curve.mjs`（1k/5k/10k 三档 × 3 次中位、
  强制 GC 采真实驻留、切视图与勾选两类峰值、20 次写后泄漏、进程树 RSS 按 pid 子树收敛）、
  `audit-unbounded.mjs`（无界累加容器审计 `bounded*` 标记 + 棘轮登记）、冷启动改应用自报首屏
  marker；**更正历史基线**——旧报告 10k 档「169MB used / 257MB total」采自未强制 GC 的
  采样点（量到的是分配量），同档位强制 GC 后真实驻留为 76MB / 128MB。

### 发布工程与质量门禁

- **CI 四 job**：web（typecheck + vitest + build + Playwright 冒烟）/ rust-core
  （`cargo check --workspace --all-targets` + `cargo test --workspace --lib`）/
  flutter-mobile（FRB codegen 一致性门禁 + analyze + test，Flutter 锁 3.44.2）/
  perf-gate（无界容器审计 + 内存增长曲线）。
- **Release 流水线**（tag 触发）：桌面三平台（tauri-action）+ Android APK + `SHA256SUMS`；
  应用内更新清单 `latest.json` 单点合成（`includeUpdaterJson` 恒 false 避开矩阵并发竞态）；
  `workflow_dispatch` dry_run 预演；发版前置门禁（版本一致性 / tag 对齐 / updater 签名私钥 /
  依赖审计）。
- **签名与分发决策** ADR 0004：未签名平台明示 + 用户侧校验指引；updater 产物签名
  （minisign）+ 应用内更新（07 backlog #20）。
- **版本单一来源** + `pnpm bump` / `pnpm bump:check` + 发版一致性护栏（vitest 断言五处
  清单 / 两个 lock / 应用内日志，e2e 断言关于页版本徽标）。
- 测试规模（2026-09-24）：Rust 617 / vitest 377 / Flutter 590（`flutter analyze`
  零告警）/ Playwright 19（基线数，以 CI 为准）。

### 文档与规范

- `AGENTS.md` 全项目规则单一真相源（含版本发布与更新流程、内存口径与有界容器、FRB 生成物
  判据、迁移增量策略等规范节）；`docs/01-09` 编号文档（产品需求 / 技术架构 / 数据模型与同步 /
  UI 复刻规格桌面 + 移动 / 里程碑 / 竞品 backlog / 发布与更新流程 / 内存与性能治理专项）。
- ADR 0001-0007、0010（SQLCipher 策略 / 移动通知 / 双端拆分 / 发布工程 / 回收站边界 /
  桌面驻留内存 / 内存度量门禁 / 同步载荷 AAD 绑定）。
- 7 份专项审查与优化报告入库（同步域五轮 + 性能与 UX + 桌面开机自启动探索）；`docs/07`
  竞品 backlog：50 项基线收口后新增的 #51–#63（开机自启动、移动端对标 P0/P1、
  修改后立即同步、日历更新时刻、桌面补齐批次等）亦全部落地，见上文 dated 条目。

### 破坏性口径与明确不做

- 移除 `todo_tasks.end_date`（迁移 / 模型 / 仓储 / CSV / FRB / 双端 UI 全链路收窄）。
- 迁移文件合并为单文件 `0001_init.sql`（多轮并回；**存量库升级口径 = 删库重初始化**）。
- 仓库重组：`orbit_core` → `orbit-core`、`flutter-plugin-orbit` → `orbit-flutter`、
  pnpm lockfile 上收仓库根、React 移动端移除（移动端改由 Flutter 承载）；云同步去 V2 化
  （存储结构重构即初始版本）。
- 明确不做：协作 / 指派、番茄钟 / 习惯追踪、i18n / Web 版、自动更新轮询（更新时机归用户）。

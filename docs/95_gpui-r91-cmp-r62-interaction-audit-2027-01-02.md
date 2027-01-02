# 95 GPUI R91 / CMP 第六十二轮：交互全量复测与状态机 / 可访问性 / 反馈收口（2027-01-02）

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
| CMP 交互 / UI | `:composeApp:desktopTest`（Skiko Compose UI 测试，真实点击 / 长按 / 输入 / 按键 / 悬停 / 像素捕获） | 本轮新增 6 套 8 例 Round62；全量 `desktopTest` 回归另跑 |
| CMP 静态门禁 | `parity-check` / `style-check` / `ktlint-check` / `token-parity` / `parity-report` / `release-readiness` / `release-log-check` / `deps-check --check` | 全量复跑 ×2 |

改动前基线：GPUI `ui_behavior` 41、`pure_logic` 249、`workflow` 4、`gpui-style-audit` 188/188、
`gpui-scorecard --gate` 绿、`audit-unbounded --gate` 0；CMP 定向 UI/交互测试与静态门禁全绿；工作区干净。

## 2. 交互覆盖矩阵（实测 + 静态守卫）

| 类别 | GPUI 实测 / 校验 | CMP 实测 / 校验 |
| --- | --- | --- |
| 点击 | 设置/关于列表行、同步操作、布局选项与窄窗视图切换接入键盘激活；保存筛选器改名/编辑统一回填 | 弹层确认钮退场窗提交闸；Toast 动作防抖；更多菜单打开时全局快捷键让位 |
| 悬停 / 焦点 | 设置分区导航、搜索命中、节假日年份、同步折叠行、关于页标签/链接/列表行补 `keyboard_focus` + `Role::Button` + 中文 `aria_label` | 继承 Round54/61 悬停焦点环；本轮补快捷键/返回链与按钮忙态/提交闸 |
| 滚动 | 查询条件变化同步复位表格纵/横向、看板板面与各列、四象限四列表 | 列表切筛选在途页头占位并隐藏旧进度线；弹层滚动隔离既有回归 |
| 切换 | 视图选项/窄窗视图切换键盘可达；查询签名切换复位各视图滚动 | 「更多」菜单/预览/Back 优先级；统计选年与列表切筛选在途态不混用旧数据 |
| 表单输入与提交 | 同步配置保存/解锁/改密重入守卫与 `button_busy`；筛选器改名不覆盖原条件 | 详情内联子任务/评论 Ctrl/Cmd+Enter 提交 + 5000 字上限；日期/时长/排程作息/标签/备份恢复确认提交闸 |
| 加载状态 | 同步三个按钮「保存中…/解锁中…/修改中…」 | 大任务集统计切年显示骨架 + 「正在统计…」；列表切筛选显示「正在筛选…」与计数占位 |
| 弹窗 | 规划今天/分诊提示成功与错误色分流；保存作息成功提示不再被刷新清空 | 日期/颜色/时长/排程作息/标签/备份恢复弹层退场窗只回调一次且不摘下层；图片预览走根 Overlay；Toast 防抖 |
| 响应式 | 项目回顾中心周期档位独立成行并允许换行，不再溢出 560px 卡片 | 节假日缓存空态保留更新入口并让过 56dp 玻璃页头 |
| 过渡动画 | 既有弹簧/错峰揭示/浮层进出场/退场残影/减弱动效守卫；本轮不改动效体系 | 既有 `orbitTransition` / `orbitItemMotion` / 减弱动效直落；本轮新增无装饰性动画，只补状态与操作反馈 |

## 3. 发现与修正

### 3.1 GPUI R91：设置/关于页可点行缺键盘焦点与读屏语义（中高）

- **成因**：`views/settings.rs` 分区导航 `nav_item`、搜索命中行 `settings-hit`、节假日年份行、同步账本/历史折叠行，
  以及 `app/about_view.rs` 标签导航、顶部源码/许可链接、更新日志、许可清单、开源组件行只有鼠标 `.on_click`，
  没有 `keyboard_focus` / `Role::Button` / `aria_label`；键盘用户无法进入这些入口。
- **修复**：统一套 `widgets::keyboard_focus(…, p.accent)` + `Role::Button` + 中文 `aria_label`（设置导航、搜索命中、
  节假日年份、同步账本/历史、关于页标签/链接/列表行）；不改变默认静态像素与布局。
- **守卫**：`gpui-style-audit` 增第五项 R91 锚点（183/183）。

### 3.2 GPUI R91：保存筛选器「改名」会用旧/空表单条件覆盖原筛选器（高，数据丢失）

- **成因**：`views/saved_filter.rs` 点击「改名」只设置 `renaming = Some(id)` 并回填名称，不加载目标筛选器的
  `conditions`；`submit()` 的改名分支仍写 `conditions: Some(self.conditions.to_json())`，表单里仍是打开弹层时的
  当前列表 preset、空条件或上一次「编辑」留下的另一条筛选器条件。
- **修复**：抽出 `load_filter_into_form(id, name, conditions_raw, window, cx)`，改名与编辑入口统一回填目标筛选器
  名称与条件；条件 JSON 损坏仍走 `conditions_broken` 禁止保存；进入表单时关闭遗留日期选择器。
- **守卫**：`gpui-style-audit` 增锚点要求两处入口调用 `load_filter_into_form` 且不再直接 `renaming = Some(id)`（184/184）。

### 3.3 GPUI R91：项目回顾中心「周期」档位溢出卡片行（中高，响应式）

- **成因**：`views/review.rs` 点击「周期」后把 6 个档位按钮追加到同一不换行 `flex` 行（行内已有项目标题与 4 个
  动作钮，按钮 `flex_shrink_0`），在 560px 卡片内超出约 700px+。
- **修复**：周期档位改为行下方独立 `flex_wrap` 行；主行不再 `mut`，档位行带左右留白。
- **守卫**：`gpui-style-audit` 增锚点（185/185）。

### 3.4 GPUI R91：同步配置保存 / 同步密码解锁 / 修改同步密码无在途守卫与忙态（中）

- **成因**：`save_sync` / `unlock_sync` / `change_sync_password` 无重入锁，按钮为普通 `widgets::button`；
  `unlock_sync` 内含 PBKDF2 600k 秒级操作，连点会并发触发多次解密/状态写入。
- **修复**：新增 `sync_saving` / `sync_unlocking` / `sync_changing` 在途标记，入口先守卫、完成分支复位；
  三个按钮改 `widgets::button_busy`（保存中…/解锁中…/修改中…）；改密按钮在途时忽略点击。
- **守卫**：`gpui-style-audit` 增锚点（186/186）。

### 3.5 GPUI R91：规划今天保存作息成功提示被同帧清空，规划今天/分诊成功提示误用红色（中低）

- **成因**：`plan_day.rs` `save_prefs` 成功写入「作息已保存：…」后立刻 `refresh(cx)`，而 `refresh` 入口同步
  `self.message = None` 把文案清掉；且 `plan_day` / `triage` 消息统一用 `p.danger` 渲染，成功文案也变红；
  分诊推进下一张卡后旧提示残留。
- **修复**：两处新增 `message_error` 标记，成功用 `p.ok`、错误用 `p.danger`；`refresh` 不再清空外部提示，
  改由「重新排程」与推进下一张卡时显式清旧提示；分诊删除/项目/截止/跳过成功后清提示，优先级与撤销成功文案
  改为成功色。
- **守卫**：`gpui-style-audit` 增锚点（187/187）。

### 3.6 GPUI R91：查询条件变化只复位主列表滚动，表格/看板/四象限保留旧偏移（中）

- **成因**：`ListQuerySig` 变化只清 `list_scroll`；`TableView` 自持 `scroll`/`h_scroll`，看板 `kanban_scroll` +
  `kanban_column_scrolls`、四象限 `matrix_scrolls` 均跨查询复用。
- **修复**：`reset_list_scroll_on_query_change(cx)` 同步复位看板板面/列滚动、四象限四列表与表格纵/横向
  （`TableView::reset_scroll`）；数据刷新签名不变时保持当前滚动位置。
- **守卫**：`gpui-style-audit` 更新 R90 签名锚点并增 R91 锚点（188/188）。

### 3.7 GPUI R91：布局选项箭头与窄窗视图切换键盘不可达（中）

- **成因**：`app/chrome.rs` 的 `view-options-toggle` 无 `Role::Button` / 键盘焦点；窄窗 `view-mode-compact` 只有
  `Role::Button` 与 `on_click`，无 `tab_index` / `focus_visible`；<1000px 键盘无法打开布局选项浮层或切换视图。
- **修复**：两处统一 `widgets::keyboard_focus(…, p.accent)`，箭头补 `Role::Button` 与既有 `aria_label`。
- **守卫**：`gpui-style-audit` 增锚点（189/189）。

### 3.8 CMP 第六十二轮：详情内联子任务/评论缺快捷键与长度上限（中高）

- **成因**：`ui/screens/DetailScreens.kt` 子任务草稿与评论输入只有按钮提交，无桌面 `Ctrl/Cmd+Enter`；也未接
  `TextInputPolicy.limit`（5000 字），与快速添加/通用弹层口径不一致。
- **修复**：两处 `onValueChange` 接 `TextInputPolicy.limit`；两个 `OrbitTextField` 挂 `onPreviewKeyEvent`：
  `TextInputPolicy.isSubmitShortcut`（Ctrl/Cmd+Enter）触发 `submit()`；子任务沿用 5000 上限与 trim 校验。
- **用例**：新增 `Round62DetailFormUiTest`：子任务 Ctrl+Enter 创建一次、评论 5005 字输入截断为 5000 并提交。

### 3.9 CMP 第六十二轮：共用弹层确认钮缺退场窗提交闸（中高）

- **成因**：日期选择、自定义颜色、预计时长、排程作息保存、新建/编辑标签、备份恢复预览的确认钮在退场动画期
  仍可点击；第二次 `overlay.dismiss()` 会关闭下层弹层或重复写库。
- **修复**：上述六处统一 `submitted` 锁存：确认钮至多回调一次、连点期间 `enabled=false`、取消与 `onDismiss`
  退场窗内不再额外 dismiss；排程作息「保存作息」成功一次后锁存，下层「规划今天」保留。
- **用例**：新增 `Round62SheetGateUiTest` 3 例：日期 / 时长确认连点只回调一次且不摘下层、排程作息连点保存
  保留规划今天；`parity-check` 锚点覆盖六处。

### 3.10 CMP 第六十二轮：图片附件预览未接入返回链（中高）

- **成因**：`DetailScreen` 用局部 `preview` 状态渲染全屏预览，不在 `OrbitOverlayState` 层栈；`AppShortcut.BACK` /
  Android 返回只看 `overlay.content`，预览时按 Esc/返回直接退出任务详情，全局快捷键也未让位。
- **修复**：点击图片改 `overlay.show { AttachmentPreviewOverlay(attachment) { overlay.dismiss() } }`；预览层进入
  根层栈后返回/快捷键门禁自动生效（点按任意处关闭仍由预览层处理）。
- **用例**：更新 `AttachmentPreviewTest` 宿主挂 `OrbitOverlayHost`；新增 `Round62PreviewBackUiTest` 走 `OrbitApp`
  真链路，按 BACK 后只关预览、仍在详情页。

### 3.11 CMP 第六十二轮：「更多」导航菜单不在快捷键守卫内（中高）

- **成因**：C61 只检查 `overlay.content == null`，而 `moreExpanded` 是 `HomeShell` 本地状态，`MoreMenuPopup`
  不是 OrbitOverlay 层；菜单打开时 Ctrl+N/P/F/设置仍叠层或切页。
- **修复**：`OrbitAppState` 上收 `moreMenuExpanded`，`HomeShell` 读写该状态；`App.kt` 快捷键在菜单展开时仅放行
  BACK，BACK/系统返回优先收菜单；`PlatformBackHandler` 同步纳入。
- **用例**：新增 `Round62MoreMenuShortcutUiTest`：打开更多菜单后 NEW_TASK/PALETTE/SEARCH/SETTINGS 均让位，
  BACK 只关菜单、底层今天页保持。

### 3.12 CMP 第六十二轮：大任务集统计/列表异步投影短暂混用旧数据（高，数据一致性）

- **成因**：`StatsScreen.rememberStatsSummary` 与 `TaskListScreen.rememberFilteredTasks` 的 `initial` 用无 key
  `remember` 固定首次查询结果，切年/切筛选后后台完成前仍返回旧投影；统计页出现「新年份标题 + 旧年份计数」。
- **修复**：两者改为 `StatsProjection` / `TaskProjection` + 投影键：在途时统计页显示「正在统计…」并渲染
  `OrbitSkeletonList` 骨架；列表页头显示「正在筛选…」、计数占位「…」并隐藏旧进度线；完成后原子换入新投影。
- **守卫**：`parity-check` 增锚点；大/小数据集同步分支行为保持。

### 3.13 CMP 第六十二轮：节假日缓存清空后成为死路且空态压到页头（中）

- **成因**：`HolidayCacheScreen` 在 `holidays.isEmpty()` 提前 return，丢弃上方「缓存概览 / 立即更新 / 按年份
  范围获取」入口，空态也未让过 56dp 玻璃页头。
- **修复**：移除提前 return，统一由 `LazyColumn`（top 56+16）承载；空态显示「缓存概览」卡与全部更新入口 +
  `OrbitEmptyState("暂无节假日缓存", "点击上方「立即更新」或「按年份范围获取」重新拉取")`；覆盖年份为空显示「暂无」。
- **用例**：新增 `Round62HolidayEmptyUiTest`：清空后「立即更新 / 按年份范围获取 / 暂无节假日缓存 / 缓存概览」
  全部存在，且概览顶部位于页头标题下沿之下。

### 3.14 CMP 第六十二轮：Toast 动作可被双击误触「重做」或退场窗重复触发（中高）

- **成因**：`OrbitToastHost` 动作按钮先 `onDismiss()` 再调用 `onAction`，撤销后立即发布同位置的「重做」Toast；
  双击第二下可能命中新「重做」按钮；退场窗保留的 `last` 内容仍可点击。
- **修复**：动作钮加 400ms 防抖窗（`lastActionAtMs`）；`toast == null`（退场旧层）时动作直接返回；保留原
  「先收起再执行、后置 dismiss 不吞新提示」顺序。
- **用例**：新增 `Round62ToastActionGuardUiTest`：点击「撤销」发布「重做」后立即点击「重做」不触发回调。

## 4. 动效参考（stringers.io/motion）取舍

沿用 R84 已复核的目录口径：只吸收「短时长、低位移、只动绘制层、尊重减弱动效」的收尾原则。本轮新增改动均为
交互状态机 / 键盘可达 / 提交与动作防抖 / 在途加载态 / 提示反馈 / 响应式布局，不新增装饰性动效，不引入
Shader / 3D / 粒子 / 外链资源；统计骨架复用既有 `OrbitSkeletonList`（减弱动态直落静态占位，不启动无限动画）。
移动端触屏无 hover 不增加额外形态，桌面端交互均不改变默认静态像素。

## 5. 提交链（均合入 `main`）

| 步骤 | 分支 | 功能提交 | 合并提交 |
| --- | --- | --- | --- |
| 一 GPUI 设置/关于页键盘焦点 | `gpui/r91-settings-about-keyboard` | `64fe7fa` | `56347db` |
| 二 GPUI 保存筛选器改名保留条件 | `gpui/r91-filter-rename-preserve` | `9049d3c` | `609ffa8` |
| 三 GPUI 项目回顾周期档位布局 | `gpui/r91-review-interval-layout` | `be6667f` | `8abde87` |
| 四 GPUI 同步操作在途守卫 | `gpui/r91-sync-busy-guards` | `a056bc8` + 锚点修正 `85088da` | `0caf6b9` / `b1d82e1` |
| 五 GPUI 规划今天/分诊反馈提示 | `gpui/r91-feedback-tone` | `7d92045` | `86c52a1` |
| 六 GPUI 表格/看板/四象限滚动复位 | `gpui/r91-view-scroll-reset` | `c595f3c` | `2a6f4e5` |
| 七 GPUI 布局选项/窄窗视图键盘 | `gpui/r91-view-options-keyboard` | `6ff1f50` | `44d5209` |
| 八 CMP 详情内联表单 | `cmp/r62-detail-form-shortcuts` | `a8a35ef` | `cd26834` |
| 九 CMP 共用弹层确认提交闸 | `cmp/r62-sheet-submit-gates` | `7b3bbc4` | `f68f915` |
| 十 CMP 图片预览返回链 | `cmp/r62-attachment-preview-back` | `7b643fd` | `ddab3a0` |
| 十一 CMP 更多菜单快捷键守卫 | `cmp/r62-more-menu-shortcut-guard` | `5b2352f` | `66aad28` |
| 十二 CMP 异步投影在途态 | `cmp/r62-async-projection-pending` | `3ffad51` | `2210d05` |
| 十三 CMP 节假日缓存空态 | `cmp/r62-holiday-cache-empty` | `267248d` | `33a06fe` |
| 十四 CMP Toast 动作防抖 | `cmp/r62-toast-action-guard` | `cf59666` | `d54ee35` |
| 十五 测试修正 | `cmp/r62-parity-fix` | `c987512` | `a0e1f62` |
| 十六 收口 | `docs/r91-r62-closeout` | 本文档 / PLAN / CHANGELOG / 索引 / 账本 | 见终验合并提交 |

## 6. 验证结果（2027-01-02）

| 检查 | 结果 |
| --- | --- |
| GPUI `cargo fmt -- --check` / `clippy --offline --lib -- -D warnings` / `check --offline --lib` | 0 / 0 / 0（两遍） |
| GPUI `ui_behavior --features ui-test` | **41 passed / 0 failed ×2** |
| GPUI `pure_logic` / `workflow` | **249 passed** / **4 passed** ×2 |
| GPUI `gpui-style-audit` / `gpui-scorecard --gate` / `audit-unbounded --gate` | **189/189** / `GPUI_SCORECARD_OK` / 0 命中 |
| CMP 定向回归（Round62 ×6 套 8 例 + AttachmentPreview + Round61 ×3 + Round59 ×2 + PlanDaySheet + Round57InteractionFix + Round54HoverFocus） | **15 套 20 passed / 0 failed ×2**（二遍 `--rerun`） |
| CMP 全量 `desktopTest --rerun-tasks` | **186 suites / 587 passed / 0 failed / 0 skipped**（`BUILD SUCCESSFUL`，13m41s） |
| CMP 静态 / 发版门禁 ×2 | `PARITY_OK` / `style-check` 通过 / `KTLINT_OK` / `TOKEN_PARITY_OK` 85/85 / `PARITY_REPORT OK` / `RELEASE_READINESS_OK` / `RELEASE_LOG_OK` / `DEPS_LATEST_OK` 13/13 |

## 7. 环境边界（如实登记）

- GPUI 为 Windows 11 下 `cargo fmt/clippy/check/test`（无头 `TestAppContext`）+ 样式/记分板/无界审计实测；
  本轮未重跑真窗几何探针、截图、release 构建、安装包与 20k 探针（未改布局几何与运行时性能路径）。
- CMP 以桌面 JVM Skiko Compose UI 测试实测（真实点击 / 输入 / 按键 / 悬停 / 像素捕获）；未在 Android / iOS
  真机或模拟器验收，未做真机 GPU 帧采样；未重打三端打包产物；`parity-report` 生成文档的 `生成时间` 行在验证后
  回滚，保持既有基准文件不因时间戳漂移。
- 本轮未新增性能指标；`gpui-scorecard` / `cmp-scorecard` 维持既有基线。
- 审计登记但未纳入本轮的项目（后续可评估）：GPUI 保存筛选器条件表单部分档位/chips 的键盘可达；CMP 320dp
  极窄屏下详情提醒行/深层子任务行与设置操作预览的换行布局；CMP 屏幕级剩余裸 `.clickable` 悬停/焦点环补齐。
- 清理本机测试日志与构建产物仅限测试目录（`build/full-final.log` 等），未触及源码/资产/正式数据目录。

# 18y GPUI 全面终态：实际差距清零与交付复验

> 触发：2026-12-11 用户再次要求「全面采用 GPUI + GPUI Kit；以本仓 Tauri 桌面版 UI 布局为准
> 复刻；以本地 Argus 为唯一参考基准做 1:1 完全复刻（样式/交互细节/动效/运行时性能/响应速度/
> 资源占用）；先出完整分阶段计划，按计划施工，每个大步骤提交主分支；最终交付可直接运行、
> 可直接投产」。
>
> 与前序关系：18d–18x 已逐批关闭信息架构、功能面、共享原语、性能数据链与生产化；
> 18x §2 的 12 项性能 P2 长尾仍处登记态。本文件是**第 20 轮三路只读审计**（Tauri 功能面 /
> Argus·gpui-kit 原语 / 性能架构）发现项的**唯一状态源**：§2 差距、§5 提交记录、
> §6 证据随施工更新。
>
> 口径不变：**信息架构与功能面取 Tauri；共享组件几何、材质、动效、交互语义与性能架构取
> Argus 源码逻辑值**；18o §2.3 的壳层裁决与 18q §6.4 / 18v §6 / 18x §2.3 的登记边界继续有效。

## 0. 完成判据（Oracle）

| # | 判据 | 验证方式 |
| --- | --- | --- |
| Y-O1 | 编译/静态检查全绿 | `build_gpui.bat check`、`clippy --lib -- -D warnings`、`fmt --check` 退出码 0 |
| Y-O2 | 纯逻辑测试只增不减 | `build_gpui.bat test --test pure_logic` 两次，≥ 本轮基线 83 |
| Y-O3 | 几何基线不漂移 | `node scripts/check-geometry.mjs` 两次退出码 0，八项数值与 18x 一致 |
| Y-O4 | release 可运行 | `build_gpui.bat build --release` 0；exe 出窗、主路径可操作 |
| Y-O5 | 视觉无回归 | `scripts/capture-screens.ps1` 63 场景全过，逐张目检本批差异点 |
| Y-O6 | 审计项清零 | 三路审计回传项逐条 ✅ 或经源码/实测证明「不适用」/降档登记（P0 不得挂账；P1 须给实测或源码依据说明为何当前不可见） |
| Y-O7 | 性能不倒退 | 20k 首帧中位 ≤350ms、WS ≤110MB、p95 ≤2ms；50k 首帧 ≤400ms、p95 ≤2ms，WS 与 18x 终版同数据集 A/B 不劣化 |
| Y-O8 | 交付链可复建 | NSIS 安装包构建成功；安装 smoke 若受宿主限制须有同口径复验记录 |
| Y-O9 | 文档/Git 收口 | 18x §2.3 状态回填、README/CHANGELOG/AGENTS/账本与 main 一致，`git log origin/main..HEAD` 为空 |

**用户六项要求的落点**：① 完整计划 → §3（阶段/时间窗/交付/验证/提交）；② 直接施工并逐步提交
→ §3 + §5；③ 布局以 Tauri 为准 → §4 口径第 2 条；④ Argus 唯一基准 1:1 → §4 口径第 2 条；
⑤ 样式/交互/动效/性能/资源一致 → Y-O3–Y-O7；⑥ 可运行可投产 → Y-O4/Y-O8。

## 1. 本轮基线（2026-12-11，HEAD `335e90f`，工作区干净，与 origin/main 同步）

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 退出码 0（11.84s） |
| `pure_logic` | **83 passed / 0 failed**（2.52s） |
| `check-geometry.mjs` | 待 release/exe（Y0 后复验，期望与 18x 同为 `1280x832 / 48 / 32 / 31 / 184 / 348 / 30 / 30 / 34`） |
| 工具链 | gpui-kit 0.12.0 / vendor `gpui-pre 0.3.15` / Rust 1.100（与 Argus 当前 HEAD `0d297bd0` 同版） |
| 18x 终版性能（同数据集） | 20k 中位 319ms / 92.9–94.4MB / p95 ≤1.52ms；50k 中位 280ms / 119.9–121.6MB / p95 ≤0.76ms |
| 性能种子 | `target/tmp/perf-20k`（40MB）/ `target/tmp/perf-50k`（98MB）在位 |

## 2. 差距与处置（唯一状态源）

> 来源：本轮三路只读审计（Tauri 功能面 / Argus 原语 / 性能架构）+ 18x §2.3 登记项复核。
> 状态：⬜ 待施工 ｜ 🟡 施工中 ｜ ✅ 已关闭 ｜ ⛔ 不适用（须给源码依据）。
> 审计回传后本表定档；已关闭/已登记项不重复上报。

### 2.1 Tauri 功能面（审计 9 项：P1 2 / P2 7）

| # | 缺口 | 处置 | 状态 |
| --- | --- | --- | --- |
| F1 | 四象限把已完成任务也分进四个桶（Tauri `task-filters.ts:703-704` `groupEisenhower` 跳过 done；GPUI `app.rs:14255-14262`） | 分桶前跳过 `done != 0` + pure_logic 用例 | ⬜ |
| F2 | 四象限行勾选框冒泡打开详情，无法就地完成；行高 28 且无标签/项目/提醒/截止/子任务/收藏（Tauri `matrix-view.tsx:280-395`；GPUI `app.rs:14354-14405`） | checkbox 独立 on_click + stop_propagation；补 Tauri 元信息行/收藏/52px + 键盘打开 | ⬜ |
| F3 | 新建抽屉内新标签立即写库，取消抽屉后残留（Tauri `task-create-drawer.tsx:116-121/348-353`；GPUI `create.rs:706-750`） | 标签改本地草稿列表，提交任务时才创建并按标题去重 | ⬜ |
| F4 | `?` 帮助面板键位与实际相反（x/ Esc / Enter 三条；GPUI `app.rs:15660-15677` vs 实际 `app.rs:3344-3352`、`detail.rs:4277-4279`） | 抽同一键位常量表，按 Tauri `shortcut-help.ts:38-53` 修正 | ⬜ |
| F5 | 设置·快捷键卡第二份手写清单与 `?` 面板矛盾且偏离 Tauri（`settings.rs:9509-9533`） | 与 F4 共用 `SHORTCUT_GROUPS` | ⬜ |
| F6 | 看板分组只能循环下一档，无菜单/当前值（Tauri `toolbar-menus.tsx:180-200`；GPUI `app.rs:11748-11760`） | 改锚定菜单，五档 radio + 当前勾选 | ⬜ |
| F7 | 四象限格头缺 3px 色带/罗马徽标/动作短语着色，空象限无提示（Tauri `matrix-view.tsx:206-249`；GPUI `app.rs:14283-14320`） | 格头补齐 + 空态「暂无任务」 | ⬜ |
| F8 | 详情评论/提醒/子任务删除钮常显（Tauri 仅 hover/focus，垃圾桶图标 `task-detail-drawer.tsx:2279`；GPUI `detail.rs:4239-4248/1516-1522`） | `delete_action` 支持 hover/focus 显现，图标改 Trash | ⬜ |
| F9 | 保存筛选器条件编辑用点击循环，看不到可选项（Tauri `saved-filter-dialog.tsx:279-313/351-370`；GPUI `saved_filter.rs:162-200/522-600`） | 改 Select 菜单 + 现有日期弹层，循环留键盘备用 | ⬜ |

### 2.2 Argus·gpui-kit 共享原语（审计 12 项：P1 4 / P2 8）

| # | 偏差 | 处置 | 状态 |
| --- | --- | --- | --- |
| B1 | Select 外点遮罩未 `occlude`，关闭点击穿透背景；点触发钮先关后开（Argus `widgets.rs:1755/1330-1334`；GPUI `ui/select.rs:552-569/154-171`） | 遮罩 `.occlude()`；触发钮已开则 close | ⬜ |
| B2 | Select 长列表无滚动条，`full_height` 取钳后值致 `scrolls` 恒 false；`wanted` 少 2px 裁末行（Argus `widgets.rs:1654/1730`；GPUI `ui/select.rs:264/290/441/520`） | `wanted=n*32+10`、`full_height=wanted`、`scrolls=wanted>height`、挂 `ui::scrollbar` | ⬜ |
| B3 | 子菜单卡面整体无 hover 监听，指针在卡面内边距/滚动槽时父菜单仍 250ms 收起（Argus `menus.rs:1282-1286`；GPUI `ui/menu.rs:1138-1140/1203-1221`） | 子菜单卡面 on_hover 清 pending/递增 token | ⬜ |
| B4 | `button/icon_button/toolbar_icon_button/toggle/segmented` 为 Div，Enter/Space 不触发（Argus 全用 `base::Button`；GPUI `ui/widgets.rs:50-61/111`、`toggle.rs:61`、`segmented.rs:168`） | 共享 helper 补 Enter/Space → 同一 on_click | ⬜ |
| B5 | 主页面入场位移未 `pixel_snap_point`（B13 只接详情；Argus `widgets.rs:1822`；GPUI `app.rs:16620-16632`） | 页面 `paint_transform` y 偏移先取整 | ⬜ |
| B6 | `button_with_icon` 图标在文字后（Argus 图标在前 `widgets.rs:973-977`；GPUI `ui/widgets.rs:139/168-176`） | 图标作为 label 前子元素 | ⬜ |
| B7 | 搜索框右侧提示拆成两个 12px 键帽（Argus 单个 11px `SEARCH_HINT` `layout.rs:986-997`；GPUI `app.rs:6408`，`field::search_hint` 未接线） | 改用 `field::search_hint(p, "Ctrl+F")` | ⬜ |
| B8 | 窗控三键静止 muted、无 press，关闭档无 danger_active（Argus `caption.rs:100-118`；GPUI `ui/shell.rs:203-210`） | 静止 `p.ink`；补 active 档 | ⬜ |
| B9 | 表格选中行缺 Argus 左侧 3×（行高−16）强调条（`tables/delegate.rs:771-780`；GPUI `views/table.rs:1058-1061`） | selected 加 absolute accent 竖条 | ⬜ |
| B10 | 菜单行 hint 未暴露 `aria_keyshortcuts`（Argus `menus.rs:1182`；GPUI `ui/menu.rs:965-970/984-991`） | 行补 `.aria_keyshortcuts(item.hint)` | ⬜ |
| B11 | 菜单/Select 打开只 dismiss 一次 Tooltip，背景 hover 仍可再弹（Argus `widgets.rs:496-502`；GPUI `ui/tooltip.rs:366-373`） | 显示前查 Menu/SelectHost is_open | ⬜ |
| B12 | Select 选项在 `on_mouse_down` 即 pick，press 态不可见且拖出仍选中（Argus `widgets.rs:1703/1726`；GPUI `ui/select.rs:461/490-503`） | 改 `on_click` 再 pick | ⬜ |

### 2.3 性能架构（18x 登记 12 项 + 本轮审计 10 项）

| # | 短板 | 处置 | 状态 |
| --- | --- | --- | --- |
| P3 | 时间轴每帧全量扫描并克隆所有时间块（18x 登记） | `TimelineCache` 按可见任务 Rc + 范围缓存，预排序；项目色走共享映射 | ✅ `097fcf1` |
| P5 | 详情每帧深拷贝（18x 登记） | 复核：`detail` 已是 `Rc<TodoTaskDetail>`，渲染只剩 2 次 `task.clone()` + projects/labels 各 1 次；改法见 N1 | 🟡 降档：非 6 次整包，按 N1 处理 |
| P7 | 乐观 patch 每次写两次全表扫描（18x 登记） | 纯字段写跳过计数/边界；done/due 写仍整表 | 🟡 `a592120`（增量计数见 N2） |
| P8 | `visible_rows` 项目/筛选选中时二次深拷贝（18x 登记） | 缓存键 Rc 身份比较已改；二次过滤仍存在（N3） | 🟡 `f2f018f` |
| P9 | `project_scope_ids` 命中仍克隆后代集合（18x 登记） | 缓存值改 `Rc<HashSet>`，命中克隆 Rc | ✅ `0da5e65` |
| P12 | 周回顾每次处置克隆整个剩余桶（18x 登记） | 仍存在（N6） | ⬜ |
| P14 | 侧栏每帧克隆归档项目与筛选器条件（18x 登记） | 归档项目已改只读切片；筛选器条件仍克隆（N4） | 🟡 `59bba0e` |
| P15 | 验收探针环境变量每帧查 7 次（18x 登记） | `ProbeEnv` OnceLock 启动读一次 | ✅ `0da5e65` |
| P16 | 200ms 常驻轮询在隐藏/空闲仍运行（18x 登记） | 复核仍存在；窗口不可见降频/通道唤醒 | ⬜ |
| P17 | `stats()` 每换代三趟全表 + `today_strip` 每帧克隆（18x 登记） | 仍存在（N5） | ⬜ |
| P19 | 选中集合每次点击克隆整个 HashSet（18x 登记） | 复核：列表选中已不克隆；表格可见时 `set_selection` 仍 clone | 🟡 |
| P20 | 启动清计划通知在 UI 线程同步初始化 WinRT（18x 登记） | 复核仍存在；标记存在时投后台 | ⬜ |
| N1 | 详情渲染期 2 次 `task.clone()` + projects/labels 各 1 次（`detail.rs:2807/3014/3015/3638`） | 渲染改借 `&detail.task`，菜单项点击时构建；项目/标签切片借用 | ⬜ |
| N2 | 乐观写 rev 自增导致行模型 + 表格模型全量重建（`app.rs:6159-6163/5892`、`table.rs:360/1777`） | 字段写行级 patch；排序键不变跳过 sort；表格按索引懒建 | ⬜ |
| N3 | 项目/筛选选中时 filter+clone 两趟（`app.rs:5933-5979`、`logic.rs:493-497`） | 谓词下推单趟收集 | ⬜ |
| N4 | 侧栏每个项目行每帧遍历后代求和 + 筛选器条件 3 次克隆（`app.rs:7417/7033/7097/7835`） | 快照期预算 root→后代 undone 总数；闭包捕获 Rc 条件 | ⬜ |
| N5 | `stats()` 命中仍深克隆，重建三趟全表（`app.rs:6249/6266/6281/6308/6341`） | 返回 `Rc<StatsData>`；每日桶仅日界重算；逾期边界复用 | ⬜ |
| N6 | 周回顾 render 全桶计数 + 每次处置整桶 clone+filter（`weekly_review.rs:231-250/262-269`） | 桶索引 + handled 计数；列表索引视图 | ⬜ |
| N7 | 详情属性菜单每帧急切构建（`detail.rs:2721/3093-3108/3698/3724/3851`） | 菜单 items 移到 on_click 构建 | ⬜ |

### 2.4 文档漂移

| # | 漂移 | 处置 | 状态 |
| --- | --- | --- | --- |
| D1 | `AGENTS.md` GPUI 段「当前状态源」止于 18v/18w/18x | 收口时补 18y 指针 | ⬜ |
| D2 | 18x §2.3 的 12 项仍标 🟡，本轮回填实际状态 | Y6 回填 | ⬜ |

## 3. 阶段计划（T0 = 本文件入库 2026-12-11）

| 阶段 | 时间窗 | 交付 | 验证 | 提交 |
| --- | --- | --- | --- | --- |
| Y0 计划与基线 | T0–T0+0.5h | 本文件入库；README 索引；账本第 20 轮开工；release 依赖后台预热 | `check` 0；`pure_logic` 83；git 同步 | `docs(gpui): 18y 全面终态计划与基线` |
| Y1 审计定档 | T0+0.5h–T0+1.5h | 三路审计回传落 §2（file:line + 档位）；逐项抽查去重 | 每条可施工/可证伪；与 18j–18x 关闭表去重 | 并入首批施工提交 |
| Y2 功能批 | T0+1.5h–T0+4h | §2.1 的 P1/P2 功能差距 | 每项定向证据（用例/截图/实机操作） | 按功能独立 commit |
| Y3 原语批 | T0+4h–T0+6h | §2.2 的几何/材质/动效/交互偏差 | check/clippy/fmt 0；截图目检 | 按类 1–2 commit |
| Y4 性能批 | T0+6h–T0+8.5h | §2.3 的 12 项登记长尾 + 审计新项 | check/clippy/fmt 0；pure_logic 只增；20k/50k 复采 | 1–2 commit |
| Y5 终验 | T0+8.5h–T0+11h | release 重建、geometry ×2、63 截图、20k/50k 采样、安装包 | Y-O1–Y-O8 全证据 | `docs(gpui): 18y 终验证据` |
| Y6 收口推送 | T0+11h–T0+11.5h | 18x §2.3 回填、README/CHANGELOG/AGENTS/账本；推送 main | `git status` clean；`git log origin/main..HEAD` 为空 | `docs(gpui): 18y 全面终态收口` |

> 时间窗按单会话顺序施工估算；release 全量重建在 Y0 起后台预热，Y5 只吃增量。
> 若审计项在单批内无法全部关闭，P2 允许带源码依据登记到下一轮，P0/P1 不得挂账。

## 4. 实施约束

- 只改 `apps/desktop-gpui` 与状态文档；不动 Tauri 壳、core 契约与同步白名单。
- 功能面以 Tauri 桌面版布局/入口为准；共享原语几何、材质、动效与性能架构以 Argus 源码
  逻辑值为准，不做「顺手优化」式的样式发明。
- 每批提交前跑 `check` + `fmt --check` + `clippy --lib -- -D warnings`；提交后核对
  `git log` 归属，防并发会话串提交。
- 截图/性能证据只落 `docs/screenshots/`（gitignore）与 §6 文字，不入库数据文件。

## 5. 实施记录（提交）

| 阶段 | 提交 | 内容 |
| --- | --- | --- |
| Y0 | `d93288e` | 计划、基线、Oracle 与阶段表；README 索引 |
| Y1 | 本提交 | 三路审计定档：功能 9（P1 2）/ 原语 12（P1 4）/ 性能 18x 12 项复核 + 新 7 项 |
| Y4 预 | `0da5e65` / `f2f018f` / `59bba0e` / `a592120` / `097fcf1` | P9/P15、P8、P14（归档切片）、P7（纯字段跳过）、P3（时间轴缓存） |

## 6. 验收证据

### 6.1 开工基线

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 0（11.84s） |
| `pure_logic` | 83 passed / 0 failed（2.52s） |
| 仓库同步 | HEAD `335e90f`，`origin/main..HEAD` 与 `HEAD..origin/main` 均为空 |
| Argus 参考版本 | HEAD `0d297bd0`；gpui-kit `=0.12.0`；vendor `gpui-pre 0.3.15` |

### 6.2 截图

- 待 Y5 填写。

### 6.3 性能

- 待 Y5 填写。

### 6.4 安装包与交付

- 待 Y5 填写。

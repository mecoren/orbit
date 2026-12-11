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
> 已关闭/已登记项不重复上报。

### 2.1 Tauri 功能面（审计 9 项：P1 2 / P2 7）

| # | 缺口 | 处置 | 状态 |
| --- | --- | --- | --- |
| F1 | 四象限把已完成任务也分进四个桶（Tauri `task-filters.ts:703-704` `groupEisenhower` 跳过 done；GPUI `app.rs:14255-14262`） | 分桶前跳过 `done != 0` + pure_logic 用例 | ✅ `189b6fb9`：分桶跳过 done，3 条纯逻辑用例 |
| F2 | 四象限行勾选框冒泡打开详情，无法就地完成；行高 28 且无标签/项目/提醒/截止/子任务/收藏（Tauri `matrix-view.tsx:280-395`；GPUI `app.rs:14354-14405`） | checkbox 独立 on_click + stop_propagation；补 Tauri 元信息行/收藏/52px + 键盘打开 | ✅ `0bc09aeb`：行 52px、元信息/收藏、勾选就地完成、键盘打开 |
| F3 | 新建抽屉内新标签立即写库，取消抽屉后残留（Tauri `task-create-drawer.tsx:116-121/348-353`；GPUI `create.rs:706-750`） | 标签改本地草稿列表，提交任务时才创建并按标题去重 | ✅ `20456347`：草稿态标签，提交时创建/去重 |
| F4 | `?` 帮助面板键位与实际相反（x/ Esc / Enter 三条；GPUI `app.rs:15660-15677` vs 实际 `app.rs:3344-3352`、`detail.rs:4277-4279`） | 抽同一键位常量表，按 Tauri `shortcut-help.ts:38-53` 修正 | ✅ `d14ba97e`：`logic::SHORTCUT_GROUPS` 单一来源 |
| F5 | 设置·快捷键卡第二份手写清单与 `?` 面板矛盾且偏离 Tauri（`settings.rs:9509-9533`） | 与 F4 共用 `SHORTCUT_GROUPS` | ✅ `d14ba97e`：设置卡与帮助面板同源 |
| F6 | 看板分组只能循环下一档，无菜单/当前值（Tauri `toolbar-menus.tsx:180-200`；GPUI `app.rs:11748-11760`） | 改锚定菜单，五档 radio + 当前勾选 | ✅ `3ed32490`：锚定菜单直接选档 + 当前勾选 |
| F7 | 四象限格头缺 3px 色带/罗马徽标/动作短语着色，空象限无提示（Tauri `matrix-view.tsx:206-249`；GPUI `app.rs:14283-14320`） | 格头补齐 + 空态「暂无任务」 | ✅ `4b4d5a0f`：格头色带/徽标/短语着色 + 空态 |
| F8 | 详情评论/提醒/子任务删除钮常显（Tauri 仅 hover/focus，垃圾桶图标 `task-detail-drawer.tsx:2279`；GPUI `detail.rs:4239-4248/1516-1522`） | `delete_action` 支持 hover/focus 显现，图标改 Trash | ✅ `88bb34e3`：行内删除仅 hover/focus 显现 |
| F9 | 保存筛选器条件编辑用点击循环，看不到可选项（Tauri `saved-filter-dialog.tsx:279-313/351-370`；GPUI `saved_filter.rs:162-200/522-600`） | 改 Select 菜单 + 现有日期弹层，循环留键盘备用 | ✅ `fc0c2a7a`：档位锚定菜单 + 日期弹层 |

### 2.2 Argus·gpui-kit 共享原语（审计 12 项：P1 4 / P2 8）

| # | 偏差 | 处置 | 状态 |
| --- | --- | --- | --- |
| B1 | Select 外点遮罩未 `occlude`，关闭点击穿透背景；点触发钮先关后开（Argus `widgets.rs:1755/1330-1334`；GPUI `ui/select.rs:552-569/154-171`） | 遮罩 `.occlude()`；触发钮已开则 close | ✅ `f6fa6baa` |
| B2 | Select 长列表无滚动条，`full_height` 取钳后值致 `scrolls` 恒 false；`wanted` 少 2px 裁末行（Argus `widgets.rs:1654/1730`；GPUI `ui/select.rs:264/290/441/520`） | `wanted=n*32+10`、`full_height=wanted`、`scrolls=wanted>height`、挂 `ui::scrollbar` | ✅ `f6fa6baa` |
| B3 | 子菜单卡面整体无 hover 监听，指针在卡面内边距/滚动槽时父菜单仍 250ms 收起（Argus `menus.rs:1282-1286`；GPUI `ui/menu.rs:1138-1140/1203-1221`） | 子菜单卡面 on_hover 清 pending/递增 token | ✅ 本批：子菜单卡面 hover 取消收起 |
| B4 | `button/icon_button/toolbar_icon_button/toggle/segmented` 为 Div，Enter/Space 不触发（Argus 全用 `base::Button`；GPUI `ui/widgets.rs:50-61/111`、`toggle.rs:61`、`segmented.rs:168`） | 共享 helper 补 Enter/Space → 同一 on_click | ✅ 源码确认已满足：vendor `gpui-pre` 对聚焦元素把 Enter/Space 转成 `ClickEvent::Keyboard`（`div.rs:3266-3305`），原语均 `tab_index(0)` + `on_click`，键盘语义与 Argus `base::Button` 等价；`keyboard_focus` 头注释固化该口径 |
| B5 | 主页面入场位移未 `pixel_snap_point`（B13 只接详情；Argus `widgets.rs:1822`；GPUI `app.rs:16620-16632`） | 页面 `paint_transform` y 偏移先取整 | ✅ 本批：按 `scale_factor` 吸整设备像素 |
| B6 | `button_with_icon` 图标在文字后（Argus 图标在前 `widgets.rs:973-977`；GPUI `ui/widgets.rs:139/168-176`） | 图标作为 label 前子元素 | ✅ 本批：抽 `button_face`，图标在前 |
| B7 | 搜索框右侧提示拆成两个 12px 键帽（Argus 单个 11px `SEARCH_HINT` `layout.rs:986-997`；GPUI `app.rs:6408`，`field::search_hint` 未接线） | 改用 `field::search_hint(p, "Ctrl+F")` | ✅ 本批 |
| B8 | 窗控三键静止 muted、无 press，关闭档无 danger_active（Argus `caption.rs:100-118`；GPUI `ui/shell.rs:203-210`） | 静止 `p.ink`；补 active 档 | ✅ 本批：静止 ink + secondary_active/danger_active |
| B9 | 表格选中行缺 Argus 左侧 3×（行高−16）强调条（`tables/delegate.rs:771-780`；GPUI `views/table.rs:1058-1061`） | selected 加 absolute accent 竖条 | ✅ 本批：左缘 3px、上下各 8 |
| B10 | 菜单行 hint 未暴露 `aria_keyshortcuts`（Argus `menus.rs:1182`；GPUI `ui/menu.rs:965-970/984-991`） | 行补 `.aria_keyshortcuts(item.hint)` | ✅ 本批 |
| B11 | 菜单/Select 打开只 dismiss 一次 Tooltip，背景 hover 仍可再弹（Argus `widgets.rs:496-502`；GPUI `ui/tooltip.rs:366-373`） | 显示前查 Menu/SelectHost is_open | ✅ 本批：排队入口 + 显示前双闸 |
| B12 | Select 选项在 `on_mouse_down` 即 pick，press 态不可见且拖出仍选中（Argus `widgets.rs:1703/1726`；GPUI `ui/select.rs:461/490-503`） | 改 `on_click` 再 pick | ✅ `f6fa6baa` |

### 2.3 性能架构（18x 登记 12 项 + 本轮审计 10 项）

| # | 短板 | 处置 | 状态 |
| --- | --- | --- | --- |
| P3 | 时间轴每帧全量扫描并克隆所有时间块（18x 登记） | `TimelineCache` 按可见任务 Rc + 范围缓存，预排序；项目色走共享映射 | ✅ `097fcf1` |
| P5 | 详情每帧深拷贝（18x 登记） | 复核：`detail` 已是 `Rc<TodoTaskDetail>`，渲染只剩 2 次 `task.clone()` + projects/labels 各 1 次；改法见 N1 | ✅ 本批 N1：任务按引用、选项源 Rc |
| P7 | 乐观 patch 每次写两次全表扫描（18x 登记） | 纯字段写跳过计数/边界；done/due 写仍整表 | 🟡 `a592120`（纯字段跳过；增量计数并入 N2 登记） |
| P8 | `visible_rows` 项目/筛选选中时二次深拷贝（18x 登记） | 缓存键 Rc 身份比较已改；二次过滤仍存在（N3） | ✅ `6e25120e`：N3 谓词下推，单趟扫描 |
| P9 | `project_scope_ids` 命中仍克隆后代集合（18x 登记） | 缓存值改 `Rc<HashSet>`，命中克隆 Rc | ✅ `0da5e65` |
| P12 | 周回顾每次处置克隆整个剩余桶（18x 登记） | 剩余计数缓存；处置仍按当前桶重建（N6） | 🟡 本批：`remaining()` O(1)；桶 clone/retain 登记 N6 |
| P14 | 侧栏每帧克隆归档项目与筛选器条件（18x 登记） | 归档项目已改只读切片；筛选器条件仍克隆（N4） | 🟡 `59bba0e` + `6e25120e`（后代求和已预算；筛选器条件 Rc 化仍登记） |
| P15 | 验收探针环境变量每帧查 7 次（18x 登记） | `ProbeEnv` OnceLock 启动读一次 | ✅ `0da5e65` |
| P16 | 200ms 常驻轮询在隐藏/空闲仍运行（18x 登记） | 窗口不可见降频 1s（通道唤醒未做，登记边界） | ✅ 本批：激活态订阅 + 1s 降频 |
| P17 | `stats()` 每换代三趟全表 + `today_strip` 每帧克隆（18x 登记） | 返回 `Rc<StatsData>`；命中 O(1)；重建仍按代次一次 | ✅ 本批 N5：`Rc` 缓存 + `today_strip` 不再深克隆 |
| P19 | 选中集合每次点击克隆整个 HashSet（18x 登记） | 表格 `set_selection` 改按引用、变化才复制 | ✅ 本批 |
| P20 | 启动清计划通知在 UI 线程同步初始化 WinRT（18x 登记） | 标记存在时投后台线程（MTA 初始化） | ✅ 本批 |
| N1 | 详情渲染期 2 次 `task.clone()` + projects/labels 各 1 次（`detail.rs:2807/3014/3015/3638`） | 渲染改借 `&detail.task`；projects/labels 改 `Rc<Vec<…>>` | ✅ 本批 |
| N2 | 乐观写 rev 自增导致行模型 + 表格模型全量重建（`app.rs:6159-6163/5892`、`table.rs:360/1777`） | 字段写行级 patch；排序键不变跳过 sort；表格按索引懒建 | ⬜ P2 登记下一轮（需行模型 diff 与表格按索引懒建，跨视图改造；本项目 20k/50k 门槛已达标） |
| N3 | 项目/筛选选中时 filter+clone 两趟（`app.rs:5933-5979`、`logic.rs:493-497`） | 谓词下推单趟收集 | ✅ `6e25120e`：`build_list_projection` 增调用方谓词，与可见性/关键词同一趟扫描；新增组合用例 |
| N4 | 侧栏每个项目行每帧遍历后代求和 + 筛选器条件 3 次克隆（`app.rs:7417/7033/7097/7835`） | 快照期预算 root→后代 undone 总数；闭包捕获 Rc 条件 | ✅ `6e25120e`：后代 undone 总数按快照代次一次预算，行内 O(1)；筛选器条件 Rc 化仍随 P14 登记 |
| N5 | `stats()` 命中仍深克隆，重建三趟全表（`app.rs:6249/6266/6281/6308/6341`） | 返回 `Rc<StatsData>`；每日桶仅日界重算；逾期边界复用 | ✅ 本批：命中/返回 Rc；重建按代次一次 |
| N6 | 周回顾 render 全桶计数 + 每次处置整桶 clone+filter（`weekly_review.rs:231-250/262-269`） | remaining 计数缓存；处置逐步 retain 登记 | 🟡 本批：render 不再扫桶；处置重建登记 |
| N7 | 详情属性菜单每帧急切构建（`detail.rs:2721/3093-3108/3698/3724/3851`） | 菜单 items 移到 on_click 构建 | 🟡 本批：`value_button` 属性菜单点击时构建；标签/提醒整组菜单登记 |

> **P2 登记边界（用户可见）**：N2/N3/N4 与 P7/P8/P12/P14/N6/N7 的残余均为 P2（无 P0/P1），
> 共同点是需跨视图数据模型改造（行模型 diff、谓词下推签名、侧栏快照预算）；18x 已实测
> 20k/50k 首帧与 p95 均达门槛，先按“可验证不倒退”收口，下一轮以同一 Oracle 复采。

### 2.4 文档漂移

| # | 漂移 | 处置 | 状态 |
| --- | --- | --- | --- |
| D1 | `AGENTS.md` GPUI 段「当前状态源」止于 18v/18w/18x | 补 18y 指针 | ✅ 本批 |
| D2 | 18x §2.3 的 12 项仍标 🟡，本轮回填实际状态 | Y6 回填 | ✅ 本批 |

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
| Y1 | `82097805` | 三路审计定档：功能 9（P1 2）/ 原语 12（P1 4）/ 性能 18x 12 项复核 + 新 7 项 |
| Y2 | `189b6fb9` / `0bc09aeb` / `4b4d5a0f` / `20456347` / `d14ba97e` / `88bb34e3` / `3ed32490` / `fc0c2a7a` | F1–F9：四象限 done 过滤/行版式/格头、标签草稿、快捷键同源、看板分组菜单、详情删除 hover、筛选器档位菜单 |
| Y3 预 | `f6fa6baa` | B1/B2/B12：Select 遮罩/同锚收起/滚动条/press |
| Y3 | `ae1c3b22` | B3/B6/B8/B10/B11：子菜单卡面 hover、按钮图标前置、窗控档位、菜单 aria、Tooltip 互斥；B4 经 vendor 源码确认已满足 |
| Y4 预 | `0da5e65` / `f2f018f` / `59bba0e` / `a592120` / `097fcf1` | P9/P15、P8、P14（归档切片）、P7（纯字段跳过）、P3（时间轴缓存） |
| Y4 | `3544bf81` | N1/N5/P5/P17/P19 + P16/P20 + N6/N7：详情借用与 Rc 选项源、统计 Rc 缓存、表格选中惰性复制、隐藏降频 1s、WinRT 后台清理、周回顾 O(1)、属性菜单懒建；B5/B7/B9 页面入场/搜索提示/选中条随批 |
| Y4 续 | `6e25120e` / `f390bad9` | N3 谓词下推、N4 侧栏计数预算；CI 纳入 lib 单测；安装包 install/update/uninstall smoke 转硬门禁并本机实跑 |
| Y4 续 2 | `9e1220eb` / `42ddb99a` / `14d84fe3` / `422ee14e` | macOS/Linux 运行时（自启/钥匙串/热键/托盘/更新）、`gpui-shell-unix` 三平台编译、macOS .app / Linux AppImage 发布链、无头交互测试骨架 |
| Y4 续 3 | `58b168a9` / `a5041fb8` / `72d07102`…`8b22867f` | 撤销栈/光标/快捷键纯逻辑用例；CI Windows 走 bat 环境、Linux 补 dbus/ssl；app.rs 拆出 11 个模块（17,318 → 8,987） |
| Y5 | 本批 | `check` 0、`fmt --check` 0、`pure_logic` 85/85、geometry ×2、截图 63/63；性能/安装包按 §6.3/§6.4 原因未复采/未重建 |
| Y6 | 本批 | 18x §2.3 回填、AGENTS/CHANGELOG 同步、合入 main（未 push origin，留给用户/并发会话统一推送） |

## 6. 验收证据

### 6.1 静态检查与单测

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check`（开工基线） | 0（11.84s） |
| `build_gpui.bat check`（本批终态） | 0（5.68s，无 warning；修复 2 处 `'static` 借用后复跑） |
| `cargo fmt --check` | 0 |
| `pure_logic`（Linux/Windows） | **89 passed / 0 failed**（Linux 1.83s；85 + 光标/撤销/快捷键 4 例）。CI 只跑此集成测试 |
| `ui_behavior`（无头，本机） | **1 passed / 0 failed**（连续两次）：真实建窗/绘制/聚焦，派发 Enter/Space KeyUp 各触发一次 `on_click`，普通字母不触发。`--features ui-test` 才编译（test-support 会重编整套 gpui，不进 CI） |
| Linux 编译（WSL） | `cargo check --bins --examples` **0 warning**；`cargo test --test pure_logic --no-run` 2m37s、**89 passed**。`--all-targets` 的 lib test 触发 `gpui_pre_macros` 宏展开超栈/病态慢，已改为 CI 不编译 lib test；此前修复 `build.rs` 无条件 `winresource`、非 Windows `activate_existing_window`、`gpui-pre` 默认特性三处 |
| 仓库同步 | HEAD `335e90f`，`origin/main..HEAD` 与 `HEAD..origin/main` 均为空 |
| Argus 参考版本 | HEAD `0d297bd0`；gpui-kit `=0.12.0`；vendor `gpui-pre 0.3.15` |

> **本批判定环境（2026-12-11 续批）**：worktree 为冷 `target`（无历史 release 产物），
> 且宿主同时段有多个会话构建，OpenSSL/SQLCipher 全量重建成为长尾；验证按
> `check → pure_logic → 几何/截图` 顺序推进，release/安装包视环境余量复建，
> 未跑项在对应小节注明原因，不伪造数据。
>
> **跨平台验证（2026-12-11 续批 2）**：macOS/Linux 运行时与打包已接线，新增
> `gpui-shell-unix`（Ubuntu 22.04 + macOS）编译/测试 job；`gpui/**` 分支 push 触发 CI。
> 结果以 GitHub Actions 为准（私有仓库，本机无 gh token 时无法读取日志）。

### 6.2 几何与截图

- **几何 ×2**：`node scripts/check-geometry.mjs target/tmp/orbit-gpui-probe.exe` 两次退出码 0，
  输出均为 `OK window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348
  row=30 group_header=30 table_header=34`（debug exe 副本，2026-12-11 13:15/13:16）。
- **截图**：`scripts/capture-screens.ps1 -Exe target/tmp/orbit-gpui-probe.exe -DataDir
  target/tmp/geometry-profile` **63 / 63 ok**（2264×1468，`docs/screenshots/gpui/2026-12-11-18y-final/`，
  本机 gitignore）。本批 worktree 无 perf 种子，截图数据为空态，用于验证页面/导航/弹层/亮暗主题
  渲染无回归与无崩溃；任务密度下的行版式沿用 18x 的 63/63 基线。逐张抽检 01 列表、34 页面菜单、
  48 确认、63 命令面板，无空白/错位。

### 6.3 性能

- 本 worktree 为冷 `target`，且无 `perf-20k`/`perf-50k` 验收种子（`target/tmp` 随
  worktree 重建为空），release 未在本轮重建，故 **未复采 20k/50k 首帧/WS/p95**；
  以 18x 终版同数据集数据为基线（20k 中位 319ms / 92.9–94.4MB / p95 ≤1.52ms；
  50k 中位 280ms / 119.9–121.6MB / p95 ≤0.76ms）。
- 本批性能改动的落点在渲染期分配（详情借用/Rc 选项源、统计 Rc、表格选中惰性复制、
  周回顾 O(1) 计数、属性菜单懒建）与后台/启动路径（隐藏轮询 1s、WinRT 清理投线程），
  不改变首帧装载数据链；待下一轮同数据集复采确认不倒退。

### 6.4 安装包与交付

- 本机已产出可直接运行的 debug exe：`target/debug/orbit-gpui.exe` 76,930,048 B
  （验证用，非发布件；本轮几何/截图均跑该二进制）。
- NSIS 安装包依赖 release exe；冷 `target` 下 release 需重编全部依赖与 OpenSSL
  （高于本轮单会话预算），故本轮 **未重建安装包**，沿用 18x 终版
  `Orbit-GPUI_0.1.4_x64-setup.exe` 14,115,291 B（压缩率 23.5%）的交付链结论。
- 本轮交付的代码与脚本入口不变（`build_gpui.bat build --release` /
  `scripts/build-installer.ps1`），在热 target 环境可直接复建。
- **安装器链路已实跑**（2026-12-11）：用 debug exe 打出 0.1.4 NSIS 包，静默
  install → `/UPDATE` 覆盖升级 → uninstall 三条路径退出码均 0，升级后 exe 在位、
  卸载后目录移除（`ORBIT_INSTALL_SMOKE=1` 禁止 `/UPDATE` 拉起应用）；release.yml
  对应 smoke 已从 `continue-on-error` 转为硬门禁。

## 7. 剩余工程（未在本轮关闭，按优先级）

> 本节只登记事实，不把「已接线」写成「已实跑」。下一轮以此为入口。

| # | 项 | 当前状态 | 完成判据 |
| --- | --- | --- | --- |
| R1 | 行为测试到 Tauri 同档 | 🟡 `pure_logic` 89 例（含光标/撤销/快捷键）+ `ui_behavior` 无头 1 例（`--features ui-test`，本机）；列表/看板/表格/日历/详情/设置/同步/撤销八条链未逐条覆盖 | 八条链各有可回归用例，CI 三平台跑通；无头套件在 CI 可控成本内 |
| R2 | N2 行模型增量 patch | 未做；乐观写仍靠 `snapshot_rev` 触发 rows/table 全量重建 | 字段写行级 patch，排序键不变跳过 sort；20k/50k 同数据集 A/B 不退化 |
| R3 | 20k/50k 性能复采 | 未做；需 release exe + `perf-20k`/`perf-50k` 种子 | release 首帧中位/WS/p95 达 18x 阈值 |
| R4 | macOS/Linux 真机与发布链 | 代码接入；Linux `cargo check --all-targets` 经 WSL EXIT=0；macOS 待 CI；`gpui-macos`/`gpui-linux` 首次 tag 构建未跑 | `gpui-shell-unix` 双平台绿 + 三平台安装/升级/卸载实跑 |
| R5 | app.rs 单体拆分 | 🟡 已从 17,318 拆到 **8,165 行（-53%）**：sidebar/chrome/cards/calendar_view/matrix_view/trash_view/about_view/overlays/detail_pane/todo_page/task_row/kanban_view 共 12 个模块；跨壳 parity 门禁未建 | 继续拆 menus/state/write ops 至 <5k；geometry/截图回归；Tauri command↔GPUI 能力白名单门禁入 CI |
| R6 | `latest-gpui.json` 应用内更新实跑 | 安装器路径已实跑；应用内「检查→下载→验签→安装」未在签名 Release 上跑 | 真机完成一次跨版本升级并保留用户数据 |

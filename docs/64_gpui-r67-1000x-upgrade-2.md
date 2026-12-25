# 64 GPUI R67：UI 表现力 / 功能覆盖 / 运行时性能再升级（2026-12-25）

> 目标：延续 R66 的三线升级口径——运行时对可复算的新路径设 ≥1000× 硬门禁；UI 表现力与功能覆盖用覆盖清单、静态审计、测试与到屏基线验收。
> 流程：每个独立大步骤从 `main` 开分支，门禁通过后立即提交并 `--no-ff` 合并回 `main`，再 push。

## 1. 提交链（均合入 `main`）

| 步骤 | 分支 | 功能提交 | 合并提交 |
| --- | --- | --- | --- |
| 一 运行时 A：视图零拷贝派生 | `gpui/r67-zero-copy-views` | 待回填 | 待回填 |
| 二 运行时 B：内存关键词倒排索引 | `gpui/r67-search-index` | 待回填 | 待回填 |
| 三 UI 表现力：弹簧/方向转场与完成反馈 | `gpui/r67-motion-direction` | 待回填 | 待回填 |
| 四 功能覆盖：命令面板 2.0 | `gpui/r67-command-palette` | 待回填 | 待回填 |
| 五 收口 | `gpui/r67-closeout` | 待回填 | 待回填 |

## 2. 运行时性能

### 2.1 步骤一：视图零拷贝派生

- `RowsCache` 删除 `tasks_owned` 物化槽；可见视图统一只持有 `Rc<Vec<usize>>` 可见下标，渲染时按 `snapshot_tasks()[index]` 借用快照里的任务本体。
- 消费点改造：矩阵/看板/日历（月/周/时间轴/年/议程/右栏）/表格兜底/拖拽写路径全部改为下标读取；`KanbanCache` / `MatrixCache` / `CalendarIndex` / `CalendarPanelCache` / `AgendaCache` / `TimelineCache` 改存快照下标并以下标 `Rc` 身份判换代；内容型乐观 patch 不再清空分桶/日历缓存。
- `views/table.rs` 新增 `set_data_from_indices`，表格行模型直接从快照切片按下标构建，`sync_views` 不再物化整表。
- `logic::visible_task_refs` 提供零拷贝下标迭代原语与 pure_logic 等价比对用例。

### 2.1.1 Release 记分板读数（Windows 11，release，1000/20k/100k）

| 指标 | 20k | 100k | 对整表 clone 基线倍率（20k / 100k） |
| --- | ---: | ---: | ---: |
| 旧 clone 基线 `visibleCloneMs` | 2.9662ms | 21.2345ms | — |
| 视图绑定 `viewBindMs` | 0.0001ms | 0.0001ms | 29,662× / 212,345×（耗时） |
| 旧 clone 分配 `visibleCloneAllocBytes` | 4,828,930B | 35,596,578B | — |
| 视图绑定分配 `viewBindAllocBytes` | 0B | 0B | 4,828,930× / 35,596,578×（分配） |

- `gpui-scorecard --gate`：`GPUI_SCORECARD_OK`；`--self-test` 全过；新增 `viewBindSpeedup` / `viewBindAllocRatio` ≥1000× 硬门禁（20k/100k）与源码守卫（禁止恢复 `visible_tasks_shared` / `tasks_owned` 整表 clone，表格必须走 `set_data_from_indices`）。
- 边界：视图缓存仍按可见下标 Rc 换代重建分桶（O(可见行)），但不再分配/复制任务本体；本地内容型乐观 patch 保留分桶缓存（渲染直接读快照）。
- 测试：pure_logic **187 passed**（新增 `visible_task_refs_match_indexed_clone_order`）；workflow **4 passed**；ui_behavior **6 passed**；check/clippy/fmt 0。

### 2.2 步骤二：内存关键词倒排索引

- 新增 `search_index::TaskSearchIndex`：对 title + description 小写字符建二元组倒排（`u64` 键 → task id posting）；查询 ≥2 字符取最稀有二元组 posting 作为候选，再逐条用 `contains_ci` 精确校验（语义与全量扫描等价）；1 字符查询回落全量扫描。
- 索引随 `Snapshot` 懒构建（首次 ≥2 字符关键词查询才构建，未搜索会话零启动/内存成本）；已构建后本地增删改按 id 增量维护；`build_list_projection_indexed` 在有关键词时走候选下标，不再扫全表任务。
- 记分板新增 `searchIndexBuildMs` / `searchIndexQueryMs` / `searchIndexBytes`，同一查询的全量扫描为冻结基线，比值门禁 ≥1000×；构建耗时与索引内存设上限观测。

### 2.2.1 Release 记分板读数（Windows 11，release，1000/20k/100k）

| 指标 | 20k | 100k | 对全量扫描基线倍率（20k / 100k） |
| --- | ---: | ---: | ---: |
| 全量扫描 `searchScanMs`（title+description） | 2.52ms | 14.52ms | — |
| 索引查询 `searchIndexQueryMs` | 0.000605ms | 0.000655ms | 4,165× / 22,168×（耗时） |
| 索引构建 `searchIndexBuildMs`（一次性） | 46.618ms | 240.402ms | 上限阈值 100ms / 500ms |
| 索引常驻 `searchIndexBytes` | 3,828,648B | 19,389,688B | 上限阈值 16MiB / 64MiB |
| 查询分配 `searchIndexQueryAllocBytes` | 40B | 40B | 上限阈值 64KiB |

- `gpui-scorecard --gate`：`GPUI_SCORECARD_OK`；`--self-test` 全过；新增 `searchIndexSpeedup` ≥1000× 硬门禁（20k/100k）与源码守卫（关键词投影必须走 `build_list_projection_indexed`，禁止 `logic::build_list_projection(` 直调；service 必须接线索引增量维护）。
- 边界：单字符关键词回落全量扫描；索引懒构建，首次 ≥2 字符搜索付一次性构建耗时（100k 实测约 240ms），未搜索会话不增加启动耗时与常驻内存；已构建后删除常见二元组任务需回摘 posting（单次约 0.3ms，属交互级；scorecard 写路径基线在建索引前测量，R66 的 localCreate/localDelete 门禁不变）。`snapshotLoadMs` 100k 复测 285.9ms、`snapshotRetainedBytes` 44.1MB 与步骤一持平。
- 测试：pure_logic **188 passed**（新增搜索索引全量语义/增量维护/Unicode/单字符回落用例）；workflow **4 passed**（本地补丁↔整快照对拍追加 5 组查询的索引命中一致）；check/clippy/fmt 0。

## 3. UI 表现力

### 3.1 步骤三：弹簧动效原语 + 方向感转场 + 完成反馈

- **弹簧/方向原语**（`ui/motion.rs`）：新增 `spring_progress`（ζ=0.72、ω=8 的阻尼弹簧阶跃响应，峰值过冲约 3.7% 且有界、端点精确 0/1）、`MotionDirection`（`Forward`/`Backward` + `from_ranks`）、`spring_slide_offset`、`spring_ease`/`spring_transition_ms`、`pop_scale`、`flash_opacity`；全部与 `motion::duration` 的减弱动效闸门联动。
- **方向感知转场**：
  - 视图切换按 `ViewMode::ALL` 序号计算 `view_switch_dir`，内容区改为方向侧 12px 弹簧滑入 + 淡入 + 4px 落位（250→280ms 弹簧曲线；初始首帧/减弱动效不播）。
  - 日历月/周/时间轴/年/议程的前后翻页按方向设置 `calendar_reveal_dir`（下一期从右 +12px、上一期从左 -12px，180ms 弹簧），「今天」与年月日跳转保持 0 方向淡入落位；滚轮翻页按步数符号定方向。
  - 命令面板、全局搜索入场改为 280ms 弹簧上升 8px + 淡入；批量操作条出现改为 280ms 弹簧底部上滑 + 淡入。
- **完成反馈**：单条任务标完成时记录 `recent_completion`（id + 时刻 + 递增序号）；任务行在 220ms 内播强调浅底淡出（`flash_opacity`，选中行保持选中底），复选框在既有入场动画上叠加 `pop_scale` 计算的约 2px 纵向弹跳 + 淡入；取消完成/减弱动效不播，不新增常驻 ticker。
- 边界：官方 GPUI 0.3.0 `Div` 无绘制期 `transform`（仅 SVG 图标支持），弹层/勾选的「轻缩放」以纵向落位 + 弹簧缓动近似，纯函数 `pop_scale` 保留供后续引擎版本或 SVG 图标复用。
- **审计与测试**：`gpui-style-audit` 102→**107/107**（新增弹簧原语、视图方向、日历方向、弹层/批量条弹簧、完成反馈 5 项锚点）；pure_logic **189 passed**（新增 `spring_direction_and_pop_motion_primitives`）；workflow 4、ui_behavior 6；check/clippy/fmt 0。到屏几何/视觉/e2e 与 release 构建在收口步骤统一复验。

## 4. 功能覆盖

### 4.1 步骤四：命令面板 2.0

- **模糊匹配 + 高亮**：新增纯函数 `fuzzy_match`（大小写不敏感子序列；前缀加分、词边界加分、连续命中加分、跨度缺口扣分；标签命中 1000 基分优先于仅关键词命中 400 基分），返回标签命中字节区间；`filter_commands` 按评分降序稳定排序，`filter_recent_tasks_scored` 对最近任务同样模糊匹配并截断 5 条（旧 `filter_recent_tasks` 保留为兼容包装）。抽 `ui/widgets.rs::highlighted_ranges` 原语（`highlighted_text` 改为其包装），命令面板行按区间高亮命中字符。
- **跨会话记忆**：`Settings` 新增 `recent_commands: Vec<String>`（serde default 兼容旧文件、不进共享 20 键）；`sanitize_recent_commands` 清洗未知/重复 id、上限 5 条；打开命令面板时宿主注入、执行命令即 `save_debounced` 回写 `settings.json`。
- **命令扩容 23→35**：新增 `NewProject`（切待办并展开+聚焦新项目输入）、`ToggleOnTop`（抽出 `OrbitApp::toggle_on_top` 供标题栏与面板共用）、`SyncNow`（复用 `sync_now`），以及 9 条设置分区直达命令（外观/待办/日历/安全/同步/备份/快捷键/诊断/关于）；`SettingsPage::open_section` 公开直达入口，宿主 `open_settings_section` 统一切页+定位分区。
- **测试与审计**：pure_logic **190 passed**（新增 `command_palette_fuzzy_recents_and_persistence_roundtrip`：35 命令唯一 id/回查、中文标签与英文关键词子序列命中区间、前缀排序、最近命令清洗、Settings serde 回环与缺省兼容、最近任务模糊命中）；workflow 4、ui_behavior 6；`gpui-style-audit` 107→**108/108**；check/clippy/fmt 0。
- 边界：最近命令为本机设置，跨壳不共享；设置直达只切分区并触发既有分区加载，不新增 core API。

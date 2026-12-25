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
- 索引随 `Snapshot` 持有（`Arc` 共享，装载时在后台预热阶段构建），本地增删改按 id 增量维护；`build_list_projection_indexed` 在有关键词时走候选下标，不再扫全表任务。
- 记分板新增 `searchIndexBuildMs` / `searchIndexQueryMs` / `searchIndexBytes`，同一查询的全量扫描为冻结基线，比值门禁 ≥1000×；构建耗时与索引内存设上限观测。

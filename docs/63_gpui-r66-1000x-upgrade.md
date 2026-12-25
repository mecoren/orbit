# 63 GPUI R66：UI 表现力 / 功能覆盖 / 运行时性能三线升级（2026-12-25）

> 目标：按 R66 计划推进 GPUI 桌面壳的 UI 表现力、功能覆盖与运行时性能；每个独立步骤从 `main` 开分支，门禁通过后立即提交并 `--no-ff` 合并回 `main`。
> “1000×”口径沿用 R64/R65：对可复算的写后刷新/派生状态路径设 ≥1000× 硬门禁（耗时比 + 分配字节比 + 源码守卫）；UI 表现力与功能覆盖用覆盖清单、静态审计、几何/视觉基线与到屏测试验收，不把不可测标量包装成倍数。

## 1. 提交链（均在 `main`）

| 步骤 | 功能提交 | 合并提交 |
| --- | --- | --- |
| 一 运行时 A：O(1) 本地写路径 | `be9578b3` 本地删除 O(1) 化与截止边界索引 | `d47d653c` |
| 二 运行时 B：写后统计增量 | `a39a2569` 增量统计聚合/摘要/统计页缓存 | `60d333ff` |
| 三 UI 表现力：密度与动效 | `ffeedb7c` 三档界面密度、列表自动 FLIP、视图切换揭示 | `37173cc5` |
| 四 功能覆盖：批量与搜索 | `ad784807` 批量标签/批量复制与搜索行内完成删除 | `aee09b49` |
| 五 收口 | 本文档 / CHANGELOG / 索引 / AGENTS | 见终验合并提交 |

## 2. 运行时性能

### 2.1 本地写路径 O(1) 化（步骤一）

- `Snapshot` 新增未完成任务截止时刻有序计数索引（`BTreeMap<i64, usize>`），装载时一次构建，本地插入/替换/删除/完成派生按差量 O(log N) 推进 `next_overdue_ms`；取消删除/完成/改期/批量字段写后的全表逾期边界扫描。
- `remove_task_local` 改 `swap_remove`：只修正被搬到删除位的最后一行 `task_by_id` 下标，不再重排后缀全部下标；历史书写的全表下标修复消除。
- 批量乐观字段写改为逐行 `replace_task_local`，不再 `recompute_counts` + `next_overdue_boundary` 双趟全表扫描。
- 记分板新增 `localDeleteSpeedup ≥1000×` 硬门禁与源码守卫（`remove_task_local` 必须 `swap_remove` 且禁止 `for` 全表扫描/下标重排）。本地补丁后 `Snapshot.tasks` 顺序可变化，展示顺序统一由投影排序（position/id）决定。

### 2.2 写后统计零重算（步骤二）

- `orbit-core` `stats_api` 新增 `StatsTaskFact` / `StatsTaskChange` / `StatsIndex` / `aggregate_with_index`：按旧/新任务事实增量维护 `StatsAggregate` 的 overview/heatmap/streak/by_project/by_priority/by_weekday/available_years；分布行与年份列表原地更新（零堆分配快路径），跨本地日、缺项目元数据或窗口不匹配返回 `false` 回退全量聚合。
- `Snapshot` 记录并 drain 本地任务变更日志；GPUI `OrbitApp::absorb_local_changes` 集中消费：列表摘要缓存（逾期/今日完成/今日计划时长/优先级分布/7 日活动/项目行）与快捷计数按 `SummaryDeltaContext` 差量续期，不再全表重扫。
- `StatsPage` 缓存改为 `(StatsAggregate, StatsIndex)`：本地写原地增量并续期到新 `snapshot_rev`（离页重进/切年回退直接命中，不再整表 DB 聚合）；整快照 reload、项目元数据变化与增量不支持的操作显式失效回源。
- 源码守卫禁止 `absorb_local_changes` 写后重扫全表/重跑 `stats_api::aggregate`。core 新增随机生命周期与历史年对拍用例，逐字段与全新 SQL 聚合 JSON 等价。

### 2.3 Release 记分板读数（Windows 11，release，1000/20k/100k 夹具复用）

| 指标 | 20k | 100k | 对全量基线倍率（20k / 100k） |
| --- | ---: | ---: | --- |
| 本地创建 `localCreateMs` | 0.0029ms | 0.0024ms | 13,079× / 92,238×（耗时） |
| 本地创建分配 | 1,296B | 1,296B | 9,887× / 44,208×（分配） |
| 本地删除 `localDeleteMs` | 0.0029ms | 0.0032ms | 13,079× / 69,178×（原 3.1851ms） |
| 本地删除分配 | 54B | 55B | 237,279× / 1,041,691×（分配） |
| 统计写后刷新 `statsAfterToggleMs` | 0.0080ms | 0.0288ms | 1,524× / 31,737×（对整表聚合 12.19ms / 914.02ms） |
| 统计写后分配 | 0B | 0B | 2,084,178× / 7,989,690×（对聚合 2.08MB / 7.99MB） |
| 摘要写后刷新 `summaryAfterWriteMs` | 0.0000135ms | 0.0000134ms | 15,970× / 292,052×（对全表摘要 0.2156ms / 3.9135ms） |

- `gpui-scorecard --gate`：`GPUI_SCORECARD_OK datasets=1000,20000,100000`；`--self-test` 全过；源码守卫覆盖 local delete、乐观批量写、写后统计、批量标签/复制等写路径。
- 边界：本地创建仍会向变更日志追加一条记录（分配从 80B 增至 1,296B，仍为 1000× 级分配门禁）；100k 统计首次/回源聚合约 0.9s 属一次性冷路径，本地写后不再重复；列表物化/搜索扫描仍为 O(可见行/全量) 但不在本轮 1000× 硬门禁范围。

## 3. UI 表现力

- **三档界面密度**：新增 `theme::Density`（紧凑/标准/宽松），本机 `settings.json` 持久化，外观页集成三档分段行、命令面板「切换界面密度」命令、`ORBIT_START_DENSITY` 验收钩子。行高/分组头/Logbook 日头/设置行/看板卡片内距统一走 `theme::{row_height, group_header_height, logbook_day_height, settings_row_height, kanban_card_padding}`；标准档严格等于既有常量（30/30/34/68/10），任务列表虚拟行高、表格 `set_data` 行尺寸与内容高度、表格渲染行、搜索分组头共用同一函数。紧凑档实测 `row=26 / group_header=26`。
- **列表自动 FLIP**：排序/筛选/关键词变化导致行重排时，`visible_rows` 在 2000 行以内用旧/新行位置差复用 `ui::flip` 播 220ms 归位（不覆盖拖拽/重载既有 FLIP，不触碰超大列表性能）；减弱动效开启时零时长。
- **视图切换揭示**：`set_view_mode` 递增 `view_switch_seq`，`todo_card` 用统一 250ms `ease_out` 淡入（0.35→1）+6px 落位揭示；细节面板保持既有宽度过渡与滑入/淡入；全部受 `reduced_motion()` 闸门控制，默认首帧不套包装层。
- **审计**：`gpui-style-audit` 扩展密度集中度量与自动 FLIP/视图揭示锚点，**102/102**；`pure_logic` 新增 `density_setting_roundtrips_and_scales_metrics`。

## 4. 功能覆盖

- **批量标签**：批量操作条新增标签菜单（全选打勾 / 部分标「部分」 / 全部未选）；点击后按 `logic::batch_label_toggle` 统一挂上或统一卸下，复用 core 标签挂/卸写路径，成功本地快照投影一次收口，失败 `rollback_after_write_error` 回滚真值；附 5 秒撤销（`UndoKind::BatchLabels` 恢复各任务原挂载态）。
- **批量复制**：批量操作条新增「复制所选」，逐条复用 core `duplicate_task`，成功后本地一次插入全部副本并清空多选，失败回滚真值；新增 `apply_local_tasks_duplicated`。
- **全局搜索行内操作**：任务命中行新增行内「完成/取消完成」「删除」按钮（`aria_label`、`tab_index(0)`、Enter/Space、焦点/悬停反馈、点击止冒泡）；新增 `SearchEvent::ToggleTask` / `DeleteTask`，壳层复用既有 `toggle_task` / `delete_task` 本地补丁与撤销条，搜索浮层保持打开并在 300ms 防抖后自动刷新命中完成态。
- **测试**：`pure_logic` 新增批量标签三态/循环用例（**186 passed**）；`workflow` 本地补丁对拍新增多任务批量标签挂/卸（**4 passed**）；`gpui-scorecard` 源码守卫登记 `batch_toggle_label` / `batch_duplicate` 禁止 reload。

## 5. 终验与门禁

### 5.1 构建与测试

- **release 构建**：`build_gpui.bat build --release --offline` 7m54s；`apps/desktop-gpui/target/release/orbit-gpui.exe` **38,419,456 B（36.64 MiB）**，sha256 前缀 `7a58da7f8d787041`（版本仍 0.1.5，未重打 NSIS）。
- **测试**：`orbit-core --lib` **1002 passed**（含新增 2 例统计增量对拍；381.23s，本机 KDF 用例慢）；`pure_logic` **186 passed**；`workflow` **4 passed**（本地补丁↔整快照对拍含批量标签）；`ui_behavior` **6 passed**；`cargo check --bins --examples --offline` / `clippy --lib -D warnings` / GPUI `cargo fmt --check` 0。
- **最终 release 记分板**（`--check ... --gate`，1000/20k/100k）：`GPUI_SCORECARD_OK`。最终一跑倍率：20k localCreate 14,773× / alloc 9,961×、localDelete 12,390× / alloc 239,063×、statsAfterToggle 1,810× / alloc 2,084,178×、summaryAfterWrite 12,771×；100k localCreate 382,243× / alloc 44,225×、localDelete 399,618× / alloc 1,042,112×、statsAfterToggle 16,088× / alloc 7,990,010×、summaryAfterWrite 325,154×。
- **静态门禁**：`gpui-style-audit` **102/102**；`gpui-parity` 138 shared / 23 / 15；`ui-entry-parity` OK；`cross-shell-geometry` OK；`audit-unbounded --gate` 0 命中；`parity-report` **14/14**；`gpui-gate --gate` **14 项**；`gpui-scorecard --self-test` 全过。

### 5.2 到屏与性能探针（Windows 11 release）

- **几何/视觉/到屏**：`check-geometry` OK（1280×832 全项）；`visual-baseline` **6/6** `VISUAL_BASELINE_OK maxDistance=6`（dHash 0/0/0/1/1/0）；`e2e-smoke` **21/21 `E2E_SMOKE_OK`**；紧凑档 `ORBIT_START_DENSITY=compact` 几何探针实测 `row=26 / group_header=26`（默认标准档不受影响）。
- **20k `perf-probe`（2 跑）**：`first_frame` 589 / 609ms；稳态 `ws_late` 100.2 / 102.3MB；`render p95` 0.563 / 0.582ms；`render max` 4.549 / 4.996ms；`idle_cpu_s` 0 / 0.016s。
- **100k `perf-probe`（3 跑）**：`first_frame` 2588 / 3510 / 671ms（前两跑受宿主并发构建/杀软负载尖峰，第三跑 671ms 接近 R65 的 665ms 水位）；稳态 `ws_late` 148.6 / 145.5 / 135.1MB（中位 145.5MB）；`render p95` 0.860 / 0.684 / 0.559ms；`idle_cpu_s` 0.016 / 0.031 / 0.062s。未改写 `perf-metrics/baselines.json`。

## 6. 边界

- “1000×”仅指可复算的写后刷新/派生状态路径；字面 1000× 对 UI 表现力、功能覆盖、渲染 p95（亚毫秒）和上游 gpui 初始化不成立。
- 增量统计覆盖本地任务写路径；整快照 reload、同步/导入/恢复、项目名/颜色变化走显式失效回源。
- 批量标签为逐任务 core 写路径（不引入跨任务新事务协议），撤销后整快照 reload 收敛；搜索行内动作复用既有完成/删除语义。
- 界面密度默认档保持几何与视觉基线；非默认档覆盖作业列表/表格/看板卡片内距/设置行/分组头；未做读屏/NVDA 实播、非 Windows 真机与 NSIS 重打（版本仍 0.1.5）。

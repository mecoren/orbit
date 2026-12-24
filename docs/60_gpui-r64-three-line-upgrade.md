# 60 GPUI R64 三线跃升：UI 表现力 / 功能覆盖 / 运行时性能（2026-12-24）

> 目标：按 R64 计划推进 GPUI 桌面壳的 UI 表现力、功能覆盖与运行时性能；每个独立阶段单独分支、门禁通过后提交并合入 `main`。
> 口径：渲染 p95 已 0.4ms、启动近半为上游 gpui 初始化，字面 1000× 不作为全维度验收值；**写后刷新由全量快照重拉改为本地增量补丁**设 ≥1000× 硬门禁（刷新耗时比 + 分配字节比 + 零整快照 reload），其余性能按实测真实倍数记录，UI/功能按覆盖清单与自动化测试验收。

## 阶段一：冻结无窗口三线性能记分板与 fail-closed 门禁

### 落地

- 新增 `apps/desktop-gpui/examples/scorecard.rs`（release 无窗口基准，不进发布包）：
  - 夹具走 core `dev_seed_api::seed_demo_data` 生成 1k / 20k / 100k 临时库（已有 fixture 复用）；
  - example 内自定义 `GlobalAlloc` 统计操作期累计分配（`snapshotLoadAllocBytes` / `visibleMaterializeAllocBytes` 等）与快照驻留净增；
  - 工作负载：`snapshotLoadMs`（全量快照装载 = 写后整快照刷新基线）、`listProjectionMs`、`searchScanMs`（`contains_ci` 扫描）、`visibleMaterializeMs`（按可见下标 clone 整表任务，对齐 `visible_tasks_shared`）、`statsAggregateMs`、`taskCreateMs`、`reloadAfterCreateMs`、`taskDeleteMs`；多次取中位。
- 新增 `perf-metrics/gpui-scorecard.mjs`：`--gate` 校验冻结基线必需指标/阈值/倍数门禁、`--check <json>` 校验一次实测输出（不回写）、`--record` 只回写 measured、`--self-test` 负向自检（缺指标/超阈值/倍数不足/超上限）。
- 新增 `perf-metrics/gpui-scorecard-baselines.json`：冻结三档读数与约 4–5× 抖动余量的阈值；`gates.ratioGates/maxGates` 在阶段二收紧。
- CI：`perf-gate` 增加 `gpui-scorecard --gate` + `--self-test` 静态门禁；Windows `gpui-shell` job 增加 release 记分板实跑（1k+20k，`--check` 不回写）。

### 基线读数（Windows 11，release，2026-12-24 本机）

| 指标 | 1k | 20k | 100k |
| --- | ---: | ---: | ---: |
| `snapshotLoadMs`（整快照刷新基线） | 2.94ms | 41.55ms | 266.05ms |
| `snapshotLoadAllocBytes` | 589,634B | 12,739,006B | 56,958,192B |
| `snapshotRetainedBytes` | 395,826B | 10,229,780B | 44,097,520B |
| `listProjectionMs` / alloc | 0.04ms / 58,864B | 0.63ms / 1,139,344B | 6.12ms / 6,088,848B |
| `searchScanMs` / alloc | 0.05ms / 0B | 1.71ms / 0B | 6.12ms / 0B |
| `visibleMaterializeMs` / alloc | 0.12ms / 287,942B | 3.57ms / 4,828,930B | 32.60ms / 35,596,578B |
| `statsAggregateMs` | 4.09ms | 82.99ms | 1452.03ms |
| `taskCreateMs` / `taskDeleteMs` | 8.51 / 9.49ms | 8.95 / 25.04ms | 15.60 / 104.92ms |
| `reloadAfterCreateMs` / alloc | 2.98ms / 581,589B | 48.12ms / 12,675,837B | 282.92ms / 56,864,509B |

关键发现：写后整快照刷新在 20k 分配 12.7MB / 48ms、100k 分配 57MB / 283ms；`visible_tasks_shared` 等价物化在 100k 一次性分配 35.6MB / 32.6ms；100k 统计聚合约 1.45s（阶段三以骨架/加载反馈处理，不在本轮改 core 聚合口径）。

### 边界

- 100k 夹具首次 `seed_demo_data` 耗时约 18 分钟（core seed 超线性，本机只种一次后复用；CI 仅跑 1k+20k）。
- 阈值是防数量级回归的静态拦停值，不用于宣称加速；阶段二在收紧写路径门禁时只更新 `gates`/新增指标，不放松既有阈值。

### 验证（阶段一）

- `node perf-metrics/gpui-scorecard.mjs --gate` → `GPUI_SCORECARD_OK datasets=1000,20000,100000`；`--self-test` → `GPUI_SCORECARD_SELFTEST_OK`。
- 后续阶段在同一文档续写。

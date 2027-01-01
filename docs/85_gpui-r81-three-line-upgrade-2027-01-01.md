# 85 GPUI R81：逾期边界推进 O(log N)、完成历史命令与侧栏选中行淡入（2027-01-01）

> 目标：在 `apps/desktop-gpui` 按「运行时性能 / 功能覆盖 / UI 表现力」三线继续推进：运行时把列表派生
> 每帧检查的逾期边界推进从全表扫描改为 `due_counts` 有序索引 range O(log N)；功能覆盖补命令面板
> 「完成历史」命令；UI 表现力为侧栏导航选中行底色加入 120ms 淡入。每个独立阶段单独提交并 `--no-ff`
> 合入 `main`。本文件为补齐收口记录（R81 两个阶段已合入，补记验证读数与边界）。

## 1. 提交链（均合入 `main`）

| 步骤 | 分支 | 功能提交 | 合并提交 |
| --- | --- | --- | --- |
| 一 运行时性能 · 逾期边界推进 O(log N) | `gpui/r81-runtime` | `6cbdc3b` | `562cc2d` |
| 二 功能覆盖 + UI 表现力 · 完成历史命令 + 侧栏选中行底色淡入 | `gpui/r81-feature-ui` | `74c933f` | `ddc7b20` |

## 2. 步骤一：运行时性能——逾期边界推进走 `due_counts` 有序索引 O(log N)

### 2.1 实现

- **快照索引推进**（`src/service.rs`）：新增 `Snapshot::next_overdue_boundary_after(now_ms)`，对装载时
  构建、本地补丁同步维护的 `due_counts: BTreeMap<i64, usize>` 取
  `range((Bound::Excluded(now_ms), Bound::Unbounded)).next()`，返回下一条未来截止时刻 O(log N)。
- **热路径接线**（`src/app/queries.rs`）：`visible_rows` 跨过 `next_overdue_ms` 后改走该入口，不再调用
  `logic::next_overdue_boundary` 全表扫描。
- **记分板与门禁**（`examples/scorecard.rs` + `perf-metrics/gpui-scorecard.mjs` +
  `gpui-scorecard-baselines.json`）：新增 `overdueBoundaryScanMs`（旧全表扫描）与
  `overdueBoundaryIndexedMs`（快照索引 1000 次均摊），断言两者结果一致；新增
  `overdueBoundarySpeedup ≥1000×`（20k/100k）硬门禁与阈值上限（`overdueBoundaryScanMs ≤ 2/10/40ms`、
  `overdueBoundaryIndexedMs ≤ 0.01ms`）；源码守卫锁定 `due_counts` / `Bound::Excluded` 接线。

### 2.2 记分板读数（本机 dev profile，1000 / 20k / 100k）

| 指标 | 1000 | 20000 | 100000 |
| --- | ---: | ---: | ---: |
| 全表扫描基线 `overdueBoundaryScanMs` | 0.0085 | 0.1879 | 1.2613 |
| 有序索引推进 `overdueBoundaryIndexedMs` | 0.0001226 | 0.0001258 | 0.0001461 |
| 推进倍率（门禁 20k/100k ≥1000×） | 69.3× | **1,493.6×** | **8,633.1×** |

- `node perf-metrics/gpui-scorecard.mjs --gate` → `GPUI_SCORECARD_OK datasets=1000,20000,100000`；`--self-test` → `GPUI_SCORECARD_SELFTEST_OK`。

### 2.3 用例

- `tests/pure_logic.rs` 新增 `snapshot_overdue_boundary_matches_linear_scan_across_local_writes`：
  插入 / 替换（改截止、完成、取消完成、清截止）/ 删除后，多组 `now` 下与
  `logic::next_overdue_boundary` 逐项一致；`pure_logic` 244 → **245 passed**。

## 3. 步骤二：功能覆盖 + UI 表现力——完成历史命令与侧栏选中行底色淡入

### 3.1 实现

- **命令覆盖**（`src/views/command_palette.rs` + `src/app/navigation.rs` + `src/app.rs`）：
  `Command` 新增 `ViewLogbook`（ALL 36 → **37**，视图组，label「完成历史」，id `view_logbook`，
  keywords `logbook done history 完成历史 已完成 回顾`）；`execute_command` 分派到
  `OrbitApp::open_logbook`：切到待办页已完成快捷视图（`Selection::QuickView(QuickView::Done)`）、
  清空 `active_filter`、关闭详情并 `sync_views`。
- **UI 表现力**（`src/ui/shell.rs`）：侧栏 `nav_row` 选中态底色改为 120ms 淡入——在选中行上叠一层侧栏
  底色覆盖层，由 `Animation::new(motion::duration(120ms))` + `with_animation` 驱动透明度 1→0，
  终帧 `opacity=0` 与旧版静态像素一致；减弱动效 `duration=0` 直接落位。
- **守卫与测试**：`tests/pure_logic.rs` 命令数断言 36 → 37，新增「完成历史」「logbook」检索命中
  `Command::ViewLogbook`；`perf-metrics/gpui-style-audit.mjs` 更新命令数守卫 37 并新增 R81 两项守卫，
  **152 → 154/154**。

### 3.2 验证

- `cargo fmt -- --check` 0；`cargo check --offline --bins --examples` 0；`cargo clippy --offline --lib -- -D warnings` 0；
- `pure_logic` **245 passed / 0 failed**（`--test-threads=1`）；`workflow` **4 passed**；
- `node perf-metrics/gpui-style-audit.mjs` → `GPUI_STYLE_AUDIT_OK（154/154）`；
- `node perf-metrics/gpui-scorecard.mjs --gate` / `--self-test` 全绿。

## 4. 环境边界（如实登记）

- 本轮以无窗口检查 / 纯逻辑用例 / 静态门禁验证，未重跑 `ui_behavior`（`--features ui-test`）、release 构建、
  真窗冒烟与几何探针，未在 macOS / Linux 验收；侧栏选中淡入仅由样式审计 + 编译锁定，未做逐帧录屏。
- `overdueBoundary` 两项指标为 dev profile 实测，既有 release 基线保持不变。
- CMP 第五十二轮同批见 `apps/mobile-cmp/docs/PLAN-2027-01-01-round52.md`（由移动端批次登记）。

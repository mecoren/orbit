# 86 GPUI R82：项目按 id 查找 O(1)、回顾中心命令与日历选中日柔光淡入（2027-01-01）

> 目标：在 `apps/desktop-gpui` 按「运行时性能 / 功能覆盖 / UI 表现力」三线继续推进：运行时为 `Snapshot`
> 增加活跃项目 id 下标表，把应用层残留的项目/标签线性 id 查找全部收口为 O(1)；功能覆盖补命令面板
> 「打开回顾中心」命令；UI 表现力为日历月/周视图选中日（非今天）加入柔光底色 120ms 淡入。每个独立阶段
> 单独提交并 `--no-ff` 合入 `main` 并推送。

## 1. 提交链（均合入 `main`）

| 步骤 | 分支 | 功能提交 | 合并提交 |
| --- | --- | --- | --- |
| 一 运行时性能 · 项目按 id 查找 O(1) | `gpui/r82-runtime` | `a380dd3` | `c740059` |
| 二 功能覆盖 + UI 表现力 · 回顾中心命令 + 日历选中日柔光淡入 | `gpui/r82-feature-ui` | `8ab6523` | `9dbf2a8` |
| 三 收口 | `gpui/r82-closeout` | 本文档 / CHANGELOG / 索引 / 账本 | 见终验合并提交 |

## 2. 步骤一：运行时性能——项目按 id 查找 O(1)

### 2.1 实现

- **快照项目索引**（`src/service.rs`）：
  - 新增 `ProjectIdMap`（与 `TaskIdMap` 同款 `GramHasher` 轻量哈希）与 `Snapshot.project_by_id`；
    装载快照时一次建好，`insert_project_local` 活跃项目尾插追加下标，`update_project_local`
    重排/归档切换后按活跃项目重建（O(P)）；
  - 新增 `Snapshot::project(id)` 与 `Snapshot::project_index(id)`：`project_by_id.get` 回
    `projects.get` 并校验 id，不绕过下标校验，与 `projects.iter().find` 逐项等价。
- **热路径接线**（`src/app/queries.rs`、`src/app.rs`、`src/app/*.rs`）：
  - 选中项目标题/颜色（`selection_label` / `selection_color`，每帧渲染调用）改 `snapshot.project(id)`；
  - `validate_selection`、快速添加 chips 项目名、项目编辑弹层父级排除、归档删除索引定位改
    `snapshot.project` / `snapshot.project_index`；
  - 日历时间轴拖拽预览项目色、Logbook 项目过滤标签改 `snapshot.project`；
  - 标签筛选名 / 筛选条 chips 标签名改 `label_map_shared()` O(1) 取用。
- **记分板与门禁**（`examples/scorecard.rs` + `perf-metrics/gpui-scorecard.mjs` +
  `gpui-scorecard-baselines.json`）：
  - 新增 `projectLookupScanMs`（旧全表 `projects.iter().find` 表尾命中）与 `projectLookupIndexedMs`
    （`Snapshot::project` 1000 次均摊），断言两者一致；夹具按工作负载规模通过
    `insert_project_local` 写入合成项目；
  - 新增 `projectLookupSpeedup20k ≥400×`（按 R80 同类 dev 校准惯例）与
    `projectLookupSpeedup ≥1000×`（100k）门禁；阈值 `projectLookupScanMs ≤ 2/10/40ms`、
    `projectLookupIndexedMs ≤ 0.01ms`；`requiredMetrics` 49 → **51**、`ratioGates` 20 → **22**；
  - 源码守卫：`service.rs` 必须保留 `project_by_id: ProjectIdMap` / `pub fn project` /
    `project_by_id.insert`；`app/` 与 `app.rs` 禁止项目/标签线性 id 扫描，`queries.rs` 必须走
    `snapshot.project(id)`。

### 2.2 记分板读数（本机 dev profile，1000 / 20k / 100k）

| 指标 | 1000 | 20000 | 100000 |
| --- | ---: | ---: | ---: |
| 全表扫描基线 `projectLookupScanMs` | 0.0031 | 0.0369 | 0.2087 |
| 下标表查找 `projectLookupIndexedMs` | 0.0000733 | 0.0000683 | 0.0000677 |
| 查找倍率（门禁 20k ≥400× / 100k ≥1000×） | 42.3× | **540.3×** | **3,082.7×** |

- `node perf-metrics/gpui-scorecard.mjs --gate` → `GPUI_SCORECARD_OK datasets=1000,20000,100000`；`--self-test` 全过。
- 边界：新增两项指标为 dev profile 实测（与 R80 任务查找同口径：own crate 未优化放大 O(1) 查找固定开销，
  100k 硬门禁 ≥1000×、20k 按校准惯例设 ≥400×）；其余既有指标沿用既有基线。

### 2.3 用例

- `tests/pure_logic.rs` 新增 `snapshot_project_lookup_matches_linear_scan_across_local_writes`：
  空库 → 活跃/归档新建 → 同序改名 → `sort_order` 前移重排（下标整体位移）→ 归档切换 →
  尾插新项目，逐次与 `projects.iter().find` 对照并断言归档项目不入活跃索引；`pure_logic` 245 → **246 passed**。

## 3. 步骤二：功能覆盖 + UI 表现力——打开回顾中心命令与日历选中日柔光淡入

### 3.1 实现

- **命令覆盖**（`src/views/command_palette.rs` + `src/app.rs`）：
  `Command` 新增 `ReviewCenter`（ALL 37 → **38**，动作组，label「打开回顾中心」，id `review_center`，
  keywords `review center project 回顾中心 项目回顾 回顾`）；`execute_command` 分派到壳层既有
  `OrbitApp::open_review(window, cx)`（项目级回顾中心弹层）。
- **UI 表现力**（`src/app/calendar_view.rs`）：
  - 新增 `calendar_selected_tint(day, p)`：绝对定位铺满选中日单元格的柔光底色层（`accent_soft()`，
    `rounded(radius_control)`），由 `Animation::new(motion::duration(120ms))` + `with_animation`
    驱动透明度 0→1 淡入（key 含 `day` 与选中状态切换即重播；减弱动效 `duration=0` 直接落位）；
  - 月视图与周视图的选中日（非今天）格统一接入；底色层不参与 flex 布局、静态几何不变；
    描边保持即时强调色，今天格仍为强调色实心不变。
- **守卫与测试**：
  - `tests/pure_logic.rs` 命令数断言 37 → 38，新增「回顾中心」「review center」检索命中
    `Command::ReviewCenter`；
  - `perf-metrics/gpui-style-audit.mjs` 命令数守卫同步 38，新增 R82 运行时 O(1) 与功能/UI 两项守卫，
    **154 → 156/156**。

### 3.2 验证

- `cargo fmt -- --check` 0；`cargo check --offline --lib --bins --examples` 0；
  `cargo clippy --offline --lib -- -D warnings` 0；
- `pure_logic` **246 passed / 0 failed**（`--test-threads=1`）；`workflow` **4 passed**；
- `node perf-metrics/gpui-style-audit.mjs` → `GPUI_STYLE_AUDIT_OK（156/156）`；
- `node perf-metrics/gpui-scorecard.mjs --gate` → `GPUI_SCORECARD_OK`，`--self-test` → `GPUI_SCORECARD_SELFTEST_OK`。

## 4. 环境边界（如实登记）

- 本轮在隔离 worktree（`apps/desktop-gpui/target/tmp/gpui-r82-wt`，不入库）完成构建与验证，未在主工作区
  触碰并行会话的移动端改动；收口时 `main` 已同步。
- 构建环境沿用 R79 §5：沙箱阻止 `reg.exe`，显式注入 MSVC 14.44.35207 / Windows SDK 10.0.26100.0 的
  `INCLUDE` / `LIB` / `RC_PATH`，`TEMP/TMP` 指向仓库内 `target/tmp`。
- 未重跑 `ui_behavior`（`--features ui-test`）、release 构建 / 安装包 / 真窗冒烟与几何探针，未在
  macOS / Linux 验收；日历选中日淡入仅由编译、样式审计与纯逻辑锁定，未做逐帧录屏验证。
- 既有死代码模块 `src/views/matrix.rs` 仍保留一处 `projects.iter().find`（未被任何模块引用，不属本轮
  修改范围，仅文字提醒，未删除）。
- `projectLookup` 两项新指标为 dev profile 实测，其余指标沿用既有基线。

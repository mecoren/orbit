# 84 GPUI R80：任务按 id 查找 O(1)、清除列表筛选命令与搜索选中行淡入（2027-01-01）

> 目标：在 `apps/desktop-gpui` 按「运行时性能 / 功能覆盖 / UI 表现力」三线继续推进：运行时把热路径
> 任务按 id 查找从全表线性扫描改为 `Snapshot::task` 下标表 O(1) 并换用轻量哈希；功能覆盖补命令面板
> 「清除列表筛选」命令；UI 表现力为全局搜索选中行加入与命令面板同源的 120ms 淡入过渡。每个独立阶段
> 从 `main` 开分支、验证通过后 `--no-ff` 合入 `main` 并推送。同批移动端 `apps/mobile-cmp` 第五十一轮
> 见 `apps/mobile-cmp/docs/PLAN-2027-01-01-round51.md`。

## 1. 基线与流程

- 主线同步：起点 `main == origin/main == f58a241`，工作区干净；先合入第五十一轮 CMP 运行时（`d5a0688`）
  再合入 GPUI R80 运行时（`bedd14a`），功能与 UI 分别合入 `a38ad97` / `750318d`。
- 基线（改动前）：`pure_logic` 243 passed；`gpui-style-audit` 150/150；`gpui-scorecard --gate` 绿。
- 构建口径：Windows 11；GPUI 目录级 Rust 1.100.1 + 显式注入 MSVC / Windows SDK 环境（同 R79 §5）；
  `cargo check --offline --lib`、`--bins --examples`、`pure_logic`、`workflow` 与 `--example scorecard`
  均在本机 dev profile（`[profile.dev.package."*"] opt-level=3`）实测。

## 2. 提交链（均合入 `main`）

| 步骤 | 分支 | 功能提交 | 合并提交 |
| --- | --- | --- | --- |
| 一 运行时性能 · 任务按 id 热路径查找 O(1) | `gpui/r80-runtime` | `a97e4c8` | `bedd14a` |
| 二 功能覆盖 + UI 表现力 · 清除列表筛选命令 + 搜索选中行淡入 | `gpui/r80-feature-ui` | `d50a59f` | `a38ad97` |
| 三 收口 | `gpui/r80-closeout` | 本文档 / CHANGELOG / 索引 / 账本 | 见终验合并提交 |

## 3. 步骤一：运行时性能——任务按 id 查找 O(1) 化

### 3.1 实现

- **快照 O(1) 查找**（`src/service.rs`）：新增 `Snapshot::task(&self, id) -> Option<&TodoTaskListItem>`，
  经 `task_by_id` 下标表取快照下标再回 `tasks.get`（不绕过下标校验）；与 `tasks.iter().find` 逐项等价。
- **热路径接线**：替换 7 处全表线性扫描——`app/writes.rs`（toggle / delete / 拖拽改期）、`app/menus.rs`
  （任务右键菜单数据）、`app/calendar_view.rs`（时间轴拖拽预览与提交落点）、`app.rs`（全局搜索
  勾选任务），均改 `snapshot.task(id)`。
- **轻量哈希**（`src/search_index.rs` + `src/service.rs`）：`GramHasher` 提升为 `pub` 并补 `write_i64`
  快路径；新增 `TaskIdMap = HashMap<i64, usize, BuildHasherDefault<GramHasher>>`，`task_by_id` 改用该
  哈希（受控内部 id，非对抗输入），装载改 `with_capacity_and_hasher`；按 id 查找不再承受 SipHash。
- **记分板与守卫**（`examples/scorecard.rs` + `perf-metrics/gpui-scorecard.mjs` + `gpui-scorecard-baselines.json`）：
  - 新增 `taskLookupScanMs`（旧全表 `tasks.iter().find`，表尾命中最坏情形）与 `taskLookupIndexedMs`
    （`Snapshot::task` 1000 次均摊），断言两者命中同一任务；
  - 新增倍率门禁：100k `taskLookupSpeedup ≥1000×`；20k 按 R48 校准惯例设 `taskLookupSpeedup20k ≥400×`
    （own crate 在 dev profile 未优化放大 O(1) 查找固定开销，20k 顺序扫描入 L2 仅 27µs；相对倍率不依赖
    构建档位，100k 已实证 ≥1000×）；
  - 阈值 `taskLookupScanMs ≤ 2/10/40ms`、`taskLookupIndexedMs ≤ 0.01ms`；
  - 源码守卫：`service.rs` 必须含 `pub fn task` / `TaskIdMap` / `with_capacity_and_hasher`，
    `search_index.rs` 必须含 `pub struct GramHasher` / `write_i64`，`app/` 与 `app.rs` 禁止
    `tasks.iter().find/position`；`gpui-style-audit` 增 R80 运行时守卫（150→151）。

### 3.2 记分板读数（本机 dev profile，1000 / 20k / 100k）

| 指标 | 1000 | 20000 | 100000 |
| --- | ---: | ---: | ---: |
| 全表扫描基线 `taskLookupScanMs` | 0.0014 | 0.0272 | 0.3648 |
| 下标表查找 `taskLookupIndexedMs` | 0.0000525 | 0.0000507 | 0.0000842 |
| 查找倍率（门禁 20k ≥400× / 100k ≥1000×） | 26.7× | **536.5×** | **4,332.5×** |

- `node perf-metrics/gpui-scorecard.mjs --gate` → `GPUI_SCORECARD_OK datasets=1000,20000,100000`；`--self-test` 全过。
- 边界：新增两项指标为 dev profile 实测，其余既有指标沿用 release 基线（`--record` 不回写旧指标）；
  `taskLookupScanMs` 取表尾任务 id 作为线性扫描最坏情形。

### 3.3 用例

- `tests/pure_logic.rs` 新增 `snapshot_task_lookup_matches_linear_scan_across_local_writes`：
  插入 4 条 → 逐 id 对照线性扫描（含不存在 id）→ 替换后标题更新且查找仍一致 → 删除后查不到、
  其余行不串位；`pure_logic` **243 → 244 passed / 0 failed**。

## 4. 步骤二：功能覆盖 + UI 表现力——清除列表筛选命令与搜索选中行淡入

### 4.1 实现

- **命令覆盖**（`src/views/command_palette.rs` + `src/app.rs` + `src/app/navigation.rs`）：
  - `Command` 新增 `ClearFilters`（ALL 35 → **36**，设置与导航组，label「清除列表筛选」，
    keywords `clear filters reset 清除 筛选 重置`，id `clear_filters`；关键词刻意避开 `CTRL`
    子序列，保持快捷键提示不进入检索文本的既有断言）；
  - `execute_command` 分派到 `OrbitApp::clear_list_filters`：重置 `active_filter` /
    `status_filter` / `priority_filter` / `label_filter` 与 Logbook 时间/项目过滤，清空行缓存、
    `sync_views` 并 Toast 提示（无筛选生效时提示「当前没有生效的筛选」，幂等）。
- **UI 表现力**（`src/views/search.rs`）：
  - 全局搜索选中行由瞬时 `bg(p.hover_strong)` 改为子层绝对定位强调底色 + 左侧强调条，由
    `Animation::new(motion::duration(120ms))` + `with_animation` 驱动透明度 0→1 淡入；
    key 含 `index` 与 `self.selected`，高亮随键盘上下移动重新播放入场；`motion::duration`
    在减弱动效下返回 0（直接落位），与命令面板 R79 选中行同源。
- **守卫与测试**：
  - `tests/pure_logic.rs` 命令数断言 35 → 36，新增「清除筛选」「clear filters」检索命中 `ClearFilters`；
  - `perf-metrics/gpui-style-audit.mjs` 命令数守卫同步 36，新增 R80 功能/UI 守卫
    （`ClearFilters` 分派 + `clear_list_filters` + `search-hit-hl-` 淡入），**151 → 152/152**。

### 4.2 验证

- `cargo fmt -- --check` 0；`cargo check --offline --lib --bins --examples` 0；
- `pure_logic` **244 passed / 0 failed**（--test-threads=1）；
- `node perf-metrics/gpui-style-audit.mjs` → `GPUI_STYLE_AUDIT_OK（152/152）`；
- `node perf-metrics/gpui-scorecard.mjs --gate` → `GPUI_SCORECARD_OK`，`--self-test` → `GPUI_SCORECARD_SELFTEST_OK`。

## 5. 环境边界（如实登记）

- 本轮完成 `--lib` / `--bins --examples` 检查、`pure_logic` 全量、`workflow` 全量、`clippy --lib -D warnings`、
  `scorecard` 示例（dev profile）与全部静态门禁；**未重跑** `ui_behavior`（`--features ui-test`）、
  release 构建 / 安装包 / 真窗冒烟与几何探针，未在 macOS / Linux 验收。
- 搜索选中行淡入仅由编译、样式审计与 `pure_logic` 命令检索锁定，未做逐帧动效录屏验证；静态布局几何不变。
- `taskLookup` 两项新指标为 dev profile 实测，20k 倍率按 R48 校准惯例设 ≥400×（实测 536.5×），
  100k 硬门禁 ≥1000×（实测 4,332.5×）；已在 `$r80Phase1` 注记。
- CMP 第五十一轮（设置页小组件刷新 / 每日摘要预览 O(1)、每日摘要命令、月历选中过渡）见
  `apps/mobile-cmp/docs/PLAN-2027-01-01-round51.md`。

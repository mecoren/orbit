# 83 GPUI R79：UI 表现力 / 功能覆盖 / 运行时性能三线升级（2027-01-01）

> 目标：先同步 `main`，随后对 `apps/desktop-gpui` 的 **运行时性能 / 功能覆盖 / UI 表现力** 三线按 R66/R67/R72 已确立的
> 1000× 口径继续推进；每个独立步骤从 `main` 开分支、验证通过后立即提交并 `--no-ff` 合并回 `main`。
> “1000×”口径沿用 docs/63/64/72：只对可复算的运行时路径设 ≥1000× 硬门禁（耗时比 + 源码守卫）；UI 表现力与功能覆盖
> 用审计项、纯逻辑用例与静态门禁验收，不把不可测标量包装成倍数。

## 1. 基线与流程

- 主线同步：`git fetch origin` 后 `git pull --ff-only` 报告 `Already up to date`（本地 `main == origin/main == 6bcf826`），
  工作区干净；同批先合入 CMP 第五十轮（`cfb057d` / `18c2868`），再按三线推进 GPUI R79。
- 基线验证（R79 改动前）：`pure_logic` 242 passed；`gpui-style-audit` 148/148；`gpui-scorecard --gate` 绿。
- 本机构建环境：Windows 11；GPUI 目录级 Rust 1.100；沙箱阻止 `reg.exe` 导致 `vcvars64.bat` 无法注入 MSVC/SDK 环境变量，
  本轮改为显式设置 `INCLUDE` / `LIB` / `RC_PATH`（Windows SDK 10.0.26100.0 `rc.exe`）后直接调用 cargo（详见 §5）。

## 2. 提交链（均合入 `main`）

| 步骤 | 分支 | 功能提交 | 合并提交 |
| --- | --- | --- | --- |
| 一 运行时性能 · 侧栏「我的一天 / 计划内」计数 O(1) | `gpui/r79-runtime` | `5c8fe06` | `1072227` |
| 二 功能覆盖 + UI 表现力 · 减弱动态效果命令 + 命令面板选中行淡入 | `gpui/r79-feature-ui` | `194810f` | `79d4e18` |
| 三 收口 | `gpui/r79-closeout` | 本文档 / CHANGELOG / 索引 | 见终验合并提交 |

## 3. 步骤一：运行时性能——侧栏快捷计数 O(1) 化

### 3.1 实现

- **Snapshot 增量字段**（`src/service.rs`）：
  - 新增 `my_day: i64`（`my_day_date == today_zero` 的任务数，含已完成，与 `matches_quick_view_prepared` 同口径）、
    `my_day_zero: i64`（对应本地日零点；跨日置哨兵 `MY_DAY_UNKNOWN`）、`planned: i64`（未完成且有截止日）；
  - `load_snapshot` 单遍聚合同时产出三字段（与既有 today/week/favorite 同趟），`recompute_counts` 全量兜底同步重建，
    `adjust_counts_for_task` 按差量维护（`my_day` 在完成早退前调整，`planned` 在未完成分支调整；跨日后置哨兵）；
  - 新增 `Snapshot::quick_view_special_counts(today_zero) -> (i64, i64)`：同日直接读增量字段（O(1)、零分配），
    跨日/未初始化回落 `logic::special_quick_view_counts` 单遍扫描，结果与旧口径逐项一致。
- **接线**（`src/app/queries.rs`）：`OrbitApp::quick_counts` 改调 `snapshot.quick_view_special_counts(today_zero)`，
  首屏/重载/跨日的「我的一天 / 计划内」计数不再全表扫描；同 revision 的 `quick_counts_cache` 仍生效。
- **记分板与门禁**（`examples/scorecard.rs` + `perf-metrics/gpui-scorecard.mjs` + `gpui-scorecard-baselines.json`）：
  - 新增 `quickCountsScanMs`（`logic::special_quick_view_counts` 全表扫描基线）与 `quickCountsO1Ms`
    （`Snapshot::quick_view_special_counts` 1000 次迭代均摊）；断言快照 `my_day_zero` 与摘要上下文 `today_zero` 一致；
  - 新增 `quickCountsSpeedup ≥1000×`（20k/100k）硬门禁与阈值上限（`quickCountsO1Ms ≤ 0.01ms`）；
  - 源码守卫：`service.rs` 必须保留 `quick_view_special_counts` / `my_day_zero` / `MY_DAY_UNKNOWN`；
    `quick_counts` 必须调用 `quick_view_special_counts(` 且不得调用 `special_quick_view_counts(`。

### 3.2 记分板读数（本机 dev profile，deps opt-level=3，1000 / 20k / 100k）

| 指标 | 1000 | 20000 | 100000 |
| --- | ---: | ---: | ---: |
| 全表扫描基线 `quickCountsScanMs` | 0.0209 | 0.3808 | 1.4592 |
| 快照增量读取 `quickCountsO1Ms` | 0.0000158 | 0.0000098 | 0.0000097 |
| 查询倍率 `quickCountsSpeedup`（门禁 ≥1000×，20k/100k） | 1,323× | **38,857×** | **150,433×** |

- `node perf-metrics/gpui-scorecard.mjs --gate` → `GPUI_SCORECARD_OK datasets=1000,20000,100000`；`--self-test` 全过。
- 边界：新增两项指标为本机 dev profile 实测（相对倍率不依赖构建档位），其余既有指标沿用 release 基线；
  跨日后首次读取回落一次全表扫描并把 `my_day_zero` 置哨兵，直到下一次 `recompute_counts`/重载；`planned` 与日界无关始终有效。

### 3.3 用例

- `tests/pure_logic.rs` 新增 `snapshot_quick_view_special_counts_match_full_scan_across_local_writes`：
  4 条任务（含已完成但在我的一天、逾期的我的一天、无日期）→ 插入 / 替换（取消我的一天并完成、清截止）/ 删除 /
  跨日读取，逐次与 `logic::special_quick_view_counts` 对拍；`pure_logic` **242 → 243 passed / 0 failed**。

## 4. 步骤二：功能覆盖 + UI 表现力——减弱动态效果命令与命令面板选中行淡入

### 4.1 实现

- **命令覆盖**（`src/views/command_palette.rs` + `src/app.rs` + `src/app/navigation.rs`）：
  - `Command` 新增 `ToggleReduceMotion`（ALL 34 → **35**，设置与导航组，label「切换减弱动态效果」，
    keywords `reduce motion animation 减弱动态 动效 动画`，id `toggle_reduce_motion`）；
  - `execute_command` 分派到 `OrbitApp::toggle_reduce_motion`：按当前 `theme::reduced_motion()` 取反 →
    `theme::set_reduced_motion_override(Some(next))` → `cx.set_reduce_motion(...)` 同步 GPUI 减少动效标志 →
    写 `settings.reduce_motion` 并 `save_debounced` → Toast 提示「已开启/已关闭减弱动态效果」。
- **UI 表现力**（`src/views/command_palette.rs`）：
  - 选中行去掉瞬时 `bg(p.accent_soft())`，改为子层绝对定位底色 + 左侧 3px 强调条，由
    `Animation::new(motion::duration(120ms))` + `with_animation` 驱动透明度 0→1 淡入；key 含 `index` 与 `self.cursor`，
    高亮随键盘上下移动时重新播放入场；`motion::duration` 在减弱动效下返回 0（直接落位），不新增逐帧重排。
- **守卫与测试**：
  - `tests/pure_logic.rs` 命令数断言 34 → 35，新增「减弱动态」「reduce motion」检索命中 `ToggleReduceMotion`；
  - `perf-metrics/gpui-style-audit.mjs` 命令数守卫同步 35，新增 R79 两项守卫（快捷计数 O(1)、减弱动效命令 + 选中淡入），
    **148 → 150/150**。

### 4.2 验证

- `cargo fmt -- --check` 0；`cargo build --offline --lib` 成功；`cargo check --offline --bins --examples` 0；
- `pure_logic` **243 passed / 0 failed**（--test-threads=1）；`workflow` **4 passed / 0 failed**（--test-threads=1）；
- `node perf-metrics/gpui-style-audit.mjs` → `GPUI_STYLE_AUDIT_OK（150/150）`；
- `node perf-metrics/gpui-scorecard.mjs --gate` → `GPUI_SCORECARD_OK`，`--self-test` → `GPUI_SCORECARD_SELFTEST_OK`。

## 5. 环境边界（如实登记）

- 本轮本机构建需显式注入 MSVC / Windows SDK 环境变量（沙箱阻止 `reg.exe`，`vcvars64.bat` / `vswhere` 无法完成环境初始化）：
  `INCLUDE`（MSVC 14.44.35207 include + SDK 10.0.26100.0 ucrt/um/shared/winrt）、
  `LIB`（MSVC lib\x64 + SDK ucrt/um x64）、`RC_PATH`（SDK `bin\10.0.26100.0\x64\rc.exe`，winresource 在无法读注册表时
  使用该环境变量定位 rc.exe），并沿用项目内 `TEMP/TMP` 与 `RUST_MIN_STACK`。
- 本轮完成 `--lib` 构建、`--bins --examples` 检查、`pure_logic` 全量、`workflow` 全量、scorecard 示例（dev profile）
  与全部静态门禁；**未重跑** `ui_behavior`（`--features ui-test`）/ `clippy -D warnings` / release 构建 / 真窗冒烟与几何探针，
  未在 macOS / Linux 验收；命令面板选中淡入仅由编译、样式审计与纯逻辑命令检索锁定，未做逐帧动效录屏验证。
- `quickCounts` 两项新指标为 dev profile 实测（其余基线保持 release 读数），已在 `$r79Phase1` 注记。
- CMP 第五十轮（运行时 insights Top-7 增量缓存、触感反馈命令、命令面板选中过渡）见
  `apps/mobile-cmp/docs/PLAN-2027-01-01-round50.md`。

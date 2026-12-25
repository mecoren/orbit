# 65 GPUI R68 端到端交付：功能对齐 / UI 优化 / 性能优化（2026-12-25）

> 目标：按「功能对齐 → UI 优化 → 性能优化」三阶段推进 `apps/desktop-gpui`，每阶段独立分支、逐节点验证，完成后立即 `--no-ff` 合并 `main` 并推送，保持主分支始终可运行。
> 基准：功能以 `apps/desktop-tauri` 为唯一基准；UI 保持 GPUI 现有核心设计语言与几何基线；性能以 `perf-metrics/gpui-scorecard.mjs` / `gpui-gate.mjs` 与真机探针为证据。
> 依赖基线：`gpui =0.3.0`、`gpui-kit =1.1.0`（2026-12-25 查 crates.io 稀疏索引均为最新发布版本，无预发布/更新版本可用）。

## 0. 基线（2026-12-25）

- 远端 `main` 已同步（`fd3b38a4`），无其它本地/远端分支可合并，工作区干净。
- `cargo check --bins --examples --offline` 0；`pure_logic` **190 passed**。
- 静态门禁：`gpui-style-audit` 108/108、`gpui-parity` 138 共享 / 23·15 白名单、`ui-entry-parity`、`parity-report` 14/14、`gpui-scorecard --self-test`、`gpui-gate --gate` 14 项全绿。

## 阶段一 · 功能对齐（Tauri 唯一基准）

| 节点 | 实施内容 | 交付标准 | 验收条件 | 预估 |
| --- | --- | --- | --- | --- |
| F1 | 今日条提示与容量语义对齐 Tauri `today-strip.tsx`：新增纯函数 `logic::capacity_tooltip(load, budget)`（over「已超出每日容量，考虑顺延部分任务或延长预算」/ tight「接近每日容量上限」/ 其余「今日排程量按未完成任务的预计时长合计（未设时长不计）」）；`today_strip` 为「今日已达成」与容量提示接 `ui::tooltip::trigger`（今日已达成 →「今天完成的任务数（本地日界）」）；今日达成数字按 `done > 0` 取 `ok` 成功色；预算输入补 `aria_label("每日容量预算（分钟）")` | 三条 tooltip 与 Tauri 逐字同文；纯函数单测覆盖 unknown/ok/tight/over | `pure_logic` 新增用例；check/clippy/fmt 0；`gpui-style-audit` 绿 | 40min |
| F2 | Tauri↔GPUI 功能面深度复核：自动提取 Tauri 桌面待办用户可见中文文案与 GPUI 源码做差集，逐条归因（已覆盖/等价变体/文案差异/缺口）；复核设置 14 分区、详情 8 区块、日历五档、看板五档、批量条、回收站、同步/备份/更新 | 差集 88 条逐条归因表落本文件；发现缺口当场补齐；无未处置功能缺口 | `gpui-parity` / `ui-entry-parity` / `parity-report` 全绿；审计表落盘 | 40min |

## 阶段二 · UI 优化（核心设计语言内）

| 节点 | 实施内容 | 交付标准 | 验收条件 | 预估 |
| --- | --- | --- | --- | --- |
| U1 | 月历日格圆点/溢出计数自适应：新增纯函数 `logic::calendar_day_dots_plan(total)`（≤4 全点；5–99 2 点 + `+N`；100–999 1 点 + `+N`；≥1000 只显 `+N`），`calendar_day_dots` 按计划渲染且 `+N` 不收缩 | 修复高密度日（20k 夹具每日 2000 条）`+1996` 被日格裁成 `+19` 并与相邻日叠压的缺陷；溢出计数始终完整 | `pure_logic` 新增用例；check/clippy/fmt 0；`check-geometry` OK；`visual-baseline` 6/6 | 45min |
| U2 | 侧栏「未分组」行操作钮零占位：分诊按钮由行内常驻（20px + gap）改为绝对定位悬浮（hover 显现，点击 `stop_propagation` 保留），不再挤压标题 | 默认态完整显示「未分组」而非「未…」；悬停分诊可用、aria 不变 | 目检截图；`visual-baseline` 6/6；`ui_behavior` 回归 | 30min |
| U3 | 卡头完成计数与进度线对齐 Tauri `task-panel.tsx`：可见已完成行 = 0 时不再显示「已完成 0」噪声；完成进度线悬停提示「已完成 X / Y」 | 与 Tauri 语义一致；完成视图仍显示「共 N 条」；进度线提示可达且有 aria | check/clippy/fmt 0；截图目检；`visual-baseline` 6/6 | 30min |

## 阶段三 · 性能优化（本壳可控热路径）

| 节点 | 实施内容 | 交付标准 | 验收条件 | 预估 |
| --- | --- | --- | --- | --- |
| P1 | 搜索索引槽位化压缩：`TaskSearchIndex` posting 由 `Vec<i64>` 改 `Vec<u32>` 槽位，索引内部维护 `slot_for_index` / `index_for_slot` / 空闲槽；`build` / `insert_task` / `remove_task` / `replace_task` 及 `swap_remove` 搬移全量维护；`matching_indices` 直接经槽位映射快照下标并排序，结果与全量扫描同序；`approx_bytes` 同步口径；构建期复用 grams 临时缓冲 | 100k `searchIndexBytes` 18.49MB → ~10MB 级、`searchIndexBuildMs` 下降；`searchIndexSpeedup` 保持 ≥1000× 门禁 | `pure_logic` 语义 + 本地增删改/搬移对拍；`workflow` 对拍；`gpui-scorecard --check --gate`；源码守卫绿 | 70min |
| P2 | 性能复采与门禁回写：release `examples/scorecard` 1000/20k/100k；静态/到屏复验；`gpui-scorecard-baselines.json` 回写 measured | 全部性能门禁绿、读数落盘 | `gpui-scorecard --record` + `--gate`；`gpui-gate --gate` | 40min |

## 验证门禁（每阶段与终验）

```bash
cmd //c "build_gpui.bat check --bins --examples --offline"
cmd //c "build_gpui.bat clippy --lib --offline -- -D warnings"
cmd //c "build_gpui.bat test --offline --test pure_logic --test workflow"
node ../../perf-metrics/gpui-parity.mjs && node ../../perf-metrics/gpui-style-audit.mjs
node ../../perf-metrics/gpui-scorecard.mjs --self-test && node ../../perf-metrics/gpui-scorecard.mjs --gate
node scripts/parity-report.mjs
```

到屏（Windows 本机 GUI 会话）：`scripts/check-geometry.mjs`、`scripts/visual-baseline.ps1`、`scripts/e2e-smoke.ps1`。

## 提交与合并策略

- 阶段一分支 `gpui/r68-phase1-parity` → 校验后 `--no-ff` 合并 `main` → 推送。
- 阶段二分支 `gpui/r68-phase2-ui` → 校验后合并 `main` → 推送。
- 阶段三分支 `gpui/r68-phase3-perf` → 校验后合并 `main` → 推送。
- 收口文档、CHANGELOG、docs 索引与终验读数单独提交并推送。

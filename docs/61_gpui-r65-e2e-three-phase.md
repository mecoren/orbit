# 61 GPUI R65 端到端交付：功能对齐 / UI 优化 / 性能优化（2026-12-25）

> 目标：按「功能对齐 → UI 优化 → 性能优化」三阶段继续推进 `apps/desktop-gpui`，每阶段独立分支、逐节点验证、完成后立即提交合并 `main` 并推送。
> 基准：功能以 `apps/desktop-tauri`（Tauri 桌面参考壳）为唯一功能基准；UI 以当前 GPUI 核心设计语言为准（不改视觉基线几何）；性能以 `perf-metrics/gpui-scorecard.mjs` / `gpui-gate.mjs` 与无窗口/到屏实测为证据。
> 依赖基线：`gpui =0.3.0`、`gpui-kit =1.1.0`（2026-12-25 查 crates.io 索引均为最新发布版本，无更新版本可用）。

## 0. 基线（2026-12-25 本机）

- 远端 `main` 已合并 CMP 第三十九轮（`2bab3ce8`），工作区干净。
- `cargo check --bins --examples --offline` 退出码 0。
- `build_gpui.bat test --test pure_logic` → **178 passed**。
- `gpui-parity`：两侧共享 138 项；Tauri 独有 23（白名单 23）；GPUI 独有 14（白名单 14）。
- `gpui-style-audit` 100/100、`gpui-gate --gate` 14 项、`gpui-scorecard --gate`、`ui-entry-parity`、`cross-shell-geometry`、`parity-report` 14/14 全绿。

## 阶段一 · 功能对齐（Tauri 基准收口）

| 节点 | 实施内容 | 交付标准 | 验收条件 | 预估 |
| --- | --- | --- | --- | --- |
| F1 | 回收站保留期与彻底删除语义对齐 Tauri：`logic::trash_expires_label` 纯函数（永久→`删除于 YYYY-MM-DD`；有档位→`N 天后自动清除` / `即将自动清除`）；行尾接入；单条/批量/清空确认文案改为「5 秒内可撤销」，移除与延迟提交实现矛盾的「无法恢复」 | 纯函数 + 行尾 + 确认文案三处同口径；与 `arm_purge_undo` 延迟提交一致 | `pure_logic` 新增用例覆盖四档；check/clippy/fmt 0；`gpui-style-audit` 绿 | 40min |
| F2 | 统计页连续完成卡补齐 Tauri「今天已完成 ✅ / 今天还没完成任何任务」状态（`logic::streak_today_hint` 纯函数 + 单测；vitals 卡说明行接入） | 文案与 Tauri `stats-page.tsx` 一致；`done_today` 口径来自 core `StreakData` | `pure_logic` 新增用例；check/clippy/fmt 0；统计页布局无回归 | 30min |
| F3 | Tauri↔GPUI 功能面逐项复核（设置 13 类/14 分区、快捷键三组、详情八区块、日历五档、看板五档分组、批量动作、回收站、计划/回顾/分诊/筛选器/模板/标签/附件/ICS/CSV、同步/备份/更新）并回填本文件审计表 | 审计表逐项给出结论与证据；发现遗漏即在本阶段补齐 | `gpui-parity` / `ui-entry-parity` / `parity-report` 全绿；审计表落盘 | 30min |

## 阶段二 · UI 优化（核心设计语言内）

| 节点 | 实施内容 | 交付标准 | 验收条件 | 预估 |
| --- | --- | --- | --- | --- |
| U1 | 自定义可点击控件焦点环补齐：新建描述占位/预览、日期选择器日期格、详情提醒时间与持续提醒、重复规则选项、保存筛选器条件行等 15 处 `tab_index(0)` 控件补 `focus_visible`（强调色描边/浅底，统一原语口径） | 键盘 Tab 聚焦时焦点可见，与既有 `focus_visible` 控件观感一致 | check/clippy/fmt 0；`check-geometry` OK；`visual-baseline` 6/6；e2e 21/21 | 40min |
| U2 | 空态对齐 Tauri 文案与引导：Planned（暂无计划任务 + 分组提示）、看板空态、矩阵空态、规划今天无可排任务、时间轴当日/本周无可排时段、统计空态引导语 | 六个空态与 Tauri 的引导语义一致，不改变数据态布局 | check/clippy/fmt 0；`check-geometry` OK；`visual-baseline` 6/6 | 35min |
| U3 | 回收站行信息层次：删除时刻与保留期倒计时分列展示（删除日期 muted + 保留期徽标，即将清除/已过期用 danger 强调），与 Tauri `expiresLabel` 语义一致 | 行高 44 / 列宽几何不变；过期态视觉醒目 | check/clippy/fmt 0；`check-geometry` OK；目检截图 | 30min |

## 阶段三 · 性能优化（本地增量补丁 + 聚合单遍 + 缓存）

| 节点 | 实施内容 | 交付标准 | 验收条件 | 预估 |
| --- | --- | --- | --- | --- |
| P1 | 重复任务完成（单条 `toggle_task` + 批量 `complete_selected`）本地增量补丁：利用 `CompleteTaskResult.next_instance` + 新实例提醒/子任务投影（service 轻量查询），本地更新本行、转移提醒投影、插入下一期；登记 `gpui-scorecard` 源码守卫 | 写后不再整快照 `reload`；20k/100k 完成重复任务从整快照刷新降为本地补丁 | `workflow` 新增本地补丁↔全新快照逐字段对拍；源码守卫通过；check/clippy 0 | 60min |
| P2 | 复制任务 / 项目归档与编辑本地增量补丁：service 返回 `TodoTask`/`TodoProject`，本地插入/移动项目；源码守卫登记 `duplicate_task`、`archive_project` | 成功路径零 `reload`；失败路径仍真值 reload 回滚 | `workflow` 对拍；源码守卫通过；check/clippy 0 | 45min |
| P3 | 统计聚合单遍化 + 结果缓存：core `stats_api::aggregate` 对完成行一次性预计算（本地日/星期/年），消除 5 次重复 chrono 本地换算；GPUI `StatsPage` 以 `(snapshot_rev, year)` 缓存聚合结果，离页不再丢失、切年回退命中缓存 | 100k `statsAggregateMs` 显著下降（scorecard 复采对比）；切页/切年重复读取不重算 | orbit-core 单测全绿；scorecard `--gate` 通过；GPUI check/clippy 0 | 60min |
| P4 | 列表任务拖拽重排本地收敛：`drop_task_row` 成功后本地更新快照 position 并走 `after_local_snapshot_change`（保留 FLIP），不再整快照 `reload`；失败路径 reload | 拖拽落位零整快照 reload；FLIP 动画保持 | `workflow` 对拍/拖拽 position 单测；源码守卫登记；check/clippy 0 | 30min |

## 4. 验证门禁（每阶段与终验）

```bash
cd apps/desktop-gpui
cmd //c "build_gpui.bat check --bins --examples --offline"
cmd //c "build_gpui.bat clippy --lib --offline -- -D warnings"
cmd //c "build_gpui.bat test --offline --test pure_logic"
cmd //c "build_gpui.bat test --offline --test workflow"
node ../../perf-metrics/gpui-parity.mjs
node ../../perf-metrics/gpui-style-audit.mjs
node ../../perf-metrics/gpui-scorecard.mjs --gate
node scripts/parity-report.mjs
```

到屏：debug 构建 `scripts/e2e-smoke.ps1`、`scripts/check-geometry.mjs`、`scripts/visual-baseline.ps1`（视本机 GUI 会话可用性）。

## 5. 提交与合并策略

- 阶段一分支 `gpui/r65-phase1-parity` → 合并 `main`（`--no-ff`）→ 推送。
- 阶段二分支 `gpui/r65-phase2-ui` → 合并 `main` → 推送。
- 阶段三分支 `gpui/r65-phase3-perf` → 合并 `main` → 推送。
- 收口文档与终验读数单独提交并推送。

# 18p GPUI 最终交付（Argus 同版工具链 + 全链路复验）

> 触发：2026-12-08 用户要求「全面采用 gpui + GPUI Kit 实现；布局以本仓 Tauri 桌面版为准，
> 组件/样式/交互/动效/性能以本地 Argus 为唯一基准 1:1 复刻；先出完整分阶段计划，再按计划
> 施工，每个大步骤提交主分支；最终交付可直接运行、可直接投产」。
>
> 口径继承 18d/18j/18k/18l/18m/18n/18o，不重新解释：**信息架构与功能面取 Tauri；
> 共享组件几何、材质、动效、交互语义与性能架构取 Argus 源码逻辑值**。
> 本文件是本轮唯一状态源，§2 审计回填、§5 提交记录、§6 证据表随施工更新。

## 0. 完成判据（Oracle）

本轮完成 = 下列全部同时成立，且证据回填 §6：

| # | 判据 | 验证方式 |
| --- | --- | --- |
| O1 | 编译/静态检查全绿 | `build_gpui.bat check`、`clippy --lib -- -D warnings`、`fmt --check` 退出码 0 |
| O2 | 纯逻辑测试全绿且可复跑 | `test --test pure_logic` 两次，≥ 基线 65 |
| O3 | 几何基线不漂移 | `node scripts/check-geometry.mjs` 两次退出码 0 |
| O4 | release 可运行 | `build --release` 0；exe 启动出窗，主路径可操作 |
| O5 | 视觉无偏差 | 截图全集（基线 53）全过并逐张目检 |
| O6 | 功能面无缺口 | Tauri 功能面逐项对照 0 未决（§2） |
| O7 | 性能达标 | 20k/50k 实测：首帧、WS、稳态空闲、滚动 p95 有数字且不劣于 18o 基线档 |
| O8 | 文档收口 | 本文 §2/§5/§6 回填、CHANGELOG Unreleased、账本、main 已推送 |

## 1. 本轮基线（2026-12-08 04:00–04:20 实测）

| 检查 | 结果 |
| --- | --- |
| HEAD | `d376c72`（18o 终验证据、CHANGELOG 与账本收口） |
| `build_gpui.bat check` | 退出码 0（4.98s） |
| `pure_logic` | **65 passed / 0 failed**（1.56s） |
| `check-geometry.mjs` | `OK window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34` |
| release exe | 56,728,064 B（18o 产物，2026-12-08 00:06） |
| 已知版本差 | **orbit-gpui 锁 gpui-kit 0.11.0 / gpui-pre 0.3.14 / Rust 1.96；Argus 用 gpui-kit 0.12.0 / gpui-pre 0.3.15 / Rust 1.100** |

### 1.1 版本差实测（本轮关键发现）

把依赖切到 Argus 同版并给 `apps/desktop-gpui` 加目录级 `rust-toolchain.toml`（1.100）后：

- `cargo check`：**0 error**（仅 `autostart.rs` 一处 1.100 新 lint `chunks_exact_to_as_chunks`，
  改 `as_chunks` 后 clippy `-D warnings` 0）；
- `pure_logic`：65 passed；
- `cargo fmt --check`：0；
- 结论：**升级成本可忽略，收益是组件/动效/文本输入/可访问性与 Argus 完全同版**，
  原先登记为「GPUI 0.3.14 能力边界」的若干近似口径可随之收紧。

## 2. 差距表（三路审计回填）

### 2.1 版本与工具链（已实测）

| # | 缺口 | 证据 | 处置 |
| --- | --- | --- | --- |
| V1 | Kit 落后 Argus 一个大版本 | `desktop-gpui/Cargo.toml` = 0.11.0 / 0.3.14；Argus `src-gpui/Cargo.toml` = 0.12.0 / 0.3.15 | P1 升到 Argus 同版 |
| V2 | 工具链落后 Argus MSRV | 根 `rust-toolchain.toml` 1.96；Argus `Cargo.toml` rust-version 1.100 | P1 目录级覆盖 1.100（不动根 workspace） |

### 2.2 组件/交互/动效审计（回填中）

_(审计进行中，结论到达后按 P0/P1/P2 排序回填)_

### 2.3 Tauri 功能面对照（回填中）

_(审计进行中，结论到达后按 ✅/🟡/❌ 回填)_

### 2.4 已登记的有意差异（沿用 18o §2.3，不重复审）

标题栏 48px 结构、侧栏 184 可拖、任务卡头快捷添加、内嵌详情栏 348、底部状态栏 31px、
Toast 右下、设置 13 分区、主密码内联、颜色取色器形态、回顾/恢复用弹层、无 DEV 设置入口。

## 3. 阶段计划（T0 = 2026-12-08 04:30）

### P0 计划与基线冻结（T0 → T0+20min）

- 交付：本文件入库；§1 基线实测；`rust-toolchain.toml` 与依赖升级试验结论记录。
- 验证：`check` 0；`pure_logic` 65；`git status` 仅本文件（升级改动留到 P1）。
- commit：`docs(gpui): 18p 最终交付计划与基线冻结`

### P1 工具链与 GPUI Kit 对齐 Argus（T0+20min → T0+50min）

- 交付：`gpui-kit = 0.12.0`、`gpui-pre = 0.3.15`（三平台 target 同步）、
  `apps/desktop-gpui/rust-toolchain.toml`（1.100）；`autostart.rs` 适配 1.100 lint；
  Cargo.toml 注释同步新版本口径。
- 验证：`check`/`clippy -D warnings`/`fmt --check` 0；`pure_logic` 65；`Cargo.lock` 仅版本面变化。
- commit：`build(gpui): 对齐 Argus 工具链——gpui-kit 0.12.0 + Rust 1.100`

### P2 组件/交互/动效缺口修复（T0+50min → T0+2h30min）

- 交付：§2.2 审计列出的真缺口逐项修复（按 P0→P2 排序，能不引依赖就不引）。
- 验证：每项修完跑 `check`；交互类补/改 `pure_logic` 或截图场景；不达标项回退并登记边界。
- commit：按功能分组提交（`fix(gpui)/feat(gpui): …`）。

### P3 Tauri 功能面缺口补齐（T0+2h30min → T0+4h）

- 交付：§2.3 中 🟡/❌ 且属用户主路径的项目补齐；非主路径的诚实边界登记。
- 验证：`check` + 对应设置/视图截图；菜单入口逐项可点。
- commit：按功能分组提交。

### P4 视觉复验（T0+4h → T0+5h）

- 交付：53 场景截图重采（`docs/screenshots/gpui/2026-12-08-18p-final/`，gitignore），
  逐张目检；几何门禁 ×2。
- 验证：`ok=53 failed=0`；`check-geometry.mjs` 0；目检结论入 §6。
- commit：`test(gpui): 18p 视觉复验——53 场景截图与对照结论`

### P5 性能复测（T0+5h → T0+6h）

- 交付：20k/50k 各 3 样本（首帧/WS/稳态空闲/滚动 p50/p95），与 18o 基线对比；
  0.12 升级若带来帧耗时/内存回退，定位并修复。
- 验证：`perf-probe.ps1` 数字进 §6；不劣于 18o 基线档。
- commit：`perf(gpui): 18p 性能复测——20k/50k 与 0.12 升级对照`

### P6 终验与交付（T0+6h → T0+7h）

- 交付：O1–O7 证据表填满；CHANGELOG Unreleased；`.goal-loop-ledger.md` 记账；推送 main。
- 验证：`check`/`clippy`/`fmt` 0；`pure_logic` ×2；geometry ×2；release 重建；
  `git log origin/main..HEAD` 为空。
- commit：`docs(gpui): 18p 终验证据、CHANGELOG 与账本收口` + `git push`

## 4. 风险与对策

| 风险 | 对策 |
| --- | --- |
| 0.12 组件皮肤/输入行为变化导致视觉回退 | P4 截图逐张对照 18o 基线；变化项判断是「更贴 Argus」还是回退，回退则显式覆写 |
| 1.100 新 lint/format 差异 | 只修本 workspace；根 workspace 仍锁 1.96，CI 不受影响 |
| 目录级 toolchain 覆盖被并发会话误改 | `rust-toolchain.toml` 单行口径写入 18p §1，收尾核对 |
| 并发会话 WIP 冲突 | 逐文件 add + `git diff --cached --name-only` 核对；不回滚非本批改动 |
| 性能采样受并行构建干扰 | 安静窗口采 3 样本；高负载样本单独记 WARN |
| 审计缺口过多导致本轮爆炸 | 按用户主路径优先，P2 打磨项可登记后置，但必须在 §2 有结论 |

## 5. 实施记录（提交）

| 阶段 | 提交 | 内容 |
| --- | --- | --- |
| P0 | _(待填)_ | 本文件入库 |
| P1 | _(待填)_ | 工具链与 Kit 升级 |

## 6. 验收证据（施工后回填）

# 18s GPUI 收官对齐（审计驱动 / 可投产交付）

> 触发：2026-12-08 用户再次要求「全面采用 GPUI + GPUI Kit；布局以本仓 Tauri 桌面版为准，
> 组件/样式/交互/动效/运行时性能以本地 Argus 为唯一基准 1:1 复刻；先出完整分阶段计划，
> 再按计划施工，每个大步骤提交主分支；最终交付可直接运行、可直接投产」。
>
> 口径继承 18d–18r，不重新解释：**信息架构与功能面取 Tauri；共享组件几何、材质、动效、
> 交互语义与性能架构取 Argus 源码逻辑值**。18o §2.3 的裁决（标题栏 48 / 侧栏 184 可拖 /
> 内嵌详情 348 / 状态栏 31 / 行高 30 / Toast 右下等）与 18q §6.4 的登记边界（X4 SectionRail /
> X5 图表系统 / 库内滚动条容器）继续有效。
>
> 本文件是本轮唯一状态源：§2 差距、§5 提交记录、§6 证据随施工更新。

## 0. 完成判据（Oracle）

| # | 判据 | 验证方式 |
| --- | --- | --- |
| O1 | 编译/静态检查全绿 | `build_gpui.bat check`、`clippy --lib -- -D warnings`、`fmt --check` 退出码 0 |
| O2 | 纯逻辑测试全绿且可复跑 | `test --test pure_logic` 两次，≥ 基线 71 且含本轮新增用例 |
| O3 | 几何基线不漂移 | `node scripts/check-geometry.mjs` 两次退出码 0 |
| O4 | release 可运行 | `build --release` 0；exe 启动出窗，主路径可操作 |
| O5 | 视觉无偏差 | 截图全集（60 基线 + 本轮新增景）全过并逐张目检 |
| O6 | 审计缺口关闭 | §2 所有 P0/P1 有代码 + 纯函数用例 + 截图或手工证据，无 TODO/占位 |
| O7 | 性能不劣于 18r | 20k 列表首帧 ≤350ms / WS ≤110MB / 空闲 ≤0.2s/5s / 滚动 p95 ≤2ms；50k 首帧 ≤400ms / WS ≤120MB / p95 ≤2ms（各 3 样本） |
| O8 | 文档收口 | 本文 §2/§5/§6、CHANGELOG Unreleased、README 索引、账本；main 已推送 |

## 1. 本轮基线（2026-12-08，HEAD `cecdc76`，工作区干净）

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 退出码 0（4.32s） |
| `pure_logic` | **71 passed / 0 failed**（1.41s，本轮开工实测，与 18r 终验同数） |
| `check-geometry.mjs` | `OK window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34` |
| 工具链 | gpui-kit 0.12.0 / gpui-pre 0.3.15（vendor 路径，与 Argus 逐字节同源） |
| 18r 性能 | 20k 首帧中位 251ms / WS 88.2–88.5MB / 滚动 p95 0.600–0.676ms；50k 223ms / 112.3–112.8MB / 0.735–0.830ms |
| origin/main | HEAD `cecdc76`，`git log origin/main..HEAD` 为空 |

## 2. 差距与处置（唯一状态源）

> 三路只读审计（Tauri 功能面 / Argus 共享原语 / 性能架构）返回后填写。

| # | 缺口 | 证据 | 处置 | 状态 |
| --- | --- | --- | --- | --- |

## 3. 阶段计划（T0 = 本文件入库时刻）

| 阶段 | 时间节点 | 交付 | 验证 | commit |
| --- | --- | --- | --- | --- |
| S0 计划与基线冻结 | T0 → T0+30min | 本文件入库；§1 基线实测回填 | `check` 0；`pure_logic` 基线；geometry ×1 | `docs(gpui): 18s 收官对齐计划与基线冻结` |
| S1 审计批 1 | T0+30min → T0+上不封顶 | §2 的 P0 项（功能/视觉硬缺口） | check/clippy/fmt 0；定向用例；截图证据 | 按项拆分 commit |
| S2 审计批 2 | 接上 | §2 的 P1 项 | 同上 | 按项拆分 commit |
| S3 审计批 3（性能） | 接上 | §2 的性能项 | 同上 + perf-probe 复测 | 按项拆分 commit |
| S4 终验与交付 | 接上 | release 重建；截图全集；20k/50k 各 3 样本；文档/账本 | O1–O8 全证据；`git log origin/main..HEAD` 为空 | `docs(gpui): 18s 终验证据与收口` + `git push origin main` |

## 4. 关键实现设计

> 按审计结果逐项补充。

## 5. 实施记录（提交）

| 阶段 | 提交 | 内容 |
| --- | --- | --- |
| S0 | （待） | 本文件入库 + §1 基线 |

## 6. 验收证据

> 施工完成后回填。

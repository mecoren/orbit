# 18x GPUI 终局审计与投产收口

> 触发：2026-12-10 用户再次要求「全面采用 GPUI + GPUI Kit；以本仓 Tauri 桌面版的 UI 布局为准
> 复刻；以本地 Argus 为唯一参考基准做 1:1 完全复刻（样式/交互细节/动效/运行时性能/响应速度/
> 资源占用）；先出完整分阶段计划，按计划施工，每个大步骤提交主分支；最终交付可直接运行、
> 可直接投产」。
>
> 与前序关系：18d–18w 已把信息架构、功能面、共享原语、性能数据链与生产化（CI/安装包/
> 更新链）逐批收口；18w 关闭了 18t §2.2 最后两项 P2。本文件是**新一轮三路只读审计**
> （Tauri 功能面 / Argus 原语 / 性能架构）发现项的**唯一状态源**：§2 差距、§5 提交记录、
> §6 证据随施工更新。
>
> 口径不变：**信息架构与功能面取 Tauri；共享组件几何、材质、动效、交互语义与性能架构取
> Argus 源码逻辑值**；18o §2.3 的壳层裁决与 18q §6.4 / 18v §6 的登记边界继续有效。

## 0. 完成判据（Oracle）

| # | 判据 | 验证方式 |
| --- | --- | --- |
| X-O1 | 编译/静态检查全绿 | `build_gpui.bat check`、`clippy --lib -- -D warnings`、`fmt --check` 退出码 0 |
| X-O2 | 纯逻辑测试只增不减 | `build_gpui.bat test --test pure_logic` 两次，≥ 本轮基线 82 |
| X-O3 | 几何基线不漂移 | `node scripts/check-geometry.mjs` 两次退出码 0，八项数值与 18t/18u/18w 一致 |
| X-O4 | release 可运行 | `build_gpui.bat build --release` 0；exe 出窗、主路径可操作 |
| X-O5 | 视觉无回归 | `scripts/capture-screens.ps1` 63 场景全过，逐张目检本批差异点 |
| X-O6 | 审计项清零 | 三路审计回传项逐条 ✅ 或经源码/实测证明「不适用」；P0/P1 不得挂账 |
| X-O7 | 性能不倒退 | 20k 首帧中位 ≤350ms、WS ≤110MB、p95 ≤2ms；50k 首帧 ≤400ms、p95 ≤2ms，WS 与 18w 终版同数据集 A/B 不劣化 |
| X-O8 | 交付链可复建 | NSIS 安装包构建成功；安装 smoke 若受宿主限制须有同口径复验记录 |
| X-O9 | 文档/Git 收口 | 18t §2.2 状态回填、18u/18w 尾注、README/CHANGELOG/AGENTS/账本与 main 一致，`git log origin/main..HEAD` 为空 |

## 1. 本轮基线（2026-12-10 17:05，HEAD `fdaf310`，工作区干净）

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 退出码 0（16.72s） |
| `pure_logic` | **82 passed / 0 failed**（1.23s） |
| `check-geometry.mjs` | 退出码 0：`OK window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34` |
| release | `target/release/orbit-gpui.exe` 为 18u 末版产物（59,639,296 B，13:02）；本轮 X5 从 HEAD 重建并回填 |
| 工具链 | gpui-kit 0.12.0 / vendor `gpui-pre 0.3.15` / Rust 1.100 |
| 18w 性能（同数据集） | 20k 中位 302ms / 104.6MB / p95 0.44ms；50k 中位 302ms / 123.7MB / p95 0.43ms |
| 性能种子 | `target/tmp/perf-20k`（40MB）/ `target/tmp/perf-50k`（98MB）在位 |

## 2. 差距与处置（唯一状态源）

> 来源：本轮三路只读审计（Tauri 功能面 / Argus 原语 / 性能架构）+ 文档漂移自查。
> 状态：⬜ 待施工 ｜ 🟡 施工中 ｜ ✅ 已关闭 ｜ ⛔ 不适用（须给源码依据）。
> 审计回传后本表定档；已关闭/已登记项不重复上报。

### 2.1 Tauri 功能面

| # | 缺口 | 处置 | 状态 |
| --- | --- | --- | --- |

### 2.2 Argus 共享原语

| # | 偏差 | 处置 | 状态 |
| --- | --- | --- | --- |

### 2.3 性能架构

| # | 短板 | 处置 | 状态 |
| --- | --- | --- | --- |

### 2.4 文档漂移（自查）

| # | 漂移 | 处置 | 状态 |
| --- | --- | --- | --- |
| D1 | `18t §2.2` 的 P-P2-12…30 仍标 🟡，但 18u §2.3 已全部关闭（18u 记录「状态回填」未落到 18t） | 按 18u/18w 提交号回填 18t §2.2 状态列 | ⬜ |
| D2 | `AGENTS.md` GPUI 段「当前状态源」仍指 18u/18v，未含 18w | 收口时更新为 18w/18x 指针 | ⬜ |

## 3. 阶段计划（T0 = 本文件入库 2026-12-10 17:05）

| 阶段 | 时间窗 | 交付 | 验证 | 提交 |
| --- | --- | --- | --- | --- |
| X0 计划与基线 | T0–T0+0.5h | 本文件入库；账本建立；release 依赖后台预热 | `check` 0；`pure_logic` 82；`geometry` OK；git 同步 | `docs(gpui): 18x 终局审计计划与基线` |
| X1 审计定档 | T0+0.5h–T0+1.5h | 三路审计回传落 §2（file:line + 档位）；逐项抽查去重 | 每条可施工/可证伪；与 18j–18w 关闭表去重 | 并入首批施工提交 |
| X2 功能批 | T0+1.5h–T0+4h | §2.1 的 P0/P1 功能差距 | 每项定向证据（用例/截图/实机操作） | 按功能独立 commit |
| X3 原语批 | T0+4h–T0+6h | §2.2 的几何/材质/动效偏差 | check/clippy/fmt 0；截图目检 | 按类 1–2 commit |
| X4 性能批 | T0+6h–T0+8h | §2.3 热路径去克隆/去全量 reload/有界化 | check/clippy/fmt 0；pure_logic 只增 | 1–2 commit |
| X5 终验 | T0+8h–T0+11h | release 重建、geometry ×2、63 截图、20k/50k 采样、安装包 | X-O1–X-O8 全证据 | `docs(gpui): 18x 终验证据` |
| X6 收口推送 | T0+11h–T0+11.5h | 18t/18u 回填、README/CHANGELOG/AGENTS/账本；推送 main | `git status` clean；`git log origin/main..HEAD` 为空 | `docs(gpui): 18x 终局审计收口` |

> 时间窗按单会话顺序施工估算；release 全量重建在 X0 起后台预热，X5 只吃增量。

## 4. 实施约束

- 只改 `apps/desktop-gpui` 与状态文档；不动 Tauri 壳、core 契约与同步白名单。
- 功能面以 Tauri 桌面版布局/入口为准；共享原语几何、材质、动效与性能架构以 Argus 源码
  逻辑值为准，不做「顺手优化」式的样式发明。
- 每批提交前跑 `check` + `fmt --check` + `clippy --lib -- -D warnings`；提交后核对
  `git log` 归属，防并发会话串提交。
- 截图/性能证据只落 `docs/screenshots/`（gitignore）与 §6 文字，不入库数据文件。

## 5. 实施记录（提交）

| 阶段 | 提交 | 内容 |
| --- | --- | --- |
| X0 | 本提交 | 计划、基线、Oracle 与阶段表 |

## 6. 验收证据

（X5 终验后回填）

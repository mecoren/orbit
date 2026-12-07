# 18m GPUI 生产就绪收口计划（M1–M4）

> 触发：2026-12-07 用户再次要求「全面采用 GPUI + GPUI Kit，1:1 复刻 Argus（组件/样式/交互/动效/性能），
> 布局以本仓 Tauri 版为准，按阶段计划施工、每个大步骤提交并进主分支，交付可直接投产版本」。
>
> 口径沿用 18d/18h/18i/18j/18k/18l，不重新解释：**信息架构与功能面取 Tauri；共享组件几何、材质、
> 动效与性能口径取 Argus 源码逻辑值**。18l 已关闭 R1–R15；本轮只做「18l 之后仍能被用户看见、
> 摸到、测到」的剩余差距，不重复施工已验收项。唯一状态源：本文件。

## 1. 基线（2026-12-07 12:00 本地实测，非台账转述）

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 退出码 0 |
| `build_gpui.bat test --test pure_logic` | **60 passed / 0 failed**（1.66s） |
| `build_gpui.bat clippy --lib -- -D warnings` | 退出码 0 |
| `build_gpui.bat fmt --check` | 退出码 0 |
| `node scripts/check-geometry.mjs` | `OK window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34` |
| git | `main == origin/main == 4d0f696`（18l 长尾两提交已推送） |
| release exe | `target/release/orbit-gpui.exe` 54,470,144 B（2026-12-07 11:24） |
| 20k 性能（本机实测 2 样本） | 启动 536/671ms、首帧 577/722ms、WS 117.3/112.4MB、私有过 107.1/102.7MB、滚动 render p50 0.40/0.44ms、p95 0.87/0.78ms、max 32.0/6.5ms |
| 稳态空闲 CPU（窗口后 12s 起测 10s） | **0.188s/10s**（≈0.094s/5s，与 18l 0.047–0.125s/5s 同档）；现有探针 6s 即测到 0.67–0.80s/5s，是启动尾活未排空 |
| 截图 | `docs/screenshots/gpui/2026-12-07-18l-r4r15/` 48 + 4 张 |

> 性能口径修正（本轮内置）：`perf-probe.ps1` 的 idle 窗口紧贴首帧（SettleMs 6s），量到的是启动尾活；
> 本轮把稳态空闲改为「首帧后 12s 起测 5s」，并在证据表同时保留 6s 口径旧值，避免与 18l 台账断链。

## 2. 差距表（审计回填）

### 2.1 Argus 共享组件/动效（源码对照）

| # | 缺口 | Argus 证据 | orbit 现状 | 严重度 | 状态 |
| --- | --- | --- | --- | --- | --- |
| A1 | **图标悬停动效缺失**：Argus 控件图标在指针进入时播一次短动效（齿轮转 60°、刷新转 360°、箭头轻推、眼睛眨、换图标时弹入），减少动效时不动 | `frontend/icon_motion.rs:1-300`（`Motion::of` 映射 / `IconMotions` 注册表 / `moving_icon` / `icon_probe`） | 全部图标静态；`ui/widgets.rs` 只有静态 `icon()`/`glyph()` | P1 | ⬜ |
| A2 | **通用 FLIP 原语缺失**：Argus 有 `Flips`（按键记录上次布局位置 + 起点，支持中断续播、220ms `ease_out` 归位），表格/列表/看板共用 | `frontend/flip.rs:1-220` | R4 用一次性 `HashMap<id, y>` 近似，二次拖拽/连续重排无续播语义 | P1 | ⬜ |
| A3 | （待审计） | | | | |

### 2.2 Tauri 功能面

| # | 缺口 | Tauri 证据 | GPUI 现状 | 严重度 | 状态 |
| --- | --- | --- | --- | --- | --- |
| F1 | （待审计） | | | | |

### 2.3 性能架构

| # | 缺口 | Argus 证据 | orbit 现状 | 预估收益 | 状态 |
| --- | --- | --- | --- | --- | --- |
| P1 | 稳态空闲口径失真（探针问题） | — | 6s 即测，混入启动尾活 | 口径修正 | ⬜ |
| P2 | 首帧 577–722ms（本机环境） | Argus 启动路径 | 需分段计时定位（建库/快照/首次渲染） | 目标 ≤350ms（空闲环境） | ⬜ |
| P3 | （待审计） | | | | |

## 3. 阶段计划（每阶段一个 commit，T0 = 2026-12-07 12:00）

| 阶段 | 任务 | 交付标准 | 时间节点 |
| --- | --- | --- | --- |
| **M0 计划** | 本文件入库；`.goal-loop-ledger.md` 开轮；基线冻结 | 文档 + 账本提交，工作区干净 | T0 + 0.5h（12:30） |
| **M1 Argus 动效原语** | ① 移植 `Motion` 映射 + `IconMotions` 注册表 + `auto_icon`（悬停播一次、换图标弹入、减少动效闸门），接入 `icon_button` 与标题栏/工具栏/行内动作；② 移植 `flip::Flips` 并替换列表/项目行的一次性 FLIP 近似（支持中断续播）；③ 新增纯函数单测（pose 关键帧、Motion::of 映射、Flips 偏移收敛） | check + clippy + fmt 0；`pure_logic` ≥66 passed；鼠标悬停图标可见动效、连续拖拽两次不跳 | T0 + 3h（15:00） |
| **M2 性能与启动** | ① `perf-probe.ps1` 增稳态空闲口径（首帧后 12s 起测）并记录双口径；② 启动分段计时（single-instance / 建库/解锁判定 / 快照查询 / 首帧），定位可省步骤并优化；③ 复测 20k WS/首帧/滚动 | 首帧目标 ≤350ms（空闲环境；有负载时记录对照）；WS ≤110MB；稳态空闲 ≤0.2s/5s；滚动 p95 ≤2ms | T0 + 6h（18:00） |
| **M3 Tauri 功能长尾** | §2.2 审计项逐条关闭（含键盘/拖拽/菜单/空态/错误态） | 每条有截图或手工证据；无死入口 | T0 + 9h（21:00） |
| **M4 终验** | release 重建；`pure_logic` ×2；clippy/fmt；geometry ×2；48 + 新增场景截图；20k 性能 ×3；文档/CHANGELOG/账本回填；推送 main | O1–O7 全证据；main == origin/main | T0 + 12h（24:00） |

## 4. 实现约束

- 一律 `build_gpui.bat`（VS 环境、Strawberry perl、仓库内 `CARGO_TARGET_DIR`）；不直接 `cargo test`。
- 写库一律走 `service.rs` → `orbit-core`；GPUI 壳不写业务规则。
- 动效一律走 `ui/motion` 与 `AppMotion` 档位；`reduced_motion()` 下所有新动效直接落位（`Motion` 不启动、`Flips` 不插值）。
- 图标动效注册表必须**有界**：Argus 以 512 项上限整体清空（控件名随通知/对话框无限增长）；照搬并在注释标注 `// bounded: ...`。
- 新动效不得引入常驻逐帧渲染：`moving_icon` 只在一次播放期内挂 `with_animation`，播完回到静态元素。
- 每个阶段先 `check`，再 `pure_logic`，最后 `clippy` + `fmt`；提交前逐文件 `git add`，核对 `git diff --cached --name-only`。
- 视觉/交互改动必须用 `capture-screens.ps1` 起真窗口目检；几何默认档不得漂移（`check-geometry.mjs`）。

## 5. 完成判据（Oracle）

- **O1** `build_gpui.bat check` 退出码 0。
- **O2** `build_gpui.bat test --test pure_logic` ≥ 66 passed / 0 failed，连跑两遍。
- **O3** `build_gpui.bat clippy --lib -- -D warnings`、`fmt --check` 退出码 0。
- **O4** `node scripts/check-geometry.mjs` 退出码 0 ×2。
- **O5** `cargo build --release` 成功；48 + 新增场景截图批采全过（0 失败）。
- **O6** 20k 性能：稳态空闲 ≤0.2s/5s、WS ≤110MB、滚动 render p95 ≤2ms、首帧有对照记录（目标 ≤350ms）。
- **O7** `rg "TODO|unimplemented!|todo!"` 无未实现分支（命名误命中除外）；文档/CHANGELOG/账本回填；`main == origin/main`。

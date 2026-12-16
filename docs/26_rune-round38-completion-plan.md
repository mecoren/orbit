# 26 Rune 桌面壳第 38 轮：端到端收口计划（2026-12-16）

> 触发：用户要求执行完整端到端 Rune 开发任务——代码限定 `apps/desktop-rune`、技术栈保持
> Rune + Rune Kit（追最新版本）、UI/交互 1:1 复刻本地 Argus 并对齐 GPUI/Tauri、功能与发版
> 流程对齐 Tauri、先出分阶段原子计划、每个大步骤独立提交并 `--no-ff` 合并 `main`，最终
> 交付可运行可发布版本。
>
> 口径继承 `docs/19`（Rune 单壳唯一状态源）、`docs/22`（三壳 1–10 评分与计划表）、`docs/20`
> （上游维护策略）：信息架构与功能面取 Tauri；共享组件几何/材质/动效取 Argus（经 GPUI 壳
> 1:1 基准）；Rune 直连 `orbit-core`。已登记的宿主边界（签名升级实跑、非 Windows 真机、
> 读屏/175% 矩阵、>100k keyset 分页、GPU present 到屏延迟）不伪造完成，本轮只收口本机可
> 验证的真实缺口。

## 0. 完成判据（Oracle）

| # | 判据 | 验证方式 |
| --- | --- | --- |
| R38-O1 | 编译/静态检查全绿 | `cargo check --all-targets`、`cargo clippy --all-targets -- -D warnings`、`cargo fmt --all -- --check` 退出码 0 |
| R38-O2 | 无测试退化且只增不减 | `cargo test --lib --offline -- --test-threads=1` ≥ 155 passed，连续两遍 |
| R38-O3 | 写路径局部收敛 | 重复任务完成（单条/详情/看板/批量/完成态新建/撤销）不再整量 `load_snapshot`；子任务转独立任务、设置实体域编辑器、项目删除撤销局部 patch；均补与整量快照的等价性单测 |
| R38-O4 | 原语/交互缺口收口 | 至少关闭一项已登记 Argus 1:1 长尾（设置条件块折叠动效或图标动效覆盖），有纯逻辑/无头/截图证据 |
| R38-O5 | 依赖追新有证据 | 尝试追到当日上游最新可达 rev；可编译则全测通过并同步 `Cargo.toml`/`Cargo.lock`，不可达/不可编译则保留证据与登记，不改坏 pin |
| R38-O6 | 门禁与文档链 | `rune-parity` / `audit-unbounded --gate` / `ui-entry-parity` / `cross-shell-geometry` / `runtime` 门禁通过；`docs/19` 新节、`docs/22` 计划表状态、`docs/README` 索引、`CHANGELOG` 一致 |
| R38-O7 | 工程收口 | 每个大步骤独立 commit 后 `--no-ff` 合并 `main`；`main` 可编译可运行；工作区仅保留并发会话 WIP |

## 1. 基线（2026-12-16，HEAD `27313fc4`）

| 项 | 结果 |
| --- | --- |
| `cargo test --lib --offline -- --test-threads=1`（TEMP 指向仓库内） | 155 passed / 0 failed（43.29s） |
| `node perf-metrics/rune-parity.mjs` | `RUNE_PARITY_OK` |
| `node perf-metrics/cross-shell-geometry.mjs` | `CROSS_SHELL_GEOMETRY_OK（10 项 × GPUI/Rune）` |
| `node perf-metrics/ui-entry-parity.mjs` | `UI_ENTRY_PARITY_OK（13 分区 / 5 路由 / 20 共享键）` |
| `node perf-metrics/audit-unbounded.mjs --gate` | 命中 0 / 拦停 0 |
| `node scripts/bump-version.mjs --check` | `VERSION_SYNC_OK: 0.1.4` |
| 当前依赖 pin | Rune / Rune Kit `ae4d6ab25fc0e73576005435a2f52af0942fe314`（2026-12-15 dev tip）；上游 HEAD `b7b1a11b…`（2026-12-16） |

## 2. 差距审计（本机可闭环项）

| # | 档 | 缺口 | 证据 | 处置 |
| --- | --- | --- | --- | --- |
| R38-1 | P1 | 重复任务完成仍整量 `load_snapshot`：列表勾选、详情状态循环、看板跨列完成、批量完成/撤销、完成态新建重复任务、字段撤销会派生下一期新任务行。 | `state.rs` `toggle_complete`/`cycle_status`/`batch_complete`/`submit_create`/`move_board_task`/`undo_field` 的 `spawn_write` / `CompletedNext` / `BatchCompleted`。 | 新增重复完成局部收敛消息：写成功后同时装载完成行与新实例详情包（含标签/子任务/提醒投影），状态层 upsert 新行 + patch 完成行，并回填撤销槽；新增等价性单测（单条+批量+提醒/子任务克隆）。 |
| R38-2 | P1 | 子任务转独立任务仍 `spawn_detail_write_full` 整量快照。 | `state.rs::promote_subtask`、`service.rs::promote_subtask` 丢弃 core 返回的新任务。 | `service::promote_subtask` 返回新任务 id；写后装载父任务详情 + 新任务详情，状态层 patch 父任务并 upsert 新行；补等价性单测（含嵌套子孙随迁）。 |
| R38-3 | P1 | 标签/保存筛选器/模板编辑器写后 `spawn_editor_write` 整量快照（16 查询）；项目删除撤销 `undo_project_delete` 走整量 `reload()`。 | `state.rs::spawn_editor_write`、`undo_project_delete`。 | 新增设置实体域局部装载（标签/筛选器+预解析条件/模板）；编辑器写后只 patch 该域；项目删除撤销改走项目域局部 patch。补等价性单测。 |
| R38-4 | P1 | 依赖 pin 落后当日上游 HEAD；「最新版本 Rune/Rune Kit」未覆盖 2026-12-16 提交。 | `Cargo.toml` 七处 rev `ae4d6ab`；上游 `git ls-remote` HEAD `b7b1a11b`。 | 下载/校验上游源码并尝试编译适配；全绿则同步七处 rev + `Cargo.lock` 32 条 git 源；抓取或 API 不兼容则登记证据、保留已验证 pin。 |
| R38-5 | P2 | 设置条件块切换为瞬时条件渲染（Argus `folding` 300/200ms + 24ms 阶梯 + 8px 滑入），无高度/透明度过渡。 | `docs/19 §32.3`；`views/settings.rs` 条件 `if` 分支。 | 在 Rune 侧实现可复用的 fold 动效状态与渲染（`on_layout` 量高 + `anim_t`/`poll` 驱动，300/200ms 缓动、8px 滑入与淡入），接设置页条件块；补纯逻辑/无头状态用例，截图目检，无法完全等价的高度优先路径如实登记。 |

## 3. 原子节点与时间预估

| 节点 | 交付物 | 验收条件 | 预估 |
| --- | --- | --- | --- |
| N0 计划与基线 | 本文件、`docs/README` 索引；基线复跑 | 文档齐备，基线命令退出码 0，独立 commit 后合并 | 0.5h |
| N1 依赖追新（R38-4） | 上游最新可达 rev 源码校验；`Cargo.toml` 七处 rev + `Cargo.lock` 同步；API 适配（若有） | `cargo check/clippy/fmt` 0；`cargo test --lib` ×2 全绿；`rune-parity` 绿；否则附抓取/编译阻断证据并保留原 pin | 2–4h |
| N2 R35 重复完成局部 patch（R38-1） | `service.rs` 完成装载与新消息、`state.rs` 收敛/撤销回填、等价性单测 | 单条/批量/详情/看板/完成态新建/撤销全部走局部 patch；等价性用例 passed；fmt/clippy/test ×2/rune-parity 0 | 2h |
| N3 R36 子任务转出与实体域局部 patch（R38-2/3） | `promote_subtask` 局部收敛；编辑器元数据域 patch；项目删除撤销 patch；等价性单测 | 三类写后 `load_snapshot` 调用清零（除已登记）；用例 passed；fmt/clippy/test ×2/rune-parity 0 | 2h |
| N4 R37 设置条件块折叠动效（R38-5） | `ui` 折叠原语/状态、设置页条件块接线、纯逻辑/无头用例 | 动效参数与 Argus 一致（300/200ms + 8px 滑入 + 淡入）；无头断言 passed；fmt/clippy/test ×2 | 1.5h |
| N5 终验与文档链（R38-O6/O7） | 全门禁复跑、`docs/19` 新节、`docs/22` 更新、`CHANGELOG`、账本；release/安装包复验（本机可跑则跑） | 全门禁 exit 0；独立 commit + 合并 `main`；`git status` 仅并发 WIP | 1.5h |

> 时间窗是执行预算，不是交付承诺；每节点以「验证通过 + 独立 commit + 合并 main」为推进
> 条件，未通过不进入下一节点。涉及并发会话（NSH）WIP 的文件不纳入本批提交。

## 4. 执行结果（2026-12-16）

| 节点 | 状态 | 提交 / 证据 |
| --- | --- | --- |
| N0 计划与基线 | ✅ 完成 | commit `441f7db5` 合并 `05fd9672`；`docs/26` + `docs/README` 索引；基线 155 passed |
| N1 依赖追新 | 🟡 阻断并如实登记 | 上游 HEAD `b7b1a11b` 源包抓取失败（直连 codeload 900s 仅 39.6MB/106MB；gh-proxy 47MB 截断）；保留已验证 `ae4d6ab` pin，流程见 `docs/19 §49.1` |
| N2 R35 重复完成局部 patch | ✅ 完成 | commit `7a3ddcfa` 合并 `60100ba1`；`cargo test --lib` 156 passed ×2；等价性用例覆盖单条/批量/撤销 |
| N3 R36 子任务转出/实体域/项目撤销 | ✅ 完成 | commit `61cb3fdd` 合并 `2c7fa705`；157 passed ×2；`spawn_detail_write_full` 旧通道删除 |
| N4 R37 设置折叠动效 | ✅ 完成 | commit `a119a724` 合并 `1c4c6403`；纯逻辑 3 + 无头 1 用例；161 passed ×2；clippy all-targets 修正 `fcba03c9` 合并 `1dea05a2` |
| N5 终验与文档链 | ✅ 完成 | `docs/19 §49`、`docs/22 §13.6`、本文件、`CHANGELOG`、账本同步；check/clippy all-targets/fmt/test×2/rune-parity/rune-gate/ui-entry/cross-shell/audit/bump 全绿；`cargo build --release --offline` 产出 `orbit-rune.exe` 77,995,008 B（8m43s，sha256 前 16 `6ba5b36d61a1e3d3`） |

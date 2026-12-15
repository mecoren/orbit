# 18ai GPUI 第 34 轮（2026-12-15）

> 触发：用户再次要求「全程 gpui + gpui-kit、以本地 Argus 为唯一 1:1 基准、功能与
> 发版流程看齐 Tauri、先出分阶段计划、每个大步骤提交主分支、交付可运行可投产版本」。
>
> 上游口径：Argus 仍锁 `gpui-kit =0.12.0` / vendor `gpui-pre 0.3.15` / Rust 1.100；
> 0.13.x 升级按 `docs/20` U1–U10 单独批次，不与功能混批。
>
> 与前序关系：18ah 收口第 33 轮。本轮先复验基线，再跑两路只读全量复审（Argus 组件面 /
> Tauri 功能面）并叠加 64 场景截图巡检；共立项 A34 5 项、T34 6 项（含截图巡检 1 项）。

## 0. 完成判据（Oracle）

| # | 判据 | 验证方式 |
| --- | --- | --- |
| D-O1 | 编译/静态检查全绿 | `build_gpui.bat check`、`clippy --lib -- -D warnings`、`cargo fmt --check` 退出码 0 |
| D-O2 | 纯逻辑测试只增不减 | `build_gpui.bat test --test pure_logic` ×2，≥ 126 |
| D-O3 | 无头交互不退化 | `build_gpui.bat test --features ui-test --test ui_behavior` 全绿 |
| D-O4 | 几何基线不漂移 | `node scripts/check-geometry.mjs` ×2 退出码 0 |
| D-O5 | 跨壳/入口/无界门禁不漂移 | `gpui-parity` / `ui-entry-parity` / `audit-unbounded --gate` / `gpui-gate --gate` / `parity-report` 退出码 0 |
| D-O6 | release 可运行 | `build_gpui.bat build --release --locked` 退出码 0；截图场景可出帧 |
| D-O7 | 文档/Git 收口 | 18ai/CHANGELOG/AGENTS/账本与 main 一致；每批独立 commit |

## 1. 基线（2026-12-15，HEAD `5410f8c6`）

| 项 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 退出码 0（10.31s） |
| `pure_logic` ×2 | **126 passed / 0 failed**（两遍） |
| `ui_behavior --features ui-test` | **5 passed / 0 failed** |
| `clippy --lib -- -D warnings` | 退出码 0 |
| `cargo fmt --check` | 退出码 0 |
| `geometry` | OK：1280×832 / 48 / 32 / 31 / 184 / 348 / 30 / 30 / 34 |
| `gpui-parity` | `GPUI_PARITY_OK`（131 项；Tauri 独有 30 白名单 30；GPUI 独有 13 白名单 13） |
| `ui-entry-parity` | `UI_ENTRY_PARITY_OK（13 分区 / 5 顶层路由 / 20 共享键）` |
| `parity-report` | `PARITY_REPORT_OK（9/9）` |
| `gpui-gate` | `GPUI_GATE_OK（12 项）`：20k 275ms/92.8MB · 50k 312.5ms/119.2MB · 100k 155MB/0.4ms · p95 0.53ms · 隐藏 91.8MB/46ms · exe 57.9MB/installer 13.6MB |
| `audit-unbounded --gate` | 命中 0 处 / 0 组 |
| release 基线 | `target/release/orbit-gpui.exe` **61,315,584 B**，sha256 前 16 `a0460ac42671b0f3`（与 18ah 终验一致） |
| 截图基线 | 64/64 场景出帧（2264×1468，`target/tmp/capture-s0-full`） |
| 20k 性能基线 | 首帧 **453ms**、启动 370ms、WS 120.4MB、private 115.7MB、空闲 CPU 0.031s/5s、滚动 CPU 2.391s |

## 2. 审计与本轮处置

两路只读审计（Argus `src-gpui` 组件/布局/动效；Tauri `todo/desktop|shared` 全视图 +
settings 12 分区 + 系统集成），每条均双向 file:line 核实；另对 64 场景截图逐张巡检。
A33/T33 已修项与 18ab §8 宿主边界避开。

### 2.1 本轮落地

| # | 档 | 差距（取证 → 本壳） | 处置 |
| --- | --- | --- | --- |
| A34-1 | P1 | 确认弹层卡片级 `on_key_down` 无条件处理 Enter（`overlays.rs:462-476`）；Tab 焦点落在「取消」时按 Enter，key-down 先于按钮 key-up 激活，危险操作仍执行。Argus `dialogs.rs:630-651` 在焦点为按钮时 `propagate`，让按钮自己处理。 | S1：Enter 仅在焦点为弹层自身（或无人聚焦）时确认；焦点在按钮时 `propagate`。 |
| T34-1 | P2 | 回收站「清理已过期」把本地 `expired_trash_ids()` 交 `purge_task` 逐条物理删（`trash_view.rs:44-66` → `writes.rs:1157`），绕过 core 的 24h 节流与「未上云墓碑保留」守卫，也不记账。Tauri 走 `trash_api::maybe_purge_expired` 并回传 guarded 条数（`trash-page.tsx:140-156`、`trash_cmd.rs:57-60`）。 | S2：改为调用 core `maybe_purge_expired`，按 purged/guarded 出提示并刷新回收站；删除本地 id 预筛执行路径。 |
| T34-2 | P2 | 批量完成把 `complete_task` 的 `next_instance` 丢弃、撤销只写回 done 三字段（`writes.rs:173-221`）；重复任务派生的下一期在撤销后残留且无提示；任一条失败即中止后续。Tauri 收集 clones、撤销软删、toast「已为 N 条重复任务生成下一期」、逐条容错（`batch-actions.ts:98-141`）。 | S3：跳过已完成项；收集 `next_instance` 与失败数；撤销增 `next_instances` 一并软删；补派生提示与部分失败提示。 |
| A34-2 | P2 | 页面入场直接用 `with_animation` 的 delta（`app.rs:4357-4376`），vendor 在 `request_layout` 起算；切页首帧 layout-only 时快速段被吞，页面从中途出现。Argus `widgets.rs:1801-1863` 用 `page_unseen` + `hold_entrance` 在首个「真正呈现」帧重锚。 | S4：新增 `page_switched` 时钟 + 零尺寸 canvas 读 `window.is_layout_only()`；上一帧未呈现则本帧重锚，按 elapsed 计算位移。**2026-12-15 注**：`965e3311` 升级官方 gpui 0.3.0 时因无 `is_layout_only` 回退，18aj 第 35 轮改用零尺寸 canvas 的 **paint** 回调确认首个呈现帧并重锚时钟，等价恢复。 |
| T34-6 | P2 | 时间轴块文字取项目色（`calendar_view.rs:1219-1220`），16% 淡底上绿/橙/青块文字几乎不可读；完成态用半透明底 + faint 字。Tauri 块文字为默认前景、完成态整块 `opacity-50 + line-through`（`timeline-panel.tsx:361-378`）。 | S5：块与拖拽预览文字改默认 `ink`；完成态改整块 0.5 透明 + 删除线（底色仍 16%）。 |
| T34-3 | P3 | 批量「移动到项目」只写 `project_id`（`cards.rs:268-272`），不按目标项目尾位重排 position；撤销也只回 project_id。Tauri 逐条 `midpoint(maxPos)` 写 position，撤销恢复双字段（`batch-actions.ts:196-238`）。 | S6：批量移动按目标项目 maxPos 递推 midpoint，写 `project_id + position`；撤销快照含 position。 |
| T34-4 | P3 | 批量改期三档统一写 18:00（`cards.rs:402-439`），丢失各任务原截止时刻；同日档也写库。Tauri 用 `rescheduleDue` 保留时分秒、同日跳过（`batch-actions.ts:276-281`）。 | S7：新增纯函数批量改期计划（复用 `logic::reschedule_due`），逐条保留原时刻/同日跳过；撤销仍恢复原 due。 |
| T34-5 | P3 | 批量字段写 `for … ?` 首错即中止（`cards.rs:151-193`），提示只报失败、已成功行已落库。Tauri 逐条容错并报「N 条中 M 条失败」（`batch-actions.ts:25-59`）。 | S8：批量写逐条容错、累计失败数；成功行仍挂撤销快照；补部分成功提示。 |
| A34-3 | P3 | 下拉选择卡高 `n*32+8` 未计 1px 卡面边框，内容区少 2px，末项底部被裁且不触发滚动条（`select.rs:320/347/581-601`）。Argus `widgets.rs:1675` 为 `n*ITEM + 10`（4×2 内边距 + 1×2 边框）。 | S9：`wanted` 计入 2px 边框（`+2.`），列表与滚动判定沿用 full_height。 |
| A34-4 | P3 | 子菜单在父菜单左侧展开时，←/→ 键仍按右侧语义（`menu.rs:1010-1035` 固定 right 开、left 关）；Argus `menus.rs:420-427/978-986` 按 `sub.on_left` 镜像按键。 | S10：新增 `submenu_on_left` 纯函数并在开子菜单时记录侧别；键盘左右按侧别镜像。 |
| A34-5 | P3 | 快捷键帮助/确认弹层正文可滚动但无滚动条与 `track_scroll`（`overlays.rs:193-219/490-499`）；Argus `dialogs/frame.rs:514-570` 带 10px 槽 + 4px 拇指。 | S11：两处正文各持 `ScrollHandle`（打开时重置），正文右侧让出 10px，叠加共享 `ui::scrollbar`。 |

### 2.2 复核关闭（登记过时，不新增改动）

| # | 审计候选 | 复核证据 |
| --- | --- | --- |
| R34-1 | 月历末行任务文字疑似溢出叠字 | **非差距**：16 倍裁剪复查为 6 周网格内相邻月份单元格正常渲染 + 视口截断；1 月 1 日单元格内容在自身行高内，无跨行绘制。 |
| R34-2 | 表级焦点/选择浮层/对话框 presence/共享遮罩等 A29/A32/A33 项 | 前轮已修，本轮 Argus 侧逐条重读未发现回归。 |
| R34-3 | 设置页逐项独立卡（Argus r6） | 维持 `docs/18o §2.3` 裁决：布局取 Tauri 分组卡，行内规格已按 Argus 对齐，不改。 |

### 2.3 继续登记（宿主边界，沿用 18ab §8/§12.3）

签名 Release 跨版本升级、macOS/Linux 安装/IME/读屏/托盘真机、CI `gpui-shell-unix`
artifact 复核——本机不可闭环，不宣称完成。

## 3. 阶段计划

| 批次 | 内容 | 交付标准 / 验收 | 预估 |
| --- | --- | --- | --- |
| S0 | 基线复验 + 两路审计 + 64 场景截图巡检 + 本文档 | §1/§2 入库，独立 commit | 0.8h |
| S1 | A34-1 确认弹层 Enter 焦点归属 | check 0；Tab 到取消按 Enter 不执行确认 | 0.7h |
| S2 | T34-1 回收站过期清理走 core 守卫 | check 0；purged/guarded 提示与 Tauri 同口径 | 0.5h |
| S3 | T34-2 批量完成派生跟踪 | pure_logic 新增用例；撤销软删派生行 | 1h |
| S4 | A34-2 页面入场首帧重锚 | check 0；切页首帧 layout-only 不吞快段 | 1h |
| S5 | T34-6 时间轴块文字与完成态 | 截图 08/61 目检对比度 | 0.4h |
| S6 | T34-3 批量移动重排 position | check 0；撤销恢复双字段 | 0.7h |
| S7 | T34-4 批量改期保留原时刻 | pure_logic 新增用例；同日跳过 | 0.6h |
| S8 | T34-5 批量写逐条容错 | check 0；部分成功提示 | 0.5h |
| S9 | A34-3 下拉卡高补边框 | check 0；末项不裁 | 0.2h |
| S10 | A34-4 子菜单侧别镜像按键 | pure_logic 新增用例 | 0.4h |
| S11 | A34-5 弹层正文滚动条 | 截图 48/帮助面板目检 | 0.6h |
| S12 | 终验 | D-O1–D-O6 全绿 + 截图 + 20k 探针 | 2h |
| S13 | 收口 | 18ai/CHANGELOG/AGENTS/账本 | 0.7h |

## 4. 落地记录

| 批次 | 提交 | 内容 | 验证 |
| --- | --- | --- | --- |
| S0 | `65c19139` | 基线 + 计划 | 见 §1 |
| S1 | `c69c8256` | A34-1 确认弹层 Enter 焦点归属 | check 0 |
| S2 | `73c2505b` | T34-1 过期清理走 core 守卫 | check 0 |
| S3 | `b829e8bc` | T34-2 批量完成派生跟踪 + 逐条容错 | check 0 |
| S4 | `364bd97d` | A34-2 页面入场首帧重锚 | check 0 |
| S5 | `1dd04ef3` | T34-6 时间轴块文字与完成态 | check 0 |
| S6 | `0f1f7ce4` | T34-3 批量移动重排 position | check 0 |
| S7 | `f18f294d` | T34-4 批量改期保留原时刻 | check 0；pure_logic 127 |
| S8 | `120fc2f4` | T34-5 批量写逐条容错 | check 0 |
| S9 | `96540663` | A34-3 下拉卡高补边框 | check 0 |
| S10 | `d0eef9c1` | A34-4 子菜单侧别镜像按键 | check 0；pure_logic 128 |
| S11 | `8e95f5c2` | A34-5 弹层正文滚动条 | check 0 |
| — | `420799ff` | rustfmt（仅格式化） | fmt 0 |

## 5. 终验证据

终验代码 HEAD 为 `420799ff`（12 个功能/样式提交；本文档与 CHANGELOG 提交另计）。

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 退出码 0（5.17s） |
| `clippy --lib -- -D warnings` | 退出码 0（6.73s） |
| `cargo fmt --check` | 退出码 0 |
| `pure_logic` ×2 | **128 passed / 0 failed**（两遍；较上轮 +2 金标用例） |
| `ui_behavior --features ui-test` | **5 passed / 0 failed** |
| `geometry` ×2（新 exe） | OK ×2：1280×832 / 48 / 32 / 31 / 184 / 348 / 30 / 30 / 34 |
| `gpui-parity` | `GPUI_PARITY_OK`（131 项） |
| `ui-entry-parity` | `UI_ENTRY_PARITY_OK（13 / 5 / 20）` |
| `parity-report` | `PARITY_REPORT_OK（9/9）` |
| `gpui-gate --gate` | 退出码 0（`GPUI_GATE_OK` 12 项） |
| `audit-unbounded --gate` | 命中 0 处 / 0 组 |
| release | `build --release --locked` 退出码 0（**8m35s**）；`target/release/orbit-gpui.exe` **61,455,360 B**，sha256 前 16 `ed95b92e83d8ba27` |
| 截图 | **7/7 ok**（2264×1468）：01 列表、08 时间轴、13 新建抽屉、34 页签菜单、48 确认弹层、61 时间轴滚到 13:00、14 详情；debug 预验另拍 08/13/34/48 |
| 20k 性能（`gpui20k`，3 runs） | 首帧 **335 / 310 / 310ms**（上轮 339–816ms，同档或更好）；WS 120.5 / 120.4 / 120.5MB；private 115.7 / 115.6 / 115.8MB；空闲 CPU 0.016 / 0.047 / 0.047s per 5s；滚动 CPU 2.406 / 2.375 / 2.328s；render p95 **0.492 / 0.492 / 0.513ms** |

视觉证据（本机 `docs/screenshots/` 为 gitignore，不提交）：
- 时间轴块文字由项目色改为默认前景后，绿/橙/蓝/青块标题清晰可读（08/61 对照
  S0 基线截图）。
- 确认弹层正文右侧已让出 10px 滚动槽；短正文不绘制滚动条（48 无回归）。
- 页签「⋯」菜单与含子项的分组正常出帧（34）；新建抽屉表单无重排（13）。

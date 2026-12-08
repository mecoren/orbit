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
| O6 | 功能面无缺口 | Tauri 功能面逐项对照 0 未决（每项 ✅ 或登记后置+理由，见 §2.3） |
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

### 2.2 组件/交互/动效审计（2026-12-08，Argus 源码逐项对照）

| # | 缺口 | 处置 |
| --- | --- | --- |
| C1 | 确认弹层点卡片内部也关闭（事件冒泡到遮罩） | ✅ `513b758` 卡片 `stop_propagation` |
| C2 | 菜单无视口钳制/滚动，超长直接出界 | ✅ `174b651` 超高限高 + 10px 滚动条槽，子菜单落位钳在父卡内 |
| C3 | Toast 无关闭/动作/标题，超 3 条硬丢 | ✅ `dd1eb0a` 标题/动作/×/4 条优雅退场 |
| C4 | Tooltip 恒在下方、无 300ms 宽限、280 强制换行、r6 | ✅ `174b651` 上方优先、300ms grace、单行自然宽、tip 底 r4 |
| C5 | 侧栏共享滑动指示条、折叠栏形态、选中 600 | 🟡 `740728e` 字重统一 500；滑动指示条/折叠栏登记后置（需导航容器坐标重构，风险大于收益） |
| C6 | 表格行分隔线/hover 强度/列表选中强调条 | ✅ `9fe47c9`；右键行 1px 描边未做（需菜单生命周期状态，登记） |
| C7 | 列宽拖拽反馈（2px 线/提示/复位 wash） | ✅ `f1de312` 2px 竖线 + 拖动常显；提示/复位 wash 登记 |
| C8 | 对话框无退场动画 | ✅ `5cb2804` 卡片淡出下移 + 遮罩淡出 167ms |
| C9 | 菜单入场缩放、FLIP 不覆盖程序化重排 | ✅ `174b651` 纯淡入；FLIP `place()` 登记（现有虚拟列表重建路径收益低） |
| C10 | 开关无「开/关」文字；勾选框配色 | ✅ `a666c83` 开/关文字；勾选框保持 20px 弱化灰（与移动端完成态同语义，属既有意差异）；disabled 未做 |
| C11 | 输入框底边错 1px/占位行高/textarea 皮肤 | ✅ `513b758` 边线 + 1.25 行高；`5030c2a` 描述框 4px 控件面 |
| C12 | muted/table_head/destructive/selection/caption/mix 偏差 | ✅ `513b758`（selection 回库默认、mix 预乘 sRGB、关闭键 Windows 红）；系统强调色接管未做（需 Win32 取色，登记） |
| C13 | 分段控件按字符数估宽 | ✅ `d938e0a` 实测文字宽 |
| C14 | 下拉选择复用菜单，形态与 listbox 不同 | 🟡 登记后置（现有 MenuHost 行高 30/选中勾已统一，改 listbox 会分叉两套菜单语义） |
| C15 | 行派生在 UI 线程、无单元格/文本缓存 | 🟡 登记：20k/50k 实测滚动 p95 0.55–0.88ms、首帧 297–329ms，未构成瓶颈 |
| C16 | 滚动条按住轨道无连续翻页 | 🟡 登记（库内 Scrollbar 行为，自造控件收益低） |
| C17 | 6px 圆角用于卡片类容器 | ✅ chip_block 改 4；live 看板卡本已 8（审计命中的 `views/kanban.rs` 为未接线死代码，不动） |

### 2.3 Tauri 功能面对照（2026-12-08）

| # | 缺口 | 处置 |
| --- | --- | --- |
| F1 | 项目回顾向导完成不写 `review_last_at` | ✅ `04610b4` 向导带 project_id，完成即标记 |
| F2 | 启动不强制同步 | ✅ `3bea650` 延迟 1.5s 先拉后推一次 |
| F3 | 提醒无「结束时/截止前」相对档 | ✅ `d948455` 详情菜单；右键「设置提醒」仍走完整日期选择器（登记后置） |
| F4 | 节假日无缓存浏览/按年补写 | ✅ `7f6b783` 按年计数 + 更新该年 + 去年/今年/明年快捷；范围批量补写登记 |
| F5 | 手动同步无实时进度 | ✅ `c3c3f35` core ProgressSender → 设置页 150ms 轮询「正在… · N%」 |
| F6 | 窗口可见时无站内提醒卡 | ✅ `dd1eb0a` 标题/副标题 + 查看任务 + 推迟 10/30/60，停留 10s |
| F7 | 行内无关联/阻塞徽标 | ✅ `f673733` dependency_flags 投影 + link 图标 |
| F8 | 未缓存附件不能手动拉取 | ✅ `43284f1` 行内「立即同步」 |
| F9 | 分诊 1-9 快捷键缺失 | ✅ 复核为误报：`views/triage.rs` 已有 digit 分支（审计抽读漏项） |
| F10 | 命令面板最近任务首启为空 | ✅ `43284f1` 会话记录不足 5 条按 updated_at 补全 |
| F11 | 规划今天应用后不可撤销 | ✅ `732423e` prev 快照走 BatchRestoreFields |
| F12 | 完成/取消完成不可撤销 | ✅ `2ea533b` ToggleDone 撤销（重复任务下一期一并软删） |
| F13 | 主题无命名预设色板 | ✅ 属 18o §2.3 已登记有意差异（GPUI 为 accent+明暗基底 + 自定义主题，与 18n F22 同构） |
| F14 | 未分组行无分诊入口 | ✅ `43284f1` hover 显形 |
| F15 | 清空通知历史无确认 | ✅ `757fc99` 行内二次确认 |

**登记后置汇总（均有理由，不阻塞主路径）**：C5 滑动指示条/折叠栏、C6 右键行描边、
C7 列复位 wash、C9 FLIP place、C10 disabled、C12 系统强调色、C14 listbox、
C15 dirty-region/文本缓存、C16 滚动条连按、F3 右键提醒相对档、F4 范围批量补写。
**2026-12-08 18q 已全部关闭上述 11 项**（见 `18q-gpui-retained-parity-plan.md` §2.1/§5）；
随后 18r 关闭 X1/X2 并补齐字重/详情栏宽度（见 `18r-gpui-final-gaps.md`）。
另有 18o §2.3 已裁决的壳层布局差异（标题栏/侧栏/详情/状态栏等）继续有效。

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
| P0 | `94d3798` | 本文件入库 + §1 基线冻结 |
| P1 | `4d29242` | gpui-kit 0.12.0 / gpui-pre 0.3.15 / Rust 1.100；`autostart` 适配新 lint；release 与首屏截图复验 |
| P2 | `513b758` | 确认点击穿透、主题 token/输入框底边/mix/关闭键对齐 |
| P2 | `174b651` | 菜单视口钳制/滚动、纯淡入；Tooltip 上方优先 + 300ms 宽限 |
| P2 | `dd1eb0a` | Toast 标题/动作/关闭/4 条优雅退场 + 站内到期提醒 |
| P2 | `d948455` | 详情提醒「结束与截止」相对档 |
| P2 | `f673733` | 列表行关联徽标（dependency_flags） |
| P2 | `f1de312` / `9fe47c9` | 列宽 2px 竖线反馈；表格/列表行分隔线/hover/选中条对齐 |
| P2 | `a666c83` / `d938e0a` / `740728e` | 开关开/关文字；分段控件实测宽；侧栏字重 500 |
| P2 | `5030c2a` / `5cb2804` | 描述框 4px 控件面；确认弹层 167ms 退场 |
| P3 | `04610b4` | 项目回顾完成即写 last_at |
| P3 | `3bea650` | 启动强制同步一次 |
| P3 | `757fc99` | 清空通知历史二次确认 |
| P3 | `43284f1` | 附件立即同步 / 未分组分诊 / 命令面板最近任务补全 |
| P3 | `2ea533b` / `732423e` | 完成/取消完成 Ctrl+Z；规划今天应用撤销 |
| P3 | `7f6b783` | 节假日缓存浏览 + 按年补写 |
| P3 | `c3c3f35` | 手动同步实时进度 |
| 收口 | `0ef48ad` | 1.100 rustfmt/clippy 收口 |

## 6. 验收证据（2026-12-08 实测）

### 6.1 构建与静态检查

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 退出码 0 |
| `clippy --lib -- -D warnings` | 退出码 0（1.100 新 lint 已修：as_chunks / useless_conversion / question_mark / type_complexity） |
| `fmt --check` | 退出码 0（仅格式化本批文件） |
| `pure_logic` ×2 | **65 passed / 0 failed**（1.50s / 1.58s） |
| `check-geometry.mjs` ×2 | `OK window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34` |
| release | `Finished release profile in 6m 09s`，`orbit-gpui.exe` **57,110,528 B**（2026-12-08 07:25） |
| 工具链 | `apps/desktop-gpui/rust-toolchain.toml` 1.100；gpui-kit 0.12.0 / gpui-pre 0.3.15（与 Argus 同版） |

### 6.2 截图（本机 `docs/screenshots/gpui/2026-12-08-18p-final/`，已 gitignore）

- **53 / 53 场景全过**（`ok=53 failed=0`），1936×1040（Per-Monitor V2）。
- 目检：01 列表（关联/提醒徽标）、04 表格（无分隔线、hover 提亮）、14 详情、
  16 外观、21 同步（开关开/关文字、进度行）、34 页面菜单（纯淡入、无缩放）、
  44 Toast（× 关闭）、48 确认（退场）、51 表格列布局、53 组件详情；无截断/错位。

### 6.3 性能（安静窗口 3 样本，最终 release exe）

| 规模 | 首帧 ms（中位） | WS MB | 稳态空闲 s/5s | 滚动 p50 ms | 滚动 p95 ms |
| --- | --- | --- | --- | --- | --- |
| 20k | **263 / 284 / 265（265）** | 87.3–87.5 | 0.078–0.125 | 0.429–0.473 | **0.777–0.825** |
| 50k | **261 / 271 / 276（271）** | 103.9–112.5 | 0.047–0.078 | 0.422–0.461 | **0.782–0.811** |

- 对比 18o：20k 首帧中位 374 → **265ms（-29%）**；50k 385 → **271ms（-30%）**；
  WS 同档（20k 87MB / 50k 104–112MB）；空闲 CPU 与滚动 p95 均不劣化。
- 结论：0.12 升级未引入运行时回退，启动与滚动均优于上一基线；C15 的性能后置有实测支撑。

### 6.4 登记后置（不阻塞主路径，理由见 §2）

C5 滑动指示条/折叠栏、C6 右键行描边、C7 列复位 wash、C9 FLIP `place()`、C10 disabled、
C12 系统强调色接管、C14 select listbox、C15 dirty-region/文本缓存、C16 滚动条按住连翻、
F3 右键「设置提醒」相对档、F4 节假日范围批量补写。

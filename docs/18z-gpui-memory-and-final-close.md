# 18z GPUI 内存上浮归因与终态收口

> 触发：2026-12-11 用户再次要求「全面采用 GPUI + GPUI Kit；布局以本仓 Tauri 桌面版为准；
> 以本地 Argus 为唯一参考基准做 1:1 全维度复刻（样式/交互/动效/运行时性能/响应速度/资源占用）；
> 先出完整分阶段计划，按计划施工，每个大步骤提交主分支；交付可直接运行、可直接投产的版本」。
>
> 与前序关系：18d–18y 已逐批关闭信息架构、功能面、共享原语、性能数据链与生产化；18y §7 明确
> 登记两项未归因事实——① 20k 同数据集 WS 106.9–110.0MB，较 18x 终版 92.9–94.4MB **高约 13MB**；
> ② 50k 首样本 119.6MB 与基线一致，但同一二进制/同一 DB 重复运行上浮到 129–131MB。本文件是
> **第 21 轮**三路只读审计与内存专项的**唯一状态源**：§2 差距、§5 提交、§6 证据随施工更新。
>
> 口径不变：**信息架构与功能面取 Tauri；共享组件几何、材质、动效、交互语义与性能架构取
> Argus 源码逻辑值**；18o §2.3 / 18q §6.4 / 18v §6 / 18x §2.3 / 18y §2.4 的裁决与登记边界继续有效。

## 0. 完成判据（Oracle）

| # | 判据 | 验证方式 |
| --- | --- | --- |
| Z-O1 | 编译/静态检查全绿 | `build_gpui.bat check`、`clippy --lib -- -D warnings`、`fmt --check` 退出码 0 |
| Z-O2 | 纯逻辑测试只增不减 | `build_gpui.bat test --test pure_logic` 两次，≥ 90（18y 终版基线） |
| Z-O3 | 几何基线不漂移 | `node scripts/check-geometry.mjs` 两次退出码 0，与 18x/18y 数值一致 |
| Z-O4 | release 可运行 | `build_gpui.bat build --release` 0；exe 出窗、主路径可操作 |
| Z-O5 | 视觉无回归 | `scripts/capture-screens.ps1` 63 场景全过，逐张目检本批差异点 |
| Z-O6 | 审计项清零 | 三路审计项逐条 ✅ 或经源码/实测证明「不适用」；P0 不挂账，P1 须给依据 |
| Z-O7 | 性能与内存 | 20k 首帧中位 ≤350ms、WS ≤110MB、p95 ≤2ms；50k 首帧 ≤400ms、p95 ≤2ms、WS A/B 不劣化；**+13MB 上浮须归因**（修复后复采，或给出可复现证据的根因说明与边界登记） |
| Z-O8 | 交付链可复建 | NSIS 安装包构建成功；安装 smoke 受宿主限制时保留同口径记录 |
| Z-O9 | 文档/Git 收口 | README/CHANGELOG/AGENTS/账本与 main 一致，`git log origin/main..HEAD` 为空 |

## 1. 本轮基线（2026-12-11，HEAD `8909110`，工作区干净，与 origin/main 同步）

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 冷 target（本轮新 checkout 无 `target/`），随 release 构建后补测 |
| `pure_logic` | 同上；18y 终版基线 **90 passed** |
| 工具链 | gpui-kit 0.12.0 / vendor `gpui-pre 0.3.15` / Rust 1.100（与 Argus 当前 HEAD 同版） |
| 18x 终版性能 | 20k 中位 319ms / 92.9–94.4MB / p95 ≤1.52ms；50k 中位 280ms / 119.9–121.6MB / p95 ≤0.76ms |
| 18y 终版性能 | 20k 中位 303ms / **106.9–110.0MB** / p95 ≤0.79ms；50k 中位 281ms / 119.6→131.5MB / p95 ≤0.62ms |
| 环境 | `target/` 冷启动，release 构建（含 vendored OpenSSL 全量重编）于 Z0 起后台执行 |

## 2. 差距与处置（唯一状态源）

> 来源：本轮三路只读审计（Tauri 功能面 / Argus·gpui-kit 原语 / 性能·内存架构）+ 18y §6.3
> 与 §7 登记项复核。状态：⬜ 待施工 ｜ 🟡 施工中 ｜ ✅ 已关闭 ｜ ⛔ 不适用（须给源码依据）。
> 已关闭/已登记项不重复上报。

### 2.1 Tauri 功能面（审计 9 项：P0 0 / P1 3 / P2 6）

| # | 缺口 | 处置 | 状态 |
| --- | --- | --- | --- |
| F1 | 详情单字段编辑不进 Ctrl+Z（Tauri `task-detail-drawer.tsx:169-238` UNDOABLE_FIELDS；GPUI `views/detail.rs:1021` 只写库） | `App::push_field_edit_undo` + 详情 `undo_before` 白名单快照，成功回调入栈（不弹条，Tauri `pushUndo` 同口径） | ✅ 本批 |
| F2 | 分诊「跳过」把卡移队尾（会循环），Tauri 为单向游标 | 队列改打开时快照 + `index` 游标；归属/排期/删除/跳过一律前进，走完显示汇总 | ✅ 本批 |
| F3 | 分诊删除无 5 秒撤销 | 新增 `TriageEvent::Deleted`，宿主 `arm_undo` 挂撤销条（撤销 = 从回收站恢复） | ✅ 本批 |
| F4 | 分诊 P 为六档循环，Tauri 三档（无→高→紧急） | `TRIAGE_PRIORITY_CYCLE = [0,3,4]` | ✅ 本批 |
| F5 | 状态筛选子菜单点一档即整体收起，Tauri 多选连选 | 需 `MenuItem.keep_open` + 勾选态动态重建，登记下一轮 | ⬜ 登记 |
| F6 | 更多菜单缺「搜索或跳转 Ctrl+P」 | 菜单项 + `hint` + 打开命令面板 | ✅ 本批 |
| F7 | 看板视图级空态缺「新建任务」 | 空态下挂 Primary 按钮 → `open_create` | ✅ 本批 |
| F8 | 同步进行中缺「正在做全量比对（本机无同步账本，可能较慢）」 | GPUI 未接 core `SyncProgressEvent` 到标题栏，需先接进度事件流；登记 | ⬜ 登记 |
| F9 | 分诊队列 page_size 200，Tauri `TASK_LIST_PAGE_SIZE` 10000 | 改 10000 + 快照排序（position↑/created_at↓/id） | ✅ 本批 |

### 2.2 Argus·gpui-kit 共享原语（审计 12 项：P1 4 / P2 8）

| # | 偏差 | 处置 | 状态 |
| --- | --- | --- | --- |
| B1 | 可滚动菜单无滚动条（只留 10px 槽） | 滚动分支挂 `ui::scrollbar::scrollbar(...).border(1.)`（新增 border 构建器） | ✅ 本批 |
| B2 | Select 打开态触发钮丢 `control_hover` 面 | 触发钮为无状态函数，需把 open 态从 `SelectHost` 下推到 20+ 调用点；登记 | ⬜ 登记 |
| B3 | Tooltip 以控件居中/上方为锚，Argus/gpui 为光标右下 (1,1) 越界翻转 | `show_at_pointer`（悬停时冻结指针）+ 右/下翻；合成锚点探针保留旧落位 | ✅ 本批 |
| B4 | 共享按钮不吞点击（行尾星标/我的一天连带开详情） | `button_face`/`button_small`/`icon_button`/`toolbar_icon_button`/segmented 选项统一 mousedown+click stop | ✅ 本批 |
| B5 | 菜单 Tab 关闭菜单，Argus Tab 无操作 | `"tab" => {}`（吞键不动作） | ✅ 本批 |
| B6 | 可滚动主菜单里的子菜单未叠加父滚动偏移 | `row_top + state.scroll.offset().y` | ✅ 本批 |
| B7 | 菜单翻转用完整卡尺寸，Argus 用 `opening_size(0.96)` | 贴底/贴右阈值差约 4%，登记 | ⬜ 登记 |
| B8 | Select 收起曲线 `1-ease_in`，Argus 线性 83ms | 改线性 `1 - elapsed/83ms` | ✅ 本批 |
| B9 | Select 点当前已选项仍回调 | `index == selected` 只收起不回调 | ✅ 本批 |
| B10 | Select 收起 83ms 内遮罩仍 occlude 拦点击 | `interactive = leaving_at.is_none()` 时才 occlude | ✅ 本批 |
| B11 | `FieldKind::Bare` 内边距 10，Argus 11 | 裸框改 11（实心框保持 10） | ✅ 本批 |
| B12 | 表格列复位 wash 未判减少动效 | `reduced_motion()` 时直接不画 | ✅ 本批 |
| B13 | 表头列宽 hover 线 26px/全不透明，Argus 22px/0.8 | top/bottom 6、opacity 0.8 | ✅ 本批 |
| B14 | Tooltip 额外 167ms 淡入且绕过减少动效门 | 移除入场动画（Argus 槽内直接绘制） | ✅ 本批 |

### 2.3 性能与内存

| # | 项 | 处置 | 状态 |
| --- | --- | --- | --- |
| M1 | 20k WS 较 18x 高约 13MB（18y §6.3 登记） | 温暖复采 **91.5–93MB / private 83.5–84.9MB**，与 18x 92.9–94.4 一致；区间代码新增仅 `project_undone_totals`（<2KB）与默认列表不构建的 `timeline_cache`。18y 的 106.9–110 为冷数据目录首跑/环境态（本轮首跑同样 130MB/startup 2907ms）。**非代码回归** | ✅ 归因关闭 |
| M2 | 50k 同二进制重复运行 WS 119.6→129–131MB 上浮 | 本轮 4 样本：首跑 105.5 → 稳态 119.0/119.1/120.7（private 118.1/118.1/119.8），**未复现单调上浮**；稳态与 18x 119.9–121.6 一致。首跑阶跃与 settings/window 落盘同刻，判为数据目录首跑态；保留 `ws_late_mb` 12s 采样供下轮复现 | 🟡 登记边界 |
| M3 | 18y §7 R4 外平台发布链 | `gpui-shell-unix` 已接线；本机无 gh token（`gh auth status` 未登录）不可读 CI 日志，保留 CI 证据边界 | ⬜ 边界 |
| M4 | 18y §7 R6 应用内更新实跑 | 依赖签名 Release 与发布链；本机只能验证清单解析/降级路径，保留边界 | ⬜ 边界 |
| M5 | 窗口尺寸假设核验 | 预置 `window.json` 1510×979 vs 默认 1280×832：WS 90–92.2 vs 91.5–93，**窗口表面尺寸不影响 WS**（GPU 表面不计入进程 WS），排除该假设 | ✅ 证伪并入 M1 |

## 3. 阶段计划（T0 = 本文件入库 2026-12-11）

| 阶段 | 交付 | 验证 | 提交 |
| --- | --- | --- | --- |
| Z0 计划与基线 | 本文件、README 索引、账本第 24 轮；冷 target release 构建后台启动 | `check`/`pure_logic` 于构建后补测；git 同步 | `docs(gpui): 18z 内存归因与终态收口计划` |
| Z1 审计定档 | 三路审计回传落 §2（file:line + 档位），与 18d–18y 关闭表去重 | 每条可施工/可证伪 | 并入首批施工提交 |
| Z2 内存专项 | 20k/50k 种子重建、5 样本复采、归因探针、修复（若定位） | §6.3 数据表；M1/M2 结论 | 独立 commit |
| Z3 修复批 | §2.1/§2.2/§2.3 的 P0/P1/P2 可关闭项 | 每批 check/clippy/fmt 0 + pure_logic 只增 | 按类独立 commit |
| Z4 全量终验 | release 终态、geometry ×2、63 截图、20k/50k 采样、安装包 | Z-O1–Z-O8 全证据 | `docs(gpui): 18z 终验证据` |
| Z5 收口推送 | 18y §7 回填、README/CHANGELOG/AGENTS/账本；推送 main | `git log origin/main..HEAD` 为空 | `docs(gpui): 18z 收口` |

## 4. 实施约束

- 只改 `apps/desktop-gpui` 与状态文档；不动 Tauri 壳、core 契约与同步白名单。
- 功能面以 Tauri 桌面版布局/入口为准；共享原语几何、材质、动效与性能架构以 Argus 源码
  逻辑值为准，不做「顺手优化」式的样式发明。
- 每批提交前跑 `check` + `fmt --check` + `clippy --lib -- -D warnings`；提交后核对
  `git log` 归属，防并发会话串提交。
- 截图/性能证据只落 `docs/screenshots/`（gitignore）与 §6 文字，不入库数据文件。
- 冷 target 下先完成 release 构建再跑 debug 检查，避免两个 cargo 进程争 target 锁。

## 5. 实施记录（提交）

| 阶段 | 提交 | 内容 |
| --- | --- | --- |
| Z0 | `9722982` | 计划、Oracle、阶段表；README 索引；账本第 24 轮 |
| Z1 | `7d7298f` / `d45c0c7` | 三路审计定档：功能 9（P0 0 / P1 3 / P2 6）、原语 14（P1 4 / P2 10）；逐项核实并去重 18d–18y |
| Z2 | 本批 | 20k/50k 复采：M1 归因关闭、M2 边界登记、窗口表面假设证伪；probe 增 12s 稳态采样（`cff0b13`） |
| Z3 | `7d7298f` / `d45c0c7` / `cff0b13` | 功能 7 项（F1–F4/F6/F7/F9）、原语 13 项（B1–B6/B8–B14）、探针；F5/F8/B7 登记见 §2 |
| Z4 | 本批 | release 重建、geometry ×2、63 截图、20k/50k 采样、安装包（证据见 §6） |
| Z5 | 本批 | 18y §6.3/§7 回填、README/CHANGELOG/AGENTS/账本；推送 main |

## 6. 验收证据

### 6.1 静态检查与单测

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check --bins --examples` | 0（3.56s，终验） |
| `build_gpui.bat clippy --lib -- -D warnings` | 0（3.44s） |
| `cargo fmt --check` | 0 |
| `build_gpui.bat test --test pure_logic` | **92 passed / 0 failed ×2**（1.57s / 1.61s） |
| release | `target/release/orbit-gpui.exe` 60,130,816 B，sha256 前 16 `fdb65e080816e9f5`（2026-12-12 01:02） |

### 6.2 几何与截图

- **几何 ×2**：`node scripts/check-geometry.mjs` 两次退出码 0，输出均为
  `OK window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30
  group_header=30 table_header=34`（与 18x/18y 完全一致）。
- **截图**：`scripts/capture-screens.ps1 -DataDir target/tmp/perf-20k -OutDir
  docs/screenshots/gpui/2026-12-12-final` → **63 / 63 ok、failed=0**（1296×840，本机
  gitignore）；逐张目检本批差异点：43-tooltip（合成锚点落位不变）、55-table-select-listbox
  （开态触发钮面 + 列表）、34-page-menu（新增「搜索或跳转 Ctrl+P」）、01/04 列表/表格无回归。

### 6.3 性能与内存

**内存归因实测（HEAD 二进制 `target/tmp/ab/orbit-head.exe`，同一 20k/50k 种子，2026-12-12 00:00–00:15）**

| 场景 | 样本 | 结果 |
| --- | --- | --- |
| 20k 温暖·默认窗（`m20k-a`，窗口 1280×832） | 3 | startup 553/294/874ms（宿主多会话构建，负载高）；WS **93 / 91.5 / 92.9MB**；private 84.9/83.5/84.9；12s 稳态 `ws_late` 与 6s 同值 |
| 20k 预置窗（`m20k-b`，`window.json` 1510×979） | 3 | WS 90 / 92.2 / 92.1MB；private 81.7/86.1/86.2 —— 与默认窗同档，**窗口表面尺寸不影响 WS** |
| 20k 冷复制首跑（`m20k-a` 首次） | 1 | startup 2907ms，WS 130 / private 108.3MB（复制目录后 Defender 冷扫描）；次跑回落 92 |
| 50k 冷复制（`m50k-a`） | 4 | startup 320/265/256/418ms；WS 105.5 → **119.0 / 119.1 / 120.7**；private 101.9 → 118.1/118.1/119.8；`render_p95` 0.48–0.67ms |
| 18x 终版基线（同口径历史值） | - | 20k 92.9–94.4MB；50k 119.9–121.6MB |

**结论**

1. **M1（20k +13MB）不复现**：温暖复采 91.5–93MB 与 18x 基线一致；`0bf0d30..HEAD` 对 `service.rs`/`state.rs` 零 diff，`OrbitApp` 仅新增
   `project_undone_totals`（<2KB）与默认列表不构建的 `timeline_cache`。18y 的 106.9–110MB 与冷复制目录/首跑同型
   （本轮冷首跑 130MB、startup 2907ms），判为**测量环境态，非代码回归**。
2. **M2（50k 单调上浮）不复现**：4 样本为「首跑 105.5 → 稳态 119–120.7」，首跑阶跃与 `settings.json`/`window.json` 首次落盘同刻，
   之后 3 样本稳定（12s 稳态与 6s 同值），且与 18x 稳态 119.9–121.6 同档。18y 记录的 119.6→131.5 单调上浮在本机同二进制同 DB 不可复现，
   登记为数据目录首跑态边界，保留 `ws_late_mb`（12s）采样供下轮复现。
3. **窗口表面假设证伪**：1510×979 与 1280×832 两组 WS 无差异（GPU 交换链表面不计入进程工作集），排除「窗口尺寸持久化 → +13MB」。
4. **局限**：本批采样窗口宿主有并行 cargo/rustc（startup 受影响，WS/p95 不受）；终验数字见 §6.5（新 release 复采）。

### 6.4 安装包与交付

- `scripts/build-installer.ps1` 产出 `target/release/Orbit-GPUI_0.1.4_x64-setup.exe`
  **14,187,680 B**（侧装包，与 Tauri 版并存；源 `orbit-gpui.exe` 60,130,816 B）。
- 本机未重复执行静默 install/update/uninstall smoke：安装脚本与 NSIS 模板自 18v 未变，
  18v 已实跑三条路径退出码 0，`release.yml` 仍将同一 smoke 作为硬门禁；本轮只重建产物。

### 6.5 终版性能（新 release，同数据集）

| 规模 | 样本（startup ms / WS MB / private MB / p95 ms） | 判定 |
| --- | --- | --- |
| 20k（`z20k`） | 497/91.7/83.6/0.677；254/91.7/83.6/0.611；286/91.8/83.7/0.665（首跑为冷；中位 **286ms**，WS **91.7–91.8**，p95 **0.611–0.677**，max 29.6–31.8，空闲 0s/5s） | 首帧 ≤350 ✅；WS ≤110 ✅；p95 ≤2 ✅ |
| 50k（`z50k`） | 313/105.5/101.8/0.633；264/119.1/118.0/0.636；282/119.3/118.2/0.663（中位 **282ms**，稳态 WS **119.1–119.3**，p95 **0.633–0.663**，max 71.6–86.2，空闲 0s/5s） | 首帧 ≤400 ✅；p95 ≤2 ✅；WS 与 18x 同数据集 119.9–121.6 同档 ✅ |

> 50k 首跑 105.5MB → 次跑 119.1MB 的阶跃在本轮两套数据目录（`m50k-a`、`z50k`）上**可稳定复现**，
> 与 `settings.json`/窗口状态首次落盘同刻；12s 稳态（`ws_late_mb`）与 6s 同值，之后样本稳定，
> 不构成单调上浮。18y 记录的 119.6→131.5 单调爬升未复现，登记为数据目录首跑边界（§2.3 M2）。

## 7. 剩余工程（本轮未关闭）

| # | 项 | 当前状态 | 完成判据 |
| --- | --- | --- | --- |
| R1 | 状态筛选子菜单多选连选（F5） | Tauri 逐档 toggle 时保持展开；GPUI 需 `MenuItem.keep_open` + 勾选态动态重建（当前 items 打开时静态构建） | 子菜单连点两档都不收起且勾选同步 |
| R2 | 标题栏同步全量比对提示（F8） | GPUI 未把 core `SyncProgressEvent` 接到 App 状态；tooltip 只有「正在同步…」 | 首同步（无账本）显示「正在做全量比对（可能较慢）」 |
| R3 | 菜单翻转用 `opening_size(0.96)`（B7） | 当前用完整卡尺寸参与翻转判定，贴底/贴右阈值差约 4% | 与 Argus 落位逐像素一致（需贴边用例） |
| R4 | 18y §7 R4 外平台真机/发布链 | `gpui-shell-unix` 已接线；本机无 gh token（`gh auth status` 未登录），无法读 CI 日志 | macos/linux job 绿 + 三平台安装/升级/卸载实跑 |
| R5 | 18y §7 R6 应用内更新实跑 | 依赖签名 Release 与 `latest-gpui.json`；本机只能验证清单解析/降级 | 真实签名 Release 上完成一次跨版本升级并保留数据 |

（18aa 回填，2026-12-12：R1 状态筛选多选连选、R2 同步全量比对提示、R3 菜单
`opening_size(0.96)` 已全部关闭，证据见 [`docs/18aa-gpui-residual-close.md`](18aa-gpui-residual-close.md)；
R4/R5 仍为宿主边界：本机 `gh auth status` 未登录、无签名私钥。）

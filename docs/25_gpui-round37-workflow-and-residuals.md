# 25 GPUI 第 37 轮：主路径工作流回归与 P2 性能长尾收口（2026-12-16）

> 触发：用户要求执行完整端到端 GPUI 开发任务：代码限定 `apps/desktop-gpui`、技术栈保持
> GPUI + GPUI Kit、UI/交互以本地 Argus 为 1:1 基准、功能面与发版流程对齐 Tauri、
> 先出分阶段原子计划、每步独立提交并合并 `main`，最终交付可运行版本。
>
> 口径继承 `docs/24`、`docs/22`、`docs/18aj`：信息架构与功能面取 Tauri，共享组件几何/材质/
> 动效取 Argus；`docs/18o §2.3`、`docs/18ab §8` 已登记的有意差异与宿主边界不重复施工。
> 本轮只收口本机可验证的真实缺口，不把宿主边界写成已完成。

## 0. 完成判据（Oracle）

| # | 判据 | 验证方式 |
| --- | --- | --- |
| G37-1 | 编译/静态检查全绿 | `build_gpui.bat check --bins --examples`、`clippy --lib -- -D warnings`、`cargo fmt --check` 退出码 0 |
| G37-2 | 主路径工作流可回归 | 新增 `tests/workflow.rs`（创建/完成/取消完成/删除/恢复/彻底删除 + 同步配置 + 备份导出/恢复），`build_gpui.bat test --test workflow` 两次全绿 |
| G37-3 | 既有测试不退化 | `build_gpui.bat test --test pure_logic` 两次 ≥138 passed；`build_gpui.bat test --features ui-test --test ui_behavior` 5 passed |
| G37-4 | 性能长尾有证据 | 周回顾处置不再整桶 clone+filter；详情标签/提醒菜单点击时构建；保存筛选条件缓存内 Rc 共享（编译 + 纯逻辑/定向用例 + 源码锚点） |
| G37-5 | 门禁覆盖新增链路 | `parity-report.mjs` 校验 CI 工作流测试步骤与 `tests/workflow.rs` 锚点；CI Windows/Unix 均接 `workflow` 测试 |
| G37-6 | 文档/Git 收口 | 本文件落地记录、`docs/22`、`CHANGELOG`、`docs/README`、账本一致；每批独立 commit 并 `--no-ff` 合并 `main`，`main` 可运行 |

## 1. 基线（2026-12-16，HEAD `6092093e`）

| 项 | 结果 |
| --- | --- |
| 工作区 | `main` 干净 |
| `build_gpui.bat check --bins --examples` | 退出码 0（热缓存 2.78s） |
| `pure_logic` | 138 passed（`tests/pure_logic.rs` 138 个 `#[test]`） |
| `ui_behavior` | 5 passed（按钮 Enter/Space、菜单键盘/子菜单/Esc、Select 键盘） |
| `parity-report.mjs` | `PARITY_REPORT_OK（11/11）` |
| `gpui-parity.mjs` | `GPUI_PARITY_OK`（131 项；Tauri 独有 30 白名单 30 / GPUI 独有 13 白名单 13） |

## 2. 差距审计（本机可闭环项）

| # | 档 | 缺口 | 证据 | 处置 |
| --- | --- | --- | --- | --- |
| R37-1 | P1 | GPUI 无主路径工作流回归：`ui_behavior` 只覆盖 5 条原语交互，创建/完成/删除/恢复/彻底删除与同步配置/备份仅靠 core 集成测试，GPUI `service.rs` 包装层与快照收敛无回归。 | `docs/22 §6` P1-4/P1-6；`tests/ui_behavior.rs`；`service.rs` 的 `mod tests` 只在 lib test 编译（CI 不跑），且仅覆盖启动/解锁两条。 | 新增 `tests/workflow.rs`：用临时明文库驱动 `service::*` 与 `load_snapshot`，覆盖任务全生命周期、同步配置读写（空密码沿用）、备份导出→改动库→导入恢复；CI 双平台 job 接步骤，`parity-report` 加锚点。 |
| R37-2 | P2 | 周回顾 `current_list_shared` 每次处置把整桶 `clone().into_iter().filter().collect()`，`refresh_remaining` 再次全桶遍历。 | `views/weekly_review.rs:245-281`；`docs/18x` P12 / `docs/18y` N6 登记。 | 处置时从桶就地 `retain` 摘除已处理 id（不 clone 整桶）、剩余数增量归零/按桶长 O(1) 求和；当前步骤列表缓存仅在命中同键时复用，桶已摘除后无需再 filter；补纯逻辑/行为校验。 |
| R37-3 | P2 | 详情「+ 标签」与「添加提醒」菜单每帧急切构建全部菜单项（标签全表逐项克隆 + 提醒相对档计算）。 | `views/detail.rs:3809-3984`；`docs/18y` N7 登记。 | 复用 `value_button` 的惰性 builder 模式：新增 `menu_button_lazy`，点击时才用最新状态构建 `Vec<OrbitMenuItem>`；标签/提醒两处改惰性构建。 |
| R37-4 | P2 | 保存筛选条件 `parsed_saved_filters` 虽按 `snapshot_rev` 缓存，但侧栏每行 `.iter().cloned()` 每帧克隆 `Option<SavedFilterConditions>` 内部字符串/Vec。 | `app/queries.rs:717-741`、`app/sidebar.rs:84/148-150/1027`；`docs/18x` P14 登记。 | 缓存值改为 `Rc<SavedFilterConditions>`（`None` 表示损坏），侧栏/rail 只克隆 Rc；点击应用时才解引用克隆给既有 `apply_saved_filter`。 |

> 不重复施工项：`docs/18ab §8` 宿主边界（真实签名升级、mac/Linux 真机、NVDA/VoiceOver/Orca、
> 175% DPI 矩阵）与 `docs/20` 官方 gpui 0.3.0 绘制期变换边界；不把「本机无法验证」写成已关闭。

## 3. 阶段计划（原子节点）

| 批次 | 节点 | 内容 | 交付标准 / 验收条件 | 预估 |
| --- | --- | --- | --- | --- |
| S0 | 计划与审计入库 | 复验基线；本文件 + README 索引 + 账本入库 | 文档可索引；独立 commit `--no-ff` 合并 `main` | 0.2h |
| S1 | 主路径工作流回归 | 新增 `tests/workflow.rs`（任务全生命周期 / 同步配置 / 备份导出导入）；CI 双平台 job 增加 workflow 步骤；`parity-report` 增工作流锚点（11→12 项） | `check`/`clippy`/`fmt` 0；`workflow` 两次全绿；`parity-report` 12/12 | 1.0h |
| S2 | 性能长尾三处 | 周回顾桶就地摘除与 O(1) 剩余；详情标签/提醒菜单惰性 builder；保存筛选条件 Rc 缓存 | `check`/`clippy`/`fmt` 0；`pure_logic` 只增；相关定向用例/源码锚点通过 | 1.0h |
| S3 | 文档与对齐报告 | 回写 `docs/25 §4/§5`、`docs/22`、`CHANGELOG`、AGENTS 当前状态源（如需要）、账本 | 文档链一致；独立 commit | 0.3h |
| S4 | 终验与合并 | `check`、`clippy`、`fmt`、`pure_logic` ×2、`workflow` ×2、`ui_behavior`、`parity-report`、`gpui-parity`、`ui-entry-parity`、`audit-unbounded`、`gpui-gate`、debug/release 构建与几何门禁（按本机缓存条件） | G37-1–G37-6 全绿；证据回填；`main` 可运行 | 1.5h |

## 4. 落地记录

| 批次 | 提交 | 内容 | 验证 |
| --- | --- | --- | --- |
| S0 | `aaa0f2a1`（合并 `e091e467`） | 基线复验 + 第 37 轮计划/审计入库 | 见 §1 |
| S1 | `077b69c9`（合并 `7785915d`） | 主路径工作流回归 `tests/workflow.rs`（3 例）+ CI 双平台步骤 + `parity-report` workflow 锚点（11→12 项） | `workflow` **3 passed ×2**；`parity-report` 12/12；fmt 0 |
| S2 | `9ba8ca5a`（合并 `2f343a45`） | 周回顾桶 Rc 就地摘除 + 详情标签/提醒菜单惰性构建 + 保存筛选条件 Rc 缓存；新增纯逻辑用例 | `check`/`clippy`/`fmt` 0；`pure_logic` **139 passed**；`workflow` 3 passed |
| S3 | `032595db`（合并 `13159c78`） | 回写 `docs/25` / `docs/22 §12` / `docs/README` / `AGENTS` / `CHANGELOG` / 账本；`parity-report` docs 校验纳入 25 | `parity-report` 12/12；文档链一致 |
| S4 | 本批 | 全量终验：静态/测试×2/门禁/几何/debug+release 构建/NSIS 安装包；证据见 §5 | 全部 exit 0；`workflow` 3 ×2、`pure_logic` 139 ×2、几何 ×2（debug+release）、`INSTALLER_OK` |

## 5. 终验证据

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check --bins --examples` | 退出码 0（4.57s） |
| `build_gpui.bat clippy --lib -- -D warnings` | 退出码 0（4.81s） |
| `cargo fmt --check` | 退出码 0 |
| `build_gpui.bat test --test pure_logic -- --test-threads=1` ×2 | **139 passed / 0 failed**（1.21s / 1.27s；较第 36 轮 +1 条） |
| `build_gpui.bat test --test workflow` ×2 | **3 passed / 0 failed**（0.68s / 0.70s） |
| `build_gpui.bat test --features ui-test --test ui_behavior` | **5 passed / 0 failed**（0.03s） |
| `node apps/desktop-gpui/scripts/parity-report.mjs` | `PARITY_REPORT_OK（12/12）`（复跑两遍；新增 workflow 锚点） |
| `node perf-metrics/gpui-parity.mjs` | `GPUI_PARITY_OK`（131 项；Tauri 独有 30 白名单 30 / GPUI 独有 13 白名单 13） |
| `node perf-metrics/ui-entry-parity.mjs` | `UI_ENTRY_PARITY_OK`（设置 13 / 顶层路由 5 / 共享键 20） |
| `node perf-metrics/cross-shell-geometry.mjs` | `CROSS_SHELL_GEOMETRY_OK（10 项 × GPUI/Rune）` |
| `node perf-metrics/audit-unbounded.mjs --gate` | 命中 0 处 / 0 组 |
| `node perf-metrics/gpui-gate.mjs --gate` | `GPUI_GATE_OK（12 项）`；20k 600ms/120MB · 50k 312.5ms/119.2MB · 100k 180MB/0.4ms · p95 0.49ms · 隐藏 91.8MB/46ms |
| `node perf-metrics/oss-parity.mjs --gate` | 清单 129 条 / 直接依赖 130 条，通过 |
| `node scripts/bump-version.mjs --check` | `VERSION_SYNC_OK: 0.1.4` |
| `pnpm typecheck` | 退出码 0 |
| debug 构建 | `build_gpui.bat build` 退出码 0（1m23s） |
| debug 几何门禁 ×2 | `node scripts/check-geometry.mjs target/debug/orbit-gpui.exe`：`1280×832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34` |
| release 构建 | `build_gpui.bat build --release --locked` 退出码 0（12m05s）；`target/release/orbit-gpui.exe` **62,351,360 B**，sha256 `d3acdec0aa58e713…` |
| release 几何门禁 ×2 | `node scripts/check-geometry.mjs target/release/orbit-gpui.exe` 两次全等：`1280×832 / 48 / 32 / 31 / 184 / 348 / 30 / 30 / 34` |
| NSIS 安装包 | `scripts/build-installer.ps1` → `INSTALLER_OK`：`Orbit-GPUI_0.1.4_x64-setup.exe` **14,489,745 B**（13.8MiB，低于 15MiB 门禁）；`AUTHENTICODE_SKIP`（本机无证书） |
| 发版守护测试边界 | 未重跑 `release-workflow/release-consistency` vitest：本机 `node_modules` 缺 vitest 包文件（`pnpm exec vitest` 报 not found）；本轮未改版本清单或 release workflow，`parity-report` 的 version/release/installer/updater/engine 锚点均通过 |

> 宿主边界与未做项：真实签名 Release 跨版本升级、mac/Linux 真机、NVDA/VoiceOver/Orca、175% DPI 矩阵仍见 §6；
> 主路径工作流走 GPUI `service.rs` + `load_snapshot` 真数据库链路，不引入 WebDriver；
> 官方 gpui 0.3.0 无全局 RTL 布局方向接口，滚动条方向开关默认 false 仅保留纯函数几何验证。

## 6. 宿主边界（不宣称完成）

沿用 `docs/18ab §8` 与 `docs/22 §6`：
- 真实签名 Release `vN-1→vN` 应用内升级：本机无 updater 私钥、GitHub Release 无 GPUI 资产，不伪造；
- macOS/Linux 安装/IME/读屏/托盘真机与 175% DPI 矩阵：本机无对应宿主；
- NVDA/VoiceOver/Orca 读屏软件实机：本机未安装；
- 官方 GPUI 0.3.0 无任意子树绘制期变换：对话框缩放仅保留 opacity，页面/行 FLIP 与列拖拽用相对偏移近似（`docs/20`）。
- 主路径工作流回归走 GPUI `service.rs` + `load_snapshot` 的真实数据库链路，不引入 WebDriver；UI 点击到屏仍由既有截图钩子/几何探针与 `ui_behavior` 原语键盘用例覆盖。

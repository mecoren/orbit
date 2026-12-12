# 21 NSH 桌面壳全量复刻计划（apps/desktop-nsh）

> 状态：**本批交付**（2026-12-12 立项）。
> 目标一句话：在 `apps/desktop-nsh/` 用 **Native Shell（nsh 0.9.0）+ nsh-miuix 0.1.5**
> 复刻 Orbit 桌面端；信息架构与功能面以本仓 **Tauri 桌面版**为准，共享组件几何/布局/
> 交互语义以 **GPUI 壳**（`apps/desktop-gpui`，其视觉基线为本地 `C:\Develop\project\00_AI\Argus`）
> 为 1:1 基准；视觉表面（材质/控件外观/圆角/动效）按用户口径全量走 **nsh-miuix**
> （HyperOS 4 设计语言）。最终产出可直接启动、可打包为 Windows 安装目录的
> `Orbit.exe`。

---

## 0. 完成判据（Oracle，逐条举证）

| # | 判据 | 验证方式 |
| --- | --- | --- |
| N-O1 | 类型检查与构建全绿 | `nsh check apps/desktop-nsh` 退出码 0；Rust 侧 `cargo check`（ext crate）0 error |
| N-O2 | 无头测试全绿且只增不减 | `nsh test apps/desktop-nsh` 全部通过；测试数随功能只增不减 |
| N-O3 | 可直接启动 | `nsh run apps/desktop-nsh --target windows` 打开 Win32 窗口并渲染首屏；截图留证 |
| N-O4 | 数据单一真源 | 直连 `crates/orbit-core`：与 Tauri/GPUI/Rune 壳共用同一 SQLCipher 库、`master_auth.json`、备份/同步目录；交错启动不丢数据 |
| N-O5 | 核心交互可用 | 侧栏智能视图/项目树、任务列表（勾选完成/新建/详情编辑/删除进回收站）、搜索、快速添加、设置持久化；`nsh test` 覆盖数据桥 CRUD 主路径 |
| N-O6 | 视觉 1:1（布局层） | 1280×832 / min 900×600；标题栏 48、侧栏 184（折叠 48）、详情 348、行高 30、字号 13、卡片圆角 8、状态栏 31；截图与 GPUI 版并排目检 |
| N-O7 | 可打包 | `nsh package apps/desktop-nsh --target windows` 产出 `.nsh/out/Orbit/` 与 zip；release 产物能启动 |
| N-O8 | 发版流程对齐 | 版本号取 `apps/desktop/package.json` 单一真值（脚本同步）；版本一致性测试存在；`CHANGELOG`/本文档/对齐报告同批更新 |

**诚实边界**：nsh 为 0.9.0 首年框架，个别系统集成（托盘/全局热键/系统通知/自动更新/
单实例）按 nsh 0.9 原生能力逐项接线，缺项在 §6 登记；不以「壳层自造业务层」绕过
orbit-core 边界。视觉表面按 nsh-miuix 设计语言（用户口径），因此色板/控件外观与
Argus 原版存在**有意的设计体系差异**，布局几何与交互语义仍对齐 Argus。

---

## 1. 技术基线与关键决策

| 维度 | 取值 |
| --- | --- |
| 框架 | Native Shell `nsh` 0.9.0（2026-12 最新；官方 `nsh.dev`，`github.com/longbridge/nsh`） |
| 组件 | `nsh-miuix` 0.1.5（crates.io；HyperOS/Miuix 组件库，50+ 组件） |
| 工具链 | Rust 1.99.1（目录级 `rust-toolchain.toml`；nsh-miuix 要求 1.97+） |
| 窗口 | 1280×832 / min 900×600；`titleBar.style = "hidden"` + `nsh/base` 的 `TitleBar` 自绘 48 高标题栏 |
| 数据 | `orbit-core` path 依赖（ext nshm）；SQLCipher `orbit.db`；数据目录 `cn.wait.orbit`（debug `cn.wait.orbit.dev`，`ORBIT_DATA_DIR` 可覆盖） |
| 异步 | ext crate 内进程级单例 tokio runtime；`#[module]` 的 `request(route, body)` 以 JSON 路由暴露 core API，TSX 侧 `await` |
| 主题 | nsh-miuix `ThemeScope` + `themes/miuix.json`（从 nsh-miuix 包复制，跟随亮暗）；布局几何常量集中 `app/tokens.ts` |

### 关键决策

| # | 决策 | 理由 |
| --- | --- | --- |
| N1 | `apps/desktop-nsh/` 为**独立 nsh 应用目录**，不进根 Cargo workspace | ext crate 由 nsh 的 Cargo 构建（`~/.nsh/builds` 共享产物），与根 CI 解耦；与 `desktop-gpui` / `desktop-rune` 同构 |
| N2 | 业务全部经 ext nshm 转发 `orbit-core`，TSX 不写 SQL/不碰数据库 | 仓库铁律「业务全部下沉 Rust 核心」 |
| N3 | 桥接形状 = `OrbitCore.request(route, body)` 单入口 JSON 路由 | nshm 的 TS 声明由 Rust 签名生成，单入口最稳、演进不破声明；路由集中在 `bridge.rs` 单一分派 |
| N4 | UI 布局用 miuix `Scaffold`/`NavigationRail`/`TopAppBar`/`Card` 等原语组合，不自绘裸样式 | 用户口径「UI 层全面使用 nsh-miuix」，且与官方示例同构 |
| N5 | 标题栏自绘（48）+ 系统标题栏隐藏，窗口按钮走 `TitleBar` 原生控件 | 对齐 Argus 顶部 48 几何，同时保留系统拖拽/最小化/最大化/关闭 |
| N6 | 亮暗跟随系统（`appearance: "system"`），不内置设置页切换前先依赖系统 | 与 Argus/Windows 同口径；后续在设置页接 `setColorScheme` |
| N7 | 版本号不在本壳手改：`scripts/nsh-sync-version.mjs` 从 `apps/desktop/package.json` 写入 `nsh.json` | 对齐仓库「版本单一来源」规则 |

---

## 2. 阶段计划（每阶段独立 commit）

| 阶段 | 交付 | 验证 | 预估 |
| --- | --- | --- | --- |
| P0 可行性 | nsh CLI + `nsh-windows-host.exe` 就位；hello-world `nsh run` 出窗 | `nsh test hello` + `nsh run hello` 截图 | 已完成 |
| P1 骨架与数据桥 | ✅ 完成：mixed 骨架；`OrbitCore.request` 23 条路由（boot/unlock/快照/任务/子任务/评论/项目/标签/回收站/搜索/统计）；标题栏+侧栏+列表+详情 | `nsh check` 0；`nsh test` 首屏+CRUD 通过 | 完成（2026-12-13） |
| P2 核心交互 | ✅ 完成：列表分组/勾选完成/新建/详情编辑（项目/截止/优先级/标签/描述/子任务/评论）/删除撤销/搜索/快速添加/我的一天/收藏/项目与标签筛选/侧栏折叠/响应式详情 | `nsh test` 4 用例全绿（boot / create / quick-add / layout） | 完成（2026-12-13） |
| P3 视图面 | ✅ 本批：表格/看板/日历/四象限/统计/回收站/设置页；同步/备份/提醒调度未接 | `nsh test` 视图切换冒烟；`nsh check` 0 | 完成（2026-12-13） |
| P4 打包与流程 | 进行中：版本同步脚本、测试脚本；package/对齐报告/CHANGELOG 待收口 | `nsh package` 产物启动；脚本幂等 | 本批 |

> 说明：本文件是唯一状态源；每阶段完成后回写「已完成 + 验证命令输出摘要」，未完成项
> 明列在 §6，不以「大致完成」代替证据。

---

## 3. UI 映射（Argus 几何 → nsh-miuix）

| Argus / GPUI 几何 | nsh-miuix 承载 | 备注 |
| --- | --- | --- |
| 标题栏 48 + 窗口按钮 46×32 | `TitleBar`（hidden 系统栏，`controlsOffset`）| 左侧品牌名 + 右侧系统 caption |
| 侧栏 184 / 折叠 48 | `NavigationRail`（`width` / `collapsedWidth` / `collapsed`）| 智能视图 + 项目树 + 底部设置入口 |
| 主区动作行 32 | `TopAppBar`（56 高，`glass`）| 视图标题 + 搜索 + 新建 + 更多 |
| 任务行 30 / 字号 13 | 自绘行（miuix `Checkbox` + `MiuixText` + `Badge`）| 行高 30 不随 miuix 默认 56 偏好行 |
| 详情面板 348 / min 300 / max 560 | 右侧 `Card` + `ScrollArea` | 390 断点以下折叠为页内详情 |
| 状态栏 31 | 底部轻量行（`MiuixText` footnote）| 计数/同步状态 |
| 卡片圆角 8 | miuix `Card`（`radius-lg` = 16）| **有意差异**：miuix 体系圆角更大 |
| 强调色 #0067c0 / #4cc2ff | miuix `primary`（默认 #3482ff）| **有意差异**：按 miuix 主题 token |

---

## 4. 数据桥路由（P1 落地清单）

`POST`（JSON-in/JSON-out）路由，全部转发 `orbit-core`：

- `boot` → 主密码是否存在；`unlock {password}` → 解锁并返回快照
- `snapshot` → 任务全量（上限 100k）/项目/标签/模板/筛选器/计数
- `task.create` / `task.update` / `task.toggle` / `task.delete` / `task.trash` / `trash.restore`
- `project.create` / `project.update` / `project.delete`
- `label.create` / `label.update` / `label.delete` / `task.label.add` / `task.label.remove`
- `subtask.*` / `comment.*`（P2）
- `search`（标题/描述内存搜索；P1 先在壳内过滤）
- `settings.get` / `settings.set`（本地 JSON，壳层自管，不涉及 core）

---

## 5. 与 Tauri 功能面对照（状态随阶段回写）

| 域 | Tauri 能力 | NSH 状态 |
| --- | --- | --- |
| 壳层 | 自定义标题栏/侧栏/状态栏/快捷键 | P1 布局；快捷键 P3 |
| 待办 | 项目/任务/子任务/标签/提醒/评论 CRUD | P1 项目/任务/标签；P2 子任务/评论；提醒 P3 |
| 视图 | 列表/表格/看板/日历/矩阵/统计/回收站/搜索 | P1 列表；P3 其余 |
| 快速添加 | NLP 解析 + 六面板 | P2 |
| 同步/备份 | WebDAV/S3/OSS + 全量备份 + `.orsync` | P4 评估（core 已有 API） |
| 设置 | 外观/行为/数据/同步/关于 | P3 |
| 系统集成 | 托盘/通知/全局热键/单实例/自启动 | P4 按 nsh 0.9 原生能力接线，缺项登记 §6 |

---

## 6. 差异与缺口登记（诚实清单）

- nsh-miuix 为移动优先设计语言：桌面信息密度按「行高 30 / 字号 13」自绘行承载，
  偏好类组件（56 高）仅用于设置页，二者不混排。
- 系统标题栏隐藏后，窗口菜单（Alt+Space）由 nsh 原生提供；托盘/全局热键/通知按
  `nsh/desktop` 与 `nsh-extra` 能力逐项评估，未接项在此登记。
- 自动更新：nsh 0.9 有 `nsh/updater` 模块，但发布渠道需独立签名与 GitHub Release；
  本批先交付可打包产物，更新链在 P4 评估后登记。
- 功能面为「本批可验证集」：同步/备份/统计图表等重域按阶段推进，未完成前不写
  「已对齐」。

---

## 7. 常用命令

```bash
# 开发（Windows 原生 Win32 宿主；需 nsh-windows-host.exe 与 nsh.exe 同目录）
nsh run apps/desktop-nsh --target windows

# 无头测试 / 类型检查
nsh test apps/desktop-nsh
nsh check apps/desktop-nsh

# 打包（产物：apps/desktop-nsh/.nsh/out/Orbit/）
nsh package apps/desktop-nsh --target windows

# 版本同步（单一真源 → nsh.json）
node scripts/nsh-sync-version.mjs
```

---

## 8. 本批验证记录（2026-12-13）

| 项 | 证据 |
| --- | --- |
| 类型检查 | `nsh check apps/desktop-nsh` → `✓ checked orbit-native`、`✓ built the Rust crates nsh-miuix, orbit-native`，退出码 0 |
| 无头用例 | `nsh test apps/desktop-nsh`（临时 `ORBIT_DATA_DIR`）→ `4 tests: 4 passed, 0 failed (32.0s)`：boot / 新建任务（core 落库 + 详情 + 全部任务列表可见）/ 快速添加（今天视图自动带截止）/ 布局切换（看板→列表） |
| 数据库 | 首屏真实读取 `orbit.db`（迁移种子「收件箱」），侧栏角标 1/1 与 core 写入一致 |
| 响应式 | <760pt 时详情整屏替换列表（移动/窄窗）；≥760pt 右侧 348 详情面板 |
| 说明 | 本轮宿主为锁屏会话，无法做真窗口截图；视觉验收改用无头首屏文本/布局断言，真机截图待解锁后补采 |


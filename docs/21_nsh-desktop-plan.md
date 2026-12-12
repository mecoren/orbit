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

> **环境注记（2026-12-13）**：本轮宿主处于锁屏会话，真窗口截图不可采；N-O3/N-O6 的
> 视觉证据以 `nsh test` 首屏/布局断言 + 打包进程冒烟替代，解锁后补采并回写 §8。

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
| P1 骨架与数据桥 | ✅ 完成：mixed 骨架；`OrbitCore.request` 35 条路由（boot/unlock/快照/任务/子任务/评论/项目/标签/回收站/搜索/统计）；标题栏+侧栏+列表+详情 | `nsh check` 0；`nsh test` 首屏+CRUD 通过 | 完成（2026-12-13） |
| P2 核心交互 | ✅ 完成：列表分组/勾选完成/新建/详情编辑（项目/截止/优先级/标签/描述/子任务/评论）/删除撤销/搜索/快速添加/我的一天/收藏/项目与标签筛选/侧栏折叠/响应式详情 | `nsh test` 6 用例全绿（boot / create / quick-add / layout / project / 改标题） | 完成（2026-12-13） |
| P3 视图面 | ✅ 本批：表格/看板/日历/四象限/统计/回收站/设置页；同步/备份/提醒调度未接 | `nsh test` 视图切换冒烟；`nsh check` 0 | 完成（2026-12-13） |
| P4 打包与流程 | ✅ 完成：`sync-version --check`、`package-windows`、`smoke-packaged`；Windows 产物 `Orbit.exe` + `Orbit.zip` + `.iss`（未装 Inno Setup） | 产物启动冒烟 `ORBIT_NSH_SMOKE_OK`；版本一致性 `NSH_VERSION_OK 0.1.4` | 完成（2026-12-13） |

> 说明：本文件是唯一状态源；每阶段完成后回写「已完成 + 验证命令输出摘要」，未完成项
> 明列在 §6，不以「大致完成」代替证据。

---

## 3. UI 映射（Argus 几何 → nsh-miuix）

| Argus / GPUI 几何 | nsh-miuix 承载 | 备注 |
| --- | --- | --- |
| 标题栏 48 + 窗口按钮 46×32 | `TitleBar`（hidden 系统栏，`controlsOffset`）| 左侧品牌名 + 右侧系统 caption |
| 侧栏 184 / 折叠 48 | `NavigationRail`（`width` / `collapsedWidth` / `collapsed`）| 智能视图 + 项目树 + 底部设置入口 |
| 主区动作行 32 | `TopAppBar`（56 高，`glass`）| 视图标题 + 搜索 + 新建 + 更多 |
| 任务行 30 / 字号 13 | 自绘行（miuix `Checkbox` + `MiuixText` + `Badge`）| 实际两行 40（标题 + 元信息），字号 13；不随 miuix 56 偏好行 |
| 详情面板 348 / min 300 / max 560 | 右侧 `Card` + `ScrollArea` | 390 断点以下折叠为页内详情 |
| 状态栏 31 | ⛔ 本批未接 | 计数在侧栏角标；同步状态待同步域接线 |
| 卡片圆角 8 | miuix `Card`（`radius-lg` = 16）| **有意差异**：miuix 体系圆角更大 |
| 强调色 #0067c0 / #4cc2ff | miuix `primary`（默认 #3482ff）| **有意差异**：按 miuix 主题 token |

---

## 4. 数据桥路由（P1 落地清单）

`POST`（JSON-in/JSON-out）路由，全部转发 `orbit-core`（35 条）：

- `boot` / `unlock` / `snapshot` / `app.info`
- `task.create` / `task.update` / `task.complete` / `task.uncomplete` / `task.delete` /
  `task.get` / `task.detail` / `task.duplicate` / `task.position` / `task.list`
- `subtask.create` / `subtask.update` / `subtask.toggle` / `subtask.delete` / `subtask.promote`
- `comment.create` / `comment.delete`
- `project.create` / `project.update` / `project.delete`
- `label.create` / `label.update` / `label.delete` / `task.label.add` / `task.label.remove`
- `trash.list` / `trash.restore` / `trash.purge` / `trash.empty`
- `search` / `stats.aggregate`

---

## 5. 与 Tauri 功能面对照

逐项状态与证据见 §9.1（本表不再维护第二份，避免两处漂移）。一句话：
任务/子任务/评论/标签/项目的读写与列表/表格/看板/日历/四象限/统计/回收站/设置
已接；提醒（编辑与调度）、附件、导入导出、同步/备份、系统集成、更新链未接。

---

## 6. 差异与缺口登记（诚实清单）

- nsh-miuix 为移动优先设计语言：桌面信息密度按「两行 40 / 字号 13」自绘行承载，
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

# 打包（产物：apps/desktop-nsh/.nsh/out/Orbit/；装 Inno Setup 6 时另出 -setup.exe）
nsh package apps/desktop-nsh --target windows
node apps/desktop-nsh/scripts/package-windows.mjs   # 先校验版本再打包

# 版本同步（单一真源 → nsh.json）
node scripts/nsh-sync-version.mjs
```

---

## 8. 本批验证记录（2026-12-13）

| 项 | 证据 |
| --- | --- |
| 类型检查 | `nsh check apps/desktop-nsh` → `✓ checked orbit-native`、`✓ built the Rust crates nsh-miuix, orbit-native`，退出码 0 |
| 无头用例 | `node apps/desktop-nsh/scripts/test.mjs`（临时 `ORBIT_DATA_DIR`）→ `6 tests: 6 passed, 0 failed (15.5s)`：boot / 新建任务（core 落库 + 详情 + 全部任务列表可见）/ 快速添加（今天视图自动带截止）/ 布局切换（看板→列表）/ 侧栏新建项目 / 详情改标题 |
| 数据库 | 首屏真实读取 `orbit.db`（迁移种子「收件箱」），侧栏角标 1/1 与 core 写入一致 |
| 响应式 | <760pt 时详情整屏替换列表（移动/窄窗）；≥760pt 右侧 348 详情面板 |
| 打包 | `nsh package apps/desktop-nsh --target windows` → `✓ built the release runner for Windows (25m 42s)` / `✓ packaged .nsh\out\Orbit and .nsh\out\Orbit.zip`；产物含 `Orbit.exe`、`nsh/bundle.nshc`、`nsh/app.json`、`nsh/icon.ico`、`Orbit.iss` |
| 产物冒烟 | `node apps/desktop-nsh/scripts/smoke-packaged.mjs` → `ORBIT_NSH_SMOKE_OK pid=35652`（临时数据目录启动 8s 存活） |
| 重打包 | `node apps/desktop-nsh/scripts/package-windows.mjs`（TSX 改动后）→ runner 缓存命中 `3.3s`、`✓ packaged`；版本门禁先跑 `NSH_VERSION_OK 0.1.4` |
| 版本门禁 | `node apps/desktop-nsh/scripts/sync-version.mjs --check` → `NSH_VERSION_OK 0.1.4` |
| 说明 | 本轮宿主为锁屏会话，无法做真窗口截图；视觉验收改用无头首屏文本/布局断言 + 打包进程冒烟，真机截图待解锁后补采 |


---

## 9. 功能与流程对标检查报告（2026-12-13 首采）

状态口径：✅ 已接并有无头/类型证据 ｜ ◐ 部分（读或写一侧、或缺调度/系统接线） ｜ ⛔ 本批未接。
Tauri 能力清单取自 `apps/desktop/src-tauri/src/commands/`（46 个命令文件）与 `AGENTS.md` 功能面。

### 9.1 功能面对照

| 域 | Tauri 能力 | NSH 状态 | 证据 / 缺口 |
| --- | --- | --- | --- |
| 壳层 | 自绘标题栏 48、侧栏 184/48、窗口控制、Mica | ✅ 布局 + 隐藏系统标题栏 + `TitleBar` 让位 caption | 无 Mica（Win32 后端不提供），背景为主题实色 |
| 壳层 | 全局快捷键 / 托盘 / 单实例 / 自启动 | ⛔ | nsh/desktop 有 tray/shortcut/singleInstance 能力，本批未接 |
| 任务 | 任务 CRUD、完成引擎（重复推进） | ✅ | `task.create/update/complete/uncomplete/delete/duplicate/position` |
| 任务 | 子任务树、评论、标签关联、收藏、我的一天 | ✅ | 详情面板读写；`subtask.*`/`comment.*`/`task.label.*` |
| 任务 | 提醒（多档/持续/到期调度） | ◐ 只读投影 | `snapshot.taskReminders` 已携带；无提醒编辑 UI 与后台调度 |
| 任务 | 重复规则编辑（weekly/monthly/end） | ◐ 引擎已接 | 完成时由 core 推进下一实例；无规则编辑弹层 |
| 任务 | 附件（内容寻址/预览/粘贴） | ⛔ | 本批未接 `asset_*` |
| 任务 | 模板 / 保存筛选器 | ◐ 只读 | 快照已加载；无管理 UI |
| 视图 | 列表（分组/排序/搜索/快速添加） | ✅ | 分组逾期/今天/之后/无日期；内存搜索；快速添加 |
| 视图 | 表格 / 看板 / 日历 / 四象限 | ✅ 首版 | 表格四列；看板按状态三列；日历月网格；四象限 2×2 |
| 视图 | 统计仪表盘 / 热力图 | ◐ 基础 | 计数卡 + 完成率；未接 `stats.aggregate` 年度图 |
| 视图 | 回收站（保留期/恢复/彻底删除/清空） | ✅ | `trash.list/restore/purge/empty` + 删除撤销轻提示 |
| 项目 | 项目创建/归档/删除/颜色/父子文件夹 | ◐ 创建/颜色 | 快照含父子关系；归档/删除/拖拽 UI 未接 |
| 标签 | 标签创建/改名/删除/应用到任务 | ◐ 应用到任务 | 详情可勾选挂载；无标签管理页 |
| 主密码 | 加密库解锁 | ✅ | 启动检测 `master_auth.json` → 解锁页 → SQLCipher |
| 同步/备份 | WebDAV/S3/OSS + 全量备份 + `.orsync` | ⛔ | core API 已具备，本批未接 UI/调度 |
| 导入导出 | CSV / ICS / 明文导出 | ⛔ | 本批未接 |
| 设置 | 外观/字号/字重/强调色/数据目录/关于 | ◐ 数据目录/关于/折叠/已完成 | 字号/字重/强调色/主题切换未接 |
| 系统 | 通知/通知历史/角标/小组件 | ⛔ | nsh 通知能力未接线 |
| 更新 | 应用内检查更新 / 签名更新链 | ⛔ | nsh/updater 需独立发布通道，本批只交付可打包产物 |

### 9.2 发版流程对照

| 环节 | Tauri 口径 | NSH 状态 |
| --- | --- | --- |
| 版本单一真源 | `apps/desktop/package.json` + `pnpm bump` 六处清单 | ✅ `scripts/sync-version.mjs`（`--check` 可门禁） |
| 更新日志 | `CHANGELOG.md` + `models/changelog/data.rs` | ✅ CHANGELOG 已补；应用内日志/关于页读取 core 同源数据（未单独接关于页日志 UI） |
| 构建校验 | typecheck/vitest/e2e/cargo/内存门禁 | ◐ `nsh check` + `nsh test` 已绿；未纳入 CI job |
| 多平台打包 | Tauri bundle（NSIS/dmg/AppImage） | ◐ `nsh package --target windows`；macOS/Linux 需对应宿主 |
| 安装器 | NSIS 签名 + 升级替换 | ◐ nsh 生成 Inno Setup 脚本（本机未装 Inno Setup 时只出目录/zip） |
| 发布/灰度/回滚 | GitHub Release + `latest.json` + 签名 | ⛔ 未接（nsh 0.9 updater 需另建通道） |
| 对齐报告 | 定期输出功能/流程差集 | ✅ 本节；后续批次更新状态 |

### 9.3 结论

- 本批已交付「可运行、可写入真实 orbit-core 数据、可无头回归」的桌面壳首版；
  **不宣称功能全对齐**——§9.1 的 ◐/⛔ 项即差距清单。
- 视觉表面按 nsh-miuix 设计语言（用户口径），与 Argus 原版存在有意的控件/色板差异；
  布局几何（标题栏/侧栏/详情/行高/字号）按 §3 对齐。
- 后续优先级：提醒编辑与调度 → 同步/备份设置页 → 标签/项目/模板/筛选器管理 →
  附件与导入导出 → 托盘/通知/更新链 → CI 门禁。

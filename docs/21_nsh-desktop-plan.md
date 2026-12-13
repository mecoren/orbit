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
| P3 视图面 | ✅ 表格/看板/日历/四象限/统计（aggregate 热力图）/回收站/设置页；提醒编辑+20s 轮询、同步/备份、导入导出、附件、托盘/通知已接（2026-12-13 第二批） | `nsh test` 12/12；`nsh check` 0；`nsh-parity` 0 | 完成（2026-12-13） |
| P4 打包与流程 | ✅ 完成：`sync-version --check`、`package-windows`、`smoke-packaged`；Windows 产物 `Orbit.exe` + `Orbit.zip` + `.iss`（未装 Inno Setup） | 产物启动冒烟 `ORBIT_NSH_SMOKE_OK`；版本一致性 `NSH_VERSION_OK 0.1.4` | 完成（2026-12-13） |

> 说明：本文件是唯一状态源；每阶段完成后回写「已完成 + 验证命令输出摘要」，未完成项
> 明列在 §6，不以「大致完成」代替证据。

---

## 3. UI 映射（Argus 几何 → nsh-miuix）

| Argus / GPUI 几何 | nsh-miuix 承载 | 备注 |
| --- | --- | --- |
| 标题栏 48 + 窗口按钮 46×32 | `TitleBar`（hidden 系统栏，`controlsOffset`）| 左侧品牌名 + 右侧系统 caption |
| 侧栏 184 / 折叠 48 | `NavigationRail`（官方 250 宽 / 折叠 64，三档断点见 §11）| 智能视图 + 项目树/标签树 + 底部统计·回收站·设置入口 |
| 主区动作行 32 | `TopAppBar`（56 高，`glass`）| 视图标题 + 搜索 + 新建 + 更多 |
| 任务行 30 / 字号 13 | 自绘行（miuix `Checkbox` + `MiuixText` + `Badge`）| 实际两行 40（标题 + 元信息），字号 13；不随 miuix 56 偏好行 |
| 详情面板 348 / min 300 / max 560 | 右侧 `Card` + `ScrollArea` | 390 断点以下折叠为页内详情 |
| 状态栏 31 | ⛔ 本批未接 | 计数在侧栏角标；同步状态待同步域接线 |
| 卡片圆角 8 | miuix `Card`（`radius-lg` = 16）| **有意差异**：miuix 体系圆角更大 |
| 强调色 #0067c0 / #4cc2ff | miuix `primary`（默认 #3482ff）| **有意差异**：按 miuix 主题 token |

---

## 4. 数据桥路由

`POST`（JSON-in/JSON-out）路由，全部转发 `orbit-core`（单一分派
`ext/orbit-native/src/service.rs`；新增路由必须同步本节与 `nsh-parity` 白名单）：

- 启动/快照：`boot` / `unlock` / `snapshot` / `app.info`
- 任务：`task.create` / `task.update` / `task.complete` / `task.uncomplete` / `task.delete` /
  `task.get` / `task.detail` / `task.duplicate` / `task.position` / `task.list`
- 子任务：`subtask.create` / `subtask.update` / `subtask.toggle` / `subtask.delete` / `subtask.promote`
- 评论：`comment.create` / `comment.delete`
- 提醒：`reminder.create` / `reminder.delete` / `reminder.poll` / `reminder.snooze`
- 附件：`attachment.add` / `attachment.remove` / `attachment.read` / `task.attachments`
- 项目/标签：`project.create` / `project.update` / `project.delete` /
  `label.create` / `label.update` / `label.delete` / `task.label.add` / `task.label.remove`
- 模板/筛选器：`template.create` / `template.update` / `template.delete` /
  `filter.create` / `filter.update` / `filter.delete`
- 回收站/搜索/统计：`trash.list` / `trash.restore` / `trash.purge` / `trash.empty` /
  `search` / `stats.aggregate`
- 同步：`sync.crypto.status` / `sync.crypto.init` / `sync.crypto.unlock` /
  `sync.config.get` / `sync.config.save` / `sync.test` / `sync.now` / `sync.history` /
  `sync.disconnect`
- 备份：`backup.list` / `backup.prefs.get` / `backup.prefs.save` / `backup.create` /
  `backup.preview` / `backup.restore` / `backup.delete`
- 导入导出：`import.csv.preview` / `import.csv.start` / `import.csv.status` /
  `import.csv.cancel` / `import.csv.drop` / `export.ics` / `export.plaintext`
- 通知：`notification.list` / `notification.clear`

---

## 5. 与 Tauri 功能面对照

逐项状态与证据见 §9.1（本表不再维护第二份，避免两处漂移）。一句话：
任务/子任务/评论/提醒/附件/标签/项目/模板/筛选器的读写与列表/表格/看板/日历/
四象限/统计/回收站/设置、同步/备份、导入导出、托盘/通知已接；更新链的应用内安装
与全局快捷键/单实例/自启动、农历节假日、KeyMismatch/rekey 仍未接（§9.1 ◐/⛔）。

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

# 无头测试 / 类型检查（必须在应用目录内跑：目录级 rust-toolchain.toml 1.99.1 才生效，
# 在仓库根跑会命中根 workspace 的 1.96，nsh-base/nsh-miuix 报「requires rustc 1.97」）
cd apps/desktop-nsh
nsh test .
nsh check .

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
| 类型检查 | `cd apps/desktop-nsh && nsh check .` → `✓ checked orbit-native`、`✓ built the Rust crates nsh-miuix, orbit-native`，退出码 0（本批两轮复跑均 0） |
| 无头用例 | `node apps/desktop-nsh/scripts/test.mjs`（临时 `ORBIT_DATA_DIR`）→ `12 tests: 12 passed, 0 failed (35.0s)`：boot / 新建任务 / 快速添加 / 布局切换 / 侧栏新建项目 / 详情改标题 + **持续提醒** / **模板创建+套用** / **ICS 导出** / **WebDAV 同步配置保存** / **统计仪表盘** / **同步加密+本地备份**（同一轮 12/12 复跑两次） |
| 数据库 | 首屏真实读取临时 `orbit.db`（迁移种子「收件箱」），侧栏角标与 core 写入一致；**直接跑 `nsh test` 不设 `ORBIT_DATA_DIR` 会命中本机旧 dev 库的基线校验差异**（预期：脚本已固定临时目录） |
| 响应式 | <760pt 时详情整屏替换列表（移动/窄窗）；≥760pt 右侧 348 详情面板 |
| 对标门禁 | `node perf-metrics/nsh-parity.mjs` → `NSH_PARITY_OK`：功能段两侧共 67 项、Tauri 独有 92（白名单 92，每条写明 NSH 覆盖方式）、NSH 独有 8（白名单 8）；流程段 12 项全 ok |
| 打包 | `nsh package apps/desktop-nsh --target windows` → `✓ built the release runner for Windows` / `✓ packaged .nsh\out\Orbit and .nsh\out\Orbit.zip`；产物含 `Orbit.exe`、`nsh/bundle.nshc`、`nsh/app.json`、`nsh/icon.ico`、`Orbit.iss`（2026-12-13 首包 25m 42s，缓存后 3.3s） |
| 产物冒烟 | `node apps/desktop-nsh/scripts/smoke-packaged.mjs` → `ORBIT_NSH_SMOKE_OK`（临时数据目录启动 8s 存活） |
| 版本门禁 | `node apps/desktop-nsh/scripts/sync-version.mjs --check` → `NSH_VERSION_OK 0.1.4`；`node scripts/bump-version.mjs --check` 已含 `nsh.json`（八处清单） |
| 说明 | 本轮宿主为锁屏会话，无法做真窗口截图；视觉验收改用无头首屏文本/布局断言 + 打包进程冒烟，真机截图待解锁后补采 |


---

## 9. 功能与流程对标检查报告（2026-12-13 首采）

状态口径：✅ 已接并有无头/类型证据 ｜ ◐ 部分（读或写一侧、或缺调度/系统接线） ｜ ⛔ 本批未接。
Tauri 能力清单取自 `apps/desktop/src-tauri/src/commands/`（46 个命令文件）与 `AGENTS.md` 功能面。

### 9.1 功能面对照

| 域 | Tauri 能力 | NSH 状态 | 证据 / 缺口 |
| --- | --- | --- | --- |
| 壳层 | 自绘标题栏 48、侧栏三档、窗口控制、Mica | ✅ 布局 + 隐藏系统标题栏 + `TitleBar` 让位 caption + 官方三档响应式（≥1200 展开 / 840–1199 图标栏 / <840 底部 NavigationBar） | 无 Mica（Win32 后端不提供），背景为主题实色 |
| 壳层 | 全局快捷键 / 托盘 / 单实例 / 自启动 | ◐ | 托盘（显示/新建/退出）已接 `Tray.set`；全局快捷键/单实例/自启动未接 |
| 任务 | 任务 CRUD、完成引擎（重复推进） | ✅ | `task.create/update/complete/uncomplete/delete/duplicate/position` |
| 任务 | 子任务树、评论、标签关联、收藏、我的一天 | ✅ | 详情面板读写；`subtask.*`/`comment.*`/`task.label.*` |
| 任务 | 提醒（多档/持续/到期调度） | ✅ | 详情/新建可编辑（含持续提醒）、删除、**推迟 10/30/60 分钟**（`reminder.snooze`）；20s 轮询 `list_due_reminders → advance_fired_reminder` + 系统通知 + 通知历史 |
| 任务 | 重复规则编辑（weekly/monthly/end） | ✅ | 详情可切每天/每周/每月/每年；结束条件（永不/按日期/按次数，`repeat_end_type/param`）编辑已接 |
| 任务 | 附件（内容寻址/预览/粘贴） | ◐ | 添加/列表/删除/读取 + **图片预览**（`attachment.read` → `data:` URL）；粘贴附件未接 |
| 任务 | 模板 / 保存筛选器 | ✅ | 设置页模板 CRUD + 套用（标题/优先级/截止偏移/子任务）、筛选器 7 键编辑 + 页头套用 |
| 视图 | 列表（分组/排序/搜索/快速添加） | ✅ | 分组逾期/今天/之后/无日期；内存搜索；快速添加 |
| 视图 | 表格 / 看板 / 日历 / 四象限 | ✅ 首版 | 表格四列；看板按状态三列；日历月网格；四象限 2×2 |
| 视图 | 统计仪表盘 / 热力图 | ✅ | `stats.aggregate` 单次往返：年度热力图 + 可用年份切换 + 连续完成 + 项目/优先级/星期分布 |
| 视图 | 回收站（保留期/恢复/彻底删除/清空） | ✅ | `trash.list/restore/purge/empty` + 删除撤销轻提示 |
| 项目 | 项目创建/归档/删除/颜色/父子文件夹 | ✅ | 创建/编辑（标题+颜色）/归档/恢复/删除；父子拖拽未接 |
| 标签 | 标签创建/改名/删除/应用到任务 | ✅ | 设置页改名/改色/删除 + 详情挂载 |
| 主密码 | 加密库解锁 | ✅ | 启动检测 `master_auth.json` → 解锁页 → SQLCipher |
| 同步/备份 | WebDAV/S3/OSS + 全量备份 + `.orsync` | ◐ | 同步：配置/加密会话/测试连接/立即同步/历史/断开；备份：导出（本地/云端副本）/列表/预览/恢复/删除/偏好。KeyMismatch/rekey/云端备份列表/后台调度未接 |
| 导入导出 | CSV / ICS / 明文导出 | ✅ | CSV/ICS 预览（4 预设）+ 可取消导入作业；ICS / 明文 JSON / 明文 CSV 导出落 `<数据目录>/exports/` |
| 设置 | 外观/字号/字重/强调色/数据目录/关于 | ◐ | 主题 `TabRow`、界面缩放 `SliderPreference`（80–110% `globalScale`）、强调色 `ColorPalette`、通知/同步/备份/数据/模板/筛选器/标签/项目/关于与更新；字号/字重独立档位未接（用统一缩放替代） |
| 系统 | 通知/通知历史/角标/小组件 | ◐ | 系统通知（授权开关）+ 通知历史 + 托盘已接；角标/小组件未接 |
| 更新 | 应用内检查更新 / 签名更新链 | ◐ | `latest-nsh.json` 发布链与 release 作业已接、关于页有「检查更新」；`nsh.json` 现为 `updater.github` 占位，启用需切 `url: …/latest-nsh.json` + `updater.publicKey` + `NSH_UPDATER_SECRET` |

### 9.2 发版流程对照

| 环节 | Tauri 口径 | NSH 状态 |
| --- | --- | --- |
| 版本单一真源 | `apps/desktop/package.json` + `pnpm bump` 八处清单 | ✅ `scripts/sync-version.mjs`（`--check` 可门禁） |
| 更新日志 | `CHANGELOG.md` + `models/changelog/data.rs` | ✅ CHANGELOG 已补；应用内日志/关于页读取 core 同源数据（未单独接关于页日志 UI） |
| 构建校验 | typecheck/vitest/e2e/cargo/内存门禁 | ✅ `nsh check` + `nsh test` 入 CI `nsh-shell` job；`nsh-parity` 入 perf-gate（功能差集 + 流程门禁） |
| 多平台打包 | Tauri bundle（NSIS/dmg/AppImage） | ◐ `nsh package --target windows`；macOS/Linux 需对应宿主 |
| 安装器 | NSIS 签名 + 升级替换 | ◐ nsh 生成 Inno Setup 脚本（本机未装 Inno Setup 时只出目录/zip） |
| 发布/灰度/回滚 | GitHub Release + `latest.json` + 签名 | ◐ release.yml `nsh-windows` + `publish-nsh-manifest`（latest-nsh.json，不覆盖 Tauri 清单）+ docs/08 回滚口径；应用内安装待密钥 |
| 对齐报告 | 定期输出功能/流程差集 | ✅ `node perf-metrics/nsh-parity.mjs --report`（CI perf-gate + artifact）；本节随批次回写 |

### 9.3 结论

- 本批在首版基础上补齐提醒/管理面/同步备份/导入导出/附件/统计/系统集成八域，
  无头用例 10/10、`nsh check` 0、`nsh-parity` 功能+流程门禁全绿；
  **仍不宣称功能全对齐**——§9.1 的 ◐/⛔ 项即差距清单。
- 视觉表面按 nsh-miuix 设计语言（用户口径），与 Argus 原版存在有意的控件/色板差异；
  布局几何（标题栏/侧栏/详情/行高/字号）按 §3 对齐。
- 后续优先级（2026-12-13 复核后剩余）：KeyMismatch/rekey 恢复面 → 云端备份列表 →
  附件图片预览/粘贴 → 全局快捷键/单实例/自启动 → 农历节假日 → `updater.publicKey` +
  `NSH_UPDATER_SECRET` 激活应用内更新 → macOS/Linux 打包宿主。

---

## 10. 对标与验证入口（2026-12-13 本批）

- **功能/流程对标**：`node perf-metrics/nsh-parity.mjs --report nsh-parity-report.md`
  —— Tauri 命令层 vs NSH ext 的 `module_api::fn` 差集（单侧能力必须白名单写明覆盖理由），
  外加版本清单 / release 作业 / 清单单点合成 / 打包脚本 / CI 对标五项流程门禁；
  已接入 `.github/workflows/ci.yml` 的 perf-gate，报告进 Job Summary 与 artifact。
- **类型/构建**：`nsh check apps/desktop-nsh`（含 ext crate 的 `cargo check`）。
- **无头回归**：`node apps/desktop-nsh/scripts/test.mjs`（每次全新临时数据目录）。
- **打包冒烟**：`node apps/desktop-nsh/scripts/package-windows.mjs` 后
  `node apps/desktop-nsh/scripts/smoke-packaged.mjs`。
- **发版**：`node apps/desktop-nsh/scripts/sync-version.mjs --check` 与
  `node scripts/bump-version.mjs --check` 同源；release.yml 的 `nsh-windows` /
  `publish-nsh-manifest` 作业见 `docs/08` §3.4「NSH 独立更新通道」。

---

## 11. 第 11 轮：原生组件全量收口与官方响应式（2026-12-13）

触发：用户再次要求「全程 nsh + nsh-miuix 最新版、以 Argus 为唯一 1:1 基准、UI 全量
nsh-miuix 原生组件、桌面+移动响应式、功能与发版流程看齐 Tauri、分阶段提交交付可运行
版本」。基线：nsh 0.9.0（本机最新）、nsh-miuix 0.1.5（GitHub tag 最新）；`nsh check` 0、
`nsh test` 12/12、`nsh-parity` 功能 67 项 + 流程 12 项全绿。

Oracle（本轮）：`nsh check` 0；无头用例只增不减（≥12）；`nsh-parity` 0；
打包产物启动冒烟通过；`grep` 自检 0 处裸 HTML 表单控件；侧栏导航走官方
`NavigationRail`/`NavigationRailItem`；外观页档位/缩放走官方表单件；三档响应式落地。

| 阶段 | 交付 | 验证 | 状态 |
| --- | --- | --- | --- |
| N1 壳层原生组件 | 侧栏导航改 `NavigationRail` + `NavigationRailItem`（`Badge` 角标、header 折叠钮） | `7dddcaa`；首屏/导航用例绿 | ✅ 完成（2026-12-13） |
| N2 外观原生表单 | 主题 `TabRow`+`Tab`；界面缩放 `SliderPreference`（80–110%，`ThemeScope.globalScale`，键 `orbit_ui_scale`）；强调色 `ColorPalette` 写 `tokens.primary/on-primary`（键 `orbit_accent`，可重置） | `241e23e`；新增「外观主题」用例（点击深色→storage 落盘→恢复跟随系统） | ✅ 完成（2026-12-13） |
| N3 官方响应式三档 | 按 `AdaptiveUtils.kt` 断点：≥1200 展开侧栏 / 840–1199 强制图标栏 / <840 隐藏侧栏 + 底部 `NavigationBar`（5 目的地）；窄窗页头「更多」补位视图与项目/标签子菜单；<760 详情整屏保留 | `aff4448`；三档用例（1280 项目树可见、960 无项目树且统计可点、600 底部 tab 替代侧栏） | ✅ 完成（2026-12-13） |
| N4 功能缺口 | 提醒推迟（10/30/60 分钟走 `reminder.snooze`）；附件图片预览（`attachment.read` → `data:` URL 交 `Image`，非图片/解码失败各有提示）；重复结束条件（永不/按日期/按次数）；新建项目/标签与设置改色统一 `ColorPalette` | `aba83c7`；新增提醒推迟、附件预览（桥层替身注入附件行与字节）、重复结束用例 | ✅ 完成（2026-12-13） |
| N5 发版与文档 | CHANGELOG Unreleased、docs/21 §11 回写、版本门禁 | 见 §11.1 | ✅ 完成（2026-12-13） |
| N6 终验 | check / test ×2 / parity / package / 文档 | 见 §11.1 | ✅ 完成（2026-12-13） |

> 诚实边界：nsh-miuix 无桌面托盘/全局热键/单实例 API 的项维持 §6 登记，不以壳层自造。

### 11.1 本轮验证记录（2026-12-13）

| 项 | 证据 |
| --- | --- |
| 类型检查 | `cd apps/desktop-nsh && nsh check .` → `✓ checked orbit-native` / `✓ built the Rust crates nsh-miuix, orbit-native`，退出码 0（每阶段复跑均 0） |
| 无头用例 | `node apps/desktop-nsh/scripts/test.mjs` → **17 tests: 17 passed, 0 failed**（12 → 17：外观主题 TabRow、三档响应式、提醒推迟、附件预览、重复结束、项目色板 HEX 行） |
| 对标门禁 | `node perf-metrics/nsh-parity.mjs` → `NSH_PARITY_OK` |
| 版本门禁 | `node apps/desktop-nsh/scripts/sync-version.mjs --check` → `NSH_VERSION_OK`；`node scripts/bump-version.mjs --check` 同源 |
| 裸控件自检 | `grep -rn "<input\|<select\|<button\|<textarea" apps/desktop-nsh/app apps/desktop-nsh/App.tsx` → 0 命中 |
| 打包冒烟 | `node apps/desktop-nsh/scripts/package-windows.mjs` → `.nsh/out/Orbit/` + `Orbit-0.1.4-windows-x86_64.zip`（release runner 重建 10m53s）；`smoke-packaged.mjs` → `ORBIT_NSH_SMOKE_OK pid=… booted=true`。冒烟已从「进程存活」升级为「**boot 真落库**」（`settings.json` + `orbit.db` 出现），防止停在启动失败页仍判通过 |
| 真窗口证据 | 本机会话仍为锁屏（全屏抓图只能拿到锁屏）；改用 `PrintWindow(PW_RENDERFULLCONTENT)` 直取窗口位图，打包版主窗渲染正常（标题栏 48 / 官方 `NavigationRail` 展开档 / 项目·标签树 / 页头搜索·新建·更多 / 空态 / 玻璃 FAB），证据 `docs/screenshots/nsh-r11-packaged.png`（本机留存，gitignore） |
| 环境注记 | 本机实测该 release runner 无法写入 `%LOCALAPPDATA%\Temp` 下的数据目录（`orbit.db` 报 SQLite code 14「数据库初始化失败」）；改指仓库内目录即刻正常落库。判定为宿主环境拦截（同机 headless 与其它壳写 TEMP 正常），故冒烟脚本数据目录就近放在 `.nsh/` 并在脚本头注记，不作为代码缺陷处理 |

**口径说明（组件边界）**：壳层导航目标全部走官方 `NavigationRailItem`（智能视图 + 底部入口）；
侧栏项目/标签树是**业务数据**（色点 + 计数 + 选中态），`NavigationRailItem` 无「色点代替图标」
与选中底色的等价插槽，故保留一条薄行（几何/圆角/选中底色逐项对齐官方 rail item，`Badge` 计数
标量同口径），不另造新控件样式；其余交互元素（按钮/菜单/弹层/表单/色板/页签/滑块）全部为
nsh-miuix 原生组件。

**口径说明（强调色作用域）**：`ThemeScope.tokens.primary` 只覆盖 nsh-miuix 组件的主题
解析（Button/Checkbox/FAB/导航选中态等），Tailwind 语义类（`bg-primary`，用于统计条与
品牌角标）仍取 `themes/miuix.json` 的根变量——两套色板**不混写**，避免同一强调色出现
两种深浅。字号/字重档位（Tauri 的 `font_size_level/font_weight_level`）仍未接，用统一
界面缩放替代（本轮口径），缺口维持 §9.1 的 ◐。

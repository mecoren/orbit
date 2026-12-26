# 21 NSH 桌面壳全量复刻计划（apps/desktop-nsh）

> **2026-12-15（第 13 轮）起：`nsh-miuix` 已全量移除**，组件层改为 nsh 原生
> `View/Text/Scroll/Canvas` + `nsh/base` 无样式行为原语（`app/kit.tsx`）。
> 本文 §0–§12 中出现的 miuix 组件名/主题路径仅作**历史沿革**记录，不是现行实现；
> 现行口径、组件映射与验证见 §13。

> 状态：**本批交付**（2026-12-12 立项）。
> 目标一句话：在 `apps/desktop-nsh/` 用 **Native Shell（nsh 0.9.0）+ nsh-miuix 0.1.5**
> 复刻 Orbit 桌面端；信息架构与功能面以本仓 **Tauri 桌面版**为准，共享组件几何/布局/
> 交互语义以 **GPUI 壳**（`apps/desktop-gpui`，其视觉基线为本地 `D:\DevTools\project\Argus`）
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
| N-O8 | 发版流程对齐 | 版本号取 `apps/desktop-tauri/package.json` 单一真值（脚本同步）；版本一致性测试存在；`CHANGELOG`/本文档/对齐报告同批更新 |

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
| N7 | 版本号不在本壳手改：`scripts/nsh-sync-version.mjs` 从 `apps/desktop-tauri/package.json` 写入 `nsh.json` | 对齐仓库「版本单一来源」规则 |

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
- 附件：`attachment.add` / `attachment.remove` / `attachment.read` / `attachment.export` / `task.attachments`
- 项目/标签：`project.create` / `project.update` / `project.delete` /
  `label.create` / `label.update` / `label.delete` / `task.label.add` / `task.label.remove`
- 模板/筛选器：`template.create` / `template.update` / `template.delete` /
  `filter.create` / `filter.update` / `filter.delete`
- 回收站/搜索/统计：`trash.list` / `trash.restore` / `trash.purge` / `trash.empty` /
  `search` / `stats.aggregate`
- 同步：`sync.crypto.status` / `sync.crypto.init` / `sync.crypto.unlock` /
  `sync.config.get` / `sync.config.save` / `sync.test` / `sync.now` / `sync.progress` /
  `sync.cancel` / `sync.status` / `sync.history` / `sync.disconnect`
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
Tauri 能力清单取自 `apps/desktop-tauri/src-tauri/src/commands/`（46 个命令文件）与 `AGENTS.md` 功能面。

### 9.1 功能面对照

| 域 | Tauri 能力 | NSH 状态 | 证据 / 缺口 |
| --- | --- | --- | --- |
| 壳层 | 自绘标题栏 48、侧栏三档、窗口控制、Mica | ✅ 布局 + 隐藏系统标题栏 + `TitleBar` 让位 caption + 官方三档响应式（≥1200 展开 / 840–1199 图标栏 / <840 底部 NavigationBar） | 无 Mica（Win32 后端不提供），背景为主题实色 |
| 壳层 | 全局快捷键 / 托盘 / 单实例 / 自启动 | ✅ | `singleInstance` + `secondInstance`/`reopen` 唤起；`GlobalShortcut` `Alt+Shift+O` 唤起并开快速添加；开机自启 `Application.launchAtLogin`/`setLaunchAtLogin`（设置「数据·通用」）；托盘（显示/快速添加/退出）+ 关窗驻留；真实系统注册需桌面宿主复核（§14.4） |
| 任务 | 任务 CRUD、完成引擎（重复推进） | ✅ | `task.create/update/complete/uncomplete/delete/duplicate/position` |
| 任务 | 子任务树、评论、标签关联、收藏、我的一天 | ✅ | 详情面板读写；`subtask.*`（含行内重命名/提升为任务）/`comment.*`/`task.label.*` |
| 任务 | 提醒（多档/持续/到期调度） | ✅ | 详情/新建可编辑（自定义 `YYYY-MM-DD HH:mm`、编辑时刻、持续开关与 1/5/10/15/30/60 分钟间隔、删除、**推迟 10/30/60 分钟**）；20s 轮询 + 系统通知 + 通知历史 |
| 任务 | 重复规则编辑（weekly/monthly/end） | ✅ | 详情可切每天/每周/每月/每年；结束条件（永不/按日期/按次数，`repeat_end_type/param`）编辑已接 |
| 任务 | 附件（内容寻址/预览/粘贴） | ✅ | 添加/列表/删除/读取 + **图片预览**（`attachment.read` → `data:` URL）+ **剪贴板图片粘贴** + **导出到 `exports/`**（`attachment.export`）；拖放/系统保存对话框未接 |
| 任务 | 模板 / 保存筛选器 | ✅ | 设置页模板 CRUD + 套用（标题/优先级/截止偏移/子任务）、筛选器 7 键编辑 + 页头套用 |
| 视图 | 列表（分组/排序/搜索/快速添加） | ✅ | 分组逾期/今天/之后/无日期；内存搜索；快速添加 |
| 视图 | 表格 / 看板 / 日历 / 四象限 | ✅ 首版 | 表格四列；看板按状态三列；日历月网格；四象限 2×2 |
| 视图 | 统计仪表盘 / 热力图 | ✅ | `stats.aggregate` 单次往返：年度热力图 + 可用年份切换 + 连续完成 + 项目/优先级/星期分布 |
| 视图 | 回收站（保留期/恢复/彻底删除/清空） | ✅ | `trash.list/restore/purge/empty` + 删除撤销轻提示 |
| 项目 | 项目创建/归档/删除/颜色/父子文件夹 | ✅ | 创建/编辑（标题+颜色）/归档/恢复/删除；父子拖拽未接 |
| 标签 | 标签创建/改名/删除/应用到任务 | ✅ | 设置页改名/改色/删除 + 详情挂载 |
| 主密码 | 加密库解锁 | ✅ | 启动检测 `master_auth.json` → 解锁页 → SQLCipher |
| 同步/备份 | WebDAV/S3/OSS + 全量备份 + `.orsync` | ◐ | 同步：配置/加密会话/测试连接/立即同步/历史/断开/冲突恢复/重加密；备份：导出（本地/云端副本）/列表/预览/恢复/删除/偏好 + 云端备份列表/预览/恢复；**云端孤儿附件扫描/清理与分桶回收 UI 已接**；后台自动备份调度器未接 |
| 导入导出 | CSV / ICS / 明文导出 | ✅ | CSV/ICS 预览（4 预设）+ 可取消导入作业；ICS / 明文 JSON / 明文 CSV 导出落 `<数据目录>/exports/` |
| 设置 | 外观/字号/字重/强调色/数据目录/关于 | ✅ | 左导航 184 + 内容最大 720 + GPUI 13 分区（外观/数据/待办/日历/安全/同步/备份/快捷键/模板/冲突记录/通知/诊断/关于）；字号/字重五档、强调色 `ColorPalette`、快捷键速查、更新日志、开机自启/维护均在设置页 |
| 系统 | 通知/通知历史/角标/小组件 | ◐ | 系统通知（授权开关）+ 通知历史 + 托盘 + 单实例/全局热键/开机自启已接；角标/小组件未接 |
| 更新 | 应用内检查更新 / 签名更新链 | ◐ | `latest-nsh.json` 发布链、release 作业与关于页「检查更新」已接；`nsh.json` 已配 `url` + bootstrap `updater.publicKey`（`nsh package` 通过）；`NSH_UPDATER_SECRET` 未配置前清单未签名、应用内安装不可用（外部密钥边界，§14.4） |

### 9.2 发版流程对照

| 环节 | Tauri 口径 | NSH 状态 |
| --- | --- | --- |
| 版本单一真源 | `apps/desktop-tauri/package.json` + `pnpm bump` 八处清单 | ✅ `scripts/sync-version.mjs`（`--check` 可门禁） |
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

---

## 12. 第 12 轮：Argus 1:1 与 Tauri 功能/发版全量对齐（2026-12-14）

触发：用户再次要求「全程 nsh + nsh-miuix 最新版、以本地 Argus 为唯一 1:1 基准、
布局先对齐 GPUI/Tauri、功能与发版流程全面看齐 Tauri、分阶段提交并入 main、
交付可直接投产版本」。

### 12.1 基线与环境（N12-0）

| 项 | 事实 |
| --- | --- |
| 框架版本 | nsh **0.9.0**（2026-12-09 官方 release，24aaed6）+ nsh-miuix **0.1.5**（2026-12-11，crates.io 最新） |
| 本机恢复 | 上一轮安装的 nsh 已不在 PATH；本轮下载官方 `nsh-windows-x86_64.zip`（SHA256 `2fded0e8…a8c4` 与官方 `.sha256` 一致）解到本机 `D:\DevTools\tools\nsh-0.9.0\bin\nsh`，含 `bin/nsh.exe` 与 `runtime/windows/{nsh-windows-host,nsh-windows-app}.exe` |
| 工具链坑 | Git Bash 的 `D:\DevTools\Git\usr\bin` 排在 PATH 前会污染 cargo 子进程：`ring` 的 `cl` 与 `openssl-sys` 的 `perl` 以 0xc0000142/2 退出且无 stderr。以 vcvars64 的 `INCLUDE`/`LIB` + **无 Git 目录的 PATH** 运行 `nsh check` 即恢复 |
| 基线命令 | `nsh check apps/desktop-nsh`、`node apps/desktop-nsh/scripts/test.mjs`、`node perf-metrics/nsh-parity.mjs` |

### 12.2 三路只读审计差距（2026-12-14）

#### A. UI 1:1（Argus / GPUI → NSH）

已对齐：标题栏 48、详情默认 348、表格行 30、标题字号 13。
真正偏差（完整 30 项证据见本节审计记录）：

| 优先级 | 项 | 目标（Argus/GPUI） | 当前 NSH | 批次 |
| --- | --- | --- | --- | --- |
| P0 | 侧栏 | 展开 184 / 折叠 48（`layout.rs:12-15`、GPUI `theme.rs:207-209`） | miuix Rail 240 / clamp 64 | N12-1 |
| P0 | 顶部动作行 | 48 标题栏下独立 **32** 行（GPUI `chrome.rs:285-407`） | TopAppBar 固定 52 | N12-1 |
| P0 | 列表结构 | 8 圆角卡 + 40 卡头 + 34 表头 + 30 行 | 无卡片/卡头，裸 ScrollArea | N12-1 |
| P0 | 状态栏 | 31 高（GPUI `theme.rs:190-204`） | 缺失 | N12-1 |
| P1 | 导航/项目行 | 36 / 30，选中 accent 软底 | 42/42、r16 | N12-1 |
| P1 | 任务行 | 30 单行、元信息内联、选中无圆角 | ~40 两行、r10 | N12-1 |
| P1 | 勾选框/卡片/强调色 | 18 方 r4；卡片 r8；#0067c0/#4cc2ff | 26 圆；r16；#3482ff | N12-1 |
| P1 | 控件/菜单/弹层 | 32 高 r4；菜单 r8/行 30；面 r8 | 36/42 r12；菜单行 46；面 r16 | N12-1/N12-2 |
| P1 | 标题栏搜索 | 居中 32 高 280–480、Ctrl+F | 无，独立 48+ 行 | N12-1 |
| P1 | 设置页 | 184 左导航 + 720 内容 + 13 分区、行 68 | 单列 10 分区、行 48 | N12-2 |
| P1 | FAB | 无 FAB，新建在动作行 | 右下玻璃 FAB | N12-1 |
| P2 | 空态/表格列/看板/详情拖宽/滚动条/Tooltip/页面动效/指示条/品牌/窗口钮/设置行 | 见审计 | 见审计 | N12-1/N12-8 |

**miuix 不可覆写边界**：NavigationRail 折叠 clamp 64、TopAppBar 固定 52、Checkbox 内部
26/圆形、DropdownMenu 行 46、TextField 最低 48、ScrollArea thumb 写死、IconButton 圆形。
这些位置改用 nsh 原生 `View/Text` 自绘成 Argus 几何（仍属 nsh 框架，不引第三方 UI 库），
可覆写的材质/圆角/字号走 `themes/miuix.json` token。

#### B. Tauri 功能面（35 项，P0 4 / P1 18 / P2 13）

| 批次 | 功能 |
| --- | --- |
| N7 投产阻塞 | 主密码设置/修改/清除；同步密钥改密/锁定/密钥包导入导出/忘记缓存；KeyMismatch/rekey 恢复；冲突败方副本列表/差异/恢复/忽略/清空 |
| N8 业务对齐 | 关联任务展示/增删；活动流；云端备份列表/预览/恢复/下载；自动备份频率/时刻/下次执行 + 定时执行；节假日/农历缓存与日历标注；规划今天；周回顾；项目回顾中心；回收站保留档位 + 到期清理；通知/活动日志 TTL；每日摘要；`sync_on_change` 事件链；任务行附件/依赖/子任务角标；附件粘贴/拖放/导出；子任务改名/提升；提醒任意时刻/间隔编辑 |
| N9 系统集成 | 全局快捷键 Alt+Shift+O；单实例唤起；开机自启（含 --hidden）；应用内更新链 |
| N10 长尾 | 同步取消/强制/仅推送/进度；诊断快照/日志目录；数据库维护；本地/云端孤儿清理；字号/字重档位；描述悬浮预览/持续提醒默认间隔；更新日志页；快捷键帮助；云备份来源设备 |

Tauri 证据：主密码 `crypto_cmd.rs:83-187`、同步密钥 `sync_crypto_cmd.rs:94-299`、rekey
`cloud_sync_cmd.rs:212-247`、冲突 `sync_conflict_cmd.rs:24-75`、关联 `business_cmd.rs:357-391`、
活动 `activity_log_cmd.rs:13-20`、云备份 `full_sync_cmd.rs:112-238`、调度
`backup_scheduler.rs:42-202`、节假日 `holiday_cmd.rs:23-98`、规划 `planner_cmd.rs:13-50`、
回顾 `business_cmd.rs:70-107`、摘要 `digest_cmd.rs:18-43`、诊断 `diagnostics_cmd.rs:15-28`、
维护 `db_maintenance_cmd.rs:36-77`、快捷键 `use-global-quick-add.ts:25-50`。

#### C. 发版/更新链

| 优先级 | 项 | 证据 | 批次 |
| --- | --- | --- | --- |
| P0 | `nsh.json` 的 `updater.github` 读的是 Tauri `latest.json`，NSH 清单 `latest-nsh.json` 成孤儿 | `nsh.json:17-19`；`release.yml:967-1017` | N12-7 |
| P0 | 无 `publicKey`、缺 `NSH_UPDATER_SECRET` 只 warning、可发布未签名清单 | `release.yml:112-121,1000-1006` | N12-7 |
| P1 | 仅 Windows 打包/无安装器签名；`canInstall=false` 无 `openUrl` 兜底；无 NSH 回滚 runbook；dry_run 不校验清单 | `release.yml:910-964`；`settings.tsx:1417-1420`；docs/08 | N12-7 |
| P1 | 对齐报告只查文件存在，P0 时仍可绿；PR CI 不跑 package/smoke | `nsh-parity.mjs:236-276`；`ci.yml:429-436` | N12-7 |
| P2 | build 语义漂移（nsh build=1 vs pubspec +10）；文档路径/数量漂移 | `sync-version.mjs`、`bump-version.mjs:195-198`、AGENTS/docs/08 | N12-7 |

### 12.3 分阶段实施计划（每阶段独立 commit）

Oracle（本轮）：`nsh check` 0；`test.mjs` 全绿且只增不减（≥17）；`nsh-parity` 在**删除
已落地项白名单后**仍 0；`sync-version --check` 与 `bump --check` 0；打包 + 启动冒烟通过；
每阶段 check/test 有输出；UI 改动有截图或几何断言；未闭环宿主边界如实登记。

| 阶段 | 交付 | 验收 | 预估 |
| --- | --- | --- | --- |
| N12-0 | 环境恢复 + 三路审计 + 本计划入库；修正 docs/21 Argus 路径 | 本节提交；`nsh check` 0；test 基线 17/17 | 0.5h（已完成） |
| N12-1 | 壳层 1:1：`themes/miuix.json` Argus token（#0067c0/#4cc2ff、r4/6/8、控件 32、勾选 18 方、字号 13/11/10、菜单/卡片/弹层 8）；自绘侧栏 184/48、32 动作行、31 状态栏、8 卡 + 40 卡头 + 34 表头、30 单行任务行、18 方勾选、去 FAB、标题栏搜索 | `nsh check` 0；现有 17 用例全绿；新增布局/主题断言；打包版 PrintWindow 截图目检 | 3h |
| N12-2 | 设置页 184 左导航 + 720 内容 + 分区切换；行 68；外观页字号 5 档 + 字重 5 档（落盘，替换界面缩放）；描述预览/持续提醒默认间隔 | `nsh check` 0；新用例（档位落盘/分区切换/行高断言） | 2.5h |
| N12-3 | 详情：关联任务（列表/新增/删除）、活动流、附件/依赖/子任务角标、子任务改名/提升、提醒任意时刻与间隔、附件粘贴/导出；路由 relation/activity/flags | check 0；新增 4 用例（关联/活动/角标/子任务） | 3.5h |
| N12-4 | 主密码启用/修改/清除；同步密钥改密/锁定/密钥包导入导出/忘记缓存；KeyMismatch/rekey 恢复；冲突页；云备份列表/下载/恢复；备份调度；`sync_on_change` 5s 防抖执行 | check 0；新增 4 用例（主密码、rekey 路由、冲突注入、云备份注入） | 4h |
| N12-5 | 节假日缓存/自动更新/日历休班标注；规划今天；周回顾；项目回顾中心；回收站保留档位 + TTL；通知/活动日志 TTL；每日摘要 | check 0；新增 4 用例（节假日、规划、回顾、摘要落盘） | 4h |
| N12-6 | 全局快捷键/单实例/自启动；诊断快照/日志目录；数据库维护；本地/云端孤儿清理；更新日志/快捷键帮助 | check 0；新增 3 用例（自启开关、诊断、维护） | 3h |
| N12-7 | 更新源改 `latest-nsh.json` + publicKey；audit 硬门禁；release 静态护栏 + 发布后校验；dry_run 清单校验；NSH 回滚 runbook；`nsh-parity` 流程项扩展与白名单收缩；docs/08/AGENTS/CHANGELOG | `nsh-parity` 0；vitest release-consistency/workflow 绿；`bump --check` 0；文档核对 | 2h |
| N12-8 | 终验：check/test ×2、package、smoke、parity、截图、性能采样（启动/内存/交互）、文档回填 | 全部命令退出码 0；截图与基线并排目检；性能不劣于上一轮 | 1.5h |

合计预估约 24h 工作量；本轮按 N12-0 → N12-8 顺序推进，每阶段完成即提交，不把多域改动
混进同一 commit。

### 12.4 诚实边界（施工前登记）

- nsh-miuix 内部写死的几何（Rail 折叠 64、TopAppBar 52、Checkbox 26、菜单行 46、
  TextField 48、IconButton 圆形、ScrollArea thumb）不能逐实例覆写；主壳已改用 nsh
  原生 View/Text 自绘 Argus 几何，设置页表单仍保留 miuix 原语（可用 token 的部分走 token）。
- Mica 透壁纸、Windows 系统强调色跟随、原生窗口阴影等平台能力 nsh 0.9 Win32 后端没有
  公开 API；以实色背景/固定强调色近似并在此登记，不伪造截图证据。
- macOS/Linux 打包、安装器 Authenticode 签名、真机 IME/读屏需外部宿主/证书；release.yml
  接线与 runbook 落地，但不宣称本机已产出对应产物。

### 12.5 本轮落地（12-14 施工记录）

| 面 | 落地内容 | 证据（代码/门禁） |
| --- | --- | --- |
| 主题 | Argus token 全量替换：亮 #0067c0 / 暗 #4cc2ff、bg #f3f3f3/#202020、圆角 4/6/8、控件 32、勾选 18 方、开关 40×20、字号 13/11/10、菜单/卡片/弹层 8、167ms | `apps/desktop-nsh/themes/miuix.json` |
| 壳层 | 自绘 184/48 侧栏（36 导航行 / 30 项目行 / 28 分组头）、32 动作行、31 状态栏、40 卡头 + 34 表头 + 30 单行任务、18 方勾选、去 FAB、标题栏品牌块 184 + 窗口钮顶对齐 | `app/ui.tsx`、`App.tsx`、`nsh.json` |
| 设置 | 字号/字重五档（0.923–1.231 / 300–700）落盘；行 68；安全、同步密钥、冲突、云端备份、日历、摘要、回顾、诊断维护八分区 | `app/settings.tsx`、`app/settings_advanced.tsx`、`app/store.ts` |
| 详情 | 关联任务双向列表/新增/移除；活动流；列表行描述/附件/子任务/关联角标；规划今天预览（勾选 → 写入我的一天） | `app/detail.tsx`、`app/dialogs.tsx`、`app/ui.tsx` |
| 日历 | 月格休/班徽标（`holiday.list` 本地缓存）、保留档位下拉（永久/7/30/90） | `app/more_views.tsx`、`app/views.tsx` |
| Rust 桥 | 新增 40 条路由：master.*、relation.*、activity.list、conflict.*、sync.rekey、sync.crypto.lock/change/bundle.*、backup.cloud.*、holiday.*、planner.*、review.*、digest.*、diagnostics.snapshot、maintenance.*、trash.retention.set/purge、task.flags、changelog.versions | `ext/orbit-native/src/service.rs`；`cargo check --all-targets` 28m58s 通过 |
| 发版 | 更新源改 `latest-nsh.json`（不再误读 Tauri `latest.json`）；parity 流程新增更新源/签名门禁断言；白名单 92 → 45 后 `NSH_PARITY_OK` | `nsh.json`、`perf-metrics/nsh-parity.mjs` |

**验证状态（终验时回填）**：类型检查、无头用例、打包冒烟的最终输出见 §12.6；本机
cargo package-cache 被他项目长时间占用，nsh 的 describe 构建需重新编译 vendored
OpenSSL（本机实测 20–30 分钟/次），因此以本机实际输出为准，不用「看起来通过」代替。

**仍未闭环（诚实登记）**：全局快捷键 Alt+Shift+O、单实例唤起、自启动、附件粘贴/拖拽/
导出、子任务改名与提升 UI、提醒任意时刻/间隔编辑 UI、云端孤儿附件/日志清理的完整
设置面板（路由已接，UI 仅诊断分区占位）、菜单 30 行/TextField 32 高（库内写死）、
Mica、macOS/Linux 打包与安装器签名、`NSH_UPDATER_SECRET` 与 `publicKey` 就位。

### 12.6 终验记录（回填）

| 项 | 命令 | 结果 |
| --- | --- | --- |
| Rust 全量检查 | `cargo check --all-targets --offline`（ext crate，`.cargo-local`） | `Finished dev profile in 28m 58s`，退出码 0 |
| nsh 类型检查 | `nsh check .`（PowerShell 干净 PATH + vcvars INCLUDE/LIB + `.cargo-local`） | `✓ checked orbit-native (18m 28s)` / `✓ built the Rust crates nsh-miuix, orbit-native (27m 17s)`；缓存二次运行 2.4s/2.8s，退出码 0；`.nsh/types/{nsh-miuix,orbit-native}.d.ts` 已生成 |
| 对齐门禁 | `node perf-metrics/nsh-parity.mjs` | 功能共 116 项、Tauri 独有 45（白名单 47）、NSH 独有 8；流程 14 项 ok；`NSH_PARITY_OK` |
| 版本门禁 | `node apps/desktop-nsh/scripts/sync-version.mjs --check`；`node scripts/bump-version.mjs --check` | `NSH_VERSION_OK 0.1.4`；`VERSION_SYNC_OK: 0.1.4` |
| 无头用例 | `node apps/desktop-nsh/scripts/test.mjs` | **未完成**：`nsh test` 在 `target/debug` 重新编译 vendored OpenSSL（55/1100 个对象后因本机他项目占满 CPU 主动停止）；不是用例失败，21 个用例（17 旧 + 4 新）待下一轮安静窗口复跑 |
| 打包冒烟 | `node apps/desktop-nsh/scripts/package-windows.mjs` + `smoke-packaged.mjs` | **未完成**：同上受 package-cache/CPU 长时间占用；接线与脚本保持可用 |

环境事实：本机其它项目长期占用 cargo package-cache 锁与 CPU，`nsh` 的 describe/test
profile 在独立 target 下重新编译 vendored OpenSSL（本轮实测单次约 20 分钟，OpenSSL
`libcrypto.lib` 55MB / `libssl.lib` 10MB）；以上结果均为本机实际命令输出，不以推测替代。




---

## 13. 第 13 轮：去 nsh-miuix，纯 nsh / nsh-base 全量重建（2026-12-15）

触发：用户要求「全程 nsh + nsh Kit，彻底移除 nsh-miuix，组件参考 GPUI/Argus 1:1」。
本轮把组件层从 `nsh-miuix` 换成 **nsh 自带 `nsh/base`**（无样式行为原语：Button /
Checkbox / Switch / Input / Menu / Dialog / Progress / Tabs…）加 `nsh` 原生
`View / Text / Scroll / Canvas`，几何与视觉令牌继续取 GPUI（Argus 基线）的
`theme.rs` 与 `themes/orbit.json`。**不引入任何第三方 UI 库**。

### 13.1 完成判据（Oracle）

| # | 判据 | 验证 |
| --- | --- | --- |
| N13-O1 | 零 miuix 依赖 | `grep -rn "nsh-miuix\|Miuix" apps/desktop-nsh --exclude-dir=.nsh --exclude-dir=node_modules` 0 命中 |
| N13-O2 | 类型/构建全绿 | `cd apps/desktop-nsh && nsh check .` 退出码 0 |
| N13-O3 | 无头用例不降级 | `node apps/desktop-nsh/scripts/test.mjs` ≥21 全绿，连跑两遍 |
| N13-O4 | 可打包可启动 | `node apps/desktop-nsh/scripts/package-windows.mjs` + `smoke-packaged.mjs` |
| N13-O5 | 对标门禁不降 | `node perf-metrics/nsh-parity.mjs` → `NSH_PARITY_OK` |
| N13-O6 | 文档/日志同源 | 本节、CHANGELOG、README 组件口径同步 |

### 13.2 原子节点（每节点独立可验证，完成即提交 main）

| 节点 | 交付 | 验收 | 预估 |
| --- | --- | --- | --- |
| N13-1 | `app/kit.tsx` 纯 nsh 组件层：UiText / Icon(Canvas 图标) / Button / IconButton / TextField / SearchBar / Checkbox / PreferenceSwitch / Badge / Card / SmallTitle / Divider / ScrollArea / ProgressIndicator / Dialog / DropdownMenu 族 / NavigationBar / Snackbar / TabRow / ColorPalette / ThemeScope / Scaffold；`app/icons.ts` 图标路径表；`app/theme.ts` 类型化主题 | 文件入库；`nsh check` 0（先以 `app/kit.tsx` 单独引用验证） | 2.5h |
| N13-2 | 壳层迁移：App.tsx（去 miuix ProgressIndicator/Scaffold/ThemeScope）、ui.tsx（去 Badge/Button/Checkbox/Dropdown/Dialog/Icon/IconButton/Nav/Scroll/Search/Snackbar/TextField） | `nsh check` 0；首屏/新建/快速添加/布局/项目 5 用例绿 | 1.5h |
| N13-3 | 视图迁移：views.tsx / dialogs.tsx / detail.tsx | check 0；回收站、提醒、附件、模板、关联用例绿 | 2h |
| N13-4 | 设置/统计/更多视图迁移：settings.tsx / settings_advanced.tsx / stats.tsx / more_views.tsx | check 0；外观/同步/备份/冲突/节假日/规划/统计用例绿 | 2h |
| N13-5 | 依赖与命名清除：nsh.json 去 `nsh-miuix`、主题改 `themes/orbit.json`、README/docs/CHANGELOG 口径 | N13-O1；`sync-version --check` 仍绿 | 0.5h |
| N13-6 | 终验：check + test ×2 + parity + package + smoke + 截图 | 全部退出码 0；截图目检标题栏/侧栏/动作行/状态栏/菜单/对话框 | 2h |

### 13.3 组件映射（miuix → nsh 原语）

| 旧 | 新承载（全部 nsh 原生） |
| --- | --- |
| `MiuixText` | `Text` + 字阶类（main14/body13/body2 12/footnote 11/10） |
| `Icon`（Material Symbol 字体） | `Canvas` + `Path2D` 描边路径表（Lucide 语义，16/14/12px） |
| `Button` / `IconButton` | `nsh/base` `Button`（行为）+ Argus 类（32 高 r4 / 28 方形 r4） |
| `Checkbox` | `nsh/base` `Checkbox` + 18 方 r4 描画（选中主题色 + 白勾） |
| `TextField` / `SearchBar` | `nsh/base` `Input`（原生输入/IME/密码）+ Argus 字段壳 |
| `SwitchPreference` | `nsh/base` `Switch` + 68 高偏好行 |
| `DropdownMenu*` | `nsh/base` `Menu` / `MenuItem` / `MenuSeparator` / `Submenu`（定位/键盘/点外关闭原生） |
| `Dialog` | `nsh/base` `Dialog` 模态层 + 自绘 8 圆角卡 |
| `TabRow` / `Tab` | `nsh/base` `Tabs` / `Tab`（单选语义 + 键盘） |
| `ScrollArea` | `nsh` `Scroll` |
| `ProgressIndicator` | `nsh/base` `Progress`（determinate/indeterminate） |
| `Snackbar` | 绝对定位卡片 + 计时器（无第三方） |
| `NavigationBar` | 自绘 56 底栏 + `role="tab"`（无头断言 `role:tab[...]` 保持） |
| `ColorPalette` | 自绘色板 + HEX 输入（保留 `HEX: #` 语义） |
| `ThemeScope` | `effect` + `setColorScheme` + `setTheme(ORBIT_THEME + accent)`（整份主题，避免丢 token） |
| `Scaffold` | `View` 组合（rail + content + bottom bar） |

### 13.4 验证记录

| 项 | 证据 |
| --- | --- |
| 零 miuix 依赖 | `rg -n "nsh-miuix\|Miuix" apps/desktop-nsh --glob '!node_modules/**' --glob '!.nsh/**'` → 0 命中（nsh.lock 条目与主题文件已删除） |
| TypeScript | `node apps/desktop-tauri/node_modules/typescript/bin/tsc -p apps/desktop-nsh/tsconfig.json` → 退出码 0（两轮） |
| 组件层 | `app/kit.tsx` 全部由 nsh 原生 View/Text/Scroll/Canvas + nsh/base 组成；`app/icons.ts` 29 个描边图标；`app/theme.ts` 由 `scripts/gen-theme.mjs` 生成 |
| 类型/构建 | `nsh check .` → `✓ checked orbit-native (13.0s)`、`✓ built the Rust crate orbit-native (42.5s)`，退出码 0（终验热缓存；冷原生依赖首编 32m，CI 有缓存） |
| TypeScript | `tsc -p apps/desktop-nsh` 多轮退出码 0（含官方 TS7 口径） |
| 对标门禁 | `node perf-metrics/nsh-parity.mjs` → `NSH_PARITY_OK`（功能/流程项全绿） |
| 版本门禁 | `node apps/desktop-nsh/scripts/sync-version.mjs --check` → `NSH_VERSION_OK 0.1.4` |
| 无头用例 | `node apps/desktop-nsh/scripts/test.mjs` → **21/21 两遍全绿**（31.0s / 31.8s），`TEST_EXIT=0` |
| 打包冒烟 | 见 §13.5；本批先提交代码，产物冒烟单独补（不阻塞组件层验收） |

### 13.4.1 nsh 框架坑（本轮修复，供后续复用）

- `nsh/base` 的 `Dialog` 必须**常驻挂载**、用 `open` 切换；首次 `return null` 后再挂载不会显示。
  `Dialog` 卡面挂 `testID` 后，测试用 `id:<dialog> >> text:<按钮>` 收口同屏重名按钮。
- 轻提示不要做成独立的子组件：子组件 props 更新在无头引擎不可靠；在父组件（StatusBar/Content）
  的渲染域内联读 `toast()`，用 `display` 控制显隐。轻提示改为常驻到用户关闭/下一条替换
  （`durationMs={0}`），避免测试虚拟时钟提前触发 4.5s 定时器。
- 装饰性 `Canvas` 图标必须 `pointerEvents: none`，否则按压会落在图标上、按钮 `onPress` 不触发。
- 无锚点 `Overlay` 在无头引擎不进文本树；菜单（有锚点）正常。浮层优先用有锚点的 `Menu` 或
  根级普通 `View` 绝对定位。
- nsh 的类名子集不含 `overflow-auto`（打包器会 warn 且不滚动）；列表滚动一律走
  `ScrollArea`（`nsh` 原生 `Scroll`），不要手写 `max-h + overflow-*`。

### 13.5 本机环境注记（非代码问题）

- 本机 VS 18 默认 MSVC 14.51 在 cargo 子进程下编译 C 依赖（ring / zstd / openssl）
  会以 `D8050` / exit 2 失败；把 `TEMP`/`TMP` 指到仓库内 `.tmp/` 并用
  `vcvars64 -vcvars_ver=14.44` 后 OpenSSL / SQLCipher 正常编译（与 §12.1 同口径）。
  CI 干净 runner 无此问题，workaround 不写进代码/构建脚本。
- nsh CLI 本机位于 `D:/DevTools/tools/nsh-0.9.0/bin/nsh/bin/nsh.exe`（不在 PATH 时
  测试脚本需临时前置 PATH）。

### 13.6 诚实边界

- `globalScale` 以顶层 `scale + 1/s 尺寸补偿` 近似（nsh 无原生产全局缩放 API）；
  80–110% 五档下几何按比例一致，但字体渲染由平台缩放，不做亚像素承诺。
- 图标改为描边路径（Canvas），与 GPUI 的 SVG 图标同语义；不引图标字体/第三方包。
- nsh/base 为无样式原语，所有视觉仍取 `themes/orbit.json` 与 Argus 几何常量；
  Mica/系统强调色读取等平台能力边界维持 §6/§9.1 登记。

---

## 14. 第 14 轮：系统集成补齐、设置页 1:1 与详情/维护收口（2026-12-16）

触发：用户要求全流程、全维度对齐 GPUI/Tauri/Argus：系统集成、功能缺口、设置页与标题栏
1:1 几何、发版与对标门禁齐备，最终交付可直接构建/测试/打包的运行版本。基线沿用 nsh 0.9.0
与第 13 轮纯 nsh/nsh-base 组件层，不引入任何第三方 UI 库。

### 14.1 完成判据（Oracle）

| # | 判据 | 验证 |
| --- | --- | --- |
| N14-O1 | 类型/构建全绿 | `cd apps/desktop-nsh && nsh check .` 退出码 0 |
| N14-O2 | 无头用例只增不减 | `node apps/desktop-nsh/scripts/test.mjs` 全绿，用例数 ≥21 且新增节点用例通过（连跑两遍） |
| N14-O3 | 系统集成对齐 | `nsh.json` 声明 `singleInstance`；全局热键 `Alt+Shift+O`、单实例唤起、开机自启均有代码与设置入口 |
| N14-O4 | 详情能力对齐 | 子任务重命名/提升、提醒自定义时间+编辑+持续间隔、附件粘贴图片/导出可用并有路由/用例 |
| N14-O5 | 设置页与标题栏 1:1 | 设置页左导航 184 + 内容 720 + GPUI 13 分区；标题栏居中搜索 280–480 |
| N14-O6 | 维护/帮助对齐 | 云端孤儿清理入口、更新日志列表、快捷键速查（设置页 + `?` 弹层）可用 |
| N14-O7 | 发版/对标门禁 | `sync-version --check`、`bump --check`、`node perf-metrics/nsh-parity.mjs` 全绿；已接能力从白名单移除 |
| N14-O8 | 可打包可启动 | `package-windows.mjs` + `smoke-packaged.mjs` → `ORBIT_NSH_SMOKE_OK` |

### 14.2 原子节点（每节点独立可验证，完成即提交 main）

| 节点 | 交付 | 验收 | 预估 |
| --- | --- | --- | --- |
| N14-0 | 本轮审计与计划入库（本节） | 文档提交；基线 parity/version 通过 | 0.3h |
| N14-1 | 系统集成：`singleInstance` + `secondInstance`/`reopen` 唤起、`GlobalShortcut` Alt+Shift+O 唤起并聚焦快速新建、设置页开机自启（`Application.launchAtLogin`/`setLaunchAtLogin`）、平台能力说明 | `nsh check` 0；新增设置页通用/快捷键用例 | 1.5h |
| N14-2 | 详情：子任务行内重命名 + 提升为独立任务；提醒自定义 `YYYY-MM-DD HH:mm` 添加、行内编辑（删旧建新）、持续间隔选择/开关；附件从剪贴板粘贴图片、`attachment.export` 导出到 `exports/` | check 0；新增 3 用例（子任务、提醒、附件） | 2.5h |
| N14-3 | 设置页 1:1：左导航 184 + 内容 720 + GPUI 13 分区（外观/数据/待办/日历/安全/同步/备份/快捷键/模板/冲突记录/通知/诊断/关于），保留全部既有管理/高级能力；新增快捷键速查分区 | check 0；既有用例更新后全绿；导航几何/分区切换用例 | 2.5h |
| N14-4 | UI 收口：标题栏居中搜索 280–480（Ctrl+F 聚焦）、状态栏对齐 GPUI 计数/主题/加密徽标；云端孤儿附件清理 UI、关于页更新日志列表、`?` 快捷键帮助弹层 | check 0；新增标题栏/云端清理/更新日志用例 | 2.5h |
| N14-5 | 性能与发版证据：新增 `scripts/perf-probe.mjs`（打包版启动落库耗时 + 内存采样口径），`nsh-parity` 白名单收缩，docs/08/AGENTS/CHANGELOG/本节回填 | `nsh-parity` → `NSH_PARITY_OK`；perf 脚本产出；版本门禁通过 | 1.5h |
| N14-6 | 终验：check + test ×2 + parity + sync-version/bump + package + smoke + 文档回填 | 全部退出码 0；证据写入 §14.5 | 1.5h |

### 14.3 施工记录

| 节点 | 落地内容 | 提交 |
| --- | --- | --- |
| N14-0 | 第 14 轮审计与 Oracle/原子节点计划入库 | `d5a065a5` |
| N14-1 | `nsh.json` 启用 `singleInstance`；`Application.setQuitMode("explicit")` + `secondInstance`/`reopen` 唤起主窗；`GlobalShortcut.register("alt+shift+o", openQuickAdd)`；设置页「通用」分区（开机自启 `launchAtLogin`/`setLaunchAtLogin` 写系统真值并回读、单实例/热键状态、托盘驻留说明）；关窗收进托盘、托盘「快速添加任务」；快捷键速查表 `app/shortcuts.ts` | `27313fc4` |
| N14-2 | 子任务行内重命名（`subtask.update`）+ 提升为独立任务（`subtask.promote`）；提醒自定义 `YYYY-MM-DD HH:mm` 添加、行内编辑时刻/持续开关/间隔档位（1/5/10/15/30/60 分钟，删旧建新）；附件剪贴板图片粘贴（`Clipboard.hasImage/readImage`）与导出（新增 `attachment.export` 路由路由到 `asset_api::export_task_attachment` 写 `<数据目录>/exports/`）；`parseLocalDateTime`/`formatConstantInterval` 纯函数 | `803c51aa` |
| N14-3 | 设置页 1:1 重构：左导航 184（`SETTINGS_SECTIONS` 13 分区，顺序/名称对齐 GPUI）+ 内容区最大 720（py20/px20/gap16）；原全部分区按语义归位（通用+数据、待办含视图/侧栏/完成/标签/项目/回顾、同步含密钥恢复、备份含云端、模板含筛选器、通知含摘要、诊断含维护、关于含更新日志）；新增「快捷键」分区 | `1df2c1a9` |
| N14-4 | 标题栏居中搜索 280–480（视口 34%，≥840 显示）；`Ctrl+F` 聚焦搜索、`Ctrl+N` 新建、`?` 快捷键帮助弹层；状态栏对齐 GPUI（版本胶囊进关于/更新日志、任务/未完成/已完成/今日计数、主题与 SQLCipher/SQLite 徽标）；云端孤儿附件扫描/清理与分桶回收 UI；关于页更新日志列表 | `1df2c1a9` |
| N14-5 | `nsh-parity` 移除已落地的 `export_task_attachment` 白名单项，新增 `singleInstance`/性能探针/第 14 轮登记与零 nsh-miuix 依赖硬门禁；新增 `scripts/perf-probe.mjs`；同步 docs/08、AGENTS.md、README、CHANGELOG | 见下条文档提交 |

### 14.4 诚实边界

- 全局热键与开机自启由 nsh 0.9 原生 API 承担；无头测试不触达真实系统注册表/热键，
  真实平台注册以打包版人工验证为准，代码路径保证失败可降级并提示。
- Mica（`backdrop: "window"`）受 NSH Win32 后端支持范围限制，维持 §13.6 登记，不伪造视觉证据。
- macOS/Linux 打包与签名仍依赖对应宿主/证书，沿用 §12.4 边界。
- 应用内更新：`nsh.json` 的 `updater.publicKey` 已配置 bootstrap 密钥公钥（第 14 轮补齐，
  否则 `nsh package` 拒绝自定义更新源）；私钥不入库（本机 `apps/desktop-nsh/.nsh/keys/orbit.secret`），
  GitHub Secret `NSH_UPDATER_SECRET` 未配置前 CI 清单仍未签名，应用内安装保持不可用——
  属外部密钥配置边界，已在 docs/08 §3.4 写明配置动作与轮换风险。

### 14.5 终验记录（2026-12-16）

| 项 | 命令 | 结果 |
| --- | --- | --- |
| 类型/构建 | `cd apps/desktop-nsh && nsh check .` | `✓ checked orbit-native (2.5s)` / `✓ built the Rust crate orbit-native (3.3s)`，**EXIT=0**（须在应用目录内跑；仓库根会命中根工具链 1.96 而报 nsh-core 需 1.97） |
| TS 独立校验 | `node apps/desktop-tauri/node_modules/typescript/bin/tsc -p apps/desktop-nsh/tsconfig.json --noEmit` | 退出码 0（多轮） |
| 无头用例 | `node apps/desktop-nsh/scripts/test.mjs` | **29 tests: 29 passed, 0 failed**（43.3s / 34.6s，**连跑两遍**，EXIT=0；21→29 新增 8 例） |
| 对标门禁 | `node perf-metrics/nsh-parity.mjs` | 功能两侧共 117 项；Tauri 独有 44（白名单 44）；NSH 独有 8（白名单 8）；流程 19 项 + 零 nsh-miuix 依赖全 ok；`NSH_PARITY_OK` |
| 版本门禁 | `node apps/desktop-nsh/scripts/sync-version.mjs --check` / `node scripts/bump-version.mjs --check` | `NSH_VERSION_OK 0.1.4`；`VERSION_SYNC_OK: 0.1.4` |
| 打包 | `node apps/desktop-nsh/scripts/package-windows.mjs` | `✓ built the release runner for Windows (32m 3s)` / `✓ packaged .nsh\out\Orbit and .nsh\out\Orbit.zip`，产出 `Orbit.exe`、`Orbit-0.1.4-windows-x86_64.zip`（18,136,049 B）、`Orbit.iss`（本机未装 Inno Setup 6，未编译安装器），**EXIT=0** |
| 产物冒烟 | `node apps/desktop-nsh/scripts/smoke-packaged.mjs` | `ORBIT_NSH_SMOKE_OK pid=29940 booted=true`（临时数据目录启动并真实落库 `orbit.db` + `settings.json`） |
| 性能采样 | `node apps/desktop-nsh/scripts/perf-probe.mjs` | `bootMs=797`，`idleRssMB=75.7`，`steadyRssMB=75.6`，`cpuSecAfter4s=0.47`；`ORBIT_NSH_PERF_OK` |
| 组件纯净度 | `nsh-parity` 源码扫描 + grep | 壳层源文件零 `nsh-miuix` / `Miuix*` 引用；组件只用 nsh 原生 + `nsh/base` |
| 更新链 | `nsh.json` updater | `url` 指向 `latest-nsh.json` + bootstrap `publicKey`；`NSH_UPDATER_SECRET` 未入库（外部密钥项，见 §14.4/docs/08） |

---

## 15. 第 15 轮：nsh 0.10 nightly 升级、Mica/窗口钮 1:1 与响应式/虚拟化收口（2026-12-17）

触发：用户要求完整端到端全流程开发（必须使用互联网最新 nsh 与 nsh-kit 技术栈，即使处于测试阶段；
以 GPUI / Rune / Tauri 为基准 1:1 复刻布局与功能；在像素对齐基础上优化布局、动效、交互与性能；
交付可直接编译运行的完整生产版本）。

### 15.1 基线与工具链

| 项 | 事实 |
| --- | --- |
| 框架版本 | nsh **nightly 2026-12-16（`cff5125`，0.10.0 系列最新构建）**：GitHub `nightly` 通道（2026-12-16 14:59Z，晚于 v0.10.0 稳定版 11:03Z 4 小时）为当前最新版本，按用户口径「无论是否测试阶段」采用；`nsh-windows-x86_64.zip` SHA256 `40424f08…c9ab53` 与官方 `.sha256` 一致；本机解压到 `D:\DevTools\tools\nsh-0.10.0\dist\nsh` |
| nsh-kit | 官方组件套件即随行 `nsh/base`（nsh 0.10.0 原语，无独立 npm/crates `nsh-kit` 包）；组件层仍零第三方 UI 库 |
| 依赖 | `ext/orbit-native` `nsh-core = "0.10.0"`（lock 随 `nsh check` 更新）；`nsh.json` `"nsh": ">=0.10"` |
| CI/发版 | `.github/workflows/ci.yml`、`release.yml` 的 `nsh-cli`/`nsh-windows-host`/`nsh-windows-app` 固定版本 0.9.0 → **0.10.0** |
| 破坏性变更核验 | 0.10 对 `Dialog`/`Menu`/`Tabs`/`Input`/`Window` 等既有 API 无移除；新增的 effect/组件体写信号告警、样式严格校验、主题 token 驱动均已在代码中适配（见 15.2） |

### 15.2 本轮落地

| 面 | 内容 | 验证 |
| --- | --- | --- |
| 响应式卫生 | `ThemeScope` 的核心动作（`setColorScheme`/`setFontScale`/`setTheme`）包 `untracked`；store 状态信号写路径统一 `untracked`（`signal` 包装：set/update 隔离，避免 nsh 0.10 debug 把 effect / 控件回调上下文的写视为图重入）；`NewTaskDialog`/`NewProjectDialog`/`NewLabelDialog`/`PlanDayDialog`/`DetailPanel` 标题与描述草稿/`SyncSection` 13 项草稿/`DigestSection` 草稿改 `linkedSignal`；`SettingsView` 首次加载移到 `effect` | 自有代码 effect 写告警 142 → 0；全部 33 用例通过 |
| 属性响应式 | `UiText`/`Icon`（Canvas `draw` 内读 props，信号驱动重绘）/`TextField`/`Checkbox`/`ProgressIndicator`/`DropdownMenuItem`/`NavigationBarItem`/`TabRow`+`Tab`（context 改值访问器，选中态真实跟随信号）/`ColorPalette`/`TaskRow`/标题栏搜索宽度（随 `windowSize()` 重算居中）均改为在 JSX 绑定 / draw 内读 props | 新增「TabRow 选中态响应式」用例；全量 UI 用例绿 |
| 字号档位 | 五档 0.923–1.231 改走 nsh 0.10 `setFontScale`（只缩文字不缩几何，对应设置页「全局文字五档（几何不缩放）」）；移除整页 `globalScale` 变换与 `uiScale` 旧状态，保留 `orbit_ui_scale` 旧键到最近档位的兼容映射 | 新增「字号缩放不改几何」用例（spanStyle 字号增大 + `settings-nav` 仍 184 / 标题栏仍 48） |
| Windows Mica | `nsh.json` `window.backdrop = "window"`（nsh 0.10 Win32 后端 DWM `DWMWA_SYSTEMBACKDROP_TYPE = Mica`，Windows 11 22H2+）；壳层根背景 `bg-background/60 dark:bg-background/85`、标题栏/侧栏/状态栏透明透出 Mica（对齐 Tauri 半透明口径；非 Win11 由系统回落窗口底色） | `nsh run --target windows` 真窗 + `PrintWindow` 截图目检（`docs/screenshots/nsh-r15-devhost-*.png`，本机留存） |
| 窗口按钮 1:1 | `nsh.json` `titleBar.controls = "app"` + 3 枚 `desktop={{ windowControl }}` 视图：46×32 顶对齐贴右（GPUI `CAPTION_BUTTON_*`），最小化/最大化⇄还原（`windowState()` 驱动图标与标签）/关闭；关闭悬停 `#c42b1c` 白图标，非关闭悬停 `muted` 底 | 新增「Argus 标题栏几何」用例：1280 下标题栏 48、搜索 435×32@x=423、控件组 x=1142；960 搜索 326@x=317；600 搜索隐藏控件仍贴右 |
| 列表虚拟化 | 任务列表与表格视图改 nsh 0.10 `List`（`estimatedItemSize=30`、`keyExtractor`、按 `row().kind` 的 `computed` 分支、回收行只通过访问器读值；空态独立） | 新增「虚拟列表滚动后回收行仍绑定原任务」用例（24 条→滚动→点开最后一行详情标题一致） |
| 上游调试告警 | nsh-base 0.10 的 `Tabs`（`Roving` 注册在 Tab 组件体写内部信号）与 `MenuItem` 响应式 prop 在 debug 构建会输出 `signal written in component body/effect` warn；属上游内部行为，`#[cfg(debug_assertions)]` 在 release 构建剥离，不影响功能与打包产物 | 全量用例仅余此类上游 warn（0 条自有代码写入告警） |
| 门禁 | `perf-metrics/nsh-parity.mjs` 流程段新增 4 条：`nsh-core 0.10`、`backdrop = window`、`controls = app`、计划第 15 轮 | `NSH_PARITY_OK` |

### 15.3 诚实边界

- Mica 依赖 Windows 11 22H2+（本机 build 26300 实机验证）；Windows 10 上系统不绘制背景，半透明壳层叠在窗口默认底色上，无黑屏。
- macOS/Linux 打包与签名仍依赖对应宿主/证书（沿用 §12.4）；`NSH_UPDATER_SECRET` 外部密钥边界、真实系统热键/自启注册的桌面宿主复核沿用 §14.4。
- 全局角标/小组件与农历全量数据源未接维持 §9.1 登记；本轮不新增业务域。

### 15.4 终验记录（2026-12-17）

| 项 | 命令 | 结果 |
| --- | --- | --- |
| 类型/构建 | `cd apps/desktop-nsh && nsh check . --format json` | `✓ Checked orbit-native (1.5s)`；`{"version":1,"ok":true,"root":"...\apps\desktop-nsh","errors":0,"warnings":0,"diagnostics":[]}`（nightly 0.10；两次运行均 0） |
| TS 校验 | `node apps/desktop-tauri/node_modules/typescript/bin/tsc -p apps/desktop-nsh/tsconfig.json --noEmit` | 退出码 0 |
| 无头用例 | `node apps/desktop-nsh/scripts/test.mjs` | **33 tests: 33 passed, 0 failed**（20.0s / 20.8s 连跑两遍，29→33 新增 4 例） |
| 对标门禁 | `node perf-metrics/nsh-parity.mjs` | 功能两侧共 117 项；Tauri 独有 44（白名单 44）；NSH 独有 8（白名单 8）；流程项 + 零 nsh-miuix 依赖全 ok，`NSH_PARITY_OK` |
| 版本门禁 | `sync-version.mjs --check` / `bump-version.mjs --check` | `NSH_VERSION_OK 0.1.4`；`VERSION_SYNC_OK: 0.1.4` |
| 打包 | `node apps/desktop-nsh/scripts/package-windows.mjs` | `✓ Built the release runner for Windows (22m 39s)` / `✓ Packaged .nsh\out\Orbit and .nsh\out\Orbit.zip (1.7s)`，退出码 0；`Orbit.exe` 53,474,816 B、`Orbit-0.1.4-windows-x86_64.zip` 32,301,875 B（本机未装 Inno Setup 6，仅出 `.iss`） |
| 产物冒烟 | `node apps/desktop-nsh/scripts/smoke-packaged.mjs` | `ORBIT_NSH_SMOKE_OK pid=15200 booted=true`（打包版启动并真实落库） |
| 性能采样 | `node apps/desktop-nsh/scripts/perf-probe.mjs` | `bootMs=126`（基线 797）、`idleRssMB=78.7`、`steadyRssMB=78.7`（基线 75.7，+3.0MB，nsh 0.10 runner 体积增长所致，可接受）、`cpuSecAfter4s=0.39`（基线 0.47）；`ORBIT_NSH_PERF_OK` |
| 真窗目检 | `nsh run . --target windows` + `PrintWindow(PW_RENDERFULLCONTENT)` | 打包版与 dev host 均渲染正常：标题栏 48、自绘 46×32 窗口钮（min/max/close）、居中搜索、侧栏 184、Mica 半透明壳层；截图 `docs/screenshots/nsh-r15-devhost-*.png`、`docs/screenshots/nsh-r15-packaged.png`（本机留存） |

---

## 16. 第 16 轮：nsh 0.10.1 升级、Tauri 功能面对齐与体验/性能收口（2026-12-18）

触发：用户要求完整端到端全流程开发：使用互联网最新 nsh / nsh-kit 技术栈（无论测试/稳定阶段）、TSX 优先 Rust 补性能、以 Tauri 为唯一功能基准并保留现有 Apple-inspired UI 语言、补齐布局/动效/交互/性能并交付可生产版本。

### 16.1 基线与 Oracle

- 框架版本：**nsh 0.10.1（`b799cb0`，2026-12-18 08:01 UTC，crates.io 最新稳定版，晚于 2026-12-17 nightly）**；`nsh-kit` 即随行 `nsh/base` 无样式行为原语（同 0.10.1 版，无独立包）。
- 依赖升级：`ext/orbit-native` `nsh-core = "0.10.1"`；CI / release 的 `nsh-cli` / `nsh-windows-host` / `nsh-windows-app` 0.10.1；`nsh-parity` 门禁同步。
- 设计语言：保留 7af10dc Apple-inspired 体系（同心圆角 26/22/16/14/12/10、32/22/17/15/13/12 字阶、墨色玻璃胶囊），新页面全面吃 `core/theme` token，消除暗色下不可见的 raw hex。
- Oracle：`nsh check` 0；`tsc` 0；无头用例全绿只增不减（≥33，连跑两遍）；`nsh-parity` → `NSH_PARITY_OK` 且已落地项从白名单移除；打包 + 冒烟 + 性能采样通过；文档/CHANGELOG 同步。

### 16.2 功能对齐（对照 Tauri，逐域落地）

| 域 | 落地内容 |
| --- | --- |
| 快速输入 | `app/nlp.ts` 移植 NLP v2（日期/时刻/时长/重复/优先级/#项目/@标签），快速添加实时预览 chips + 视图默认 18:00/周五/我的一天/收藏注入；新建任务弹层补描述/开始/自定义截止/时长/重复/标签/模板子任务 |
| 视图与列表 | 新增 计划内 / 未完成 / 已完成（Logbook 按完成日倒序分组）；排序（手工/截止/优先级/标题/创建/完成 × 升降序）；批量选择工具条（完成/取消完成/改期/优先级/移动项目/收藏/我的一天/全选/删除）；任务右键菜单（详情/完成/收藏/我的一天/今天/明天/下周/清除截止/复制/删除）；侧栏筛选器分组；项目树父子嵌套 + 项目视角聚合后代 + 项目编辑（上级文件夹/回顾周期） |
| 日历 | 五档：月 / 周 / 年（12 迷你月 + 干支生肖）/ 议程 / 时间轴（日/三日/周/两周 24h 时间块）；农历/节气/节日副标签（`app/lunar.ts` + `app/almanac.ts`）；截止/开始日期口径切换；选中日任务侧栏 + 当日 NLP 快速添加；右键日格新建；节假日更新/取消 |
| 管理与流程 | 收件箱分诊（逐卡归项目/今明/清日期/优先级循环/跳过/删除/汇总）；引导式周回顾（逾期/无日期/停滞三步 + 批量顺延 + 唤醒）；项目回顾中心视图（到期项目/开始回顾/已回顾/稍后一周/周期切换）；全局搜索 Ctrl+K（core search FTS+拼音 tasks/projects/comments）；命令面板 Ctrl+P（命令/跳转/最近任务）；快捷键速查更新 |
| 详情与附件 | 状态（待办/进行中/已完成）、预计时长编辑、拖放附件挂载（`attachment.add_path`）、系统保存对话框导出（`pickSavePath`）/系统默认应用打开（`openPath`）、未同步标记；批量状态 |
| 同步/备份 | `sync.now` 模式（push_only/pull_then_push/force）+ 取消 + 状态；v2 改密自动 rekey + 失败回滚；v1→v2 升级；`sync_on_change` 5s 防抖；KeyMismatch 识别与恢复提示；同步历史范围筛选；STS Session Token；备份定时调度 tick（60s）+ 偏好（频率/时刻/星期/日期/月份/上次/下次）；云端/本地恢复与删除确认 |
| 系统与数据 | 节假日 `fetch_range`/`cancel_fetch`/`auto_update`/`is_on` 路由 + 自动更新窗口；CSV 导入进度条与取消；每日摘要预览；开源组件清单；跨零点滚动刷新；开机自启/单实例/全局热键/托盘沿用 |
| P0 修复 | 900–1199 折叠轨项目/标签不可达 + 侧栏折叠持久化；统计进度条比例 100% 错；统计失败空白 + 重试；详情加载竞态/旧数据/草稿重置；ColorPalette HEX 逐字编辑 + 选中态；看板已完成列与状态；设置导航/筛选弹层溢出；备份偏好快照不响应；暗色 raw 颜色不可见；回收站单条确认/过期清理/到期文案；解锁 busy 态 |

### 16.3 性能与动效

- 派生缓存：`projectScopeMap` / 项目未完成计数 / 活跃筛选条件解析一次 / 热力图索引与最大值 / 年视图按日索引 / 象限一次性分组 / 月历任务映射（替代逐格全量扫描）。
- 虚拟化：任务列表 / 表格 / 回收站使用 `List`；任务行自适应列宽（<1040 隐藏项目/截止列）；日历/看板按需渲染。
- 动效：菜单入场/退场过渡（`popupStartingClass`/`popupEndingClass` + `transition`）；按钮/图标钮/开关/色板 hover/active/focus-visible 过渡；`motion-reduce:transition-none` 尊重减少动效；toast 桌面 4.5s 自动收起 + `role=status` + 底部导航避让。
- 无障碍：行/导航/色板 `role`/`accessibilityState`；破坏性确认 `alertdialog`；附件/关联可点击区域语义化。

### 16.4 诚实边界

- 日历拖拽改期与时间轴块拖拽（Tauri 的 timeslot-drag）本轮未做指针拖拽，改期走右键菜单/批量改期与详情字段。
- 看板列间拖拽未做，状态切换走详情/批量/右键；表格排序走表头点击。
- 同步进度为运行中状态 + 取消（nsh 桥为请求-响应单入口，无 Tauri 事件流逐阶段进度事件）。
- macOS/Linux 打包、安装器签名、`NSH_UPDATER_SECRET` 仍属外部宿主/密钥边界（沿用 §12.4/§14.4）。

### 16.5 终验记录（2026-12-18）

| 项 | 命令 | 结果 |
| --- | --- | --- |
| 类型/构建 | `cd apps/desktop-nsh && nsh check . --format json` | `✓ Checked orbit-native (4.2s)`；`{"version":1,"ok":true,"errors":0,"warnings":0,"diagnostics":[]}`（Rust 侧前次 `Built the Rust crate orbit-native (43.0s)` 通过） |
| TS 校验 | `node apps/desktop-tauri/node_modules/typescript/bin/tsc -p apps/desktop-nsh/tsconfig.json --noEmit` | 退出码 0 |
| 无头用例 | `node apps/desktop-nsh/scripts/test.mjs` | **41 tests: 41 passed, 0 failed**（25.2s / 23.9s 连跑两遍，无 warn/error；33 → 41 新增 8 例：NLP/Logbook/日历五档/分诊/周回顾/全局搜索/命令面板/批量） |
| 对标门禁 | `node perf-metrics/nsh-parity.mjs` | 功能两侧共 130 项；Tauri 独有 31（白名单 31）；NSH 独有 9（白名单 9）；流程检查全 ok + 零 nsh-miuix；`NSH_PARITY_OK`（白名单 44 → 31） |
| 版本门禁 | `sync-version.mjs --check` / `bump-version.mjs --check` | `NSH_VERSION_OK 0.1.4`；`VERSION_SYNC_OK: 0.1.4` |
| 发版护栏 | `vitest run src/test/release-consistency.test.ts` | 12/12 passed（0.43s） |
| 静态门禁 | `audit-unbounded --gate` / `bridge-parity` / `oss-parity --gate` | 0 违例；通过；清单 129 vs 依赖 130 一致 |
| 打包 | `node apps/desktop-nsh/scripts/package-windows.mjs` | 首包 `✓ Built the release runner for Windows (40m 53s, 本机他项目占用 cargo 锁)` / `✓ Packaged .nsh\out\Orbit and .nsh\out\Orbit.zip (1.3s)`；复包缓存 `Built App.tsx (330.3 KB js)` + 1.8s 产出最新 bundle；`Orbit.exe` 54,035,456 B、`Orbit.zip` / `Orbit-0.1.4-windows-x86_64.zip` 22,510,107 B、`Orbit.iss`（本机未装 Inno Setup 6，未编译安装器） |
| 产物冒烟 | `node apps/desktop-nsh/scripts/smoke-packaged.mjs` | `ORBIT_NSH_SMOKE_OK pid=48480 booted=true`（打包版启动并真实落库 `orbit.db` + `settings.json`） |
| 性能采样 | `node apps/desktop-nsh/scripts/perf-probe.mjs` | `bootMs=131`、`idleRssMB=83.3`、`steadyRssMB=83.3`、`cpuSecAfter4s=0.38`；`ORBIT_NSH_PERF_OK`（§15 基线：126ms / 78.7MB / 0.39s；RSS +4.6MB 随 runner 体积 54.0MB 增长，可接受） |
| 真窗截图 | PrintWindow 采集尝试 | 本轮未采得（本机采集脚本超时；不伪造截图）。视觉与交互以 41 例无头用例（含日历五档/布局/响应式/虚拟化/字号几何）与打包冷启动冒烟为准 |

---

## 17. 第 17 轮：nsh nightly 2026-12-18 升级、原生拖拽四域与 Tauri 交互面补齐（2026-12-19）

触发：用户要求完整端到端全流程开发——使用互联网最新 nsh / nsh-kit（含测试/nightly）、不得 webview；
以 Tauri 桌面实现为唯一功能基准并保留现有 Apple-inspired UI；补齐布局/动效/交互/性能并交付可生产版本。

### 17.1 基线、工具链与审计

| 项 | 事实 |
| --- | --- |
| 分支 | `git fetch --all --prune` 后仅 `main`（`a51cb55`，已含 origin/main）无其它可合并分支；工作区干净 |
| 最新 nsh | **nightly 2026-12-18（`f930f60`，2026-12-18T14:13:52Z 发布，晚于 v0.10.1 稳定版 11:15Z）**；`nsh-windows-x86_64.zip` 139,342,667 B，SHA256 `f0980b9d94eb08e458426ad2e727467fa033a1aa787f41729e69a56e50daadc0` 与 GitHub API asset digest 一致；解压到 `C:\Users\wait\.nsh-dist\nightly-2026-12-18\extracted\nsh`，`nsh --version` → `nsh 0.10.0 (f930f60 nightly 2026-12-18)` |
| nsh-kit | 官方随行套件即 `nsh/base`（同 nightly 构建；crates.io / GitHub 无独立 `nsh-kit` 包，`nsh-core`/`nsh-base` 无第三方 UI 库） |
| 版本约束 | nightly CLI 的 `.nsh/rust-describe` 生成 git rev `f930f60` 的 `nsh-core`/`nsh-base`，并拒绝高于自身版本的 crate；`ext/orbit-native` 固定 `nsh-core = "=0.10.0"`（crates.io 0.10.0，与 nightly 同线） |
| 基线门禁 | `nsh-parity` → `NSH_PARITY_OK`（共享 130 / Tauri 独有 31 白名单 / NSH 独有 9 白名单）；`sync-version --check` → 0.1.4；`bump --check` → VERSION_SYNC_OK |
| 差距审计 | 三路对照 Tauri 前端（features/todo/desktop、components/settings、components/layout、hooks）与 NSH 壳（app/*.tsx）：P0 = 原生拖拽整域缺失（列表/看板/日历/时间轴/项目侧栏）、TodayStrip 今日上下文条 + 每日容量预算、任意日期时间选择器、描述多行+Markdown+悬停预览、新建任务未带视图默认；P1 = 右键菜单能力、表格排序方向/列、侧栏项目菜单/归档/折叠、子任务嵌套/关联搜索/重复规则加深、设置项（描述预览/持续提醒默认/安全确认等）、列表键盘与范围多选、布局/排序/日历口径持久化、标题栏同步状态、待办提醒 toast 选项、窄窗搜索；P2 = 设置页深项（主题预设、日历范围抓取、云备份预览、诊断选单等） |

### 17.2 完成判据（Oracle）

| # | 判据 | 验证方式 |
| --- | --- | --- |
| N17-O1 | 最新工具链可用 | 本机 `nsh --version` 为 `nightly 2026-12-18 (f930f60)`；`ext/orbit-native/Cargo.toml` 适配 nightly；`nsh check .` 退出码 0；`tsc` 0 |
| N17-O2 | 无头用例只增不减 | `node apps/desktop-nsh/scripts/test.mjs` 全绿、数量 ≥ 41 且新增拖拽/TodayStrip/交互用例通过（连跑两遍） |
| N17-O3 | 原生拖拽四域落地 | 列表手排、看板跨列/重排、日历月周改期（保留时刻）、项目侧栏重排/嵌套/顶层，均有 `dragValue`/`onDrop` + 拖拽态样式 + `app.drag` 无头断言 |
| N17-O4 | Tauri 功能缺口补齐 | TodayStrip + 容量预算；列表/表格/日历右键与操作；任意日期时间选择器；描述多行/Markdown/悬停预览；新建视图默认；表格排序方向；持久化；子任务嵌套/关联搜索；安全确认与设置项等（按 17.3 节点逐条有测试证据） |
| N17-O5 | 体验与性能 | 拖拽/悬停/弹层动效（`transition` + `data-dragging:`/`data-drag-over:`）落地；热路径走 `computed` 缓存；`perf-probe` 启动/内存不劣化 |
| N17-O6 | 对标/版本/发版门禁 | `nsh-parity` → `NSH_PARITY_OK`（已落地项从白名单移除、新增第 17 轮与 nightly 流程检查）；`sync-version --check`、`bump --check`、`release-consistency` 全绿 |
| N17-O7 | 可打包可启动 | `package-windows.mjs` 产出 + `smoke-packaged.mjs` → `ORBIT_NSH_SMOKE_OK`；`perf-probe.mjs` → `ORBIT_NSH_PERF_OK` |
| N17-O8 | 文档同步 | 本节回填终验证据、CHANGELOG Unreleased 条目、README/AGENTS 口径一致 |

### 17.3 原子节点（每节点独立可验证，完成即提交 main）

| 节点 | 交付 | 验收 | 预估 |
| --- | --- | --- | --- |
| N17-0 | 拉取/合并核对 + 三路审计 + 本节计划入库 | 本节提交；`nsh-parity` / 版本门禁基线通过 | 0.3h |
| N17-1 | nsh nightly 2026-12-18 工具链接入：`ext/orbit-native` `nsh-core = "=0.10.0"`、锁文件更新、CI/release/门禁口径更新（本机 nightly，CI 固定 0.10.1 兼容） | `nsh check .` 0；`nsh-parity` 0；`nsh --version` nightly | 0.5h |
| N17-2 | 拖拽原语与纯函数（`app/drag.ts`：`midpoint`、`rescheduleDue/Start`、看板列/卡目标判定、项目落点规划 `planProjectDrop`）+ 列表手工拖拽排序（行内落点上下半区插前/插后、拖拽态、`task.position` 持久化） | `nsh check` 0；`app.drag` 用例：拖 A 到 B 前后改变手排顺序并落库 | 2h |
| N17-3 | 看板拖拽：卡片拖到列/卡片改状态/优先级/项目 + 列内 `position` 重排；拖拽预览与列/卡 `data-drag-over:` 高亮；非手工排序档提示 | `nsh check` 0；新增看板拖拽用例（状态列/优先级列/项目列各一） | 2h |
| N17-4 | 日历月/周格拖拽改期：任务 chip 可拖，日格 `onDrop` 按当前 `basis` 改 `due_date`/`start_date`（保留原时分；零点/无日期→18:00；同日不写库）；toast 反馈 | `nsh check` 0；新增日历拖拽用例（验证 due 改期保留时刻 + 起始口径） | 1.5h |
| N17-5 | 侧栏项目树拖拽：同级重排（上/下半区）、右移嵌套为子项、拖到「项目」分区头移到顶层；`project.update` 写 `sort_order`/`parent_uuid`；防环；拖拽态/指示 | `nsh check` 0；新增项目拖拽用例（重排/嵌套/顶层）+ 树结构断言 | 2h |
| N17-6 | 今日上下文条 TodayStrip（今日已达成 + 今日已排/每日预算三档色 + 每日容量输入，`Storage` 持久化键 `orbit_capacity_budget_minutes`，空则自隐藏）与容量纯函数 | `nsh check` 0；新增 TodayStrip 用例（完成计数/预算写入与提示） | 1.5h |
| N17-7 | Tauri 交互面批 A：视图默认注入新建弹层；表格表头排序方向切换；任意日期时间选择器（可复用月历 + 时刻）接详情截止/开始与新建；描述多行编辑 + 轻量 Markdown 渲染 + 悬停预览设置；布局/排序/隐藏完成/日历口径持久化；右键菜单补优先级/项目/标签/删除确认；窄窗搜索框；`mod+k`/`mod+p` 编辑中可用 | `nsh check` 0；每项新增/更新用例；既有用例全绿 | 5h |
| N17-8 | Tauri 管理/详情面批 B：子任务嵌套（父子缩进/添加子项/提升）；关联任务搜索选择器；重复规则周几/结束预览；安全主密码清除需验证/设置确认；日历设置范围抓取 + 取消；项目侧栏右键菜单/归档区/删除保护；设置项描述预览开关与持续提醒默认间隔；待办提醒 toast 推迟选项 | `nsh check` 0；新增/更新用例；全部通过 | 4h |
| N17-9 | 体验/性能收口：拖拽/悬停/弹层过渡；热路径 `computed` 缓存（日历月格/项目色/列表派生）；修复审计中布局瑕疵；`perf-probe` 复查 | `nsh check` 0；test ×2；`perf-probe` 达标 | 2h |
| N17-10 | 终验：check/test×2/parity/version/release-consistency/静态门禁/package/smoke/perf-probe/文档回写 | 全部退出码 0；证据回填 §17.5 | 1.5h |

### 17.4 诚实边界（施工前登记）

- 时间轴（timeline）Tauri 侧存在块移动/缩放拖拽（`timeline-panel.tsx:163-237`），本轮优先落地月/周改期与四域核心；时间轴块拖拽若未完成如实登记并在 §17.5 说明。
- macOS/Linux 打包、安装器签名、`NSH_UPDATER_SECRET` 仍属外部宿主/密钥边界；沿用 §12.4/§14.4。
- nsh 为滚动 nightly（同日重编），CI 仍以 crates.io 0.10.1 为可复现基线（与 nightly 0.10.0 同线），本机开发/验收以 nightly 为准。

### 17.5 施工记录与终验（2026-12-19）

| 节点 | 落地内容 | 提交 / 证据 |
| --- | --- | --- |
| N17-0 | 拉取核对（仅 main，无其它可合并分支）+ 三路差距审计 + §17 计划 | `3b1dd94` |
| N17-1 | 本机 nsh 换装 nightly 2026-12-18（`f930f60`，zip SHA256 `f0980b9d…adc0` 与 API digest 一致；cargo git 缓存离线化，仅稀疏检出 `crates/`）；`nsh-core = "=0.10.0"`；`pickSavePath` → `FileDialog.saveFile` | `nsh --version` → `nsh 0.10.0 (f930f60 nightly 2026-12-18)`；`nsh check . --format json` → `ok:true, errors:0, warnings:0` |
| N17-2 | `app/drag.ts` 纯函数（中值/落点/改期/项目树落点规划）+ 列表行拖拽（上下半区插入线、预览、`task.position`、非手工档提示） | 用例「reorders tasks by dragging rows in manual sort」通过 |
| N17-3 | 看板卡片/列拖拽：状态/六档优先级（6 列精确分档）/项目跨列改归属 + 列内重排，列与卡 `data-drag-over` 高亮 | 用例「drags board cards across status and priority columns」通过 |
| N17-4 | 日历月/周 DayCell 拖拽改期（按截止/开始口径，保留时刻；零点/无日期→18:00；开始日期零点），chip `label:任务 …` + `data-dragging` 预览 | 用例「reschedules a task by dragging its calendar chip to another day」通过（含详情 09:30 时刻保留校验） |
| N17-5 | 项目侧栏树拖拽：上下半区同级重排、行内右移（≥62% 宽）嵌套子项、拖到「项目」分区头移回顶层；全量 DFS 序写 `sort_order` + `parent_uuid`，防环 | 用例「reorders, nests and lifts projects by dragging in the sidebar」通过 |
| N17-6 | `TodayStrip` + `app/capacity.ts`：今日已达成/今日已排/预算三档色、每日容量输入、`orbit_capacity_budget_minutes` 持久化、空态自隐藏 | 用例「shows today's done count and daily capacity budget in the today strip」通过 |
| N17-7 | 新建任务视图默认（今天/计划内/本周/我的一天/收藏）；`DatePickerDialog` 接详情截止/开始；多行描述 + `app/markdown.tsx` Markdown 渲染 + 任务行描述悬停预览（可关）；表格升降序切换 + 开始/时长列；右键菜单优先级/项目二级面板/多选 + 日历议程/周列表右键；布局/排序/显示完成/日历口径持久化；窄窗页头搜索；Ctrl+K/P 输入中可用、Ctrl+Z 撤销；Shift 区间多选 | 用例「applies view create defaults…」「picks an arbitrary due date…」「edits a multiline description…」「toggles table sort direction…」通过 |
| N17-8 | 子任务嵌套（缩进/添加子项/移至顶层/提升）、关联任务搜索选择器、主密码双确认与清除前 `master.verify` 校验（状态读取失败不降级）、节假日年份/区间拉取、持续提醒默认间隔 | 用例「nests and lifts subtasks…」「searches tasks in the relation picker dialog」通过；`nsh check` 0 警告 |
| N17-9 | 日历月格/项目色映射、看板分列 computed 缓存；`data-dragging:`/`data-drag-over:` + 过渡；`TaskContextMenuOverlay` 改为 `If` 响应式分支（修复组件体早退导致菜单不随信号更新的隐患） | `nsh check` 0；本轮 53 用例全绿（52/52 ×2 + 右键菜单面板用例单独通过） |
| N17-10 | 终验与文档回写（见下表） | 见 §17.5.1 |

#### 17.5.1 终验记录

| 项 | 命令 | 结果 |
| --- | --- | --- |
| 工具链 | `nsh --version`（nightly 解压目录） | `nsh 0.10.0 (f930f60 nightly 2026-12-18)`；zip SHA256 `f0980b9d94eb08e458426ad2e727467fa033a1aa787f41729e69a56e50daadc0` 与 GitHub API asset digest 一致 |
| 类型/构建 | `cd apps/desktop-nsh && nsh check . --format json` | `✓ Checked orbit-native (10.2s)`；`{"version":1,"ok":true,"errors":0,"warnings":0,"diagnostics":[]}`，EXIT=0 |
| TS 校验 | `node apps/desktop-tauri/node_modules/typescript/bin/tsc -p apps/desktop-nsh/tsconfig.json --noEmit` | 退出码 0 |
| 无头用例 | `node apps/desktop-nsh/scripts/test.mjs`（nightly PATH，每次临时数据目录） | **52 tests: 52 passed, 0 failed**（47.5s / 53.8s 连跑两遍，EXIT=0；41 → 52 新增 11 例）+ 新增「右键菜单二级面板」用例单独通过（1 test: 1 passed，合计 53）；并行会话随后补齐时间轴/键盘/提醒/侧栏/筛选器/云备份预览并提交（`78618c7`），合并后全量 **63 tests: 63 passed, 0 failed**（59.7s）；其后并行会话的新 WIP（主题预设）未纳入本轮 |
| 对标门禁 | `node perf-metrics/nsh-parity.mjs` | 功能两侧共 130 项；Tauri 独有 31（白名单 31）；NSH 独有 9（白名单 9）；流程检查 +7 项（第 17 轮、拖拽/今日条/看板/日历/选择器/Markdown）全 ok；`NSH_PARITY_OK` |
| 版本门禁 | `sync-version.mjs --check` / `bump-version.mjs --check` | `NSH_VERSION_OK 0.1.4`；`VERSION_SYNC_OK: 0.1.4` |
| 发版护栏 | `cd apps/desktop-tauri && ./node_modules/.bin/vitest run src/test/release-consistency.test.ts` | 12/12 passed（1.01s），EXIT=0 |
| 打包 | `node apps/desktop-nsh/scripts/package-windows.mjs` | 首跑 release runner 编译 `nsh-core` 时 rustc-LLVM OOM（宿主内存被并行构建占满，非代码错误）；重试 `✓ Built the Rust crate orbit-native (1m 21s)` / `✓ Built App.tsx (377.3 KB js, 457.7 KB bytecode)` / `✓ Built the release runner for Windows (18m 41s, 2 warnings)` / `✓ Packaged .nsh\out\Orbit and .nsh\out\Orbit.zip (2.5s)`，EXIT=0；`Orbit.zip` / `Orbit-0.1.4-windows-x86_64.zip` 32,670,446 B，`Orbit.iss` 已生成（本机未装 Inno Setup 6，仅警告不阻断） |
| 产物冒烟 | `node apps/desktop-nsh/scripts/smoke-packaged.mjs` | `ORBIT_NSH_SMOKE_OK pid=38500 booted=true`（打包版启动并真实落库 `orbit.db` + `settings.json`） |
| 性能采样 | `node apps/desktop-nsh/scripts/perf-probe.mjs` | `ORBIT_NSH_PERF_OK bootMs=128 idleRssMB=84 steadyRssMB=84 cpuSec=0.44`（§16 基线 131ms / 83.3MB / 0.38s：启动更快、内存 +0.7MB 随 runner 体积 32.7MB zip 增长，可接受） |

#### 17.5.2 诚实边界与下轮候选

- 时间轴视图的块拖拽/缩放（Tauri `timeline-panel`）本轮未做；月/周改期四域已落地。
- 仍留待后续的审计项（P1/P2）：项目侧栏右键菜单/归档区/折叠/删除保护、重复规则周几/结束预览控件、待办提醒 toast 多档推迟（当前单档 10 分钟 + 通知历史）、列表 `j/k` 键盘导航、命令面板/搜索键盘上下选择、保存筛选器多项目与互斥日期条件、主题预设/自定义主题、云备份详细预览、诊断孤儿清理选择弹窗、同步进度 ledger 展示。
- macOS/Linux 打包、安装器签名、`NSH_UPDATER_SECRET` 仍属外部宿主/密钥边界。
- 测试注意：headless 默认平台为 iOS（非 desktop），原生拖拽需长按才起拖；拖拽用例显式 `open(..., { platform: "windows" })` 以模拟桌面鼠标（4pt 即起拖，与生产桌面壳一致）。
- 第 18 轮（§18）已闭环上述全部遗留项（时间轴拖拽/缩放、侧栏菜单/归档/折叠、重复规则、提醒三档推迟、键盘导航、筛选器多项目互斥、主题预设/自定义、云备份预览、孤儿选择清理、同步账本），并补齐 Esc 对话框放行等回归修复。
- 并行会话：本轮代码提交（`82c7867`）之后，共享工作区出现了并行会话的后续 NSH 提交（`d71f124` 时间轴拖拽、`f74d22f` 键盘导航、`7dc5842` 提醒多档推迟、`f72ccde` 项目侧栏增强、`a448c04` 保存筛选器多项目互斥、`78618c7` 云备份预览/孤儿清理/同步账本）及其后续未提交 WIP（主题预设）；本轮的 docs/CHANGELOG/README 仅记录第 17 轮范围，未纳入上述并行 WIP。

---

## 18. 第 18 轮：Tauri 交互面残余清零、主题体系与生产级收口（2026-12-19）

触发：用户要求完整端到端全流程开发——互联网最新 nsh / nsh-kit（含测试/nightly、不得 webview）、
以 Tauri 桌面实现为唯一功能基准并保持现有 Apple-inspired UI、补齐布局/动效/交互/性能并交付可生产版本。
基线：`main`（已含第 17 轮代码 `82c7867` 与终验文档 `596676f`）；nsh nightly 2026-12-18（`f930f60`）+ `nsh-core = "=0.10.0"`；
无其它可合并分支；上一轮遗留 P1/P2（§17.5.2）为本轮目标。

### 18.1 完成判据（Oracle）

| # | 判据 | 验证方式 |
| --- | --- | --- |
| N18-O1 | 工具链与编译 | nightly `nsh check . --format json` → `ok:true, errors:0, warnings:0`；`tsc --noEmit` 退出码 0 |
| N18-O2 | 无头用例只增不减 | `node apps/desktop-nsh/scripts/test.mjs` 全绿、数量 ≥ 67 且连跑两遍 |
| N18-O3 | 第 17 轮遗留项清零 | §17.5.2 全部项逐条落地：时间轴拖拽/缩放、项目右键菜单/归档区/折叠/删除保护、重复规则周几/预览、提醒三档推迟、列表 j/k、搜索/命令面板键盘选择、筛选器多项目/互斥、主题预设/自定义、云备份详细预览、孤儿选择清理、同步账本 |
| N18-O4 | 回归修复 | Esc 关闭 nsh/base 对话框（passThrough）、时间轴缩放口径、项目编辑 linkedSignal 归零 |
| N18-O5 | 对标门禁 | `node perf-metrics/nsh-parity.mjs` → `NSH_PARITY_OK`（流程段新增第 18 轮 9 项） |
| N18-O6 | 版本与发版护栏 | `sync-version --check` / `bump --check` / `release-consistency.test.ts` 全绿 |
| N18-O7 | 可打包可启动可采样 | `package-windows.mjs` + `smoke-packaged.mjs` → `ORBIT_NSH_SMOKE_OK`；`perf-probe.mjs` → `ORBIT_NSH_PERF_OK` |
| N18-O8 | 文档同步 | 本节回填终验证据；CHANGELOG Unreleased、README、`.goal-loop-ledger.md` 同批更新 |

### 18.2 原子节点（每节点独立提交 main）

| 节点 | 交付 | 验收 | 预估 | 状态 |
| --- | --- | --- | --- | --- |
| R18-1 | 时间轴完整对齐（`app/timeblock.ts` + TimelineGrid 重写 + 跨日拖拽改期/缩放把手 + 2 用例） | 用例通过 + tsc 0 | 1.5h | ✅ `d71f124`（缩放口径修正 `e8bc937`） |
| R18-2 | 键盘导航（列表 j/k/↑/↓/Enter + 滚动跟随；命令面板/全局搜索 ↑↓/Enter 高亮执行）+ 用例 | 用例通过 | 1h | ✅ `f74d22f` |
| R18-3 | 提醒弹卡多动作（查看任务 + 10/30/60 分钟推迟）、锚点 max(remind_at, now)、启动即 poll + 用例 | 用例通过 | 1h | ✅ `7dc5842` |
| R18-4 | 项目侧栏：编辑项目弹窗 / 归档·恢复内联确认 / 删除保护 / 已归档区 / 文件夹折叠 + 用例 | 用例通过 | 1.5h | ✅ `f72ccde` |
| R18-5 | 保存筛选器多项目多选 + 截止三条件互斥（`app/filterform.ts`）+ 用例 | 用例通过 | 1h | ✅ `a448c04` |
| R18-6 | 云端备份预览弹窗 / 云端孤儿选择清理 / 同步账本展示（`app/backuppreview.ts`、`app/syncledger.ts`）+ 用例；Esc passThrough 修复 | 用例通过 | 1.5h | ✅ `78618c7` |
| R18-7 | 主题预设 5 套 + 自定义主题（`app/themepresets.ts`、ThemeScope token 合并、持久化）+ 用例 | 用例通过 | 1.5h | ✅ `aacdd76` |
| R18-8 | 重复规则周几多选 / 每月第 N 个星期 / 规则预览（`app/repeat.ts`、详情 UI、setRepeat 扩展）+ 用例 | 用例通过 | 1.5h | ✅ `5319edd` |
| R18-9 | 收口：本地孤儿选择清理弹窗；目录对齐（折叠箭头钉行尾）；重复连点合并落库；布局动效复核；`perf-probe` 复测 | 用例通过 + 性能不劣化 | 1h | ✅ `435bc1f`（+ `99ae311` 折叠箭头钉行尾、`e4d4e70` 侧栏滚动复位、`165ce67` 重复连点合并、`3d1dc1b` 模式切换清预设） |
| R18-10 | 终验：check/tsc/test×2/parity/version/release-consistency/package/smoke/perf-probe/文档 | 全命令退出码 0；证据见 §18.4 | 1h | ✅ 见 §18.4 |

### 18.3 诚实边界

- 同步逐模块进度事件（Tauri `sync-progress` 事件流）：NSH `sync.now` 为单次请求，仅以「同步中… + 取消」与账本卡展示，不伪造逐模块进度。（**第 21 轮已闭环**：`NshProgressSender` 单槽捕获 core `SyncProgress` + `sync.progress` 轮询 + 设置页进度条/状态栏，见 §21。）
- 项目删除不可撤销：core 无项目恢复路由，仅在 UI + store 层做未完成任务删除保护（Tauri 的 5 秒撤销窗口未复刻）。（**第 21 轮已闭环**：按 Tauri `use-undoable-delete` 同口径改为 5 秒延迟提交 + 乐观隐藏 + toast 撤销，见 §21。）
- 时间轴跨零点超长块按起点日列渲染并截断到 24:00（对齐 Tauri 可视口径）；不做跨列延展。
- macOS/Linux 打包、安装器签名、`NSH_UPDATER_SECRET` 仍属外部宿主/密钥边界（沿用 §12.4/§14.4）。

### 18.4 终验记录（2026-12-19）

| 项 | 命令 | 结果 |
| --- | --- | --- |
| 工具链 | nightly 解压目录 `nsh --version` | `nsh 0.10.0 (f930f60 nightly 2026-12-18)` |
| 类型/构建 | `cd apps/desktop-nsh && nsh check . --format json` | 见下（`✓ Checked orbit-native (13.8s)` / `✓ Built the Rust crate orbit-native (19.3s)`；`{"version":1,"ok":true,"root":"...","errors":0,"warnings":0,"diagnostics":[]}`，EXIT=0） |
| TS 校验 | `node apps/desktop-tauri/node_modules/typescript/bin/tsc -p apps/desktop-nsh/tsconfig.json --noEmit` | 退出码 0 |
| 无头用例 | `node apps/desktop-nsh/scripts/test.mjs`（nightly PATH，每次全新临时数据目录） | **67 tests: 67 passed, 0 failed**（1m 4s / 59.4s 连跑两遍，EXIT=0；含第 18 轮新增 14 例：时间轴 2、键盘 1、提醒 2、侧栏 1、筛选器 2、云/账本 2、主题 2、重复 2） |
| 对标门禁 | `node perf-metrics/nsh-parity.mjs` | 功能两侧共 130 项；Tauri 独有 31（白名单 31）；NSH 独有 9（白名单 9）；流程新增第 18 轮 9 项全 ok；`NSH_PARITY_OK` |
| 版本门禁 | `sync-version.mjs --check` / `bump-version.mjs --check` | `NSH_VERSION_OK 0.1.4`；`VERSION_SYNC_OK: 0.1.4` |
| 发版护栏 | `cd apps/desktop-tauri && ./node_modules/.bin/vitest run src/test/release-consistency.test.ts` | 12/12 passed，EXIT=0 |
| 打包 | `node apps/desktop-nsh/scripts/package-windows.mjs` | `✓ Built the Rust crate orbit-native (54.9s)` / `✓ Built App.tsx (416.5 KB js, 500.6 KB bytecode, 1.9s)` / `✓ Built the release runner for Windows (1m 0s)` / `✓ Packaged .nsh\out\Orbit and .nsh\out\Orbit.zip (10.5s)`，EXIT=0；`Orbit.exe` 54,212,096 B、`Orbit.zip` 32,685,906 B；`Orbit.iss` 已生成（本机未装 Inno Setup 6，仅警告不阻断） |
| 产物冒烟 | `node apps/desktop-nsh/scripts/smoke-packaged.mjs` | `ORBIT_NSH_SMOKE_OK pid=52216 booted=true`（EXIT=0） |
| 性能采样 | `node apps/desktop-nsh/scripts/perf-probe.mjs` | `ORBIT_NSH_PERF_OK`：首采 `bootMs=1061 idleRssMB=84.4 steadyRssMB=84.4 cpuSec=0.77`（外部 cargo 抢占下）；复采 **`bootMs=258 idleRssMB=84.2 steadyRssMB=84.2 cpuSec=0.5`**（§17 基线 128ms / 84MB / 0.44s：RSS 持平，启动受外部负载波动仍过门限） |
| 真窗截图 | 打包产物 + `scripts/grab_window.ps1` PrintWindow | `hwnd=0x4C0AA8 class=NshWindow 1296×841` PrintWindow(PW_RENDERFULLCONTENT) 抓取成功（`printwindow=True`，`docs/screenshots/nsh-r18-packaged-4983464.png` 本机留存、gitignore）；目检标题栏 48 + 居中搜索 + 自绘窗口钮、应用侧栏 184、设置左导航 184 + 内容 720、外观页主题三档/字号/字重/强调色色板/主题预设（默认+5 预设）/自定义主题行渲染正常，无溢出遮挡 |

---

## 19. 20k/50k 数据集探针与视图窗口化（2026-12-19，GOAL Loop 计划表执行）

背景：`docs/32 §4.7` 的 N-P1-1/N-P1-2 要求补齐 NSH 20k/50k 性能证据并窗口化大库视图。
本机已有与 GPUI/Rune 共用的 core 夹具（`apps/desktop-rune/target/tmp/rune20k` / `rune50k`），直接复用。

### 19.1 新增探针脚本

- `apps/desktop-nsh/scripts/perf-probe-fixture.mjs` + `perf-probe-fixture.ps1`：
  复制夹具 `orbit.db*` 到全新 `.nsh/perf-fixture-<pid>` 数据目录（不复制 settings.json），
  Node spawn 打包版 `.nsh/out/Orbit/Orbit.exe` 后写 PID 文件；PowerShell 轮询
  `MainWindowHandle != 0`（25ms，规避 PowerShell `Start-Process` 在 GUI 进程上阻塞），
  窗口可见后静置 8s 取 5s 空闲窗口 CPU 与稳态 WorkingSet64。
- 口径边界：`bootMs` 为「进程出现 → 主窗口句柄可见」（**不是**可交互首帧；窗口出现后仍会装载快照/首屏）。

### 19.2 读数（2026-12-19，Windows 本机，打包版 `Orbit.exe` 54,212,096 B）

| 数据集 | 行数 | bootMs（窗口可见） | 稳态 WS | 5s 空闲 CPU | 备注 |
| --- | ---: | ---: | ---: | ---: | --- |
| `rune20k` | 20,000 | **36–61 ms**（冷态首采 166 ms；并发 cargo 构建下 588 ms 排除） | **123.5–126.8 MB**（首采 99–129 MB 随装载） | **0.016–0.55 s/5s 波动**（干净 0.016–0.031；另 0.19/0.42/0.55 复采，随定时器/负载浮动） | 窗口可见 ≠ 可交互首帧；旧空库 `perf-probe` 基线 84 MB |
| `rune50k` | 50,000 | **36–89 ms**（另 177 ms 冷态） | **154.9–163.1 MB** | **1.23–1.61 s/5s**（四次复测一致偏高） | 50k 空闲 CPU 偏高，待 profile 定位（疑似大列表每帧/定时重算） |

> 说明：20k/50k 探针运行期间曾与并行 cargo 编译争用共享 OpenSSL 构建（huacnlee cargo 的
> `~/.cargo/targets/shared-deps`），离群样本已复采排除；20k 空闲 CPU 随定时器/负载在
> 0.016–0.55 s/5s 波动（不能当 10 档），50k 四次复测 1.23–1.61 s/5s 稳定偏高，
> 作为 N-P1-2 后续 profile 项登记（不当作偶发噪声）。`nsh test .` 67/67 ×2 已通过（12m33s 冷构建 / 1m33s 复跑）。

### 19.3 视图窗口化（N-P1-2 部分）

- `app/more_views.tsx`：看板每列首屏 40 卡（「显示更多」每次 +40，切分组清空）；四象限每格首屏 30 条（+30）。
- `app/calendar.tsx`：周视图每天任务列表首屏 30 条（+30）；日程「选中日面板」首屏 40 条（+40）；
  议程视图每天首屏 30 条（+30）；月格仍按格容量截断（既有 `DayCell.slice(0,2)` + 「+N 条」）。
- 尚未做：时间轴单列块窗口化（按 24h 可视区裁剪）、`snapshot` 100k→keyset/分页（全量快照仍在）。

### 19.4 门禁与边界修正

- `perf-metrics/ui-entry-parity.mjs` 已纳入 NSH：解析 `SETTINGS_SECTIONS` 13 分区与 Tauri 13 分类逐键映射；
  输出 `UI_ENTRY_PARITY_OK（... / NSH 13 分区；...）`。
- **OSS 语义修正**：Tauri `sync_config_save` 与 core `create_adapter` 也只接受 `webdav`/`s3`（OSS 经 S3 兼容 endpoint，
  `infer_use_path_style` 识别 OSS 域名），NSH 口径一致，非功能缺口；**仍缺**同步逐模块进度事件流与项目删除 5s 撤销。
- 外部阻塞：Inno Setup 6（`iscc` 不在 PATH）与 `NSH_UPDATER_SECRET` 未配置，N-P0-1 签名安装/更新未执行；
  50k 空闲 CPU 偏高待 profile（N-P1-2 后续）。

---

## 20. 时间轴块窗口化与跨壳几何门禁纳入 NSH（2026-12-19，GOAL Loop 计划表续收口）

### 20.1 时间轴单列块窗口化

- `app/calendar.tsx` 的 `TimelineGrid`：单列时间轴块首屏 40（`TL_PAGE=40`），列内按 40 递增展开（`+N 条` 按钮，`testID=timeline-more-*`）；溢出列不再一次挂载全部块节点。
- 同时把 `taskById` 的逐块 `visibleTasks().find(...)` 改为 `taskMap` computed（`Map<id, Task>` 一次构建），时间轴每块取色/取标题不再 O(N) 线性查找。
- `app/ui.tsx` `TaskList` 的 `taskCount` / `taskRows` 与 `TodayStrip` 的 `doneTodayCount` / `todayLoadMinutes` 由每次 render 全量扫描 `listRows`/`tasks` 收敛为 `computed`（50k 结构下列表重绘/滚动不再每帧 O(n) 扫描）。
- `scripts/perf-probe-fixture.ps1/.mjs` 支持 `ORBIT_NSH_SETTLE_SEC` / `ORBIT_NSH_WINDOW_SEC`（默认 8s/5s）与返回 `settleSec`/`windowSec`，便于复采首屏装载溢出后的稳态窗口。

### 20.2 跨壳几何门禁

- `perf-metrics/cross-shell-geometry.mjs` 纳入 NSH 几何解析：按 Tailwind 类名锚点提取 9 项共享常量
  （titlebar 48 / tabs 32 / status 31 / nav 184 / details 348 / row 30 / group_header 30 / table_header 34 / settings_row 68）；
  `settings_title=13`（SmallTitle）作为已登记设计差异明确输出，不伪装 10/10。
  门禁输出：`CROSS_SHELL_GEOMETRY_OK（10 项 × GPUI/Rune + 9/10 项 × NSH（settings_title=13 设计差异登记）…）`。

### 20.3 验证

- `npx tsc -p apps/desktop-nsh/tsconfig.json --noEmit`：退出 0。
- `nsh check .`：`Checking orbit-native… ✓ Checked orbit-native (1m 6s)` → `Building the Rust crate orbit-native… ✓ Built (23m 44s, 2 warnings)` → `✓ No type errors in .`。
- `node scripts/test.mjs`：**67 tests: 67 passed, 0 failed**（18m 19s 冷构建；时间轴窗口化 + taskMap 已覆盖；TodayStrip/TaskList computed 收口后以 `tsc` 复核）。
- `node perf-metrics/cross-shell-geometry.mjs`：通过（10 项 × GPUI/Rune + 9/10 项 × NSH（settings_title=13 设计差异登记））。
- `node perf-metrics/nsh-parity.mjs`：新增 5 条流程断言（时间轴窗口化 / geometry 纳入 NSH / 第 20 段 / 探针参数 / computed 收口）全 ok，`NSH_PARITY_OK`。

---

## 21. 第 21 轮：最新 nightly f82061a、语义缺口闭环与生产交付（2026-12-19 晚 → 2026-12-20）

触发：用户要求执行完整端到端全流程开发——使用互联网最新 nsh / nsh-kit（允许测试阶段版本、不得使用旧版或稳定版替代、不得使用 webview）、先同步 main 与可合并分支、以 Tauri 为唯一功能/布局基准、按 nsh 栈优化布局/动效/交互/性能，交付可直接编译运行的生产版本。

### 21.1 基线与工具链

| 项 | 事实 |
| --- | --- |
| 分支 | `git fetch origin --prune` 后仅 `main`（与 `origin/main` 同步，无其它可合并分支） |
| 最新 nsh | **nightly 2026-12-19（`f82061a08f4a87f73973ffd3c276e341be656180`，GitHub `nightly` 通道 2026-12-19T02:22:35Z 发布，晚于 v0.10.1 稳定版）**；资产 `nsh-windows-x86_64.zip` 139,420,018 B，SHA256 `88172d8c8356cc08a2e99b4302a5d523fba96e59e869685b929c8b292a0dbcbb` 与 GitHub API digest 一致；`nsh --version` → `nsh 0.10.0 (f82061a nightly 2026-12-19)` |
| nsh-kit | 官方随行组件套件即 `nsh/base`（同 nightly 构建；上游无独立 `nsh-kit` 包），组件层继续零第三方 UI 库、零 webview |
| 兼容性 | nightly CLI 的 `.nsh/rust-describe` 为宿主生成 `rev = f82061a` 的 `nsh-core`/`nsh-base`；`ext/orbit-native` 保持 `nsh-core = "=0.10.0"`（与 nightly 同线、crates.io 可复现） |
| 基线门禁 | `tsc --noEmit` 0；`nsh-parity` → `NSH_PARITY_OK`；`sync-version --check` → `NSH_VERSION_OK 0.1.4`；`ui-entry-parity` 初始因 GPUI 2026-12-19 Apple 侧栏移除旧 Page 标签匹配函数报错，已修为读取 `app.rs` 的 `enum Page`（`b1eb789`）恢复 `UI_ENTRY_PARITY_OK` |
| 残余差距（docs/32 §4.7–4.8 与 §18.3） | P1：同步逐模块进度（Tauri 事件流 vs NSH 单请求）、项目删除 5 秒撤销；性能：50k 稳态空闲 CPU 1.23–1.61 s/5s 偏高、100k/可交互首帧/p95 未做、`snapshot` 100k 全量；外部边界：Inno Setup 6/`NSH_UPDATER_SECRET`、macOS/Linux 打包宿主、真实系统注册/UIA/IME/175% |

### 21.2 完成判据（Oracle）

| # | 判据 | 验证方式 |
| --- | --- | --- |
| N21-O1 | 最新工具链 | 本机 `nsh --version` 为 `nightly 2026-12-19 (f82061a)`；CI/release 同步 nightly 安装；`nsh check . --format json` → `ok:true, errors:0`；`tsc --noEmit` 0 |
| N21-O2 | 语义缺口清零 | 同步逐模块进度：Rust `NshProgressSender` + `sync.progress` 路由 + TS 轮询 + 设置页进度条/状态栏 + 用例；项目删除：5 秒撤销窗口（乐观隐藏 + toast 撤销 + 超时提交）+ 用例；`nsh-parity` 新增流程断言 |
| N21-O3 | 无头用例只增不减 | `node apps/desktop-nsh/scripts/test.mjs` 全绿、数量 ≥ 69 且连跑两遍 |
| N21-O4 | 性能证据与治理 | 重建最新包后复采 20k/50k 夹具（bootMs/WS/5s 空闲 CPU），定位并收敛 50k 空闲 CPU；补 100k 夹具读数；`perf-probe` 空库不劣化 |
| N21-O5 | 体验与布局 | 设置/同步进度/项目菜单/状态栏改动后几何断言与真窗目检通过；1280/960/900×600 无溢出 |
| N21-O6 | 生产交付 | `package-windows.mjs` + `smoke-packaged.mjs` + `perf-probe.mjs` 通过；全部门禁（parity / ui-entry-parity / cross-shell-geometry / bump:check / release-consistency / audit-unbounded / oss-parity）退出码 0 |
| N21-O7 | 文档与提交 | docs/21、CHANGELOG、README、AGENTS、docs/32、账本回填；每个原子节点独立 commit 并推送 `origin/main`，工作区干净 |

### 21.3 原子节点（每节点独立提交）

| 节点 | 交付 | 验收 | 预估 | 状态 |
| --- | --- | --- | --- | --- |
| N21-0 | 同步 main + 最新 nightly 下载校验 + 基线门禁 + 本节计划 + ui-entry-parity 解析修复 | 计划/账本入库；`ui-entry-parity` 恢复 0 | 0.5h | ✅ `b1eb789` / `cffe977` |
| N21-1 | 工具链追新：本机安装 nightly f82061a 到 PATH；CI/release 改 nightly 安装；`nsh-parity` 流程断言/文档口径更新 | `nsh --version` nightly；`nsh check` 0；流程门禁 0 | 1h | ✅ `cae40aa` |
| N21-2 | 同步逐模块进度：`service.rs` 进度单槽 + `NshProgressSender` + `sync.progress`；`app/syncprogress.ts`；`runSyncNow` 200ms 轮询；设置页进度条 + 状态栏；纯函数/路由用例 | `tsc` 0；新旧用例绿 | 2h | ✅ `79e934b` |
| N21-3 | 项目删除 5 秒撤销：`app/undo.ts` 延迟提交原语；`deleteProject` 乐观隐藏 + toast 撤销 + 超时落库；设置/侧栏文案与入口统一；撤销/超时用例 | 撤销恢复与 5s 后落库用例通过；既有项目测试无遗留计时器 | 1.5h | ✅ `79e934b` |
| N21-4 | 性能治理：最新包 20k/50k/100k 复采；修正 `perf-probe-fixture.ps1` PowerShell 5.1 注释吞 settle 的时序缺陷并加守卫；记录到 docs/21 | 探针读数可复现并回写 | 3h | ✅ 见 §21.5.1 |
| N21-5 | 体验/布局收口：同步进度/状态栏/菜单真窗目检与截图；修复发现的溢出/交互瑕疵；几何断言 | 1280/960/900×600 无溢出；截图目检 | 1.5h | ✅ `layout.ts` 断点 + 侧栏单行截断/计数 `shrink-0` + 截图目检（§21.5.1） |
| N21-6 | 终验交付：`nsh check`/`tsc`/`test.mjs` ×2/全部门禁/打包/冒烟/性能/文档/推送 | 全部退出码 0 并回填 §21.5 | 2h | ✅ 全部门禁 0（§21.5.1） |

### 21.4 诚实边界（施工前登记）

- 签名安装/更新：本机缺 Inno Setup 6 与 `NSH_UPDATER_SECRET`，仍只能产出便携 zip 与 `.iss`；应用内更新验签链属外部密钥边界。
- macOS/Linux 打包需对应宿主；真实系统托盘/热键/开机自启注册、UIA/IME、150%/175% 真机矩阵仍属宿主人工验收边界（代码与无头断言已接）。
- 同步逐模块进度采用「Rust 单槽捕获 + `sync.progress` 轮询」等价事件流（nsh 桥为 JSON 请求-响应，无 Tauri Event）；不改 core 同步协议/账本语义。
- 项目删除无 core restore 路由，按 Tauri `use-undoable-delete` 同口径做「5 秒延迟提交 + 乐观隐藏」，不回滚 core 数据模型。

### 21.5 施工记录与终验（2026-12-20）

| 节点 | 落地内容 | 提交 / 证据 |
| --- | --- | --- |
| N21-0 | 拉取核对（仅 `main`，无其它可合并分支）+ 最新 nightly 校验 + `ui-entry-parity` 修复（读 `app.rs` 的 `enum Page`）+ 本节计划；`ui-entry-parity` 同时纳入 NSH `ViewKey` 15 项 | `b1eb789` / `cffe977`；`UI_ENTRY_PARITY_OK（… NSH 13 分区；顶层路由 5 项 → 三壳（NSH ViewKey 15 项））` |
| N21-1 | nsh 追新到 **nightly 2026-12-19（`f82061a`）**（zip SHA256 `88172d8c…adcbb` 与官方 digest 一致，运行 `nsh --version` → `nsh 0.10.0 (f82061a nightly 2026-12-19)`）；CI `nsh-shell` / release `nsh-windows` 用官方 `install.ps1`（`NSH_VERSION=nightly`），`publish-nsh-manifest` 用官方 `install.sh --nightly`；`ext/orbit-native` 保持 `nsh-core = "=0.10.0"`（nightly 同线） | `cae40aa`；`nsh check . --format json` → `ok:true, errors:0, warnings:0` |
| N21-2 | 同步逐模块进度：`service.rs` `NshProgressSender` 单槽捕获 core `SyncProgress`（`create_engine` 注入，替代 noop 引擎）+ `sync.progress` 路由（seq/running/percent/text/event）；`app/syncprogress.ts` 归一化/文案/百分比；`runSyncNow` 启动 200ms 轮询（结束清理并复位空帧）；设置页同步卡进度条、状态栏同步进度 | `79e934b`；`normalizes sync progress frames…` + `sync.progress` 空闲帧路由用例通过 |
| N21-3 | 项目删除 5 秒撤销：`app/undo.ts` `createDelayedRun`（对齐 Tauri `undo-delete`）；`deleteProject` 乐观隐藏 + 5 秒撤销 toast + 超时 `project.delete`；`pendingProjectDeletes` 过滤快照防复活；设置项目删除与侧栏确认统一走 `deleteProject`，文案「5 秒内可撤销」 | `79e934b`；撤销恢复 + 5 秒超时落库用例通过；既有项目菜单/归档用例适配 |
| N21-4 | 性能复采（修正探针）：`perf-probe-fixture.ps1` 的 BOM-less UTF-8 中文注释被 Windows PowerShell 5.1 误解析并吞掉 settle 的 `Start-Sleep`，导致旧「50k 空闲 CPU 1.2–1.6 s/5s」实为启动窗口读数。已改 ASCII-only 注释并加 `windowAtMs >= (settle+window)*1000` 守卫；修正后新包读数见 §21.5.1 | 探针 bug 修复 + 三夹具复采；`ORBIT_NSH_FIXTURE_PROBE_OK` |
| N21-5 | 布局/体验：`app/layout.ts` 按真实内容宽（窗口 − 侧栏 − 详情栏 − 页边距）判定列表项目/截止列（≥680）、表格附加列/日历双栏（≥880）并接入三视图；排序比较器前置读取档位/方向；侧栏 `NavRow`/`DataRow` 加单行截断 + 计数 `shrink-0`，防 5 位计数把「最近 7 天 / 全部任务」挤成两行；`nsh-parity` 增断点接线断言 | `79e934b` + 本批 UI 收口；截图目检见 §21.5.2 |
| N21-6 | 终验：`nsh check` 0/0、`tsc` 0、`nsh test` **71/71 ×2**、全部门禁 0、打包 + 冒烟 + 性能采样、文档/CHANGELOG/账本回填、逐批推送 `origin/main` | §21.5.1 / §21.5.2 |

#### 21.5.1 终验记录

| 项 | 命令 | 结果 |
| --- | --- | --- |
| 工具链 | `nsh --version` | `nsh 0.10.0 (f82061a nightly 2026-12-19)` |
| 类型/构建 | `cd apps/desktop-nsh && CARGO_NET_OFFLINE=true nsh check . --format json` | `{"version":1,"ok":true,…,"errors":0,"warnings":0,"diagnostics":[]}`（EXIT=0，复跑 `Checked orbit-native` 2.2s / `Built` 4.3s） |
| TS 校验 | `node apps/desktop-tauri/node_modules/typescript/bin/tsc -p apps/desktop-nsh/tsconfig.json --noEmit` | 退出码 0 |
| 无头用例 | `CARGO_NET_OFFLINE=true node apps/desktop-nsh/scripts/test.mjs` | **71 tests: 71 passed, 0 failed ×2**（终版 1m1s / 1m4s；布局收口前另跑 49.9s/51.6s/1m3s）；含新增 4 例：同步进度/延迟提交纯函数+路由、项目删除 5 秒撤销/超时、工作区断点、时间轴周日日期敏感修复；列表拖拽慢盘等待上限 45s（并发构建下曾 16.8s 超时、UPDATE 12.5s） |
| 对标门禁 | `node perf-metrics/nsh-parity.mjs` | 共享 **131**；Tauri 独有 **30**（白名单 30）；NSH 独有 **8**（白名单 8）；流程项含第 21 轮/同步进度/项目撤销/断点接线全 ok + 零 `nsh-miuix`；`NSH_PARITY_OK` |
| 入口一致性 | `node perf-metrics/ui-entry-parity.mjs` | `UI_ENTRY_PARITY_OK（设置 13 类 → GPUI/Rune/NSH 13 分区；顶层路由 5 项 → 三壳（NSH ViewKey 15 项）；共享偏好键 20）` |
| 跨壳几何 | `node perf-metrics/cross-shell-geometry.mjs` | `CROSS_SHELL_GEOMETRY_OK（… NSH 9/10（settings_title=13 设计差异登记））` |
| 版本/发版护栏 | `sync-version.mjs --check` / `scripts/bump-version.mjs --check` / `vitest release-consistency.test.ts` | `NSH_VERSION_OK 0.1.4` / `VERSION_SYNC_OK: 0.1.4` / **12/12 passed** |
| 静态门禁 | `audit-unbounded --gate` / `oss-parity --gate` | 0 违例 / 清单 129 vs 依赖 130 一致 |
| 打包 | `CARGO_NET_OFFLINE=true node apps/desktop-nsh/scripts/package-windows.mjs` | 首次冷构建 release runner `42m 43s`（新 nightly 首次）+ 打包 10.0s；终版（侧栏收口）热复包 `14.8s` + `3.1s`；`Orbit.exe` **54,268,928 B**、`Orbit-0.1.4-windows-x86_64.zip` **32,715,877 B**（sha256 前 24 `4ee46256d556b00d88f9feca`）；`Orbit.iss` 已生成（本机缺 Inno Setup 6 未编译） |
| 产物冒烟 | `node apps/desktop-nsh/scripts/smoke-packaged.mjs` | `ORBIT_NSH_SMOKE_OK pid=33332 booted=true`（终版包临时数据目录启动并真实落库） |
| 空库探针 | `node apps/desktop-nsh/scripts/perf-probe.mjs`（多跑） | `bootMs=126–489`、RSS **83.7–86.9 MB**、`cpuSecAfter4s=0.44–0.63`（含启动）；终版 `bootMs=443 / RSS 84.1→86.9 / cpu 0.63`；`ORBIT_NSH_PERF_OK` |
| 夹具探针 | `ORBIT_NSH_SETTLE_SEC=… node apps/desktop-nsh/scripts/perf-probe-fixture.mjs <fixture>`（修正探针后，终版包含 `windowAtMs >= (settle+window)*1000` 守卫） | 20k（settle8/win5，`windowAtMs≈13.2s`）：窗口可见 16–73ms、稳态 WS **122.5–125.8 MB**、idle **0–0.047 s/5s**；50k（15/5，≈20.2s）：18–87ms、**155.2–157.0 MB**、**0–0.016 s/5s**；100k（25/5，≈30.2s）：18–41ms、**194.5–195.3 MB**、**0 s/5s**；均 `ORBIT_NSH_FIXTURE_PROBE_OK` |
| 真窗截图 | `scripts/grab_window.ps1 -Class NshWindow`（20k 夹具临时数据目录） | `class=NshWindow 1296×841`，`PrintWindow=True`，终版 `docs/screenshots/nsh-r21-packaged-2026-12-19T19-44-50.png`（本机留存、gitignore）；目检标题栏/侧栏/列表项目·截止·优先级列/状态栏正常；发现并修复侧栏 5 位计数致「最近 7 天 / 全部任务」换行（单行截断 + 计数 11px/shrink-0，终版截图全称完整显示） |

#### 21.5.2 诚实边界与后续

- 无 Inno Setup 6 / `NSH_UPDATER_SECRET`：`Orbit.iss` 未编译、`latest-nsh.json` 未签名；macOS/Linux 打包与真实系统注册、UIA/IME、150%/175% 真机矩阵仍属外部宿主/人工验收边界。
- 性能口径：`bootMs` 为「进程出现 → 主窗口句柄可见」（窗口可见 ≠ 可交互首帧）；首屏 20k/50k/100k 在 8s/15s/25s 静置窗内完成装载后 5s 空闲 CPU 为 0–0.016s，但无同口径滚动/render p95 与可交互首帧探针（P3 仍按缺失封顶）。
- 100k 快照仍为 `page_size=100_000` 全量读取（超过 100k 截断边界未做 keyset 分页）；视图窗口化为首屏 40/30 + 展开更多。
- 同步逐模块进度采用「Rust 单槽捕获 + `sync.progress` 轮询」等价事件流（nsh 桥无 Tauri Event）；不改 core 同步协议/账本。
- 项目删除无 core restore 路由，按 Tauri `use-undoable-delete` 同口径做 5 秒延迟提交 + 乐观隐藏（窗口内退出 = 未删除）。

---

## 22. 第 21 轮续：主线合并、详情草稿竞态修复与最终生产复验（2026-12-20）

触发：继续 GOAL Loop 收口本轮——同步 main 与可合并分支，复验最新 nightly 与全部交付判据，修复复验中暴露的真实竞态。

### 22.1 基线与工具链复核

- 分支同步：仓库仅有 `main`（远端无其它分支）；本地 5 个 CMP 提交变基到 `origin/main`（含 6 个 Rune 新提交），清理 `CHANGELOG.md`/`.goal-loop-ledger.md` 冲突与远端遗留冲突标记；随后逐节点推送。
- 最新 nightly 复核：GitHub API `repos/longbridge/nsh/releases/tags/nightly` 返回 `published_at=2026-12-19T02:22:35Z`、`target=f82061a08f4a87f73973ffd3c276e341be656180`，`nsh-windows-x86_64.zip` SHA256 `88172d8c…adcbb` 与官方 digest 一致；本机 `nsh --version` 同版。nsh-kit 即随行 `nsh/base`；零第三方 UI 库、零 webview。
- 对标现状：`nsh-parity` 共享 131 项、Tauri 独有 30（全白名单，覆盖分页/单行读取/事件序列化/开发种子/偏好镜像）、NSH 独有 8（全白名单，全量快照与备份入口等价能力）。

### 22.2 缺陷修复：详情草稿被同任务刷新覆盖（`49c1488`）

- 现象：全量无头用例首轮偶发失败 `edits weekly weekdays and monthly nth-week repeat rules`（预览停在「每周一五」，缺「三」）；单用例隔离运行通过。
- 根因：`app/detail.tsx` 的标题/描述/重复星期/月模式/月序数草稿使用 `linkedSignal(() => { detail()?.id; ... })`；nsh 的 `linkedSignal` 按其读取的信号变化重算，`detail()` 刷新（同任务对象换新）也会重置草稿。连点星期时，120ms 合并落库触发的 `refresh()` 若落在两次点选之间，会吞掉尚未落库的点选；标题/描述编辑同样存在被后台刷新覆盖的风险。
- 修复：新增 `createTaskDraft`（`signal<{ id, value }>` + `detail().id` 变化才清理；同任务刷新返回草稿值），标题/描述与重复规则草稿迁入；`nsh-parity` 增流程断言（`createTaskDraft` + 本节登记）。
- 验证：定向用例 1.7s 通过；全量 **71/71 ×2**（修复后 1m1s / 并发构建争用下 4m5s；中途一次环境级 `LNK1318` PDB 争用重试即绿）。

### 22.3 最终复验记录（2026-12-20）

| 项 | 命令 | 结果 |
| --- | --- | --- |
| 工具链 | `nsh --version` | `nsh 0.10.0 (f82061a nightly 2026-12-19)` |
| TS 校验 | `node apps/desktop-tauri/node_modules/typescript/bin/tsc -p apps/desktop-nsh/tsconfig.json --noEmit` | 退出码 0 |
| 类型/构建 | `cd apps/desktop-nsh && CARGO_NET_OFFLINE=true nsh check . --format json` | `{"version":1,"ok":true,…,"errors":0,"warnings":0,"diagnostics":[]}`（Checked 35.8s / Built 9.4s，EXIT=0） |
| 无头用例 | `CARGO_NET_OFFLINE=true node apps/desktop-nsh/scripts/test.mjs` | **71 tests: 71 passed, 0 failed ×2**（修复后 1m1s / 4m5s） |
| 对标门禁 | `node perf-metrics/nsh-parity.mjs` | 共享 **131**；Tauri 独有 **30**（白名单 30）；NSH 独有 **8**（白名单 8）；新增 `createTaskDraft` 与第 22 节流程断言；`NSH_PARITY_OK` |
| 入口/几何 | `node perf-metrics/ui-entry-parity.mjs` / `node perf-metrics/cross-shell-geometry.mjs` | `UI_ENTRY_PARITY_OK` / `CROSS_SHELL_GEOMETRY_OK`（NSH 9/10） |
| 版本/发版护栏 | `sync-version.mjs --check` / `scripts/bump-version.mjs --check` / `vitest release-consistency.test.ts` | `NSH_VERSION_OK 0.1.4` / `VERSION_SYNC_OK: 0.1.4` / **12/12 passed** |
| 静态门禁 | `audit-unbounded --gate` / `oss-parity --gate` | 0 违例 / 清单 129 vs 依赖 130 一致 |
| 打包 | `CARGO_NET_OFFLINE=true node apps/desktop-nsh/scripts/package-windows.mjs` | `Packaged .nsh\out\Orbit and .nsh\out\Orbit.zip (3.0s)`；`Orbit.exe` **54,268,928 B**（sha256 `d6483c0e…8356`）、`Orbit-0.1.4-windows-x86_64.zip` **32,716,099 B**（sha256 `f213d08f…2bda`）；`Orbit.iss` 已生成（本机缺 Inno Setup 6 未编译） |
| 产物冒烟 | `node apps/desktop-nsh/scripts/smoke-packaged.mjs` | `ORBIT_NSH_SMOKE_OK pid=31360 booted=true` |
| 空库探针 | `node apps/desktop-nsh/scripts/perf-probe.mjs` | `ORBIT_NSH_PERF_OK bootMs=124 idleRssMB=84.9 steadyRssMB=84.9 cpuSec=0.39` |
| 夹具探针 | `ORBIT_NSH_SETTLE_SEC=… node apps/desktop-nsh/scripts/perf-probe-fixture.mjs <fixture>` | 20k（8/5，`windowAtMs=13702`）：boot 91ms、WS **123.5 MB**、idle **0.016 s/5s**；50k（15/5，`20210`）：22ms、**155.9 MB**、**0 s/5s**；100k（25/5，`30365`）：43ms、**195.3 MB**、**0 s/5s**；均 `ORBIT_NSH_FIXTURE_PROBE_OK` |
| 真窗截图 | `scripts/grab_window.ps1 -Class NshWindow`（终版包 + 20k 夹具） | `hwnd=0x270FB4 class=NshWindow 1296×841`、`PrintWindow=True`，`docs/screenshots/nsh-r21-final-2026-12-20.png`（本机留存、gitignore）；目检标题栏/侧栏全称（最近 7 天、全部任务不再换行）/列表项目·截止·优先级列/状态栏正常，无溢出遮挡 |

### 22.4 诚实边界

- 沿用 §21.5.2：无 Inno Setup 6 / `NSH_UPDATER_SECRET`，仅便携 zip 与 `.iss`；macOS/Linux 打包、真实系统注册/UIA/IME、150%/175% 真机矩阵属宿主人工验收边界；`bootMs` 为窗口句柄可见（≠可交互首帧），无滚动/render p95；100k 快照仍全量读取上限。
- 并行会话共享 Cargo 目标目录时偶发 `LNK1318` PDB 争用，属构建环境问题（重试即绿），不伪造为代码通过。

## 23. N52 静态设计令牌审计与 CI 接入（2026-12-21）

触发：用户要求按 docs/36 计划对 Rune / GPUI 主做并完成 NSH 可执行项；NSH 签名安装/外部密钥属宿主边界，
本轮补可静态防漂移的设计令牌与组件门禁。

- 新增 `perf-metrics/nsh-style-audit.mjs`（零依赖，17 项）：窗口默认 1280×832 / 最小 900×600；标题栏 48 +
  `controls: "app"` + `backdrop: "window"`；单实例/更新清单；`themes/orbit.json` token（控件 32 / 卡片 26 /
  触控 44 / 遮罩 0.32）；5 套主题预设 + 默认预设/自定义模型；`app/` 仅允许 `nsh` / `nsh/base` / `orbit-native` /
  相对导入（零第三方 UI 库、零 `nsh-miuix`）；`kit.tsx` 原语入口；窗口钮 46×48；`setFontScale` 五档；
  任务列表/表格/回收站 `List` 虚拟化；13 设置分区顺序与 GPUI/Tauri 一致。
- 已接入 `.github/workflows/ci.yml` perf-gate（与 `rune-style-audit` 同列）；本轮扩至 **22/22**（新增快照键集分页/无 100k 单页读取/页面层零裸原生控件/Dialog 语义与动效降级/产物清单与陈旧包冒烟守卫），本地复跑 `NSH_STYLE_AUDIT_OK（22/22）`。
- 宿主边界沿用 §22.4（Inno Setup 6 / `NSH_UPDATER_SECRET` / mac/Linux 打包 / 真实 UIA/IME/DPI），不伪造闭环。


## 24. N-P0/X-P1：NSH 0.1.5 重打包、产物清单与冒烟防陈旧（2026-12-21）

- 背景：`nsh.json` 已升到 `0.1.5`（build 11），但本机 `.nsh/out` 仍是 `0.1.4` 旧包；`smoke-packaged.mjs`
  只闻进程落库、不校验版本，旧包可冒烟通过造成「已交付 0.1.5」假象。
- 落地：`package-windows.mjs` 改为打包后校验 `Orbit/Orbit.exe`、`Orbit-<version>-windows-x86_64.zip`、
  `Orbit.zip` 存在且非空，生成 `.nsh/out/artifact-manifest.json`（version/build/bytes/sha256/updaterSecretConfigured）；
  支持 `--verify` 只校验现有产物。`smoke-packaged.mjs` 读取清单并拒绝与当前 `nsh.json` 版本不一致的陈旧包，
  成功输出带 `version=0.1.5`。`release.yml` 的 `nsh-windows` 改走 `scripts/package-windows.mjs`，确保发版也落清单。
- 重打包（2026-12-21）：`nsh 0.10.0 (f82061a)` + 本机缓存 OpenSSL（`OPENSSL_NO_VENDOR=1` +
  `OPENSSL_DIR=...openssl-sys.../install`）重打 0.1.5；release runner 30m16s（首次冷编），产物
  `Orbit.exe` **54,368,256 B**（sha256 前 16 `dc61c14adfc6cf37`）、`Orbit-0.1.5-windows-x86_64.zip` /
  `Orbit.zip` **32,752,936 B**（sha256 前 16 `1bf8d794328a80e5`）；`Orbit.iss` 已生成但本机无 Inno Setup 6
  未编译安装器，`NSH_UPDATER_SECRET` 未配置（manifest `updaterSecretConfigured=false`），签名安装/应用内更新仍为宿主边界。
- 验证：`node apps/desktop-nsh/scripts/package-windows.mjs --verify` →
  `NSH_PACKAGE_OK version=0.1.5 build=11 ...`；`node apps/desktop-nsh/scripts/smoke-packaged.mjs` →
  `ORBIT_NSH_SMOKE_OK pid=10000 version=0.1.5 booted=true`。已清理 `.nsh/out` 旧 0.1.4 zip。
- 说明：本机 MSYS perl 触发 `openssl-src` 失败，重打包用 NSH 原生 crate 缓存 OpenSSL 复用；CI 继续使用
  runner 自带 Strawberry Perl/NASM。GPUI/Rune 当前仍无本机 release 产物，留待 X-P1-0 后续处理。
- 注：以上为 N-P0 首轮打包数字；含 N-P1 快照分页改动的最终重打数字/哈希见 §25。


## 25. N-P1/N-P2：首屏快照键集分页与审查补强（2026-12-21）

- **首屏快照分页（N-P1-1 可执行部分）**：`ext/orbit-native/src/service.rs` 的 `snapshot` 从单页
  `page_size: 100_000`（>100k 静默截断）改为 `updated_at DESC, id DESC` 键集循环（`SNAPSHOT_PAGE_SIZE=1000`，
  core `list_todo_tasks_page_with_description`），硬上限 `SNAPSHOT_TASK_LIMIT=200_000`，超限截断并返回
  `tasksTruncated: true`；`types.ts` 的 `Snapshot` 补对应可选字段。客户端本来就按用户排序字段重排，键集顺序
  不影响列表语义。
- **样式/原语审计扩至 22 项**：新增①快照键集分页 + 200k 上限 + `tasksTruncated`；②移除单页 100k 读取；
  ③页面层零裸 `<button>/<input>/<select>/<textarea>`（全部走 `kit.tsx`）；④Dialog `role/accessibilityLabel`
  与菜单/控件 `popupStartingClass`/`motion-reduce` 钩子；⑤打包产物清单（版本/大小/sha256）与冒烟拒绝陈旧包。
- **测试**：`App.test.tsx` 新增「snapshot loads through keyset pagination with truncation flag」断言
  `tasks` 数组与 `tasksTruncated === false`；`tsc --noEmit` 通过。`nsh check .` 本机因 `ext/orbit-native`
  的 `target/debug` 缓存下 `zstd-sys` cl.exe 返回 2 未完成（清理该 debug 缓存重试仍同；与产品代码无关），
  最终以 `nsh package` 的 release 编译（orbit-native 14.5s / App 311ms）+ 冒烟 + `nsh-style-audit` 守卫验证；
  `App.test.tsx` 新用例需在干净 nsh runner/CI 上跑（不伪造通过）。
- **最终包（含快照分页改动）**：增量重打 release runner **9m 24s**，`Orbit.exe` **54,386,176 B**
  （sha256 前 16 `cb1350d950d532a0`）、`Orbit-0.1.5-windows-x86_64.zip` / `Orbit.zip` **32,760,506 B**
  （sha256 前 16 `ccbcbdcd6fb52510`）；`package-windows --verify` + `smoke-packaged` 通过
  （`ORBIT_NSH_SMOKE_OK pid=22740 version=0.1.5 booted=true`）；`NSH_PARITY_OK`、`NSH_STYLE_AUDIT_OK（22/22）`。
- **保留边界**：N-P1-1 的同口径可交互首帧/滚动 p95 探针、看板/日历/四象限虚拟化；N-P1-2 真实系统注册/
  UIA/IME/150%/175%；N-P1-3 包体压缩与 Inno Setup 安装器；N-P2-1 弹层/页面动效续播与焦点归还探针仍跟踪。

---

## 26. 第七十五轮：最新 nsh nightly 31e5a00、功能对齐/撤销栈/虚拟化与性能探针（2026-12-22）

触发：用户要求完整端到端全流程开发——desktop-nsh 必须使用互联网最新 nsh / nsh-kit（允许 nightly/测试版），先同步 main 与可合并分支，按「功能对齐 → UI 优化 → 性能优化」三阶段执行，以 Tauri 为功能唯一基准并交付可直接编译运行的生产版本。

- **工具链**：GitHub `longbridge/nsh` `nightly` 于 `2026-12-21T00:24:26Z` 发布 `31e5a008422cfc6b5238ff54287503d510b83e9f`；`nsh-windows-x86_64.zip` 140,399,233 B，SHA256 `b253703838c46f3b2eb93b57550bb449633cad0b9bcade08fce82c8c3043b089` 与官方 `.sha256`/API digest 一致；解压运行 `nsh --version` → `nsh 0.10.0 (31e5a00 nightly 2026-12-20)`。`nsh-kit` 为随行 `nsh/base`（上游无独立包）。
- **功能对齐**：
  - 首屏快照计数改单条 SQL 全库聚合（`all/undone/done/today/week/favorite/myDay/inbox/planned`），200k 截断不影响计数；`tasksTruncated` 时列表顶部显式提示；
  - 新增 `trash.meta`（retentionDays/lastPurgeMs）、启动 `trash.purge_expired` 补跑、`import.limits`（选文件/界面文案统一取 core：20MB / 200,000 行）；
  - 任务右键菜单新增「修改标签（勾选，保持菜单）」「设置提醒（1h/今天/明天/持续/自定义时间弹层）」「添加评论（面板内输入）」「选择截止时间…（复用 DatePickerDialog）」；
  - 抽出 `QuickAddBar` 常驻全部任务视图底部（含看板/表格/四象限/日历/已完成）；分诊键盘流 `1-9/T/M/N/P/D/S/Enter/Backspace` + `撤销` 按钮/历史栈；
  - 批量完成/取消/删除/改期/优先级/项目/收藏/我的一天/状态、单条删除、逾期顺延接入 30 条撤销栈（`undoStack`/`pushUndo`/`undoLast`），Ctrl+Z 与 toast「撤销」共用入口；
  - 托盘注册失败时关闭主窗退化为 `Application.quit()`，首次收进托盘提示（Storage 键 `orbit_tray_hint_shown`）；快捷键速查补分诊组并改 `ScrollArea` 防止关闭按钮被挤出弹层。
- **UI/虚拟化**：看板列（`board-list-*`）、四象限（`matrix-list-*`）、日历周视图（`week-day-list-*`）、选中日面板（`calendar-day-list`）、议程（`agenda-day-list`）全部接 `List` 虚拟化并定高滚动；时间轴保留按 40 块窗口化。`nsh-style-audit` 22→27 项（设置分区顺序真断言、虚拟化、QuickAddBar/右键菜单、撤销栈/分诊键盘/托盘降级、计数 SQL/元数据路由、探针接线）。
- **性能探针**：`orbit-native` 新增 `perf.mark` / `perf.report` 路由（仅 `ORBIT_PERF_PROBE=1` 或数据目录存在 `perf-probe.flag` 时写 `perf-interactive.json` / `perf-report.json`）；`armPerfProbe` 在 `phase=ready` 后下一帧（80ms 兜底）落标记并切「全部任务」，`TaskList` 在探针激活时 120 帧 `scrollToOffset` 采样 rAF 帧间隔（p50/p95/max/dropped）。`perf-probe-fixture.mjs` 输出追加 `interactiveMs` / `scrollP50Ms` / `scrollP95Ms` / `scrollMaxMs` / `scrollFrames` / `scrollDroppedFrames`；PS 辅助脚本聚焦窗口；新增 `.github/workflows/nsh-probes.yml`（手动 + 每周定时 Windows runner：最新 nightly → seed 20k → 打包 → 冒烟 → 夹具探针 → 上传产物）。
- **验证读数（2026-12-22）**：
  - `nsh check . --format json` → `ok:true, errors:0, warnings:0`；`tsc -p tsconfig.json --noEmit` 0；
  - 无头用例 **76/76 passed**（含新增：快照全库计数/trash.meta·import.limits·perf.mark no-op、右键菜单标签/评论/提醒、分诊键盘 M+Backspace 撤销、批量完成撤销、看板底部 QuickAddBar）；
  - `NSH_PARITY_OK`（流程 50+ 项含第 75 轮全部接线 + `nsh-probes.yml`）；`NSH_STYLE_AUDIT_OK（27/27）`；
  - 重打包（最新 nightly + 缓存 OpenSSL）：`NSH_PACKAGE_OK version=0.1.5 build=11 exe=54788096 zip=32927479 sha256=235875d4af5e7b26`（`Orbit.exe` sha256 `05b2692d…`）；`ORBIT_NSH_SMOKE_OK pid=57744 version=0.1.5 booted=true`；
  - 20k 打包探针（settle 8s / window 5s）：`bootMs=25`、`interactiveMs=980`、`idleRssMB=131.7`、`steadyRssMB=131.2`、`idleCpu5s=0`；`perf-interactive.json` 中 `tasks=20000`；
  - 滚动帧间隔：本机会话锁屏（`LockApp` 为前台窗口）时打包窗口 rAF 不回调（空库/1 任务/20k 同现；同进程隐藏窗 idle 0.016s/5s）；headless 20k 采样 `frames=109, p50=22.63ms, p95=25.16ms, max=26.59ms, dropped=11, rows=17777`（debug headless 口径，`perf-report.json`）。解锁桌面 rAF 口径待复采（边界登记）。
- **保留边界**：Inno Setup 6 未安装（仅 `.iss`）、`NSH_UPDATER_SECRET` 未配置（应用内更新仍不可用）；`Application.setLaunchAtLogin(boolean)` 不支持 `--hidden` 参数（nsh 宿主 API 边界）；mac/Linux 真机、UIA/IME、真实 150%/175% DPI 与包体压缩未验。



## 27. R56：NSH 性能/几何/平台/安装器收口（2026-12-23）

- **core 0004 索引**：`idx_todo_tasks_keyset_updated (is_deleted, updated_at, id)`；20k 首屏快照改单查询 `business_api::list_todo_tasks_snapshot_with_description` + `SnapshotPayload` 强类型直序列化（跳过 Value 树/二次序列化），`perf-boot.json` / `perf-snapshot.json` / JS `bootRequestMs/applyMs/readyAtMs` 分项探针。
- **几何/UI**：`SettingsTitle` 18px 对齐 GPUI/Rune（跨壳几何 10/10）；侧栏导航 ScrollArea + 底部动作固定修 900×600 裁切；时间轴跨零点按日列拆分（`taskTimeBlockDayIndices`）与续块 resize 修正；`App.test.tsx` +41 → **117 passed ×2**（36 组几何矩阵 ×2 表面 + 13 分区×2 窗 = 98 场景、跨零点、凭据库、共享偏好、跨零点/基线/原回归）。
- **共享偏好**：`prefs.get`/`prefs.merge`（core `ui_preferences_api`）+ `SHARED_PREFERENCE_KEYS` 20 键 + setter 镜像/加载采纳（`updated_at` 比较）；`test.mjs` 注入 `ORBIT_DISABLE_SHARED_PREFS=1` 隔离无头测试共享数据目录（`raw:true` 显式读回）。
- **系统能力**：Windows Credential Manager 原始 FFI `keystore.rs`（target `sync-password.orbit.sync-crypto` 与 Rune/GPUI 同条，`keystore.selftest` 实测通过，启动恢复/改密缓存/forget）；`perf-integration.json` + `scripts/integration-probe.mjs`（tray/hotkey/autoStartRead/单实例 `secondExit=0` 实测）。
- **安装器/探针/门禁**：Inno Setup 6 安装器 `Orbit-setup.exe` **23,414,347 B**（sha `8c1e136a3f1acb4a…`）随 `package-windows.mjs` 自动编译并写入 `artifact-manifest.json`；`nsh-style-audit` **35/35**；`nsh-parity` 共享 **135** / Tauri 独有 **26** / NSH 独有 **8**；`perf-probe-fixture.mjs` 输出 boot/snapshot/integration 细分；干净 20k 实测 **interactiveMs 628 / WS 129.3MB / rAF p95 13.24ms (dropped 0) / idle 0 s/5s**；`nsh check .` 与 `tsc --noEmit` 0。
- **边界**：nsh 宿主 `scripts/uia-probe.ps1` 查询超时（不稳定，登记）；`NSH_UPDATER_SECRET` 未配置（签名清单/应用内更新未跑）；nsh 无 fontFamily API；`NSH_INSTALLER_OK` 依赖本机 Inno Setup 6 ISCC（`D:\DevTools	ools\innosetup6`）。


## 28. R57：首屏紧凑快照与静默换值、滚动更新成本、安装器（2026-12-23）

- **首屏紧凑快照**：`service.rs` `COMPACT_TASK_COLUMNS`（17 列）+ `CompactTask`/`CompactTasks`/`CompactSnapshotPayload` 自定义 Serialize（Tuple/Seq）+ `compact_snapshot_json`；`boot/unlock` 走列式数组线格式（20k JSON 字符 7.7MB→3.2MB），`snapshot` 路由保留对象格式兼容测试/刷新。
- **静默换值与解码**：`store.ts` `largeArraySignal`（大数组 + 版本号）、phase 未 ready 时 `setSilent` 不推进版本；`decodeCompactTasks` 固定列序展开并清空原行数组；`applySnapshot` 复用 wire 对象；`bootApplyDetail` 分项落 `perf-interactive.json`。实测干净 20k `interactiveMs` **628→552–624ms（中位 ~580，最优 537）**，维持 P1 8（≤700；距 ≤550 差 ~30ms），`bootApplyMs` ~56–68ms（decode 31–46ms、tasksSet 0）。core `list_tasks_snapshot_with_description` 试探顺序扫描+固定列序下标解码（Python 155→103ms；Rust tasksMs 188–215ms，sqlx 解码主导无显著端到端收益，保留语义等价实现）。
- **滚动更新成本**：`ui.tsx` 滚动探针新增单步 `scrollToOffset` JS 更新成本 p50/p95/max（`scrollUpdateP95Ms≈0.02ms`），与 60Hz rAF 帧间隔（p95 11.5–13ms、dropped 0）分开记；`perf-probe-fixture.mjs` 输出 `scrollUpdateP95Ms`；`nsh-style-audit` **36/36**。
- **安装器**：`package-windows.mjs` 修复 ISCC 默认路径转义（`/`）并启用 Inno `Compression=lzma2/ultra64` → `Orbit-setup.exe` **23,116,610 B（22.05MiB）**，写入 `artifact-manifest.json`；117 无头单测 **passed ×2**（含紧凑快照解码路径）；docs/44 复评 **83.60 → 85.50**。
- **边界**：nsh 宿主 UIA 查询超时、无 fontFamily API、NSH_UPDATER_SECRET 未配置、P2 129–133MB 卡 130 边界、P5 22.04MiB 未进 ≤20MiB 档（移除 dxcompiler.dll 会退化软件渲染）沿用登记。


## 29. 第 76 轮：最新 nightly 58f2f64、新建任务深度对齐、测试数据与轻维护（2026-12-24）

触发：用户要求完整端到端全流程开发——desktop-nsh 必须使用互联网最新 nsh / nsh-kit（允许 nightly/测试版），先同步 main 与可合并分支，按「功能对齐 → UI 优化 → 性能优化」三阶段执行，以 Tauri 为功能唯一基准并交付可直接编译运行的生产版本。

- **工具链**：GitHub `longbridge/nsh` `nightly` 最新 `58f2f6415d38ed36bb25d62bee5037da32301e80`（2026-12-23T02:23:34Z 发布）；`nsh-windows-x86_64.zip` **141,822,155 B**，SHA256 `7ac15bb6322419038fc6534354b189a0c6f36cf97ec6695a48e0708b0ec4e83f` 与官方 `.sha256` 一致；解压到 `~/.nsh-dist/nightly-2026-12-23/extracted/nsh` 并同步至 PATH 的 `%LOCALAPPDATA%/nsh`，`nsh --version` → `nsh 0.10.0 (58f2f64 nightly 2026-12-22)`。`nsh-kit` 在 npm/crates.io 均无独立包，仍为随行 `nsh/base`（同 nightly 构建）。
- **阶段一 · 功能对齐（新建任务面板深度对齐 Tauri `task-create-drawer`）**：
  - `app/dialogs.tsx` `NewTaskDialog`：新增 状态（待办/进行中/已完成；新建即完成挂载标签/子任务/提醒后走 core 完成引擎，重复任务可承接下一期）、开始/截止复用 `DatePickerDialog`（可清除、含时刻、快捷今天/明天/下周；替换旧自由文本输入）、预计时长 15/30/45/60/90/120 预设 + 自定义分钟、完整重复规则（间隔、周几掩码、按月按日号/第 N 个星期 + 星期几、结束永不/日期/次数、按完成日、实时重复预览）、子任务草稿（增删、随模板套用）、提醒自定义时间 + 持续提醒与间隔；
  - `app/store.ts` `CreateTaskInput`/`createTask` 透传 `status` 与 repeat 扩展八字段（`repeat_end_*`/`repeat_from_done`/`repeat_month_mode`/`repeat_nth_week`），新建弹层内 `refresh()` 收敛子任务/提醒/完成后的快照；
  - **测试数据（DEV-only）**：`ext/orbit-native/src/service.rs` 新增 `dev.seed_demo` / `dev.clear_demo` 路由（`cfg!(debug_assertions)` 门禁，release 拒绝；转发 core `dev_seed_api` 幂等单事务）；`settings_advanced.tsx` 诊断分区在 `appInfo().development` 时展示测试数据卡（300/1,200/5,000 三档、生成/清除二次确认、结果计数），`store.ts` 增 `devSeedDemo/devSeedClear`；
  - **启动空闲轻维护**：`service.rs` 新增 `maintenance.routine` 路由调用 `db_maintenance_routine`（不含 VACUUM），`store.ts` 桌面启动 20s 后触发一次（对齐 GPUI/Rune，不影响首屏与探针窗口）；
  - `nsh-parity` 白名单同步移除 `dev_seed_api::seed_demo_data` / `clear_demo_data` / `db_maintenance_api::db_maintenance_routine` 三条 → 共享 **138** / Tauri 独有 **23** / NSH 独有 **8**。
- **验证读数（2026-12-24）**：`nsh check . --format json` → `ok:true, errors:0, warnings:0`（带 `OPENSSL_NO_VENDOR=1` + 共享 OpenSSL 缓存 `OPENSSL_DIR` 跑，避免与并行会话争 `shared-deps` 重编 vendored OpenSSL）；`tsc -p tsconfig.json --noEmit` 0；无头用例 **120/120 passed**（新增 3 例：新建任务全字段落库/开始截止日期选择器/测试数据生成清除与轻维护路由）；`NSH_PARITY_OK`（138/23/8）、`NSH_STYLE_AUDIT_OK（36/36）`、`UI_ENTRY_PARITY_OK`、`CROSS_SHELL_GEOMETRY_OK`；无头测试日志见 `target/tmp/phase1-test.log`（本机临时产物不入库）。


## 30. 第 76 轮 · 阶段二：短窗/高缩放适配、交互动效与布局缺陷修复（2026-12-24）

- **极短窗 / 高缩放适配（900×600 × 175% × 最大字号暴露的真实溢出）**：
  - `app/layout.ts` 新增 `shortLayout(height) = height < 420`；该档位下（900×600 物理窗 + 175% 缩放 = 514×343 逻辑点）折叠次要 chrome：`App.tsx` 隐藏 `TodayStrip`/`QuickAddBar`（页头「+」仍可新建）、`ViewHeader` 窄窗搜索行让位为页头搜索图标（打开全局搜索，Ctrl+K 常驻）、`TaskList` 隐藏 34px 列表表头、`calendar.tsx` 工具栏隐藏日期基准/更新节假日按钮以保住月历可视高度；
  - `kit.tsx` `DropdownMenu` 弹层 `maxHeight = clamp(windowSize().height - 120, 140, 420)`，修复高缩放短窗下「更多操作」菜单 735px 越出 600px 屏的问题（库内滚动视图接管溢出条目）；`ScrollArea` 支持 `style`，`NewTaskDialog` 滚动区高度改为 `clamp(height - 210, 110, 400)`，900×600×175%×字号 4 下弹层完全在屏内；
- **真实功能缺陷修复**：`ViewHeader` 更多操作 →「项目回顾」此前只置 `reviewCenterOpen`（无消费者、点击无反应），改为 `selectView("review")` 与侧栏入口同口径；`QuickAddBar` 重复预览改用 `REPEAT_LABELS`（补齐「每年」档）；
- **动效/焦点一致性**：`NavRow`（展开/折叠）、`DataRow`、`TaskRow`、归档头、`NewTaskDialog` 字段行与日期行统一 `transition-colors duration-150 + motion-reduce:transition-none`，自定义可点行补 `focus-visible:ring-2 ring-primary/50`；
- **验证**：新增无头用例「all primary layouts survive 900x600 max font and 175% zoom」（列表/表格/看板/日历/四象限/项目回顾/统计/回收站全零越界 + 实际可视校验）与「new task dialog fits 900x600 at max font and 175% zoom」；全量 **122/122 passed**（1m07s）；`nsh-style-audit` 36→**40/40**（新增新建任务深度/DEV 测试数据与轻维护/短窗弹层菜单/动效守卫 4 项）；`tsc --noEmit` 0；`nsh-parity` 138/23/8 与 `ui-entry-parity`/`cross-shell-geometry` 保持全绿。
- **边界**：极短窗下 TodayStrip/QuickAddBar/日历基准切换与节假日更新按钮隐藏（正常高度与设置页入口保留）；真实物理显示器 175% 与锁屏会话真窗目检仍属宿主机边界。


## 31. 第 76 轮 · 阶段三：首屏并发读、紧凑快照 v2 与终验交付（2026-12-24）

- **首屏读并发化**：`ext/orbit-native/src/service.rs` `snapshot_payload` 改 `tokio::spawn` 三路并行——任务主表（`list_todo_tasks_snapshot_with_description`）/辅助小表（项目·归档项目·标签·模板·保存筛选器·标签投影·提醒投影）/全库计数 SQL 聚合（连接池上限 3 恰好一人一条）；`perf-snapshot.json` 的 `tasksMs` 175–206ms、`auxMs` 1–6ms（辅助与计数藏进任务扫描窗口）、`totalMs` 194–217ms；`perf-boot.json` `openMs` 8–11ms、`snapshotMs` 186–217ms。
- **紧凑快照 v2 哨兵线格式**：`CompactTask::serialize` 可空列改 0 / `""` 哨兵（毫秒时间戳/自增 id 永不为 0）、`status` 编码 0 待办 / 1 进行中 / 2 已完成；JS 解码抽到纯函数 `app/snapshot_wire.ts` `decodeCompactTasks`（`store.ts` 引用，旧对象通道 `snapshot` 不变）；20k 夹具 JSON 字符 3.07MB → **2.65MB（-13.6%）**，`bootRequestMs` 271.6–299.4ms、`bootApplyMs` 32.3–42.9ms（decode 20.7–24.6ms、rest 11.6–18.6ms、tasksSet 0）、`readyAtMs` 319.9–345.4ms（R57 基线 bootRequestMs 324–406 / bootApplyMs 56–68 / decode 31–46ms）。
- **首帧让路**：`store.ts` `primeReadyServices`（同步态/主密码/回收站元数据/CSV 限额/TTL 补跑/提醒轮询）延后 60ms 到首帧之后；`armPerfProbe` 的 rAF 不触发兜底 80→**20ms（≈一帧）**，`perf-probe-fixture.mjs` 轮询 20→**5ms**（锁屏会话 rAF 不回调时不再把等待兜底/轮询粒度算进可交互首帧）。
- **性能实测（干净 20k 夹具 `target/tmp/fixture-20k`，packaged release）**：
  - 并行会话编译负载下 4 跑 `interactiveMs` **479 / 494 / 510 / 558ms（中位 ~502，最优 479）**，其中首跑 `bootMs=115`（冷页）→ 558，其余 `bootMs=18–19`；早前空闲窗口 3 跑 **437 / 453 / 452ms（中位 452）**；较 R57 552–624ms（中位 ~580）实降；详情分解见上（`sinceStartMs` 368–395ms，JS 进程启动到 boot 约 8ms）。
  - 内存如实登记：20k 稳态 WS **139.9–144.6MB**（空库 79.9MB；R57 为 127.7–133.8MB，上浮未归因完成，疑与最新 nightly 运行时/负载有关；P2 仍落 ≤180 档）。
  - 滚动：锁屏会话 rAF 间隔不可用（`scrollP95Ms≈78ms`/dropped 109 为环境边界）；JS 单步更新成本 `scrollUpdateP95Ms 0.04–0.05ms` 有效。
  - 打包：安装 Inno Setup 6.7.3（winget）后 `package-windows.mjs` 重打——`Orbit.exe` **55,932,416 B**（sha256 `7862e3e1f6f1f0dd…`）、`Orbit.zip`/versionedZip **33,410,928 B**（sha256 `d398d1e955df6529…`）、`Orbit-setup.exe` **23,775,478 B（22.67MiB）**（sha256 `68731657fbbc8052…`），全部写入 `artifact-manifest.json`；`smoke-packaged` → `ORBIT_NSH_SMOKE_OK pid=35372 version=0.1.5 booted=true`。
- **终验读数（2026-12-24）**：`nsh check . --format json` → `ok:true, errors:0, warnings:0`；`tsc --noEmit` 0；无头用例 **124/124 passed ×2**（1m41s / 1m09s；新增紧凑解码纯函数与 boot v2 哨兵 2 例）；`NSH_PARITY_OK`（共享 138 / Tauri 独有 23 / NSH 独有 8）、`NSH_STYLE_AUDIT_OK（42/42）`、`UI_ENTRY_PARITY_OK`、`CROSS_SHELL_GEOMETRY_OK`、`audit-unbounded --gate` 0 命中。
- **边界/未验**：`integration-probe.mjs` 本轮 `tray=true / autoStartSupported=true / singleInstance secondExit=0 firstAlive=true` 通过，但 `quickAddHotkeyRegistered=false`（同机并行会话的 `AppData/Local/Orbit/orbit.exe` 常驻占用 `Alt+Shift+O`，非本轮回归；待其退出后复跑）；`NSH_UPDATER_SECRET` 未配置（签名清单未跑）；真实物理显示器 150/175%、UIA/IME、非 Windows 真机沿用登记；安装器 22.67MiB 落 P5 7 档（≤30MB）。

## 32. 第 77 轮：最新 nightly a6ab419、功能对齐、UI/PERF 优化与终验（2026-12-24）

> 完整计划/交付报告、逐节点验收与边界见 [`docs/47_nsh-r77-e2e-2026-12-24.md`](47_nsh-r77-e2e-2026-12-24.md)。

- **工具链**：nsh nightly `a6ab419`（`nsh 0.11.0 nightly 2026-12-23`；zip SHA256 `7df3f8c0…d001` 与 API digest 一致），`nsh-core = "=0.11.0"`；nsh-kit 为随行 `nsh/base`（无独立包）。
- **阶段一·功能对齐**：活动历史 `describeActivity` 全集（22 动作/target/label/changes/fields/重复规则/30 字截断）；快捷日期/时间与相对截止/结束时提醒档（`quickdates.ts`）接线详情与右键提醒菜单；开始日期纯日期语义 + 新建默认今天零点；DEV 测试数据两步确认；保存筛选器严格日期解析/损坏条件禁写/区间倒置提示；任务字段编辑与单条完成撤销、新建草稿放弃确认、规划今天原因/午休/apply 撤销、表格/看板/四象限共享批量操作条。
- **阶段二·UI**：活动行可换行排版；任务右键菜单按窗高约束 + ScrollArea；snackbar/日历格/看板列/任务行/表格行/看板卡补 motion-reduce 与焦点环/角色标签；快速添加 NLP 预览改 computed 单次解析、多行占位符顶对齐。
- **阶段三·性能**：`snapshot` 路由支持 `compact:true`，`refresh` 走紧凑列式快照并去掉详情双拉；命令面板/全局搜索 computed + top-k/O(1) 激活行 + 请求序号防旧回包；`reminderTaskIds`/`taskById`/`Intl.Collator`/过滤零二次拷贝/看板单遍分桶；周回顾批量顺延仅刷新一次。
- **终验**：`nsh check` ok、`tsc` 0、无头 **131/131 ×2**、`nsh-style-audit` **51/51**、`nsh-parity` 全绿；打包/冒烟/20k 探针读数与遗留边界见 docs/47。


## 33. 第 78 轮：最新 nightly b57d470、功能对齐、UI/PERF 优化与终验（2026-12-25）

> 完整计划/交付报告、逐节点验收与边界见 [`docs/62_nsh-r78-e2e-2026-12-25.md`](62_nsh-r78-e2e-2026-12-25.md)。

- **工具链**：`nsh upgrade nightly` → `nsh 0.11.0 (b57d470 nightly 2026-12-23)` 为 latest（官方 `nightly` tag 一致；上游 12-24 main 尚未产出新 nightly），`nsh-core = "=0.11.0"`；nsh-kit 为随行 `nsh/base`（无独立包）；合入远端 GPUI R64/R65 与 CMP 第四十轮，main 同步。
- **阶段一·功能对齐**：列表状态多选/优先级筛选与开始时间排序（due/start 空值恒沉底、`BASE_SORT_DIR`、表格开始列）；看板按标签/截止日期分组（五桶+代表时刻 18:00、跨列换主标签/改期、列内完成钮与标签/提醒徽标）；同步冲突记录（待处理/全部、载荷解析与字段 diff、载荷损坏禁用、恢复/清空二次确认、表/字段中文化）；同步生命周期（启动延迟强制同步、退出 flush 遮罩、标题栏状态钮、后台失败指数退避、KeyMismatch 自动引导一次与恢复区解锁/v2 升级/确认弹层）；新建任务描述 Markdown 双态（5000 上限/计数/Esc/Ctrl+Enter）与提醒快捷档/日期时间选择器；QuickAdd 内联截止/提醒/优先级/项目控件（NLP 显式命中 > 手动选择 > 视图默认，提醒随手创建）；附件未缓存「立即同步」、32px 缩略图（≤40 条有界 LRU）、全局 Ctrl+V、移除二次确认、未缓存预览守卫。
- **阶段二·UI**：新控件全走 kit 原语/主题 token/焦点环/motion-reduce；冲突列表工具条独立换行适配窄窗；新建任务描述 Esc/Ctrl+Enter 由 keymap 在输入框焦点内消费（不误关弹层）；看板卡/附件行与既有 hover/focus 语言一致。
- **阶段三·性能**：`visibleTasks` 单遍过滤（视图谓词/状态/优先级/隐藏完成/保存筛选合并一次遍历）、看板项目列序 computed 缓存、看板标签/截止单遍分桶、附件缩略图有界缓存、排序比较器空值先行短路；20k 打包探针与产物指纹见 docs/61。
- **终验**：`nsh check` ok、`tsc` 0、无头 **143/143 ×2**、`nsh-style-audit` **60/60**、`nsh-parity` / `ui-entry-parity` / `cross-shell-geometry` / `audit-unbounded` / `oss-parity` 全绿；打包/冒烟/20k 探针读数与边界见 docs/61。


## 34. 第 79 轮：最新 nightly d5c9c3c、功能对齐、UI/PERF 优化与终验（2026-12-26）

> 完整计划/交付报告、逐节点验收、读数与诚实边界见 [`docs/66_nsh-r79-e2e-2026-12-26.md`](66_nsh-r79-e2e-2026-12-26.md)。

- **工具链**：`nsh upgrade nightly` → **`nsh 0.11.0 (d5c9c3c nightly 2026-12-24)`**（官方 `longbridge/nsh` `nightly` tag 同 commit；晚于 R78 的 `b57d470`），`nsh-kit` 在 npm/crates.io 无独立包、随行 `nsh/base`，`nsh-core = "=0.11.0"`。最新 nightly 的 `nsh-core` 要求 rustc ≥1.97，`nsh check` 必须在 `apps/desktop-nsh` 目录执行命中目录级 Rust 1.99.1（仓库根 1.96 会报不支持已记录 AGENTS）。
- **阶段一·功能对齐（F1–F8，`94dfd2e`）**：回收站保留期文案/guarded 汇报/5s 撤销彻底删除与清空/恢复与两段确认（永久档禁用清理）；本地任意备份文件导入 + 富预览、云端 schema 强制恢复勾选；明文 HTTP 保存后示警、忘记同步密码缓存（`sync.crypto.forget`）、同步历史中文化/状态点/耗时/冲突、明文导出确认与墓碑开关；批量删除确认 + 进行中/待办/取消收藏/移出我的一天；详情标签就地新建挂载、评论多行发送与删除确认、子任务删除确认、描述 5000 计数 + Ctrl+Enter；到期提醒有界队列与隐藏抑制；主密码/项目/标签/评论错误反馈、triage 在途防连发、详情不串任务、提醒先建后删、批量撤销清理重复下一期、看板归档项目回落未分组、窄窗切视图收详情、折叠侧栏持久化；规划今天 48 档时间/粒度 5–60/兜底 120/超载警告/起止时段。
- **阶段二·UI（U1–U4，`5f78f05`）**：看板批量选择换框+禁拖拽、短窗列高收缩不裁切、空看板提示+新建且保留列头、卡片进度/时长；月历 `+N` 全量任务弹层、日格 role/aria/焦点环、迷你月历 28 热区；列表逾期徽标/子任务进度/时长、日期列 104/表格 116 与完整时间 tooltip；`muted-foreground` 亮 `#64646c` / 暗 `#a1a1aa`（≥4.5:1，titanium-2 保留基线）；标题栏主题循环、Esc 关闭项目右键菜单、模态快捷键互斥。
- **阶段三·性能（P1–P3，`75de1e3`）**：`refresh` 单飞 + 尾随合并；附件加载请求序号、详情仅换任务加载、缩略图按 hash 重置与 24 条/4MiB 文本预算 LRU；详情关联搜索 computed、任务行项目标题映射 O(1)、设置 loader 去重、review 去重、容量输入落盘 300ms 防抖。
- **终验修补（`8f2046f`）**：空看板保留列头、状态栏同步进度/错误按窗宽裁切（900×600 最大字号）、色板基线恢复、同步进度用例稳定化。
- **终验**：`nsh check` ok（0/0）、`tsc` 0；无头 **153/153 ×2**（1m51s / 1m49s）；`nsh-style-audit` **67/67**、`nsh-parity`/`ui-entry-parity`/`cross-shell-geometry`/`audit-unbounded`/`oss-parity`/`VERSION_SYNC_OK 0.1.5` 两轮全绿；终版打包 exe 57,007,616 B + zip 33,976,805 B + 安装器 24,175,493 B（sha256 见 docs/66 §5.3）；`smoke-packaged` → `ORBIT_NSH_SMOKE_OK pid=53524`；20k 打包探针两跑 `interactiveMs` 545/466（中位 505.5，R78 基线 515.5）、稳态 WS 141.4/143.6MB、`scrollUpdateP95Ms` 0.03/0.04；集成探针 tray/autostart/单实例通过，热键仍被同机常驻 `orbit.exe` 占用（边界如实登记）。

## 35. 第 80 轮：最新 nightly 0.11.1 (64ccb79)、功能对齐、UI/PERF 优化与终验（2026-12-27）

> 完整计划/交付报告、逐节点验收、读数与诚实边界见 [`docs/67_nsh-r80-e2e-2026-12-26.md`](67_nsh-r80-e2e-2026-12-26.md)。

- **工具链**：官方 `longbridge/nsh` nightly tag `64ccb79`（2026-12-26T12:22:32Z，版本 **0.11.1**），`nsh --version` 同 commit；zip SHA256 `0126070b…abd30` 与官方一致；`nsh-core = "=0.11.1"`（nsh-macros 0.11.1 / read-fonts 0.47.0 / skrifa 0.50.0）；`nsh-kit` 无独立包，随行 `nsh/base`；应用目录 Rust 1.99.1 口径不变。
- **阶段一·功能对齐（F1–F3，`d8d9e16`）**：保存筛选器完整工作流（工具栏/页头保存当前筛选预填、共享 `SavedFilterDialog` 新建/编辑/损坏禁写/日期校验、侧栏 hover 编辑删除与确认、设置复用、删除确认、激活筛选回落）；描述悬停预览延迟（`desc_preview.ts` 五档/容错、`descPreviewDelayMs` 落盘 + 共享偏好镜像/采纳、待办设置下拉、`<Tooltip delay>`）；诊断/关于运行时（`app.info` 补 `encrypted/platform/arch`、关于页 Shell 0.11.1/数据库模式/技术栈/MIT、诊断页数据目录与日志路径复制、按需 `perfStats` FPS/掉帧/内存采样、明确不伪造 DOM/JS 堆）。
- **阶段二·UI（U1–U3，`50e91c2`）**：表格/四象限补工具行 + 批量入口 + 可见计数（批量态隐藏入口由操作条接管）；批量条「当前可见 / 另有 N 项不在可见集」提示（`hiddenSelectionCount` + 懒建 `visibleTaskIdSet`）；筛选行 `focus-within` 显形与激活态；关于/诊断信息分组小标题、许可证行、复制路径无障碍标签；900×600×175% 最大字号全 13 分区零越界。
- **阶段三·性能（P1–P3，`c623afb`）**：节假日共享 O(1) Map 索引（`buildHolidayMap` 首条语义，日历与 `holidayOn` 共用 `holidayByDate`，移除本地重复 map）；任务搜索小写索引按快照引用缓存（`search_cache.ts`，连续击键不再全库 `toLowerCase`，非搜索零构建）；启动偏好 19 键 `Promise.all` 并行读取（顺序/容错不变）。
- **终验**：`nsh check` ok（0/0）、`tsc` 0；无头 **160/160 ×2**（1m51s / 1m44s；首轮 158/160 两例为共享测试库「今天」视图窗口受新增用例影响，已将批量用例改在收件箱创建，不改产品断言）；`nsh-style-audit` **76/76**（67→76），`nsh-parity`/`ui-entry-parity`/`cross-shell-geometry`/`audit-unbounded` 0/`oss-parity`/`VERSION_SYNC_OK 0.1.5` 两轮全绿；重打包 release runner 20m31s → `Orbit.exe` **58,121,728 B** + zip **34,476,777 B** + setup **24,483,479 B**（sha256 见 docs/67 §5.3）；`ORBIT_NSH_SMOKE_OK pid=27792`；20k 探针两跑 `interactiveMs` **513/508**（R79 505.5 中位，基本持平）、稳态 WS **147.0/150.6MB**（+5.6–7.0MB 如实登记未归因）、`scrollUpdateP95Ms` 0.04/0.04；集成探针 tray/autostart/单实例通过，热键仍被同机常驻 `AppData\Local\Orbit\orbit.exe` 占用（外部边界）。

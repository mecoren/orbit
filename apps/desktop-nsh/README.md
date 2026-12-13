# Orbit · NSH 桌面壳（apps/desktop-nsh）

用 **Native Shell（nsh 0.9）** + **nsh-miuix 0.1.5** 复刻 Orbit 桌面端的独立壳。
信息架构与功能面以本仓 Tauri 桌面版为准；布局几何对齐 GPUI 壳（Argus 基线）；
视觉表面（材质/控件/圆角/动效）按 nsh-miuix（HyperOS 4）设计语言。

## 功能面（2026-12-13 本批）

- 任务：列表分组/搜索/快速添加、详情（标题/项目/开始/截止/优先级/重复/标签/描述）、
  子任务、评论、提醒（一次性/持续）、附件（内容寻址）、删除撤销、回收站。
- 视图：列表 / 表格 / 看板 / 日历 / 四象限 / 统计（年度热力图）/ 回收站 / 设置。
- 管理：项目（编辑/归档/恢复/删除）、标签（改名/改色/删除）、模板（CRUD + 套用）、
  保存筛选器（7 键条件 + 页头套用）。
- 同步/备份：WebDAV/S3 配置、同步加密会话、连接测试、立即同步、历史、断开；
  全量备份导出/列表/预览/恢复/删除/偏好。
- 导入导出：CSV/ICS 预览 + 可取消导入；ICS / 明文 JSON / 明文 CSV 导出。
- 系统：托盘、系统通知 + 通知历史、主题（系统/浅/深）。

## 结构

```text
App.tsx                 入口：ThemeScope + 标题栏 + 侧栏 + 列表/详情
app/                    壳层与页面（store / ui / detail / dialogs / views / more_views）
app/settings.tsx        设置页（外观/通知/同步/备份/数据/模板/筛选器/标签/项目/关于）
app/stats.tsx           统计聚合页（stats.aggregate）
ext/orbit-native/       Rust nshm：OrbitCore.request(route, body) 转发 orbit-core
themes/miuix.json       nsh-miuix 设计令牌（从 nsh-miuix 0.1.5 复制）
nsh.json                应用清单（id/version/窗口/依赖）
nsh.lock                nshm 锁定版本（提交）
scripts/test.mjs        无头用例（每次全新临时数据库）
scripts/sync-version.mjs 版本单一真源同步
```

## 架构约束

- 业务全部在 `crates/orbit-core`；`ext/orbit-native` 只做 JSON 路由搬运，
  TSX 不写 SQL、不碰数据库。
- 数据目录与 GPUI/Rune 壳同口径：`cn.wait.orbit`（debug `cn.wait.orbit.dev`，
  `ORBIT_DATA_DIR` 可覆盖），共用同一 SQLCipher 库、主密码元数据与设备标识。
- UI 只用 `nsh` 宿主元素 + `nsh-miuix` 组件；不引入其它 UI 框架。

## 常用命令

```bash
# 开发（Windows 原生 Win32；需 nsh.exe 与 nsh-windows-host.exe 同目录）
nsh run apps/desktop-nsh --target windows

# 类型检查 / 无头测试（测试用临时库，不污染真实数据）
nsh check apps/desktop-nsh
node apps/desktop-nsh/scripts/test.mjs

# 打包（产物 apps/desktop-nsh/.nsh/out/Orbit/）
nsh package apps/desktop-nsh --target windows

# 版本同步（apps/desktop/package.json → nsh.json）
node apps/desktop-nsh/scripts/sync-version.mjs

# 与 Tauri 的功能/流程对标（CI perf-gate 同一入口）
node perf-metrics/nsh-parity.mjs
```

## 数据桥路由

`OrbitCore.request(route, body)`（JSON 字符串进出），单一分派在
`ext/orbit-native/src/service.rs`，详见 `docs/21_nsh-desktop-plan.md` §4：

- 启动/快照：`boot` / `unlock` / `snapshot` / `app.info`
- 任务域：`task.*` / `subtask.*` / `comment.*` / `reminder.*` / `attachment.*` / `task.attachments`
- 组织域：`project.*` / `label.*` / `template.*` / `filter.*`
- 视图域：`search` / `stats.aggregate` / `trash.*` / `notification.*`
- 同步/备份：`sync.crypto.*` / `sync.config.*` / `sync.test` / `sync.now` / `sync.history` /
  `sync.disconnect` / `backup.*`
- 导入导出：`import.csv.*` / `export.ics` / `export.plaintext`

新增路由必须同步 `docs/21` §4 与 `perf-metrics/nsh-parity.mjs` 白名单口径。

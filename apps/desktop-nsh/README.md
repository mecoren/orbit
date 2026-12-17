# Orbit · NSH 桌面壳（apps/desktop-nsh）

用 **Native Shell（nsh 0.10 / nightly 2026-12-16 验证）+ nsh/base 原语** 复刻 Orbit 桌面端的独立壳。
信息架构与功能面以本仓 Tauri 桌面版为准；布局几何对齐 GPUI 壳（Argus 基线）；
视觉表面与几何按 GPUI 壳（Argus 基线）1:1；组件层只用 nsh 原生原语与 `nsh/base`。

## 功能面（2026-12-16 第 14 轮）

- 任务：列表分组/搜索/快速添加、详情（标题/项目/开始/截止/优先级/重复/标签/描述）、
  子任务（重命名/提升为任务）、评论、提醒（一次性/持续、自定义时刻、编辑与持续间隔）、
  附件（内容寻址、粘贴图片、导出到 `exports/`）、删除撤销、回收站。
- 视图：列表 / 表格 / 看板 / 日历（节假日休/班）/ 四象限 / 统计（年度热力图）/ 回收站 / 设置。
- 管理：项目（编辑/归档/恢复/删除）、标签（改名/改色/删除）、模板（CRUD + 套用）、
  保存筛选器（7 键条件 + 页头套用）。
- 同步/备份：WebDAV/S3 配置、同步加密会话、连接测试、立即同步、历史、断开、冲突留档、
  重加密；全量备份导出/列表/预览/恢复/删除/偏好、云端备份列表/预览/恢复。
- 导入导出：CSV/ICS 预览 + 可取消导入；ICS / 明文 JSON / 明文 CSV 导出。
- 系统：单实例唤起、全局热键 `Alt+Shift+O`、开机自启、托盘驻留与快速添加、
  系统通知 + 通知历史、主题（系统/浅/深）、标题栏居中搜索、快捷键速查（`?`）、更新日志。
- 第 15 轮（nsh 0.10）：Windows 11 Mica 系统背景（`backdrop: "window"`，半透明壳层透出）、
  应用自绘 46×32 窗口按钮（`controls: "app"` + `windowControl`，含最大/还原切换与关闭悬停）、
  字号五档走 `setFontScale`（只缩文字不缩几何）、任务列表/表格 `List` 虚拟化、
  TabRow 选中态/图标/复选框等属性响应式修复。
- 维护：诊断快照、数据库维护、日志清理、本地/云端孤儿附件清理、云端孤儿分桶回收。
- 设置页：左导航 184 + 内容区最大 720 + GPUI 13 分区（外观/数据/待办/日历/安全/同步/
  备份/快捷键/模板/冲突记录/通知/诊断/关于）。

## 结构

```text
App.tsx                 入口：ThemeScope + 标题栏 + 侧栏 + 列表/详情
app/                    壳层与页面（store / ui / detail / dialogs / views / more_views）
app/kit.tsx             组件层：nsh 原生 View/Text/Scroll/Canvas + nsh/base 行为原语
app/icons.ts            线性图标路径表（Canvas Path2D 绘制）
app/theme.ts            由 themes/orbit.json 生成的主题对象（ThemeScope 覆盖强调色用）
app/settings.tsx        设置页（左导航 184 + 内容 720 + 13 分区）
app/settings_advanced.tsx 安全/同步恢复/冲突/云端备份/日历/摘要/回顾/诊断维护分区
app/shortcuts.ts        快捷键速查表（设置页与 `?` 弹层共用）
app/stats.tsx           统计聚合页（stats.aggregate）
ext/orbit-native/       Rust nshm：OrbitCore.request(route, body) 转发 orbit-core
themes/orbit.json       Argus 设计令牌（亮/暗两套）
nsh.json                应用清单（id/version/窗口/依赖/singleInstance）
nsh.lock                nshm 锁定版本（提交）
scripts/test.mjs        无头用例（每次全新临时数据库）
scripts/smoke-packaged.mjs 打包产物启动落库冒烟
scripts/perf-probe.mjs  打包版启动耗时 + 内存/CPU 采样
scripts/gen-theme.mjs   从 themes/orbit.json 生成 app/theme.ts
scripts/sync-version.mjs 版本单一真源同步
```

## 架构约束

- 业务全部在 `crates/orbit-core`；`ext/orbit-native` 只做 JSON 路由搬运，
  TSX 不写 SQL、不碰数据库。
- 数据目录与 GPUI/Rune 壳同口径：`cn.wait.orbit`（debug `cn.wait.orbit.dev`，
  `ORBIT_DATA_DIR` 可覆盖），共用同一 SQLCipher 库、主密码元数据与设备标识。
- UI 只用 `nsh` 原生元素 + `nsh/base` 组件（`app/kit.tsx` 统一二次封装）；不引入其它 UI 框架。

## 常用命令

```bash
# 开发（Windows 原生 Win32；需 nsh.exe 与 nsh-windows-host.exe 同目录）
nsh run apps/desktop-nsh --target windows

# 类型检查 / 无头测试（测试用临时库，不污染真实数据）
nsh check apps/desktop-nsh
node apps/desktop-nsh/scripts/test.mjs

# 打包（产物 apps/desktop-nsh/.nsh/out/Orbit/）+ 启动冒烟 + 性能采样
nsh package apps/desktop-nsh --target windows
node apps/desktop-nsh/scripts/smoke-packaged.mjs
node apps/desktop-nsh/scripts/perf-probe.mjs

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

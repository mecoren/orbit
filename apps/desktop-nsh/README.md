# Orbit · NSH 桌面壳（apps/desktop-nsh）

用 **Native Shell（nsh nightly 2026-12-19 / f82061a）+ nsh/base 原语** 复刻 Orbit 桌面端的独立壳。
信息架构与功能面以本仓 Tauri 桌面版为准；布局几何与视觉表面对齐 GPUI 壳（Argus 基线），
并沿用 Apple-inspired 设计体系（同心圆角/字阶/墨色玻璃胶囊/双主题 token）；
组件层只用 nsh 原生原语与 `nsh/base`。

## 功能面（2026-12-20 第 21 轮）

- 任务：列表分组/搜索/快速添加（NLP v2：日期/时刻/时长/重复/优先级/#项目/@标签 + 实时预览）、
  排序（手工/截止/优先级/标题/创建/完成 × 升降序，表格表头点击切换方向）、批量选择工具条（Shift 区间多选）、
  任务右键菜单（优先级/项目二级面板/多选/删除撤销）、Ctrl+Z 撤销上一步删除、
  详情（状态/项目/开始/截止/优先级/时长/重复/标签/描述 Markdown 渲染、可复用日期时间选择器、子任务嵌套/移顶层/提升、关联任务搜索、评论、提醒、附件）、
  **原生拖拽四域**：列表手工排序（上下半区插入指示）、看板跨列改归属+列内重排、日历月/周格改期（保留时刻）、项目树重排/嵌套/移回顶层；
  **时间轴**：48px 小时网格 + 星期表头 + 当前时刻红线 + 空态 + 任务块分车道、跨日拖拽改期（15 分钟吸附）与底边把手缩放时长（`app/timeblock.ts`）；
  列表 `j/k/↑/↓` + Enter 打开详情、命令面板/全局搜索 `↑/↓/Enter` 键盘选择；提醒弹卡三档推迟（10 分钟/30 分钟/1 小时）+ 查看任务（锚点 `max(原时刻, now)`）。
- 今日上下文条 TodayStrip：今日已达成 + 今日已排/每日容量预算三档色 + 每日容量输入（`Storage` 持久化）。
- 视图：列表 / 表格 / 看板（按状态/六档优先级/项目分组） / 日历五档（月/周/年+农历节气/议程/时间轴） /
  四象限 / 计划内 / 未完成 / 已完成（Logbook） / 统计（年度热力图＋错误重试＋空态） / 回收站 / 设置。
- 管理：项目（侧栏右键菜单编辑/归档·恢复内联确认/删除保护与 **5 秒撤销**〔乐观隐藏 + 延迟提交，`app/undo.ts`〕、
  已归档区、父文件夹折叠箭头、父子层级拖拽/回顾周期）、
  标签（改名/改色/删除）、模板（CRUD+备注+子任务+套用）、
  保存筛选器（14 键条件、多项目多选、截止逾期/N 天内/区间的互斥约束 + 页头/侧栏套用）、收件箱分诊、引导式周回顾、项目回顾中心、
  全局搜索（Ctrl+K，输入框内可用）、命令面板（Ctrl+P）。
- 重复规则：每天/周/月/年 + 周几多选（星期位掩码）+ 每月第 N 个星期 + 结束条件（永不/按日期/按次数）+ 规则预览行（`app/repeat.ts`）。
- 同步/备份：WebDAV/S3（含 OSS 端点与 STS Session Token）、同步加密会话（v1/v2 改密自动重传与回滚、v1→v2 升级）、
  连接测试、立即同步/仅推送/先拉后推/强制/取消/状态、**逐模块同步进度**（Rust `NshProgressSender` 捕获 core `SyncProgress`，
  `sync.progress` 200ms 轮询 → 设置页进度条与状态栏百分比）、修改后 5s 防抖同步、历史范围、断开、冲突留档、KeyMismatch 恢复提示、
  重加密；全量备份导出/列表/预览/恢复/删除/偏好 + 60s 定时调度（频率/时刻/星期/日期/月份/上次/下次）、
  云端备份列表/预览（元信息/来源设备/schema 预警/任务统计/表计数/样例任务）/恢复、同步账本（水位线/epoch/设备/数据桶与墓碑桶指纹）。
- 导入导出：CSV/ICS 预览 + 可取消导入（进度条/取消）；ICS / 明文 JSON / 明文 CSV 导出（系统保存对话框）。
- 系统：单实例唤起、全局热键 `Alt+Shift+O`、开机自启、托盘驻留与快速添加、
  系统通知 + 通知历史（摘要预览）、主题（系统/浅/深 + 5 套预设黑曜石/深海/暮光/翡翠夜/日光 + 自定义主题）+ 强调色/字号/字重、
  标题栏居中搜索、快捷键速查（`?`）、开源组件清单、更新日志、跨零点刷新。
- 第 15 轮起：Windows 11 Mica 系统背景（`backdrop: "window"`）、应用自绘 46×32 窗口按钮
  （`controls: "app"` + `windowControl`）、字号五档走 `setFontScale`、任务列表/表格/回收站 `List` 虚拟化。
- 维护：诊断快照、数据库维护、日志清理、本地/云端孤儿附件选择清理（逐项/全选/已选字节数与确认弹窗）、云端孤儿分桶回收。
- 设置页：左导航 184 + 内容区最大 720 + GPUI 13 分区（外观/数据/待办/日历/安全/同步/
  备份/快捷键/模板/冲突记录/通知/诊断/关于）；新增描述悬停预览、持续提醒默认间隔、主密码确认与清除前校验、
  节假日按年份/区间拉取（可取消）；布局/排序/隐藏完成/日历口径/容量预算等偏好跨会话持久化。

## 结构

```text
App.tsx                 入口：ThemeScope + 标题栏 + 侧栏 + 列表/详情 + 全局对话框
app/                    壳层与页面（store / ui / detail / dialogs / views / more_views）
app/actions.tsx         分诊 / 周回顾 / 项目回顾中心 / 全局搜索 / 命令面板
app/calendar.tsx        日历五档（月/周/年/议程/时间轴）
app/nlp.ts              快速输入 NLP v2 解析器（Tauri 同口径）
app/lunar.ts            农历/节气换算表（Tauri 同源）
app/almanac.ts          农历副标签 / 24 节气 / 干支生肖
app/kit.tsx             组件层：nsh 原生 View/Text/Scroll/Canvas + nsh/base 行为原语
app/drag.ts             拖拽纯函数（位置中值/日历改期/看板列/项目树落点规划）
app/capacity.ts         今日工作量容量（今日已排/预算/三档判定）
app/timeblock.ts        时间轴时间块纯函数（布局/车道/15 分钟吸附移动与缩放/落库 patch）
app/reminder.ts         提醒推迟纯函数（三档预设/锚点 max(原时刻, now)）与标签
app/syncprogress.ts     同步进度归一化/文案/百分比纯函数（设置页进度条与状态栏共用）
app/undo.ts             延迟提交删除原语（项目删除 5 秒撤销窗口，对齐 Tauri undo-delete）
app/layout.ts           工作区可用宽度与列表/表格/日历响应式断点纯函数（扣侧栏/详情栏/页边距）
app/filterform.ts       保存筛选器条件构建纯函数（14 键/多项目/截止三条件互斥）
app/syncledger.ts       同步账本纯函数（桶指纹/排序/时钟格式）
app/backuppreview.ts    备份预览纯函数（表标签/有序计数/样例任务）
app/themepresets.ts     主题预设与自定义主题 token 纯函数
app/repeat.ts           重复规则纯函数（星期掩码/第 N 个星期/规则标签）
app/date_picker.tsx     可复用日期/日期时间选择器（日历 + 时刻 + 快捷档）
app/markdown.tsx        轻量 Markdown 渲染（标题/列表/引用/代码块）
app/icons.ts            线性图标路径表（Canvas Path2D 绘制）
app/theme.ts            由 themes/orbit.json 生成的主题对象（ThemeScope 覆盖强调色用）
app/settings.tsx        设置页（左导航 184 + 内容 720 + 13 分区）
app/settings_advanced.tsx 安全/同步恢复/冲突/云端备份/日历/摘要/回顾/诊断维护分区
app/shortcuts.ts        快捷键速查表（设置页与 `?` 弹层共用）
app/stats.tsx           统计聚合页（stats.aggregate）
ext/orbit-native/       Rust nshm：OrbitCore.request(route, body) 转发 orbit-core
themes/orbit.json       Apple-inspired 设计令牌（亮/暗两套）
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

# 版本同步（apps/desktop-tauri/package.json → nsh.json）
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
- 同步/备份：`sync.crypto.*` / `sync.config.*` / `sync.test` / `sync.now` / `sync.progress` /
  `sync.cancel` / `sync.status` / `sync.history` / `sync.disconnect` / `backup.*`
- 导入导出：`import.csv.*` / `export.ics` / `export.plaintext`

新增路由必须同步 `docs/21` §4 与 `perf-metrics/nsh-parity.mjs` 白名单口径。

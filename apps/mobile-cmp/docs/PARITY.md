# 功能与流程对标表（Flutter → Compose Multiplatform）

> 状态源：本文件。对照对象：`apps/mobile-flutter`（Flutter）。最近更新：2026-12-30（第四十八轮）。
>
> 历史说明：第十三至二十轮曾接入 SaltUI；第二十二轮首次移除（ADR 0018）；第二十六轮曾按当时口径恢复（ADR 0019，历史记录）；**第三十二轮（2026-12-20/21）最终移除 SaltUI 并全面切换 Miuix OS4 纯栈（ADR 0020，现行口径）**：唯一 UI 组件库为 Miuix 0.9.5-rc08 全家桶（`miuix-ui` / `miuix-blur` / `miuix-glass` / `miuix-nav` / `miuix-preference` / `miuix-material` / `miuix-icons-symbol`），无 SaltUI/Material3/shadcn/平台原生 UI 组件；主题走 `ThemeController`（默认 `#3482FF` 原生亮/暗 + 18 档种子色 Monet 派生）、OS4 玻璃顶栏/底栏（`GlassTopAppBar` / `GlassNavigationBar`）、设置与外观页走 Miuix 偏好组件、模块根页 `HorizontalPager` 弹簧滑动切页、页面栈与转场走 `miuix-nav`（`NavDisplay` / 预测返回 / 侧滑返回 / 卡片展开）。
> 说明：本文件 §一 中第十三/十四/二十六/二十七轮等历史小节保留当时决策沿革，不代表现行依赖口径。
> 图例：✅ 已对齐主路径｜🟡 部分/有明确边界｜⛔ 未实现（原因见备注）

## 一、上一轮遗留项（本轮清零情况）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 看板视图 | ✅ | 状态/优先级/项目三档分组，横向列卡片；模拟器 + 离屏 UI 截图 |
| 表格视图 | ✅ | 完成/标题/优先级/截止四列，多选沿用列表；截图 `09-table` |
| 保存筛选器 | ✅ | 状态/优先级/项目/标签/截止/收藏/我的一天/提醒/附件条件；保存/编辑/应用；可从列表 ⋮「保存为筛选器」 |
| 收件箱分诊 | ✅ | 一次一卡：归项目/优先级/日期/清日期/删除/跳过，全部可撤销；空态截图 `10-triage` |
| 本机加密 | ✅ | 主密码 PBKDF2 600k → AES-256-GCM 信封落盘；启动解锁门；开启/修改/关闭；`UnlockGateTest` 全链路 |
| 云同步 | ✅ | WebDAV 与 S3/OSS 单文件同步 + 同步口令 E2E 加密 + uuid 合并 + 墓碑保留 + 真并发冲突留档；本地假服务集成测试通过 |
| 备份 | ✅ | JSON 全量（含附件 base64）、CSV 追加、ICS(VTODO) 导出；JSON 覆盖恢复 / CSV 追加导入；Android SAF / 桌面对话框 |
| 系统提醒调度 | ✅ Android / 🟡 桌面 | Android AlarmManager + 通知渠道 + 开机恢复（`ReminderReceiver`/`BootReceiver`）；桌面前台 30s 轮询轻提示；iOS 未接 |
| 通知历史 | ✅ | 本地轨迹表（到期/推迟/完成/跳过）+ 类型筛选/分页（50→200）/清空 + 提醒总开关；Android 广播先写 SharedPreferences，启动或进页导入仓库；轨迹不进云同步（对齐 Flutter notification_log 本地表） |
| 今日横向 TodayStrip | ✅ | 40dp 固定条：今日已达成 N 项 + 今日已排/预算（超载/偏紧分档）+ 每日容量编辑；三空自隐藏；今天与各任务列表均挂载 |
| 保存筛选器绝对日期 | ✅ | 截止区间左闭右开（due_from / due_until）+ 创建/完成下限；表单内联月历选日、区间与「N 天内」互斥 |
| 周回顾向导 | ✅ | 三步（逾期/无日期/停滞，可重叠）+ 行内今天/明天/下周/动一动/跳过 + 逾期整组顺延；列表 ⋮ 与回顾中心「开始回顾」双入口 |
| 同步冲突记录页 | ✅ | 真并发（双方都在上次同步后修改）留档，500 条上限；列表/差异展开/恢复败方/忽略/清空；留档不进云同步 |
| S3 / 阿里云 OSS 同步 | ✅ | SigV4 单文件同步（AWS 官方向量校验）；OSS `*.aliyuncs.com` 自动 service=oss，AWS/OSS virtual-host、自建 path-style；STS 会话令牌支持 |
| 自动备份 | ✅ | 六档频率（时/日/周/月/年）进程内 60s tick + 下次打开补做；加密库写主密码可解信封，保留最新 10 份或仅 1 份；列表可恢复 |
| 日历周档 / 议程 | ✅ | 月历/周/议程三档；周档单周条 + 本周按日分组（周位移翻页），议程整月按日分组；空日不生成组 |
| 日历时间轴档 | ✅ | 24h 时段轴 + 1/3/7/14 天跨度 + 15 分钟拖拽；startDate 优先、无时长 30 分钟兜底、并行泳道与项目色；第三十一轮修正截止倒推块拖拽只写 dueTime=起点+时长并夹取起点 |
| 生物识别解锁 | ✅ Android | BiometricPrompt 闸门 + Android Keystore AES-GCM 保存主密码；启动门「指纹解锁」、设置页开启/关闭、改密/关密自动清理；真机指纹待人工验收 |
| 附件 | ✅ | 添加（单任务 20 个 / 50MB、单文件 50MB，对齐 Flutter）/列表/删除/导出，随 JSON 备份迁移；图片 32dp 缩略图 + 全屏预览（双指缩放、点按关闭）；非图片点按走系统「打开」端口 |
| 导入导出 | ✅ | 见「备份」；CSV 项目/标签按名称自动创建；ICS 仅未完成任务 |
| 农历 / 节气 | ✅ | 1900–2100 全量 lunarInfo/lTermInfo 离线表；月历显示农历日/初一称月/节气 |
| 节假日 | ✅ | 内置 2025–2026（NateScarlet/holiday-cn 快照）+ 设置页按年联网更新缓存；月历「休/班」标记 |
| 左滑 / 右滑 | ✅ | 右滑完成/恢复、左滑删除（确认 + 可撤销），两向统一 56dp 阈值；回弹走 folmeSpring |
| 拖拽排序 | ✅ | 手动排序档行尾手柄长按拖拽，落库 `reorderTasks`；支持撤销 |
| 版本最新线（第五十七轮复核） | ✅ | CMP 1.13.0 + Miuix **0.9.5-rc08**（ui/blur/glass/nav/preference/material/icons-symbol）+ Kotlin 2.5.0 + AGP 9.5.3 + Gradle **9.9.4** + Ktor **3.6.3** + kotlinx-datetime **0.9.1** + AndroidX activity 1.13.1 / fragment **1.9.2** / biometric 1.4.0（2027-01-02 线上核验当前最新线，`deps-check.mjs` 常态化巡检） |
| 主题与 OS4 视觉（第三十二轮） | ✅ | Miuix `ThemeController`（默认 #3482FF 原生亮/暗 + 18 档种子色 Monet 派生）、OS4 `GlassTopAppBar` 渐进模糊顶栏、OS4 `GlassNavigationBar` 胶囊底栏、Miuix `Card`/偏好行设置页、外观页亮暗预览卡 + 主题色下拉 + 自定义取色、模块根页 `HorizontalPager` 左右滑动切页 |
| 模块结构 | ✅ | AGP 9 官方拆分：`composeApp`(KMP 库) + `androidApp` + `desktopApp` |
| MSI 安装包 | ✅ | `Orbit CMP-0.1.5.msi` **71,220,881 B**（jpackage + WiX 3.11；中文控制台需 `chcp 65001`） |
| Android 真机验收 | ✅ | Pixel_9_Pro_XL 模拟器：安装/启动/今天/设置/清单/看板/表格截图，无崩溃 |
| 桌面截图 | ✅ | 锁屏下用离屏 Compose 渲染（15 张），不依赖桌面会话 |

| 快速添加工具栏 | ✅ | 8 档快捷操作可配置（工具栏/更多两段）；任意日期与提醒、多图、模板预填、全屏完整表单；NLP 兼容 `!1-!5`/今晚/明晚/上午下午 X点/半小时/每周X |
| 详情字段补齐 | ✅ | 开始日期/预计时长/进度/完成时间/重复星期/完成后顺延；提醒任意时刻；活动流展开全部 |
| 子任务树 | ✅ | parentId DFS 缩进渲染，行内加子级/提顶层/转独立任务（继承 project/priority/due/start/重复/收藏上下文，完成态保留，整棵子树随迁并重算双侧 percent_done）/级联删除；孤儿与成环兜底 |
| 批量操作 | ✅ | 九动作横向滚动工具条（完成/状态/我的一天/收藏/优先级/改期/移项目/加标签/删除）；完成/状态/我的一天/收藏按选中集双向派生；重复任务批量完成同事务推进下一期；改期四档（今天/明天/下周一 18:00/清除截止）；删除二次确认 + 单次快照撤销（`BatchActionsTest`） |
| 列表筛选 | ✅ | 状态（待办/进行中/已完成）+ 优先级 + 全量标签芯片；逾期组整组顺延 |
| 诊断 / 存储清理 | ✅ | 存储规模/计数/附件体积/进程内存只读采样；通知历史/节假日缓存/自动备份（保留 3 份）清理 |
| 更新日志 / 开源页 | ✅ | 版本列表→明细、组件列表→详情、完整许可全文；版本取构建期 BuildInfo；更新日志与 core `data.rs` 全量同源（5 版本 63 条、分类徽标）；开源组件 28 条覆盖 Gradle 直接依赖与主要运行时传递依赖；Apache-2.0 / MIT / Lucide ISC 全文；组件页名称/说明搜索（`AboutContentTest`） |
| Android 快捷方式 / 分享 / 摘要 | ✅ | 启动器三档、ACTION_SEND 文本/图片、每日摘要六档闹钟 + 开机恢复 |
| 性能治理 | ✅ | 后台单飞合并落盘、派生索引缓存、单遍计数、搜索防抖、附件上限与缩略降采样、冲突留档剥离附件 |
| 发版硬化 | ✅ | release 先跑测试；签名四件硬门禁 + apksigner；APK/AAB/MSI + SHA256SUMS 同 `vX.Y.Z` Release |
| 同步口令会话（第五轮） | ✅ | 口令只存 PBKDF2 校验器 + 进程内会话；设置/解锁/锁定/改密/旧明文迁移；同步与备份未解锁即拒绝（`SyncCryptoTest`） |
| 同步历史（第五轮） | ✅ | 最近 20 条（同步/上传/拉取 · 结果 · 字节 · 冲突数），本地留档不进云同步，可清空（`SyncCryptoTest`） |
| 加密全量备份（第五轮；第三十轮 OFS2 互通） | ✅ | 新导出统一写 Flutter/Rust core 同容器 **OFS2 v2**（PBKDF2 600k 随机盐 + 分帧 AES-256-GCM + 帧序号 AAD）；11 张 core 表双向映射 + `end` 帧后 CMP 扩展帧无损保留附件/回收站/设置（core 忽略尾帧）；旧 CMP JSON 信封读兼容；云端 WebDAV/S3 列表同时列出两端 `.orfullsync` 并按 `backupYYYY-MM-DD-device.orfullsync` 命名；双向夹具 `fixtures/cross-shell/{core_v2_backup,cmp_core_v2_backup}.orfullsync.b64` + Rust `cmp_backup_interop` 集成测试 |
| 项目默认视图档（第五轮） | ✅ | 项目编辑页选列表/看板/表格；打开清单按项目档渲染，改视图即落库，清除回落全局（`ProjectViewModeTest`） |
| 桌面小组件（第五轮） | ✅ | RemoteViews 今日截止+逾期 5 行、行点进详情、勾选广播入队回前台落库、空态；设置页手动刷新（`WidgetSnapshotTest`） |
| 快捷设置磁贴（第五轮） | ✅ | 副标题今日待办数；点击进「今天」；Android 13+ 一键请求添加 |
| 应用内更新（第六轮） | ✅ | 检查 `latest-cmp.json` / 版本比较 / 下载 APK / FileProvider 安装；解析清单 `apk` 资产名与 `sha256`，下载流内 SHA-256 不匹配即失败；模拟器验证「检查更新 → 已是最新版本（0.1.4）」；下载安装链路待发布更高版本后真机复验 |
| 系统备份关闭（第六轮） | ✅ | `allowBackup=false` + `fullBackupContent=false` + `dataExtractionRules` 全量排除；parity-check 断言；APK manifest 复核 |
| S3 备份历史（第六轮） | ✅ | `ListObjectsV2` 签名/解析/分页游标；云端恢复可选具体 key；假服务用例 `s3ListObjectsReturnsBackupHistoryAndDownloadsSelectedKey` |
| 性能门禁（第六轮；第二十七轮加固） | ✅ | `perf-metrics/cmp-mobile.mjs`：冷启动 p50/p95 + PSS + jank；`--gate --record` 先校验 thresholds 再写 `measured`，超阈值 exit 1 不落盘；无效 jank（无帧/软件 GPU）记 `null` SKIP；CI 移除 `continue-on-error`（exit 1 必拦、exit 2 显式 SKIP） |
| UI token/a11y（第六轮） | ✅ | `style-check.mjs`（0 裸 hex / 10 白 / 2 黑 / 0 裸 Duration）；`OrbitA11yTest` 48dp；快速添加焦点回归 |
| 跨端契约（第六轮） | ✅ | `fixtures/cross-shell/` + `TaskBridgeMapperTest`；`docs/adr/0014` 明确 Rust 桥边界 |
| 桌面真实会话（第六轮） | ✅ | 真实 Windows 会话截图（今天页）；既有 10 个桌面 UI 测试 |
| 规划今天（第八轮） | ✅ | core `day_planner_api` 同口径纯函数（四类桶排序/午休挖段/粒度对齐/今日截止硬线/容量超载）；今天与列表 ⋮ 双入口；勾选应用写 `startDate + startTime + myDayDate`、**不改 dueDate**，撤销回写 prev；`DayPlannerTest` 纯函数 12 例 + 仓库 4 例 + `PlanDaySheetTest` UI 链路 1 例 |
| 排程作息（第八轮） | ✅ | 工作开始/结束、午休开始/结束、排程粒度、无时长兜底、逾期是否纳入七项；`sanitized()` 镜像 core 钳制（越界回落默认、无效午休清零）；只存本机偏好，不参与云同步合并 |
| 开始时刻（第八轮） | ✅ | `Task.startTime`（当日分钟数）；详情显示「M月d日 HH:mm」；Flutter DTO `start_date` 毫秒 → epochDay + 分钟（零点映射 null），跨端夹具不变 |
| 导入预设（第八轮补充） | ✅ | Orbit/Todoist/TickTick/ICS 四档映射（对齐 core `csv_import_api` + `ics_import_api`）；CSV 引号/BOM/CRLF 与 ICS 续行/TEXT 转义解析；预览统计 + 跳过行原因；执行按标题自动建项目/标签；ICS 导出优先级 5→1、DTSTART/CATEGORIES 修正后可往返；`CsvImportTest` 8 例 + `CsvImportSheetTest` 1 例（预览→确认落库） |

## 一之二、第九轮关闭项（2026-12-14）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 数据安全 | ✅ | 损坏主文件先回退 `.bak`、再隔离 `.corrupt-*`，启动期不写盘；桌面/Android 临时文件 + fsync + ATOMIC_MOVE；`DataSafetyTest` |
| 后台合批落盘 | ✅ | 按「最新代次」去重（50 次连写从 35 次降到合批），`AsyncPersistTest` 连跑 3 次通过 |
| 导入任务 | ✅ | 解析/映射/分批落库在 Default 线程，进度条 + 取消（解析 8K 字符、导入批次边界），字节预检 20MB；`ImportJob.kt` + `CsvImportTest` |
| 任意时分 | ✅ | Miuix NumberPicker 时/分双滚轮，非整档时间自动展开；`OrbitMonthGrid.kt` |
| 提醒编辑 / 持续提醒 | ✅ | 点时间改期、持续/单次开关与 1/5/10/15/30/60 分钟间隔、关闭保留间隔、删除确认、默认间隔设置；`ReminderTest` |
| 重复规则 | ✅ | 日/周/月/年 + 间隔 + 周几掩码 + 每月第 N/最后个星期 + 结束日期/次数 + 按完成日；`RepeatEngineTest` 13 例 |
| 任务关联 | ✅ | 独立边表（单向可见）、搜索添加、移除确认、行内徽标、同步 LWW 合并、Json 往返；`RelationTest` 5 例 |
| 计划内分组 | ✅ | 先前/今天/明天/稍后 + 分组折叠；已完成按本地完成日倒序分组；`TaskGroupingTest` 5 例 |
| 统计补项 | ✅ | 历史最长连续、今日完成状态、可用年份芯片、已完成/未完成双段分布；`StatsBreakdownTest` 4 例 |
| 描述 Markdown | ✅ | 标题/粗体/斜体/行内代码/链接/无序列表/段距；解析纯函数 + `MarkdownTest` 4 例 |
| 云端备份列表 | ✅ | WebDAV/S3 历史条目列表（名称/大小）逐条预览后恢复 |
| 自定义取色 | ✅ | 外观/项目色色板「+」展开 Miuix ColorPicker（HSV + 预览） |
| 列表显示偏好 | ✅ | 显示详细/所属清单/标签三项开关；紧凑行只留标题+截止时间 |
| 四象限展开 | ✅ | 象限内独立滚动（上限 280dp），移除「+N」折叠 |
| 分诊增强 | ✅ | 今天/明天快捷、页头撤销快照栈、清空摘要（已分诊/跳过/删除） |
| Android Manifest | ✅ | 补 MY_PACKAGE_REPLACED/QUICKBOOT 恢复、VIBRATE/WAKE_LOCK、安装器 queries、singleTop/taskAffinity/adjustResize |
| 静态审计 | ✅ | style-check 扩到全 commonMain：0 裸 hex/Duration/println/TODO/Material 组件 |
| 发版链 | ✅ | iOS job（模拟器+真机）、macOS DMG/Linux DEB 矩阵、产物版本化命名、`SHA256SUMS.cmp-*`、更新日志同源门禁 |
| 明文导出选项 | ✅ | JSON/CSV 支持包含或排除回收站条目，导出前弹明文风险确认；`ExportOptionsTest` |
| 回收站永久保留 | ✅ | 保留档 0=永久（TTL 不清理）、设置页「立即清理过期任务」、文案随档位切换；`TrashRetentionTest` 2 例 |
| 完整表单字段 | ✅ | 状态（待办/进行中/已完成）与自定义时长（1–480 分钟滚轮）随创建落库；`FullFormTest` 2 例 |
| 项目树交互 | ✅ | 并行会话 `9c2ff14`：折叠、横向改层级、父级候选排除自身与后代（`ProjectTreeTest`） |
| 年视图 | ✅ | 并行会话 `34648fe`：1901–2100 横向翻年、干支/生肖、春节与农历初一标记 |
| 时间轴完整性 | ✅ | 并行会话 `8e7791b`：startDate 优先 / 无时长 30 分钟 / 重叠车道 / 项目色（未纳入本轮 187 例终验） |
| 模板编辑 | ✅ | 并行会话 `2b256d4`：编辑入口 + notes/子任务字段 + 套用预填 |
| 日历月交互 | ✅ | `850db40`：左右滑翻月、长按新建、4+N 圆点、点圆点改期（保留原时刻/无时刻 18:00） |
| 图片管理 | ✅ | `f339955`：相册/拍照二选一（Android FileProvider）、待挂图移除/清空、附件删除确认 |
| 同步设置 | ✅ | `fee9423`：自动同步/间隔/变更即同步/超时/跳过 TLS/断开；`localWriteSeq` 去 pull→push 回环；`SyncSettingsTest` 2 例 |
| 自动备份双目标 | ✅ | `9cd67d6`：本机/云端开关、云端 `.orfullsync` 异步上传、未解锁提示；`BackupSchedulerTest` +2 例 |
| 节假日管理 | ✅ | `b60d6f6`：每月自动更新开关、缓存年份列表、2013–明年按年补更、今年/次年一键更新 |
| 回收站滑动手势 | ✅ | `8d48163`：行内右滑恢复/左滑彻底删除（二次确认+撤销），与待办列表同手势语言 |

> 第十轮终验：`:composeApp:desktopTest` **194/194 ×2**；`:androidApp:assembleDebug` **17,826,907 B**；
> `:androidApp:assembleRelease` **3,504,495 B**；`PARITY_OK` / `VERSION_SYNC_OK 0.1.4 (10)` / `style-check 通过`。

## 一之三、第十一轮关闭项（2026-12-15）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 应用内更新装错包（P0） | ✅ | 改读自有 `latest-cmp.json`、APK 直链 `Orbit-CMP_<ver>.apk`（原拼 Flutter 的 `Orbit_<ver>.apk`，applicationId 不同）；发版作业生成清单并随 Release 上传 |
| 发版链竞态与门禁（P1） | ✅ | publish 等主链创建 Release 后用 `gh release upload` 挂载（不再抢跑公开半套）；非 tag 禁正式发布；versionCode 单调硬门禁；keystore 别名/口令与可选证书指纹复核；iOS framework 只编译验证不上传；桌面壳改名 Orbit CMP 避免覆盖 Tauri |
| Android 持续提醒只响一次（P0） | ✅ | 接收器后台续排下一次 + 冷启动注入 context；开机/启动重排口径一致（`ReminderPlatform.android.kt`） |
| 提醒生命周期（P1） | ✅ | 勾选/删除/改期后 400ms 合并 `cancelAll + 全量重排`；重复任务下一实例继承提醒并按到期差平移；声明 `SCHEDULE_EXACT_ALARM` 优先 `setAlarmClock` 回落 `setAndAllowWhileIdle` |
| 明文备份泄露同步凭据（P1） | ✅ | `exportJson` 剥离 `syncConfig`/`masterAuth`/`syncCrypto`/`syncHistory`，业务与通知轨迹保留；用例断言密码/服务地址不出现 |
| 同步覆盖入口（P1） | ✅ | 「仅上传」改「覆盖云端」+ 破坏性二次确认（pushOnly 本就存在） |
| 侧栏入口（P1） | ✅ | 补「未分组」清单与云同步状态入口（失败态红图标） |
| 同步实体合并（P1） | ✅ | 标签/模板/筛选器补 uuid+updatedAt 并按实体 LWW 合并（不再整表替换）；项目/标签/模板/筛选器加 `deletedAt` 软删墓碑随同步合并、同刻删除胜出、90 天过期回收（`TombstoneTest` 4 例） |
| 看板/表格多选（P1） | ✅ | 两视图透传选择/长按，点击切换勾选、长按进入多选；看板选中描边 |
| 平板/横屏适配（P1） | ✅ | ≥840dp 常驻 Miuix NavigationRail（88/280、今日计数、无障碍描述），手机保留悬浮底栏；1200×800 离屏用例与 `18-wide-rail` 截图 |
| 月历几何（P0） | ✅ | 日格 74dp / 日号 19.5 / 副标 12 / 圆点 4dp+16 行 / 今天 10dp 圆角块；周末识别蓝、休班徽标与底色 |
| 日历页骨架（P0） | ✅ | 去卡片化（横 12 + 520 封顶）；页头月份大字 20/w800 + 左右翻页 + 相对日，动作槽收敛，点标题进年视图 |
| 底部导航（P0） | ✅ | Miuix FloatingNavigationBar 纯图标（27 圆角/左右 12/阴影 6dp），角标破坏红 9sp 99+；底部留白 96→32 |
| 列表行几何（P0） | ✅ | 标题 16/w500、勾选框 22、优先级环 26；滑动改 26% 相对宽度、动作层常驻、拖动去协程风暴与每帧重组、补触感 |
| 统计版式（P0） | ✅ | 3+2 卡、值 24sp、连续图标 22dp、分布条 6dp |
| 农历节日副标（P1） | ✅ | 公历/农历节日与除夕（优先级对齐 `ChineseAlmanac.daySubLabel`） |
| 派生缓存与虚拟化（P1） | ✅ | tasks/projects/labels 分域修订号替代整份 data 深比较；四象限改 LazyColumn |
| 通知推迟三档（P2） | ✅ | 通知动作「完成 + 推迟10/30/60分钟」 |
| 模板套用（P2） | ✅ | 改为预填快速添加表单（标题/备注/项目/优先级/标签/子任务/截止偏移），不再直接落库 |
| 逾期顺延（P2） | ✅ | 落 18:00；18 点后顺延到明天 18:00（原只改日期会原地留在逾期桶） |

## 一之四、第十三轮：SaltUI 融合（2026-12-15）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 依赖与版本 | ✅ | `io.github.moriafly:salt-ui:3.1.0`（最新稳定，仅 Miuix/SaltUI 两套 UI 库）；桌面产物为 Java 25 字节码，桌面单测/打包与 CI 统一 JDK 25 |
| 主题桥 | ✅ | `OrbitSaltTheme`：Orbit 色板/间距/圆角/字阶 → `SaltColors`/`SaltDimens`/`SaltShapes`/`SaltTextStyles`；只包 SaltUI 子树，不覆盖 Miuix 全局字色字号 |
| 组件融合 | ✅ | `OrbitSwitch` 走 SaltUI `Switcher`（未选中圆环 → 选中竖条形变，folme 回弹）；设置/同步/备份 9 处布尔开关零业务改动替换 |
| 组件取舍 | ✅ | 弹层保留 Miuix `OverlayBottomSheet`（Flutter 版式 + 已验收的遮罩/拖拽/返回键；SaltUI Sheet 需重做单槽 Overlay 退场，收益不足）；卡片/Toast 保留自绘（Flutter 1px 描边与顶部轻提示位置是硬规格，库内组件无等价物）；后续新增组件按「撑得起 SaltUI 外观才引入」逐件评估 |
| 发版硬化 | ✅ | `androidApp` 关闭 `dependenciesInfo` 上报（SaltUI 使用 ART 内部 API，Google Play 上架要求）；parity-check 新增 SaltUI 依赖/主题桥/上报开关三条门禁 |
| 验证 | ✅ | `desktopTest 210/210`（JDK 25）；`assembleDebug` 成功；`05a-backup-auto`/`05b-sync-s3` 截图复核开关形态 |

## 一之五、第十四轮：SaltUI 原生玻璃与壳层 1:1 几何（2026-12-15）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 底栏玻璃 + 几何 | ✅ | 自绘 `OrbitBottomNav`：高度 54 / 左右 12 / 上 8 / 下 12+手势区 / 宽屏 520 居中的 Flutter 同值几何；卡面走 SaltUI 原生玻璃（`Modifier.glass` + Haze 采样），纯图标 24dp、选中主题色、角标 9sp 99+ |
| 玻璃 FAB | ✅ | `OrbitFab` 接 `glassSource`：圆形玻璃 + 描边 + 投影 + 主题色加号；无采样源时回落实心强调色；点击/长按/语义保留 |
| 内容铺底 + 净空 | ✅ | 手机端带壳页内容铺到屏底（对齐 Flutter `extendBody`）；14 个页面滚动尾部与多选操作条补 `orbitBottomNavClearance`，末行不再被底栏遮挡；无壳页仍避让系统底栏 |
| 清单根页 OS4 页头 | ✅ | `OrbitPageHeader` 新增 `os4`/`leading`：标题 20sp + 日期副标 12sp 居中；清单页头左云同步、右设置（搜索回到列表功能行），两侧 44dp 裸图标槽（对齐 Flutter `sidebar_screen.dart`） |
| 今天页头 | ✅ | 标题「今天」+ 下箭头 + 未完成计数 + 日期副标，标题与 ⋮ 同开视图菜单（对齐 Flutter 今天页） |
| 采样/几何回归 | ✅ | `OrbitGlassTest`（3 例）：玻璃栏区域像素标准差 > 8（采样退化实色必红）、底栏/FAB 几何、OS4 页头居中；`OrbitUiSmokeTest` 仍全绿 |
| 模拟器实测 | ✅ | Pixel_9_Pro_XL（Android 15/API 35）：今天页、统计滚动页截图；底栏 54+12+手势区、FAB 位于栏上方，统计卡片滚入栏后被模糊采样 |
| 构建与门禁 | ✅ | `desktopTest **213/213 ×2**`；Debug **26,398,644 B** / Release **3,946,498 B**；`:desktopApp:createDistributable` 成功（app 目录 139MB）；parity（新增 14 条 Glass/OS4 断言）/ style（0 裸 hex / 7 白 / 1 黑）/ version / release-log / version-monotonic 全 0 |

## 一之六、第十五轮：Flutter 现网 UI 1:1 对齐（一）（2026-12-16）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 参考包同机实拍 | ✅ | 同一模拟器构建并运行 Flutter x86_64 release（38.1MB），截取今天/侧栏/四象限/快速添加等参考图（`docs/screenshots/flutter-round15-*.png`，本机留存）；按源码逐值整改 |
| 勾选框 | ✅ | `OrbitCheckbox` 改为自绘方角（对齐 Flutter 2026-11-09 版）：22dp 视觉、4dp 圆角、2dp 描边、优先级着描边色、完成弱化灰底白勾、48dp 热区、120ms 底色/勾形缩放；详情标题 28dp |
| 按钮 | ✅ | 主/次/文字按钮统一 Miuix `Button`：48 最小高 / 14 圆角 / 水平 16 垂直 12 内边距 / 17sp；次级去描边（对齐 Flutter `OrbitButton` + `MiuixButton`） |
| 页头几何/质感 | ✅ | 非 OS4 页头左右 16、返回钮 48、标题起点 16/64；叠加主题色 8%/10% 渐变层（静止态对齐 Flutter 层 B）；OS4 页头保持居中 |
| 底栏选中胶囊 | ✅ | 自绘底栏内容左右 8、槽宽 (W-16)/N、选中胶囊向两侧探 5 / 上下 3、亮 6% 黑 / 暗 12% 白、220ms 快速缓动、按压 0.6 透明；`OrbitGlassTest` 几何断言同步更新 |
| 卡片原语 + 任务行 | ✅ | 新增 `OrbitCardEdge` / `OrbitCardSegment`（FIRST/MIDDLE/LAST/SINGLE 填充 + 1dp 描边 + 段间 divider，四角弧线对齐 Flutter painter）；`TaskRow` 重写：左列标题 16/500 单行 + Wrap（标签色点 ≤3、项目色名、重复/提醒/时长/进度/关联图标），右列截止短标签（今天/明天/昨天/M月d日 + HH:mm，蓝/红/灰）+ 我的一天/收藏 32dp 开关；行高 ≥48、16×8 内边距 |
| 列表接入 | ✅ | 今天页：逾期头行（警示图标 + 逾期计数 + 顺延）→ 逾期行 →「今天」分隔行 → 今天行拼一张卡（12 外边距）；已完成卡独立；任务列表按组切段；多选态仍卡片化并保留底部操作条净空 |
| 侧栏 | ✅ | 快捷视图 9 行拼卡：彩色线性图标 22（无淡色底块）+ 16/500 标题 + 灰底计数徽标 + 22 右箭头，语义色/图标对齐 Flutter `QuickViewMeta`；功能卡 6 行同款（保留 CMP 的未分组/收件箱分诊入口）；OS4 页头左云图标、右深色设置图标；快捷视图文案「近7天」 |
| 图标集 | ✅ | 新增 link / triangle-alert / cloud / calendar-range / calendar-x 五枚 lucide 图标（`fetch-icons.mjs` + `gen-icons.mjs` 可复现，共 50 枚） |
| 回归与产物 | ✅ | `OrbitTaskRowTest` 2 例 + `OrbitGlassTest` 4 例 + `OrbitUiSmokeTest` 全绿；`desktopTest 216/216 ×2`；Debug/Release/desktop 产物可构建；五门禁 0；parity-check 新增 11 条第十五轮断言 |
| 同机 A/B（模拟器） | 🟡 | 同一 Pixel_9_Pro_XL（软件 GPU）实测 CMP Release vs Flutter x86_64 release：PSS **31.5–40.8MB vs 90.1–97.3MB**、APK **3.95MB vs 38.1MB**（明显占优）；冷启动 CMP 成功轮次 2.05–3.17s，但 **6 次中 2 次 `am start -W` 超时（约 10.4s）**，Flutter 2.31–4.59s 全部成功（CMP 启动稳定性待查，见下轮） |

## 一之七、第十六轮：启动性能 P0 + 侧栏项目卡/未分组 + 四象限 1:1（2026-12-16）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 冷启动超时/ANR（P0） | ✅ | 根因实测：SaltUI `GlassEffect.Regular`（Haze 折射玻璃 HazeGlass）软件 GPU 首帧 >15s、RenderThread 100% kernel 致输入焦点超时 ANR；改 `GlassEffect.Blur`（Haze 模糊档，保留采样/边缘高光）后同机冷启动 **1.42–3.09s 全部成功**（异步门控后 6 次 1.42–2.46s；最终构建 6 次 COLD 1.69–3.09s 中位 2.57s；原 4.33–9.41s + 1 次 timeout 10.66s）；Flutter 参考包 2.31–4.59s；PSS 31.3–39.2MB（最终 34.8MB） |
| 启动门控异步化 | ✅ | `OrbitApp` 读取/解密/反序列化/种子构建移到 `Dispatchers.Default`（`BootState`），Loading 期只绘底色；`UnlockGateTest` 改 `waitUntil` 适配；大库不阻塞首帧 |
| 侧栏功能卡/未分组 | ✅ | 功能卡收敛为 4 行（搜索/筛选器/回顾/回收站）；分诊入口迁至任务列表 ⋮ 菜单「分诊未分组」；未分组为项目段后独立单段卡（inbox 图标 + 16/500 + 计数徽标 + 右箭头） |
| 侧栏项目卡 | ✅ | 「项目」段标题 + 分段卡：项目行 = 深度×14 缩进 + 折叠箭头（22/30×48 热区，叶子等宽占位）+ 彩色 folder 22 + 标题 16/500 + 待回顾琥珀点 8 + 计数徽标 + 拖拽把手 30×48；新建项目为卡末段（+ 图标 + 15sp 次要）；已归档段 = folder 彩色 + 15sp 次要 + 恢复文字钮；行 16/12 内边距、横向拖动改层级保留、长按操作菜单 |
| 项目垂直重排 | ✅ | 把手拖拽跟手位移并在松手后按行高折算步数，`OrbitRepository.reorderProjects` 回写可见序 `sortOrder`；`SidebarParityTest` 2 例（结构 + 重排落库） |
| 四象限 1:1 | ✅ | 2×2 常驻四格等分剩余视口（不整页滚动、格内 LazyColumn 自滚、每象限上限 60 + 溢出提示）；卡头 16dp 圆底白罗马数字 + 行动短语 13/600 着色 + 计数 12/600（空态灰）+ 1px 分隔线；空象限居中「没有任务」12 次要；行 = compact 勾选（视觉 22/宽 44 热区）+ 标题 13/500 单行 + 次行（截止短标 11 蓝/红 + 铃铛 11 + 进度 11）+ 星标 32 热区；点进详情/长按菜单/勾选完成/星标收藏；`MatrixParityTest` 2 例（空矩阵 2×2 无整页滚动、勾选/星标） |
| 发版收口 | ✅ | `RELEASE.md` 补灰度放量门槛表、回滚触发标准与三端动作（Play Halt/Release 下架/`latest-cmp.json` 只升不降/数据备份/热修复流程）、发布检查单对齐；CI `mobile-cmp.yml` 增 `version-monotonic` 门禁（fetch-depth 0）与 Java 25 文案 |

## 一之八、第十七轮：看板五档分组与表格六列 1:1（2026-12-16）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 看板五档分组 | ✅ | 新增 `BoardGroupBy`=PROJECT/STATUS/PRIORITY/LABEL/DUE（顺序与文案对齐 Flutter）；状态三列常驻、优先级 P5–P0 六列常驻、截止五桶（逾期/今天/本周/以后/无截止日期，颜色取优先级板）、标签有任务各列按标题排序 + 未贴标签（任务按最小有效 label id 单归属）、项目有任务才成列 + 未分组 |
| 看板版式 | ✅ | 列宽 264 / 列间距 12 / 页边 12；列头色点 8 + 标题 13/600 + 总数 12；卡片圆角 14、1px 描边（选中强调色）、内边距 12、compact 勾选 + 标题 14/1.3 两行 + 星标仅已收藏、脚注（日历 12 + 截止短标 / 铃铛 12 + HH:mm / 进度% / 标签色点≤4）/ 非项目分组项目名 11；空列「暂无任务」12sp 70%；每列 60 条窗口 + 「还有 N 条（进入列表查看全部）」；多选态勾选位换选集图标 |
| 表格六列 | ✅ | 表头 32 / 行高 56 / 水平 12 / 底部 divider / 选中 10% 强调底；列 = 勾选(48) + 标题 flex4（星标/我的一天 32dp 行内开关 + 标题 13 + 进度%）+ 项目 flex2 + 标签 36（色点≤2 或 —）+ 截止 76（短标 + 铃铛 11）+ 时长 44（m/h 或 —）；表头「标题」内前 64dp 占位与行内双开关同宽，五列与数据行逐像素对齐 |
| 视图/分组持久化 | ✅ | `AppSettings.taskViewMode`（LIST/BOARD/TABLE）与 `kanbanGroupBy`（默认 STATUS）落库，列表页切换即 `updateSettings`；未知值回落默认 |
| 长按操作菜单 | ✅ | 列表/看板/表格长按任务统一弹 `showTaskActions` 操作菜单（对齐 Flutter）；批量选择仍由 ⋮ 菜单「批量选择」进入，多选态行/卡点击切换选中 |
| 回归用例 | ✅ | 新增 `ViewModesParityTest` 1 例（看板状态三列常驻、按截止日期五桶列头、表格五列头、视图/分组落库、表格星标行内开关 +1）；模拟器截图 `android-r17-board.png`/`android-r17-board-due.png`/`android-r17-table.png` 目检 |

## 一之九、第十八/十九轮：列表矩阵、搜索/空态/快速添加、设置主页与 ktlint（2026-12-16）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 列表「矩阵」视图档 | ✅ | `TaskViewMode.MATRIX`；抽出共用 `EisenhowerMatrixBoard`（四象限页与列表筛选上下文共用）；菜单/项目默认视图自动四档；`ViewModesParityTest` 补矩阵断言 |
| 搜索页 1:1 | ✅ | 无副标页头、自动聚焦、清除按钮、300ms 防抖、占位/空态/无结果文案对齐；三路结果行 16 页边 + 22 图标 + 项目色名 + 截止短标 12（逾期红/主题蓝）+ 评论 message 图标；虚拟化列表保留 |
| 空态原语 | ✅ | 56dp 图标（iconText 50%）、12 间距、14sp 居中文案、可选 16 间距 `OrbitTonalButton` 动作；全部页面空态同源 |
| 快速添加面板 | ✅ | 无标题行/无预览胶囊（`OrbitSheet(title=null)` + `contentPadding`）；输入框 + 工具栏（42dp 图标钮、已选展开「图标+值」胶囊）+ 更多固定 42 + 发送 40（语义 `创建任务`）；`QuickAddFlowTest`/冒烟适配 |
| 设置主页 1:1 | ✅ | 新增设置版式原语 `OrbitSettingsTitle/Card/Row/SwitchRow/Divider/Desc/Note/Actions`；按 Flutter 顺序重写：同步（引擎摘要/上次同步/云同步设置/冲突待处理/立即同步）、回收站（保留时间/查看/立即清理）、每日摘要（开关+时刻+口径注）、持续提醒默认间隔、安全（加密态+修改/清除主密码+指纹开关/无硬件注）、组织（标签/模板/编辑操作/外观/功能模块/通知历史/存储清理/诊断）、日历与节假日（自动更新+缓存）、数据安全（备份与恢复）、桌面小组件（刷新/磁贴）、关于（版本）；新增 lock/lock-open 图标 |
| ktlint 静态门禁 | ✅ | `scripts/ktlint-check.mjs` 按需下载 ktlint-cli 1.6.0 到 `.tools/`（gitignore），`scripts/ktlint-baseline.xml` 基线零新增检查全部 Kotlin 源集；`mobile-cmp.yml` 与 `mobile-cmp-release.yml` 接入；本机 `KTLINT_OK` |
| 回归用例 | ✅ | `desktopTest **223/223 ×2**`（新增视图/搜索断言共 2 例）；`SettingsOpsUiTest`/`OrbitGlassTest`/`OrbitUiSmokeTest`/`QuickAddFlowTest` 同步新标签与弹层断言；模拟器截图 `android-r19-settings*.png`/`android-r19-quickadd.png` 目检 |

## 一之十、第二十轮：页头实时玻璃采样与 iOS 平台能力（2026-12-16）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 页头实时玻璃采样 | ✅ | `OrbitPageHeader` 加 `modifier/glass`：有 `LocalOrbitGlassSource` 时走 `OrbitSaltTheme` + SaltUI `Modifier.glass(GlassEffect.Blur)`（底色 72% + 主题渐变）；抽 `OrbitGlassHeaderPage`（滚动内容入独立 GlassSource，页头为源外后置兄弟，避开 Haze 自采样把页头抹掉的坑）；35 处页头全部迁移（Today 用本地源 + TodayStrip overlay，主滚动页 `contentPadding` 顶部 +56/+58 让内容滚过页头下方）；模拟器 `android-r20-header-glass.png` 目检 |
| iOS 文件选择/导出 | ✅ | `IosFileIO.kt`：`UIDocumentPickerViewController(forOpeningContentTypes=UTTypeItem, asCopy=true)` 读 NSData → ByteArray；导出写 Caches 临时文件 + `forExportingURLs`；delegate 强引用防释放 |
| iOS 提醒/摘要 | ✅ | `ReminderPlatform.ios.kt`：`UNUserNotificationCenter` 单次 TimeInterval 触发、持续提醒 ≥60s 重复、按 `orbit-reminder-` 前缀重排/取消；`DigestPlatform.ios.kt`：`UNCalendarNotificationTrigger` 每日重复（`orbit-digest`）；iOSApp.swift 注册前台 delegate |
| iOS 自动备份 | ✅ | `BackupStore.ios.kt`：Application Support/backups，NSData atomically 写，列表按修改时间倒序，读/删 |
| iOS 生物识别 | ✅ | `BiometricVault.ios.kt`：`LAContext` 闸门 + Keychain（`kSecClassGenericPassword`/WhenUnlockedThisDeviceOnly）存主密码；Info.plist 补 NSFaceIDUsageDescription/相册/相机 |
| iOS 小组件 | 🟡 | `WidgetPlatform.ios.kt` 写/读 App Group `group.cn.wait.orbit.cmp` 共享 UserDefaults（快照 + 勾选队列）；新增 `iosApp/OrbitWidget` WidgetKit Swift 源码/Info.plist/entitlements 与主壳 `Orbit.entitlements`；需 macOS Xcode 添加 target 验证 |
| iOS 验证口径 | 🟡 | 6 个 iosMain 实现经 `kotlinc-native -target ios_simulator_arm64 -produce library` 类型检查（5 个核心文件+桩编译通过，WidgetPlatform 的 suite API 单独 snippet 通过）；完整 framework 链接/真机运行仍需 macOS CI |
| ktlint 基线 | ✅ | 因页头批量迁移行号漂移重建 `scripts/ktlint-baseline.xml`，门禁保持基线零新增；`KTLINT_OK` |

## 一之十一、第二十一轮：Rust FFI 探针（orbit-cmp-ffi）（2026-12-16）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| FFI 层选型与命名 | ✅ | 新增 ADR 0017：crate `crates/orbit-cmp-ffi`（lib `orbit_cmp_ffi`、C 符号前缀 `orbit_cmp_ffi_`，命名对齐 `orbit-flutter`；不叫 `orbit-cmp`/`orbit-cmpffi`）；采用 JSON-over-JNI + C ABI 双入口，不使用 FRB（Dart 专属）与 UniFFI（KMP 不统一 + codegen 锁） |
| Rust 探针 crate | ✅ | `crates/orbit-cmp-ffi`：`dispatch(op,payload)` JSON 协议实现 `ping`/`init`（明文库初始化，对齐 Flutter `db_init_plaintext`）/`create_task`/`get_task`/`list_tasks`（全部委托 `orbit_core::api::business_api`）；JNI 导出 `Java_cn_wait_orbit_cmp_core_ffi_OrbitCoreNativeJni_nativeCall`；C ABI `orbit_cmp_ffi_call/free`（iOS staticlib 预留）；3 个 Rust 单测（ping/unknown/init-create-get-list 往返） |
| Kotlin FFI 端口 | ✅ | commonMain `OrbitCoreNative`（expect）+ `OrbitCoreProbe`；androidMain/desktopMain 共用 JNI actual（`ORBIT_CMP_FFI_LIB` 可指绝对路径，默认 `System.loadLibrary("orbit_cmp_ffi")`）；iosMain 探针阶段返回 `[ios_ffi_pending]`；desktopTest `OrbitCoreFfiProbeTest`（无 `ORBIT_CMP_FFI_LIB` 时跳过） |
| 构建矩阵 | ✅ | `scripts/build-ffi.mjs`：Android x86_64 `.so` **24,361,696 B** ELF Android 26（NDK r29，含 3 符号）；桌面 Windows `orbit_cmp_ffi.dll` **11,262,976 B**（首编 22m49s，含 JNI/C 符号）；Rust 单测 3/3；Kotlin `OrbitCoreFfiProbeTest` 挂 `ORBIT_CMP_FFI_LIB` 实跑通过（1.24s） |
| 迁移边界 | 🟡 | Kotlin `OrbitRepository` 仍为主路径（既有测试口径不动）；后续按域扩展 ops 后逐域切换：todo 全量 → 同步/备份 → 加密/迁移；iOS cinterop 需 macOS 验证 |

## 一之十二、第二十二轮：纯 Miuix 技术栈收敛 + 设置数据操作 1:1 + 发版治理（2026-12-17）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 依赖合规（去 SaltUI） | ✅ | 删除 `salt-ui`、`OrbitSaltTheme` 与全部 `com.moriafly.*` 引用；依赖仅 Compose 1.13.0 + Miuix 0.9.4（`miuix-ui` + 官方 `miuix-blur 0.9.4`）；ADR 0018；parity-check / release-readiness 禁用 SaltUI 断言 |
| 玻璃迁 Miuix 原生 | ✅ | `OrbitGlass.kt` 改 `LayerBackdrop` + `Modifier.layerBackdrop` + `Modifier.textureBlur`（20dp 高斯 + 半透明表面混合）；底栏/FAB/35 处页头（Today 本地源）接通；runtime shader 不可用回退实色；`OrbitGlassTest.miuixBlurGlassSamplesContentBehindBar` SD>8 |
| 开关迁 Miuix 原生 | ✅ | `OrbitSwitch` → Miuix `Switch` + `SwitchDefaults.switchColors`（Orbit token 派生）；11 处调用点零改动；删除 `Switcher` |
| Android minSdk 26 保障 | ✅ | `tools:overrideLibrary="top.yukonga.miuix.kmp.blur"`；API<33 由库内 `isRuntimeShaderSupported()` 跳过模糊 + 实色回退；合并清单与 APK badging 复核 minSdk 26；Debug/Release 构建成功 |
| 设置主页明文导出 | ✅ | `SettingsPlaintextExportCard`：JSON/CSV/ICS 三按钮、明文风险二次确认弹层（含「排除已删除条目」开关）、后台生成 + `PlatformFileIO` 导出 |
| 设置主页数据库维护 | ✅ | `SettingsMaintenanceCard` + `OrbitRepository.maintainStorage()`：裁剪通知历史(500)/同步历史(20)/冲突留档(500) + 规范重写快照；不改任务/同步数据；`MaintenanceTest` 3 例 + 卡内结果注记 |
| 设置主页导入迁移 | ✅ | `SettingsImportCard`：Orbit/Todoist/TickTick/ICS 四档 + 文件选择 + 后台解析预览 + 复用 `CsvImportPreviewSheet`（进度/取消） |
| 回归与产物 | ✅ | `desktopTest` **227/227 ×2**（0 fail/0 skip）；Debug APK **18,384,209 B** / Release **3,602,835 B**；desktop app **126MB** / MSI **67,689,162 B**；Android Debug 冷启动 3 次 COLD 2.996–3.783s；离屏截图 `19-settings-data-cards.png` |
| 发版治理 | ✅ | `release-readiness.mjs`（`--self-test` 负向检出 2 项）+ `parity-report.mjs`（7/7 门禁 + PARITY 差距）接入 CI 与 release workflow；报告 `docs/对齐报告-CMP-2026-12-17.md` |

## 一之十三、第二十三轮：设置子页逐屏 1:1（原语收口）+ 弹层层栈 + 调试测试数据页（2026-12-17）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 设置原语补齐 | ✅ | `OrbitSettingsTitle(title, subtitle, trailing)`、`OrbitDropdownPreferenceRow`（行内当前值 + 上下双箭头 + 摘要，点击经 Miuix `OverlayBottomSheet` 选择）、`OrbitColorSwatches`（36dp 色点/48 热区/2px 选中描边+白勾）、`colorToHex`、`OrbitTextButton` 支持 enabled/color、`OrbitTonalButton` 支持 danger、`OrbitConfirmSheet` 支持 `holdSeconds` 倒计时（「确认（3s）」禁用态） |
| 外观页 1:1 | ✅ | 四行下拉偏好（主题模式/字号/字重/强调色）+ 摘要/当前值/上下箭头；字号小/标准/大、字重常规/适中/加粗；10 色标签板 + 当前色补项 + 「自定义…」取色弹层（HEX 输入 + Miuix ColorPicker 双向同步）、切换 toast 与底部说明；移除「恢复默认外观」 |
| 标签管理 1:1 | ✅ | 分组卡（标题+数量+说明）+ 行内色点改色（48 热区，标签颜色抽屉）/编辑/删除（行内图标钮）+ 底部「新建标签」；10 色板、确认文案与 toast 对齐；`标签颜色` 抽屉 |
| 模板管理 1:1 | ✅ | 分组卡 + 卡片点击编辑 + 底部「新建模板」；优先级/截止偏移改下拉偏好（含「不预填」，`TaskTemplate.priority` 可空，套用不写脏值）；校验仅要求名称；删除确认/提示文案对齐；`TaskTemplate.uuid/dev-seed` 兼容 |
| 通知历史 1:1 | ✅ | 页头无副标/动作；「提醒设置 / 历史记录」两组；类型改下拉偏好；「清空」置组标题尾随（空态禁用）；「加载更多」文字钮；空态 `暂无通知历史`；时间 `MM-dd HH:mm`（`formatMonthDayTime`） |
| 节假日数据缓存独立页 | ✅ | 新 `Screen.HolidayCache` 页：缓存概览（总条数/放假/补班/覆盖年份/上次成功更新）+ 每月自动更新开关 + 立即更新 + 按年份范围获取（可取消进度弹层）+ 按年分组每日 休/班 徽标行 + 单年「更新该年」；**修复旧弹层「更新今年与明年」只更一年**（`holidayUpdateScopeYears`：今年 / 12 月追加明年） |
| 诊断 / 存储清理 1:1 | ✅ | 诊断页：设置分组卡 + 采样场景下拉偏好 + 页头刷新文字按钮 + 平台/进程内存/峰值/版本/加密与存储读数；存储清理：设置行（通知历史/节假日缓存/自动备份清空）+ 二次确认 + 目录注记（保留 CMP 缓存语义，附件内嵌 JSON 无孤儿对象） |
| 同步冲突 1:1 | ✅ | 分组说明/标题「冲突记录」+「待处理 N 条」/筛选芯片 + 标题尾随清空；行含警告图标/表标签/裁决说明；差异默认收起（查看差异（N）/收起）、载荷损坏态禁用展开与恢复；恢复/清空确认与 toast 文案对齐 Flutter |
| 云同步配置版式 | ✅ | 标题「云同步配置」；「云同步连接」（卡片说明 + 引擎下拉偏好 WebDAV / S3 / OSS + 字段）/「同步调度」（定时同步/同步间隔/修改后立即同步/跳过 TLS 验证开关行 + 超时 + 断开）/「同步密码（端到端加密）」设置分组；保留 CMP 引擎语义（S3/OSS 单文件同步、无 Rust 密钥包与云账本） |
| 关于 / 更新日志 / 开源族 1:1 | ✅ | 关于：品牌区（循迹/版本+build/内联检查更新）+ 更新日志/开源组件/开源许可三组 + 端到端脚注；更新检查补发布日/完整说明/桌面回退发布页/下载完成二次确认；更新日志列表分段行（摘要/日期/N 项更新）+ 详情标题卡/信息/摘要/变更分类徽标（新增/修复/优化/其他）；开源组件筛选与排序下拉 + 分段行 + 详情基础信息/说明/链接；许可列表/详情分段与「许可详情」版式 |
| 弹层层栈（P0 修复） | ✅ | `OrbitOverlayState` 单槽改层栈（`show` 压层 / `dismiss` 弹栈顶层 / `clear` / `layerEntries`）；快速添加面板上弹日期/提醒/优先级/标签/项目/模板/图片选择器不再销毁草稿，收层后焦点回输入框；确认弹层与选择器改为先收本层再回调；任务/批量菜单/规划今天/周回顾/筛选器编辑先收菜单再开选择器 |
| 完整表单状态字段（P0 修复） | ✅ | `TaskDraft` 补传 `status`（此前完整表单选中的状态被静默丢弃） |
| 日历周/时间轴翻页（P0 修复） | ✅ | 周档 `shift(-7)` 曾被再乘 7 跳 49 天、时间轴档误走 `shiftMonth`；箭头改 `shift(±1)`/`shiftMonth(±1)` |
| 调试测试数据页 | ✅ | `TestDataScreen` + `Screen.TestData`（仅 `isDebugBuild()` 显示设置入口与页面）：三档 300/1200/5,000、两步确认 + 3 秒冷静期、生成/清除结果统计；`OrbitRepository.devSeedDemoData/devSeedClear`（`dev-seed-` 前缀/`【示例】`标题、幂等清旧、手工数据不受影响）；`isDebugBuild` expect/actual 四端 |
| 回归用例 | ✅ | 新增 `DevSeedAndHolidayTest` 3 例（幂等生成/清理保留手工行、节假日更新范围、模板不预填）、`SettingsSubpagesParityTest` 6 例（外观四下拉/标签与模板/通知历史与节假日/诊断与存储/关于日志开源/测试数据两步确认）；`SettingsOpsUiTest`/`OrbitUiSmokeTest`/`OrbitGlassTest` 同步新文案 |
| 终验与门禁 | ✅ | `desktopTest **236/236 ×2**`（0 fail/0 skip）；Debug APK **17,752,182 B** / Release **3,635,603 B**；`:desktopApp:createDistributable` 成功；七门禁 + `parity-report` 全 0；ktlint 基线随新源集重建后 `KTLINT_OK` |

## 一之十四、第二十四轮：功能长尾对齐收口（2026-12-17）

> 第二十四轮 S1–S12 已按节点提交（`ac87151`、`7d68af1`、`bc44928`、`bf79ef0`、`57802a7`、`ad6b97f`、`26d761d`、`f5baef2`、`3e5ada5`、`49a1318`、`68c5cd7` 等）；S13 终验与 S14 文档回写随第二十五轮收口。

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 计数 / 过滤 / 重复任务 | ✅ | 快捷视图计数与列表共用 `TaskQuery` 口径（全部/未完成=未完成、计划内=有截止未完成、近 7 天含逾期）；重复任务无截止不派生、逾期多周期快进、派生实例 `startDate` 平移；`RepeatEngineTest` / `RepeatRepositoryTest` 补边界 |
| 保存筛选器 | ✅ | `TaskFilterConditions` 增 `priorityMin` / `dueOverdue` / `hasOpenSubtask`；`dueWithinDays` 改 `[today, today+days)`；编辑器三态/下限控件；「保存为筛选器」带入列表条件；`SavedFilterConditionsTest` 5 例 |
| 快速添加 NLP 与默认值 | ✅ | `QuickParse` 全量移植 Flutter v2（时段/半点/点钟/全角冒号/已过顺延/组合时长/每月 N 号/`#` `@` 精确优先前缀匹配/输出 repeatMode/after）；NLP > 手动 > 视图默认；`QuickParseVectorsTest` 共享 54 向量 |
| 提醒快捷档 | ✅ | `ReminderPresets` 统一详情、快速添加工具栏、完整表单、长按任务菜单（结束时/截止当天 9:00/截止前 1h·30m·15m/无截止今天明天 9:00，同刻去重）；`ReminderPresetsTest` 4 例 |
| 长按菜单 / 今天视图菜单 | ✅ | 长按任务菜单补多选/编辑/评论与日期快捷档；今天视图菜单九档打勾并持久化 `todayQuickView`；完整表单预填回写；`QuickDateOptions` |
| 任务表单 / 详情 / 日历 / 垃圾箱 | ✅ | 持续提醒间隔、内联新建标签、时长 45/90/180 与自定义 1–10080、评论删除确认、拍照附件；项目归档二次确认；日历紧凑时间线与拖拽上限；垃圾箱单条 3 秒、清空两段 3 秒确认与长按菜单 |
| 统计 / 列表 / 分诊 / 空态 / 周回顾 | ✅ | 统计零数据空态 + 星期分布 + 下拉刷新；编辑项目、清除筛选重置、手动排序隐藏方向、矩阵隐藏批量选择；空态动作按钮；分诊与日历共用 `RescheduleDue`；周回顾停滞边界 `<= today-7`；今天页不含裸「我的一天」 |
| 回归用例 | ✅ | `Round24LogicTest` 5 例、`Round24ParityTest` 3 例，以及筛选器/提醒/快速解析/重复/表单等新增与扩充用例；全量 265 例通过 |

## 一之十五、第二十五轮：备份与恢复页 1:1 + 元数据/三段确认（2026-12-17）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 备份元数据与设备身份 | ✅ | `FullBackupEnvelope` 增 `deviceId` / `schemaVersion` / `appVersion`（旧信封无字段仍可读，来源设备回退备份内 settings）；`FullBackupPreview` 输出 schema 比对、存活/已完成/回收站统计、抽样任务（标题/项目/完成态）；`AppSettings.deviceId` 首次导出懒生成并稳定落库；`FullBackupTest` +2 例 |
| 恢复保留本机身份与凭据 | ✅ | `OrbitRepository.importJson` 保留本机 `deviceId` / `masterAuth` / `syncConfig` / `syncCrypto` / `syncHistory` / `backup`；修复全量恢复后同步校验器被清空、云端同步配置丢失的数据安全缺陷；恢复后设备标识不被来源设备覆盖 |
| 备份偏好对齐 | ✅ | `BackupPrefs` 默认 `scheduleType=off`、`targetCloud=true`，新增可空 `scheduleMinute`（0 分有效，旧数据回退 `minute`）；`nextBackupAt` hourly 使用 `scheduleMinute`；`BackupSchedulerTest` +1 例并补 hourly 边界 |
| 自动备份下拉偏好行 | ✅ | 频率六档、每小时分钟（5 分步进）、小时 24 档、普通分钟 15 档、星期（周日–周六）、日期 1–28、月 1–12 全部 `OrbitDropdownPreferenceRow` + 选择弹层；行内常驻当前值；本机/云端目标至少保留一个；`OrbitSettingsSwitchRow` 整行可点（对齐 Flutter） |
| 备份与恢复四段卡片 | ✅ | 新 `BackupScreen.kt`：备份（加密说明/上次备份/本机设备标识/导出本地备份 + 备份到云端/云端可用状态）、恢复（从本地文件恢复 / 从云端副本恢复 + 份数）、自动备份、本机备份文件（整行恢复 + 删除二次确认）；明文 JSON/CSV/ICS 与导入迁移仍在设置主页数据卡；旧 `BackupScreen` 从 `SyncBackupScreens.kt` 移除 |
| 恢复预览与三段 5s 冷静期 | ✅ | 本地文件 / 云端副本 / 本机备份条目统一 peek → 预览确认（来源、备份时间、来源设备、应用版本、任务统计、抽样任务、破坏性说明；5s 倒计时）→ 最后确认（5s）→ schema 不一致追加「版本不一致仍要恢复」（5s）；确认后覆盖恢复并刷新；`Round25BackupUiTest` 3 例（四段/下拉偏好、两段 5s + 身份保留、schema 第三段） |
| 测试隔离 | ✅ | `BackupStore.desktop` 支持 `-Dorbit.backupDir` / `ORBIT_BACKUP_DIR`（缺省仍 `~/.orbit/backups`）；新增 UI 用例只写 `build/test-backups-round25` |

## 一之十六、第二十六轮：恢复 SaltUI —— Miuix 主体 + SaltUI Switcher 融合（2026-12-17）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 依赖与版本 | ✅ | `gradle/libs.versions.toml` 增回 `saltui = "3.1.0"`（Maven Central 最新稳定，Apache-2.0）、`io.github.moriafly:salt-ui`；`composeApp` commonMain 同时依赖 `miuix-ui`、`miuix-blur`、`salt-ui`；仅 Compose + Miuix + SaltUI 两套 UI 库，无 Material3/shadcn 或其它 UI 框架；业务源码不直接依赖 Haze |
| 主题桥 | ✅ | `OrbitTheme.kt` 恢复 `OrbitSaltTheme`：Orbit token → `SaltColors/SaltConfigs/SaltDynamicColors/SaltTextStyles/SaltDimens/SaltShapes`，只包 SaltUI 子树，色板按引用 `remember` 缓存，不覆盖 Miuix 全局字色/字阶 |
| SaltUI 组件融合（第二十七轮） | ✅ | `OrbitSaltTheme` 字阶/shapes/stroke 对齐 Flutter 现网（main 16/500、sub 12、10/14/20 圆角、outline 描边）；设置分组卡改 SaltUI `RoundedColumn`（surface 卡面 + hairline 描边 + 14dp 圆角）；开关 `Switcher`；设置行/动作行/色点统一 SaltUI `ripple()` 按压反馈（`Modifier.orbitClickable`）；几何与 Flutter 1:1 |
| 开关融合 | ✅ | `OrbitSwitch` 改 SaltUI `Switcher(state, onChange)`（圆环→竖条形变、folme 弹簧拖拽）；`OrbitSettingsSwitchRow` 保持整行可点；按钮/勾选/输入/弹层/导航/玻璃继续由 Miuix 或同语言自绘原语承载 |
| 玻璃取舍不回退 | ✅ | 底栏/FAB/页头实时玻璃继续走 Miuix 官方 `miuix-blur`（`LayerBackdrop` + `textureBlur`，API 26–32 实色回退）；不恢复已定位软件 GPU ANR 的 SaltUI Haze 折射玻璃 |
| 上架硬化 | ✅ | Android 壳 `dependenciesInfo` 保持关闭（SaltUI 动画使用 ART 内部 API 兜底，按 SaltUI 官方口径不上报依赖元数据）；`OrbitGlassTest` 注释与 `SettingsSubpagesParityTest` 开源组件（SaltUI 条目可见）同步 |
| 门禁与文档 | ✅ | `parity-check` / `release-readiness` 改为强制 Miuix + SaltUI 精确依赖、主题桥/Switcher 接入且无 Haze 直用；新增 `docs/adr/0019-cmp-saltui-fusion.md`，ADR 0018 标注部分被取代；关于页开源组件清单新增 SaltUI 3.1.0 |
| 回归与构建 | ✅ | `desktopTest` **265/265**（0 fail / 0 skip，81 suites，本机 20m06s——SaltUI 开关弹簧动画使测试时钟等待变长，仍在 CI 45m 超时内）；Debug APK **26,051,996 B** / Release unsigned **3,889,785 B**；desktop app **144,978,748 B**（252 文件）；`sync-version` / `version-monotonic` / `parity-check` / `style-check` / `ktlint` / `release-log` / `release-readiness --self-test` / `parity-report` / `bump:check` 全 0；截图 `25-backup-top.png` 已复核 SaltUI 开关形态 |

## 一之十七、第二十九轮：可发布终局——稳定性、性能、发版可执行化与审计收口（2026-12-20）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 稳定性与依赖最新线 | ✅ | 日期敏感重复用例改 `todayLocal()`（固定 2026-12-13 在 12-20 假红）；`activity-compose 1.13.0→1.13.1` 同步 AboutContent/README/RELEASE；`desktopTest` **305/305 ×2**（0 fail / 0 skip） |
| 并发与热路径性能 | ✅ | `OrbitRepository` 派生索引改不可变单对象 + `@Volatile` 发布、按业务列表引用复用（设置/主题写入不重建，20k 场景）；`businessWriteSeq` 业务写序号；看板五档分组单遍构建；日历月/周圆点单遍；列表派生键改 `tasksRevision/projectsRevision`；保存筛选器 `today` 单次求值；`Round29LogicTest` 覆盖 |
| 功能/交互/数据审计 P1 清零 | ✅ | `setStatus` / 完整表单 / 创建即完成统一走完成引擎派生重复下一期；表单补 `repeatEndType/repeatEndParam/repeatMonthMode/repeatNthWeek`；归档项目任务从聚合/计数/搜索/统计排除、主动进项目视图放行；通知推迟按动作时刻计算并丢弃过期意图；「修改后立即同步」用业务写序号 + 推送期新写入下轮补推 + 进/退前台强制同步；回收站 TTL 启动首轮 + 每日自动清理；快捷磁贴冷启动用 `applicationContext`；CSV 加 BOM + core `parse_date_ms` 兼容毫秒；ICS 含完成态/VTIMEZONE/UTC DTSTAMP/date-only DUE；同步载荷剥离 `deviceId/masterAuth/syncConfig/syncCrypto/syncHistory/backup`；云端备份列表按 CMP 命名隔离 Flutter 备份、文案修正；设置页桌面隐藏摘要/小组件卡；摘要精确闹钟回退；小组件排序对齐 core + 整行可点 |
| 发版可执行化 | ✅ | 新增 `scripts/release-rollback.mjs`（9 项正/负向自检）校验上一稳定清单（版本/APK 命名/SHA-256）→ 生成回滚清单 → `gh release upload --clobber`；接入 CI、release workflow、`release-readiness`、`parity-report`（9 门禁）；RELEASE §4.3/检查单更新 |
| 性能门禁诚实化 | ✅ | `cmp-mobile.mjs` fail-closed：阈值/指标缺项 exit1、jank 无有效样本默认 exit2 SKIP、显式 `--allow-jank-skip` 才通过；新增 warmStart、设备/GPU/版本指纹、精确点击优先、水平翻页场景、SwiftShader 检测、`--self-test` 9 项；阈值校准 cold 3500/5000ms、warm 2500ms、PSS 55MB、jank 3% |
| 回归与构建 | ✅ | Debug APK **35,264,798 B** / Release unsigned **4,028,803 B** / AAB **8,273,821 B** / desktop app **147,376,434 B**（254 文件）；模拟器 Release 性能 `--gate --allow-jank-skip --record`：冷启动 p50 **1535ms** / p95 **2323ms**、warm p50 **587ms** / p95 **1133ms**、PSS 中位 **39.7MB**、jank 5 场景 software-gpu 记 `null` SKIP；静态门禁 9/9 + `pnpm bump:check` 全 0 |

## 一之十八、第三十轮：OFS2 备份互通、UI/数据缺口清零与发版门禁硬化（2026-12-20）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| `.orfullsync` OFS2 双向互通 | ✅ | `CoreBackupCodec.kt` 纯 Kotlin 实现 OFS2 容器（PBKDF2 600k/随机盐、帧序号递增 + AAD、GCM tag、弱 KDF/篡改/截断/计数不符拒绝）；CMP↔core 11 表映射（项目/任务/子任务/标签/关联/评论/关系/提醒/筛选器/模板，毫秒↔本地日、重复结束条件、ID 与外键保留）；`end` 后加密 `cmp_extension` 帧无损保留附件/回收站/设置且 core 忽略；旧 CMP 信封读兼容；`CoreBackupInteropTest` + `CoreBackupFixtureTest` + Rust `cmp_backup_interop` 2/2（双向真实夹具） |
| 云同步/备份交互 | ✅ | 备份页导出/云端上传/本地恢复/云端恢复全部改字节流；文件名对齐 core `backupYYYY-MM-DD-device.orfullsync`，云端列表不再隔离 Flutter 备份；明文拒绝异形 JSON（`orbit.plaintext-export` 等不再被静默解成空库覆盖） |
| UI/交互细节对齐 | ✅ | 已完成任务左滑「恢复」+ undo 图标；搜索防抖/加载/错误三态不闪空结果；保存筛选器自定义 N 天内截止；日期选择器 日→月→年 层级与节假日标记；日历选中日描述标记；活动流 30/100 分页 + Flutter 同口径结构化文案格式化；子任务/评论/提醒/附件变更同步回写父任务 `updatedAt`；恢复任务时解绑已删项目 |
| 数据语义与同步稳健 | ✅ | 云合并远端 ID 重映射（同 uuid 复用本机 id、新实体新 id，并改写 projectId/labelIds/关系/模板/筛选器引用，消除跨端撞号）；CSV 只匹配存活项目/标签；统计完成数含无 `doneAt` 的行且年份限 1900..当前年；快速解析纯时刻按本地时刻含秒口径顺延；项目回顾按逾期天数降序+标题；`Round30LogicTest` |
| 发版/性能门禁硬化 | ✅ | `style-check` 规则计数移到扫描后并覆盖全部生产源集+desktopApp；`cmp-mobile` 阈值缺失 exit 1、`--self-test` 10 项接入 CI/release、`--record` 禁止非 CMP 包；`version-monotonic` 浅克隆/解析失败 fail-closed；`sync-version`/`bump-version` 支持预发布版本；`ktlint-check` 覆盖 desktopApp 且 spawn 失败即失败；`release-rollback` 11 项含预发布排序；工作流补 self-test、双跑单测、APK versionCode 校验、等待 `latest.json`、dry-run 不误拦 CMP Secrets、`build-ffi` Unix `llvm-ar` |

## 一之十九、第三十一轮：残余交互、OFS2 跨帧、性能热路径、视觉融合与发版门禁（2026-12-20）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 云同步信息/取消 | ✅ | `SyncInfoSheet.kt` 共享面板（状态/上次/下次/失败/阶段进度/立即同步/取消/云同步设置），侧栏云图标就绪时打开；设置主页 `SyncNowControl` 内联取消+进度并向导解锁/错误映射；侧栏下拉刷新改完整双向同步；`Round31UiTest` 覆盖 |
| 数据语义对齐 | ✅ | 冲突恢复保留附件并支持 label/template/saved_filter/task_relation；子对象活动事件 Flutter 同口径 + `repeat_rule` 格式化；重复结束日/次数与提醒真实时间差平移对齐 core；合并/导入后重排闹钟；CSV 时刻/归档任务往返、ICS IANA 时区；搜索命中子任务；`Round31LogicTest` |
| OFS2 与性能 | ✅ | 跨帧换行流重组修复 >4MiB 单行读取（大行/空库测试）；`data` 引用相等、单落盘 worker、batchUpdate/Set、batchSetDone 单趟；CSV 哈希索引、日历/侧栏热点；`PerformanceProbeTest` 5k 批量 74ms / 时间轴 3ms |
| 视觉融合 | ✅ | 轮廓 chip（10dp/1dp/13sp）、任务行 SaltUI ripple、菜单选中态去冲突箭头、底栏 spring + 图标缩放、空态语义文案；`token-parity 118/118`、`style-check` 0、UI 冒烟/截图目检通过 |
| 发版/性能门禁 | ✅ | `cmp-mobile` 版本绑定/精确包名/record 门禁/warm p95/adb fail-closed/14 项自检；发布先传包后清单+远端复核；`release-readiness` 8 项精确变异+基线版本绑定；`version-monotonic` fail-closed+自检；rollback SemVer 数值排序+上一版资产哈希复核（13 项）；Gradle/ktlint SHA-256；CI perf-emulator |
| 附件/日期/详情细节 | ✅ | 附件 UI 统一 `AttachmentLimits`（移除 5MB 硬编码）；日期选择器统一透传节假日；详情标签 FlowRow、完成时间恒显；小组件卡仅 Android |
| 本轮暂缓 | ✅ 已由第三十二轮收尾 | 原暂缓的 0.1.5 升版、全量双跑、三端产物与模拟器性能复测在第三十二轮 R32-2/R32-3 执行并回填（见下节与计划验证记录） |

## 一之二十、第三十二轮：Miuix OS4 纯栈收口、去 SaltUI 与可发布终验（2026-12-20/21）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 依赖纯 Miuix | ✅ | `gradle/libs.versions.toml` 仅 Compose Multiplatform 1.13.0 + Miuix 0.9.5-rc06 全家桶（ui/blur/glass/preference/material/icons-symbol）；SaltUI / Horiafly / Haze 依赖与引用清零；`parity-check` / `release-readiness` / `token-parity` 固化禁止 SaltUI 与 Material3/shadcn 断言；ADR 0020 取代 ADR 0019 的依赖口径 |
| 主题与 OS4 布局 | ✅ | `OrbitTheme` 走 Miuix `ThemeController`（默认 `#3482FF` 原生亮/暗 + 18 档种子色 Monet 派生），语义色全由 Miuix 色板派生；`GlassTopAppBar` 渐进模糊页头、`GlassNavigationBar` 胶囊底栏（手势区让位、选中胶囊可拖动）、模块根页 `HorizontalPager` 弹簧切页 |
| 设置/组件统一 Miuix | ✅ | 设置/外观页改 Miuix `Card` + ArrowPreference / SwitchPreference / GlassDropdownPreference 偏好行；`OrbitCheckbox`/`OrbitSwitch`/按钮/输入/弹层/下拉/导航统一 Miuix 原语，按压反馈走 `LocalIndication`；外观页亮暗预览卡 + 主题色种子下拉 + 自定义取色 |
| 数据修复 | ✅ | `snapshotForExport(includeDeleted=false)` 剔除回收站任务关联轨迹，排除回收站导出不再泄露已删任务标题（`ExportOptionsTest` 恢复通过） |
| 文档/门禁收口 | ✅ | `README` / `RELEASE` / `PARITY` 活跃口径切换纯 Miuix OS4；`androidApp` 注释清理；`release-readiness` 绑定第三十二轮计划；开源组件清单补 Miuix Material / Icons Symbol 并移除 SaltUI |
| 软件 GPU 玻璃回退（性能） | ✅ | 新增 `orbitNativeGlassSupported()`（Android API<33 或 `ranchu/goldfish/sdk_gphone/generic/swiftshader` 软件环境关闭 RuntimeShader）：`OrbitGlassPanel` / `orbitHeaderGlass` 跳过 `textureBlur`、`OrbitPageHeader` 纯色回退、`GlassNavigationBar(backdrop=null)` 走库内 `surfaceContainer` 实色胶囊、`OrbitFab` 实心强调色、`OrbitGlassHeaderPage` 不录制 `layerBackdrop`；修复 SwiftShader 下 `Shader compilation error 'w' : memory exhausted` 导致的启动慢帧（p95 从 5450/18378ms 降至 1761/588ms），真机与桌面仍走完整 OS4 玻璃 |
| 终验（R32-3） | ✅ | 全量 `desktopTest --rerun-tasks` **330/330 ×2**（5m43s / 5m38s，0 fail / 0 skip）；Debug APK **20,105,399 B** / Release unsigned **3,951,064 B** / AAB **8,473,357 B** / 调试签名 Release **3,994,179 B** / desktop app **134,996,709 B（242 文件）** / MSI **71,220,881 B**；Rust `cmp_backup_interop` 2/2 + changelog 2/2、`release-consistency.test.ts` 12/12；模拟器 Release `--gate --allow-jank-skip --expect-version 0.1.5 --expect-code 11 --record`：冷启 p50 **1126ms** / p95 **1761ms**、热启 p50 **374ms** / p95 **588ms**、PSS 中位 **33.4MB**、jank software-gpu `null` SKIP；静态门禁 9 项 + `bump:check` 全 0；详见 `docs/PLAN-2026-12-21-round32.md` §四 |
| 第三十三轮数据语义对齐 | ✅ | 完成重复/普通任务时清空已完成实例提醒（对齐 core 软删旧行）+ `dueReminders` 过滤已完成僵尸行 + `ToggleResult.task` 返回完成态；重复下一实例只克隆 core 同口径字段（不复制标签/附件，子任务标题重置完成态并做嵌套 `parentId` 重映射，提醒按 due 真实时间差平移）；Orbit CSV 导入解析 `percent_done` 并随任务落库（14 列导出往返保留进度）；回归见 `FeatureTests` / `RepeatRepositoryTest` / `CsvImportTest` |

## 一之二十一、第三十四轮：交互与数据语义收口（2026-12-21）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 提醒/快加/编辑表单数据安全（P1） | ✅ | 表单编辑提醒只定位首条：清空仅删该条、变更原地更新（保留 id/顺序/其余提醒）、未动跳过（`OrbitRepository.updateTaskFromForm`）；`QuickParse` 空标题返回空串，快加拒绝并提示「请输入任务标题」，`ShareIntake` 回退原文且分钟口径用 `currentParseMinutes()`；编辑态隐藏标签/子任务并原样保留任务树与标签；`ConstantInterval.label` 90s→每 2 分钟；回归 `ReminderTest` / `Round24LogicTest` / `OrbitLogicTest` / `Round28ShareAndSpoolTest` / `QuickAddFlowTest` |
| 列表/日期/活动语义 | ✅ | 列表关键词匹配 title+description、标题排序码元序大小写敏感；计划内组内按截止日+时刻复合键排序；保存筛选器毫秒边界按本地日首毫秒换算；`ActivityFormat` 未知动作回退动作名/非法 JSON 回退基础文案；`relativeText` 仅今天/明天/昨天，`dueDateText`/`dueShortText` 零点不显示 00:00；`Round34LogicTest` 覆盖 |
| 项目/导航/详情/拖拽（P1） | ✅ | `ProjectEditScreen` 无效项目 id 显示「项目不存在或已删除」空态（不再误建）、空名校验 toast、保存/创建/失败提示、删除后回 `SIDEBAR` 根；重复点击当前底栏/导航轨页签弹回模块根（`selectModule`）；手动排序拖拽按可见未完成列表重排；`DetailScreen` 缺失任务显示空态+页头返回；`Round34LogicTest` / `Round34UiTest` 覆盖 |
| CSV/ICS 与 core 互通 | ✅ | Rust core `CsvImportRow.labels` + `TodoTaskCreateInput.percent_done`：Orbit 预设解析 labels/小数进度，执行时按标题自动建/复用标签并关联（同行去重）；CMP 小数进度四舍五入、跳过全空字段行、CSV 转义补 CR；ICS UID `@orbit`、跳过空描述、纯日期 DUE 本地时区 00:00 与导入午夜归一；Rust `csv_import` 28 passed + CMP `CsvImportTest` |
| 设置/组件/提醒详情 P2 | ✅ | 小组件快照上限 7 并补布局行 5/6；回收站保留时间含非预设自定义值置顶；「立即清理过期」两段 3s 时停确认；自定义主题色作为下拉首项显示真实 hex；重复编辑器「下次 M月d日（周X）」预览（`previewNextRepeatDay`）；详情提醒行相对时间+重复徽标+预设/自定义编辑；`Round34UiTest` / `WidgetSnapshotTest` / `Round34LogicTest` 覆盖 |
| 终验 | ✅ | `desktopTest --rerun-tasks` **349/349 ×2**（4m41s / 4m47s，0 fail/0 skip，95 XML）；静态门禁 10 项全 0（ktlint 基线随行号位移重建）+ `bump:check` 0.1.5 + Rust `csv_import` 28/28 + `cmp_backup_interop` 2/2 + changelog 2/2 + `cargo fmt --check`；Debug APK **20,255,835 B** / Release unsigned **3,951,500 B** / AAB **8,478,134 B** / 调试签名 Release **3,994,179 B** / desktop app **135,007,948 B（242 文件）** / MSI **71,229,071 B**；模拟器 `--gate --allow-jank-skip --expect-version 0.1.5 --expect-code 11 --record`：冷启 p50 **1076ms** / p95 **1883ms**、热启 p50 **279ms** / p95 **1026ms**、PSS 中位 **33.5MB**、jank software-gpu `null` SKIP；详见 `docs/PLAN-2026-12-21-round34.md` §四 |

## 一之二十二、第三十五轮：CMP 优化计划落地与 Flutter 转只读参考（2026-12-21）

> 计划与边界全文见 `docs/PLAN-2026-12-21-round35.md`。同日 `apps/mobile` 更名为 `apps/mobile-flutter`（只读参考；活跃移动壳为 `apps/mobile-cmp`，见根 `AGENTS.md`）。

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| Rust FFI 业务域桥（P0-1） | ✅ 可验证部分 | `orbit-cmp-ffi` 由 5 op 扩至 **48 op**（任务/项目/标签/子任务/评论/关联/提醒 CRUD、完成推进、分页/搜索/统计、OFS2 备份路径导出/预览/导入）；`init` 支持可选 `db_key`；Kotlin 新增 `OrbitCoreBridge` 门面（保留 `OrbitCoreProbe`）；Rust 单测 **7/7**；挂桌面 FFI 库后 `OrbitCoreBridgeTest` 与 `OrbitCoreFfiProbeTest` 通过（0 skip）；跨壳 DTO 字段对拍测试（`task_flutter_dto_v1` 键全集覆盖） |
| 完成时刻毫秒精度（P1-2） | ✅ | `Task.doneAtMs` 新建/完成/重开/批量/表单/状态切换全链路维护；ICS `COMPLETED` 精确秒、OFS2 `done_at` 毫秒往返、CSV 14 列 `done_at` 往返、`TaskBridgeMapper` 映射；`TimestampPrecisionTest` 三链路通过；仍存 `updatedAt` 日粒度 LWW 边界 |
| 附件 50MB + 打开端口（P1-3） | ✅ | `AttachmentLimits` 单任务 20 个 / 50MB、单文件 50MB；详情/快加/分享统一引用；`PlatformFileIO.openBytes`（Android FileProvider `ACTION_VIEW` + `file_paths.xml` open/、桌面 `Desktop.open`、iOS 回落另存）；`AttachmentLimitsTest` 通过 |
| A11y/视觉基线（P2-1） | ✅ | `OrbitA11yTest` 2→4 例（toggleable 语义、页头返回钮读屏/48dp、色板 48dp 点选）；`OrbitUiSmokeTest.capture` 新增 16px 采样像素守卫（颜色数 ≥4、非暗像素 ≥5%，拒绝空白/全黑/单色帧） |
| 依赖稳定性（P2-2） | ✅ 评估留痕 | Maven Central metadata 复核最新 release 仍为 `0.9.5-rc06`（无 0.9.5 正式版）；保持精确锁版并在 `libs.versions.toml` 留痕 |
| 桌面提醒托盘（P2-3） | ✅ 部分 | `ReminderPlatform.notifyNow`：桌面 AWT `TrayIcon` 系统托盘气泡（无托盘回落 toast），Android/iOS no-op（系统调度兜底）；前台轮询命中同时发通知；桌面/iOS 其余平台能力与生物识别保持边界 |
| 跨壳夹具/常态门禁（BOTH-P1-1） | ✅ | `parity-check` 增补 FFI ops/跨壳夹具/附件 50MB 与打开端口/完成毫秒精度/无障碍 5 条断言；Rust `cmp_backup_interop` + CMP `CoreBackupFixtureTest`/`TimestampPrecisionTest` 双向夹具 |
| 云同步协议互通（P1-1） | ⏸ 边界 | 依赖全量 Rust 业务桥（当前 Kotlin 仓库仍为主路径；core 为分桶 manifest 协议 vs CMP 单文件快照），登记为 P0-1 全量迁移同批，不伪造互通 |
| 真机 jank / iOS Xcode（P1-4/P1-5） | ⏸ 边界 | 当前无在线 Android 设备（adb 空）、历史为软件 GPU（jank null）；iOS Xcode/IPA/TestFlight 需 macOS |

## 一之二十三、第三十六轮：动效体系、完成态划线动画与筛选热路径（2026-12-24）

> 计划与边界全文见 `docs/PLAN-2026-12-24-round36.md`。目标口径：用户提出「UI 表现力、功能覆盖、运行时性能都提升 1000 倍」，按可验证的最大幅度优化执行，不宣称字面倍率。

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 动效 Token 单一来源 | ✅ | 新增 `core/theme/OrbitMotion.kt`（对齐 Flutter `AppMotion`：时长/曲线/缩放档）；`style-check` 0 裸 `Duration` |
| 完成态划线动画 | ✅ | 新增 `OrbitStrikethroughText`（真实 `Text` 节点 + 行度量绘制 1.5dp 删除线 + 260ms 进度 + 文字色过渡，首帧即终态）；接入 TaskRow/详情标题与子任务/四象限/搜索行/看板卡/表格行 7 处 |
| 微交互补齐 | ✅ | 任务行收藏/我的一天颜色过渡 + 1.3× 弹跳；`OrbitChip` 底色/描边/文字颜色过渡；页头进度线平滑推进；FAB 按压缩放 + 长按触感；`OrbitAppState.navForward` 驱动入栈/出栈页转场（页面自右/自左轻滑入 + 淡入，根页静态） |
| 列表筛选热路径 | ✅ | `TaskQuery.filter` 7 层 Sequence 链改单趟循环（谓词逐条等价 + `matchesView` 单点）；20k 过滤+排序桌面 **7ms**（并发全量 13ms） |
| 写路径探针 | ✅ | `PerformanceProbeTest.repositoryMutationProbe`：20k `toggleDone` 200 次 **312ms（1.5ms/op）**（并发 856ms/4ms/op）；基线 `filter 7–13ms / stats 12–25ms / encode 16–41ms / decode 49–57ms / heap 35–71MB` 宽松阈值守卫 |
| 用例与门禁 | ✅ | 新增 `OrbitTaskRowTest.doneTogglePlaysStrikethroughWithoutLosingTextNode` + `repositoryMutationProbe`；全量 `desktopTest` **356/356**（0 fail/0 skip，单跑 10m17s）；`:androidApp:assembleDebug` 成功（Debug APK 19,925,859 B）；10 项静态门禁全 0（ktlint 基线随行号位移重建） |

## 一之二十四、第三十七轮：桌面快捷键、搜索命中高亮与勾选触感（2026-12-24）

> 计划与边界全文见 `docs/PLAN-2026-12-24-round37.md`。承接第三十六轮目标，本轮补齐「功能覆盖」：桌面快捷键、搜索可读性与系统触感。

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 桌面全局快捷键 | ✅ | 新增 `navigation/AppShortcuts.kt`（`AppShortcut` + `PendingShortcuts` StateFlow）；`DesktopMain.kt` `Window(onPreviewKeyEvent)` 映射 `Ctrl/Cmd+N` 新建、`Ctrl/Cmd+F`/`K` 搜索、`Ctrl/Cmd+,` 设置、`Esc` 返回（不消费，库内弹层仍可响应）；`OrbitApp` 根装配消费（新建走快速添加、搜索/设置切模块、返回先关弹层再退栈） |
| 搜索命中高亮 | ✅ | 新增 `ui/components/OrbitHighlightText.kt`：纯函数 `highlightRanges(text, query)`（大小写不敏感/不重叠/升序/trim）+ `OrbitHighlightedText`（真实 `Text` + 主题色/12% 底纹/半粗 SpanStyle）；接入搜索页任务标题（与完成态划线叠加）、项目标题、评论正文 |
| 勾选触感 | ✅ | `OrbitCheckbox` 勾选/取消触发 `HapticFeedbackType.ToggleOn/ToggleOff`（桌面/iOS 安全忽略） |
| 用例与门禁 | ✅ | 新增 `HighlightRangesTest` 4 例 + `NavIntentTest.desktopShortcutEventsRoundTripAndConsume` + `NavigationIntentUiTest.desktopShortcutEventsDriveSearchQuickAddSettingsAndBack`（真实根装配链路）；`:desktopApp:classes` 编译通过；`style-check` 40/157 文件全 0、`parity-check` PARITY_OK、`token-parity` 85/85、`ktlint-check` KTLINT_OK；全量 `desktopTest` **362/362**（0 fail/0 skip，单跑 7m53s）；`:androidApp:assembleDebug` 成功（Debug APK 19,930,863 B） |

## 一之二十五、第三十八轮：三线优化（运行时引擎阶段）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 性能记分板 | ✅ | `CmpScorecardTest` 1k/20k/100k 夹具 + `perf-metrics/cmp-scorecard.mjs` fail-closed 门禁；20k 完整快照 12,385,096B，单编辑基线写放大 1× |
| 增量日志持久化 | ✅ | 桌面/Android/iOS 存储新增快照 + 增量日志；单任务编辑只追加 355B 帧（20k 写放大 **34,887×**、100k 174,921×），加密帧 AAD、坏尾修复、压缩残帧跳过、重排/恢复兜底；`JournalPersistenceTest` 10 例 |
| 增量派生索引 | ✅ | 同序单/少量任务更新增量维护映射与项目计数；`incrementalDerivedIndexesMatchFullRebuildAcrossMutations` 逐步对照全量口径 |
| 后台视图投影 | ✅ | ≥2000 任务列表筛选与统计移出主线程，变更期间保留上一结果；`Round38ProjectionUiTest` 2100 任务刷新回归 |
| UI 表现力（阶段三） | ✅ | `orbitTween`/`orbitSpring` + 减弱动态开关（外观页持久化、根装配注入）；按压弹簧、微光骨架、数值滚动、错峰入场原语；接入任务行/详情标题/统计数字与分布条/热力图/日历月网格/搜索骨架/同步阶段/FAB；`Round38MotionUiTest` 2 例 |
| 功能覆盖（阶段四） | ✅ | Logbook 完成历史（「更多」菜单 + 已完成卡入口、项目/时间筛选、恢复/删除撤销、空态）；看板跨列拖拽（把手长按、五档纯函数落点、列高亮/浮层、撤销）；表格五列表头排序（升降序/空值沉底/设置持久化）；`Round38FeatureTest` 6 例 |
| 门禁与构建 | ✅ | 全量 `desktopTest`、静态门禁（style/token/parity/ktlint 基线随行号重建）、Android Debug 构建通过 |

## 一之二十六、第三十九轮：运行时引擎 2.0（2026-12-24，阶段一）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 增量搜索索引 | ✅ | `SearchIndex` 小写文档 + `updatedAt` 降序桶，命中 20 条提前结束；同序更新 overlay 只叠加变更文档，`updatedAt` 跨日变化仅用原始 int 表重建日期桶、不重建 10 万文档；100k 热命中 1.4–3.1ms、编辑后 3.0–8.8ms（原整表扫描约 56ms）；`Round39RepositoryTest` 与全量参考实现逐查询对拍。 |
| 增量统计索引 | ✅ | `StatsAccumulator` 随同序任务更新 O(变更数) 维护，`repo.stats` 按 revision + 年/日缓存；`Round39RuntimeLogicTest` 80 次随机变更逐步对拍 `StatsCalc.aggregate`；100k 热命中 0.001ms、编辑后 0.86ms。 |
| 批量派生索引与日志帧 | ✅ | 同序更新取消 8 条上限并一次重建受影响列表；`TaskLookup` overlay 避免每次复制 100k 映射；日志 v2 批量差分帧（短 id 编码 + 共享字段列 + 活动追加 + 特殊/派生任务全量项）让 2k 批量完成只追加单帧 **2,881B**（20k 写放大 4,299×、100k 21,554×），单编辑零快照重写；v1 帧含旧 AAD 加密兼容（`JournalPersistenceTest` 4 新例）。 |
| 有界投影缓存与统一摘要 | ✅ | `BoundedProjectionCache` 32/16/4 项有界 LRU；`repo.taskList` / `repo.stats` / `repo.insights` 统一复用；底栏/导航轨今日计数、每日摘要、启动器角标与桌面小组件共用一次扫描；100k 列表投影缓存命中 0.002ms。 |
| 记分板 2.0 | ✅ | `CmpScorecardTest` + `cmp-scorecard.mjs` 新增编辑后搜索/统计、缓存命中、2k 批量帧字节与写放大；门禁 50 项（新增 2k 批量为硬 ≥1000×、批量帧 ≤12KB、批量零快照重写/单帧追加、100k 搜索编辑后 ≤12ms、统计编辑后 ≤4ms 等），实测与门槛回写 `cmp-scorecard-baselines.json`。 |
| 回归 | ✅ | 新增 `Round39RuntimeLogicTest` 6 例 + `Round39RepositoryTest` 3 例 + `JournalPersistenceTest` 4 例；全量测试/门禁/Android 构建见本轮计划文档验证记录。 |

## 一之二十七、第三十九轮：宽屏自适应工作区与交互层（2026-12-24，阶段二）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 窗口分级与分栏几何 | ✅ | `OrbitAdaptive.kt` 定义 Compact <840 / Medium 840–1199 / Expanded ≥1200 与 `orbitDetailPaneWidth`（40% 夹取 360–480dp、主栏 ≥420dp）；`OrbitTheme` 新增宽屏几何 token；`Round39AdaptiveLogicTest` 2 例覆盖 839/840/1199/1200 与宽度夹取。 |
| Expanded 任务主从工作区 | ✅ | `HomeShell` 在 Expanded 且任务来源页（今天/清单/日历/矩阵/搜索/完成历史/任务列表）推入详情时渲染左主栏 + 右详情栏，保留导航轨与 FAB；`OrbitAppState.openTask` 已开详情时原地替换右栏，返回关闭收栏；`Screen.Detail` 嵌入模式去重复返回箭头，页头提供 48dp「关闭详情」；缩窄到 Medium 退回全屏详情、再扩宽恢复分栏。 |
| 状态保持与动效 | ✅ | `SaveableStateHolder` 以 screen/detail key 保存滚动状态，缩窄/扩宽/收栏不丢主栏与详情状态；详情栏按 `OrbitMotion.pageEnter/pageInCubic` 轻滑淡入，`LocalOrbitReduceMotion` 开启直接终态；分栏阴影/分隔线走 token。 |
| 指针/键盘反馈 | ✅ | 任务行共享 interactionSource 接 hover/focus 环；`OrbitIconButton` 改自绘 48dp 圆钮（contentDescription/click/按压指示保持），hover 弱强调描边、键盘 focus 2dp 主题色环；页头动作槽高度 44→48dp。 |
| 视觉/几何守卫 | ✅ | `Round39WideWorkspaceTest` 3 例：主从分栏与 48dp 关闭钮、替换右栏/收栏、900/1200 往返状态保持、浅/深色截图守卫（`39-wide-workspace-light/dark.png`、`39-medium-detail.png` 本机 gitignore 留存）；`OrbitUiSmokeTest` 2 例、`OrbitA11yTest` 4 例、`OrbitGlassTest` 4 例、`NavigationIntentUiTest` 3 例通过。 |

## 一之二十八、第三十九轮：高阶检索与命令面板（2026-12-25，阶段三）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 搜索查询语法 | ✅ | `data/SearchQuery.kt` 解析自由词/引号短语/`-排除词`/`project:`（含子孙项目）/`tag:`/`is:open|done`/`due:overdue|today|week|none`/`priority:>=N`/`p:N`/`has:reminder|attachment|subtask`；不识别的 `key:value` 回落自由词；`repo.searchQuery` 走索引降序桶并返回未知项目/标签未命中说明；纯查询无操作符仍委托旧三路全文搜索。 |
| 搜索页筛选 chip 与高亮 | ✅ | 命中条件在输入框下方显示可点删 chip（`项目: 工作 ×` 等）与「清除筛选」；未知项目/标签空态提示「未找到项目「…」」；结构化结果只出任务段，多自由词高亮合并区间（仅高亮自由词，不把操作符当关键词）；`Round39SearchQueryTest` 7 例 + `Round39RepositoryTest` 结构化查询用例 + 搜索 UI 链路。 |
| 全局命令面板 | ✅ | `navigation/CommandPalette.kt` 定义 21 个固定命令与子序列模糊匹配（连续/词边界/靠前加分 + 命中区间）；`OrbitCommandPalette.kt` 根 Overlay 层：模糊过滤与高亮、最近使用（会话内 LRU 上限 6）、命令/项目/最近任务/匹配任务分组、↑↓/Enter/Esc/点击执行；只调用现有 `OrbitAppState`/仓储动作，不复制业务逻辑。 |
| 入口、快捷键与帮助 | ✅ | 桌面 `Ctrl/Cmd+Shift+P` 映射 `AppShortcut.PALETTE`；搜索页页头与宽屏导航轨提供「打开命令面板」入口；面板内「快捷键与查询语法」帮助层列出全部桌面快捷键与搜索操作符；`OrbitCommandPaletteUiTest` 3 例覆盖快捷键打开/过滤/执行/最近使用/帮助返回层级/项目打开/主题切换与结构化搜索 chip/未命中提示。 |

## 一之二十九、第四十轮：Miuix 原生导航与转场（2026-12-25，阶段一）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 依赖与构建目标 | ✅ | 新增 `miuix-nav 0.9.5-rc06`（Miuix 官方仓库同版本最新发布线），仍零 Non-Miuix UI 依赖；其公开内联导航 API 需 JVM 21，`composeApp` 桌面/Android 与 `desktopApp`/`androidApp` 统一 JVM 21（JDK 25 跑测/打包不变）。`parity-check` / `release-readiness` / 开源组件清单同步。 |
| 原生页面栈与转场 | ✅ | `navigation/OrbitNavStack.kt`（`OrbitNavKey(screen, depth)` + `syncOrbitNavBackStack` 单向同步）+ `ui/shell/OrbitNavHost.kt`（`NavDisplay` + `NavTransitions.MiuixDefault` + `NavDisplayEffects` 系统圆角/遮罩/背景 + 减弱动态 `NavTransitions.None` 直落）；`HomeShell` 底栏 Pager 页与宽/窄页路径统一接入，移除手写页面滑入；非顶层条目语义屏蔽、遮挡层保留视差/状态；Expanded 分栏左主栏复用同一 NavDisplay、右栏 `WideDetailPane` 保留轻滑淡入。 |
| 预测返回/侧滑返回/卡片展开 | ✅ | `PlatformBackHandler` 只在弹层、宽屏分栏或模块历史兜底时启用，页面栈返回交给 NavDisplay 原生预测返回与边缘侧滑返回（`onBack` 回写 `OrbitAppState.back()`，弹层优先关闭）；Manifest 开启 `enableOnBackInvokedCallback`；任务行在 NavDisplay 内绑定 `navTransitionSource` → 详情 `NavTransitions.expansion`（Android 13+ 真机 GPU / 桌面 / iOS；软件 GPU 与低版本回落 `MiuixDefault`）。 |
| 回归 | ✅ | `Round40NavStackTest` 4 例 + `Round40NavigationUiTest` 3 例；`OrbitUiSmokeTest`/`NavigationIntentUiTest`/`Round39WideWorkspaceTest`/`OrbitA11yTest`/`OrbitGlassTest`/`Round39CommandPaletteUiTest`/`ViewModesParityTest` 全绿；Android Debug 20,230,979 B / Release unsigned 4,099,229 B 构建成功；静态门禁全过。 |

## 一之三十、第四十轮：灰度发布通道与回滚闭环（2026-12-25，阶段二）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 应用内更新双通道 | ✅ | `AppSettings.updateChannel`（STABLE/BETA，本机偏好，全量导入不覆盖）；关于页「更新通道」下拉偏好行；`UpdateService` 稳定 `latest-cmp.json` / 预览 `latest-cmp-beta.json`（`tag=cmp-beta`、可选 `version_code`、旧清单向后兼容）；SemVer 2.0 预发布比较 + 同版本名 versionCode 比较；`UpdateServiceTest` +2 例 + `Round40UpdateChannelUiTest` 2 例。 |
| 预览通道（beta canary） | ✅ | `scripts/beta-version.mjs`（下一补丁 `X.Y.(Z+1)-beta.<run>`、`--apply` 构建期版本改写、`--write-manifest`，14 项自检）；`.github/workflows/mobile-cmp-beta.yml`：main 推送/手动触发→与正式发版同口径静态门禁→签名四件检查（缺失显式 SKIP，不发未签名 beta）→签名 Release APK + 验签/包名/versionName 校验→滚动覆盖 prerelease `cmp-beta`（APK + `SHA256SUMS.cmp-beta` + `latest-cmp-beta.json`）。 |
| 回滚工具扩展 | ✅ | `release-rollback.mjs` 支持 `--tag cmp-beta`（保留 `tag`/`version_code`、上一预览版本严格低于当前、下载 `cmp-beta` 旧包复核 SHA-256 后覆盖清单，自检 18 项）；`release-readiness` 10 项负向变异；`parity-report` 纳入 beta 自检（10 门禁）；RELEASE §4.4 记录预览灰度/退出/回滚。 |

## 一之三十一、第四十轮：可发布终验（2026-12-25，阶段三）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 全量回归 | ✅ | `desktopTest --rerun-tasks` **423/423 通过**（113 suites，0 fail / 0 error / 0 skip，10m32s）；定向导航/玻璃/无障碍/命令面板/宽屏/更新通道用例全绿。 |
| 运行时记分板 | ✅ | `cmp-scorecard --run --gate` `SCORECARD_OK`：20k 单编辑 361B / **34,307.98×**、100k **172,014.07×**；2k 批量完成 2,881B 单帧 / **4,298.92×（20k）**、**21,554.00×（100k）**；20k 搜索编辑后 4.777ms、统计编辑后 0.684ms、100k 堆 72MB。 |
| 构建产物 | ✅ | Debug APK **20,527,225 B** / Release unsigned **4,115,613 B** / AAB **8,893,930 B** / desktop app **136,182,494 B**；`aapt2 dump badging` 校验包名/版本/versionCode/targetSdk/compileSdk；MSI 由 CI en-US 构建（本机 zh-CN WiX 本地化输出限制）。 |
| 发布彩排 | ✅ | 静态/发版门禁全绿：sync-version 0.1.5 (11)、version-monotonic 11、parity-check、token-parity 85/85、style-check、ktlint、release-log、release-readiness 10 项、release-rollback 18 项、beta-version 14 项、cmp-mobile 14 项；`parity-report` **10/10** → `docs/对齐报告-CMP-2026-12-25.md`；beta 回滚清单演练通过。 |

## 一之三十二、第四十一轮：运行时引擎 3.0 / 撤销重做中心 / UI 表现力 2.0 / 快速捕获 2.0（2026-12-25～26）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 运行时引擎 3.0 | ✅ | `7c50c66`：结构变更（新建/重复派生/软删/恢复/物理删除）走增量派生（`SearchIndex.withChanges(structural = …)`），搜索文档按 id 存储、跨日仅搬移桶内索引；创建/派生位置取派生索引缓存（移除整表 `minOfOrNull` 扫描）；记分板新增结构变更组与写放大 ≥1000× 硬门禁；`Round41RuntimeTest` 对拍全量重建。 |
| 多步撤销重做中心 | ✅ | `99a8b7e`：`data/EditHistory.kt` 会话内 20 步（`OrbitDelta` 优先、快照回退）；`OrbitAppState.undoable/recordUndoable` 统一入口，轻提示重做、列表菜单、命令面板与 `Ctrl/Cmd+Z`/`Ctrl/Cmd+Shift+Z`/`Ctrl+Y` 串联；修复轻提示动作后置 `dismiss` 吞新提示；`Round41UndoHistoryTest` 3 例 + `Round41UndoHistoryUiTest`。 |
| UI 表现力 2.0 | ✅ | `e966a03`：`data/SwipePhysics.kt` 横滑越界阻尼/阈值速度提交 + 任务行阈值触感/图标缩放/减弱动态回弹；勾选脉冲、拖拽抬升阴影与触感、日历时刻浮标与 15 分钟吸附；热力图长按擦洗 + `HeatmapGeometry`；`AppSettings.oledBlack`/`highContrast` 与 OLED 近黑/高对比派生；`Round41ExpressionTest` 3 例 + `Round41ExpressionUiTest`。 |
| 快速捕获 2.0 | ✅ | 2026-12-26 收尾：`data/QuickParse.kt` 增 `QuickField` 字段锁定、时间段→起始+时长、提前提醒（需同时有日期与时刻）、重复增强（每 N 天/周/月、每周一三五、每月最后一个/第 N 个周 X、每月 N 号）、相对日期（N 天后/下月 N 号/月末）、12 小时制（3pm/11am/时段前缀）；`QuickAddSheet` 实时解析预览 chips + 清除解析、工具栏手动选择优先、预览/提交共用生效值、完整表单预览同步；`Round41QuickParseTest` 5 例 + `Round41QuickCaptureUiTest` 2 例（7/7 复验通过）。 |

## 一之三十三、第四十二轮：参考开源交互升级 / 功能复核 / 性能 A/B / 发版彩排（2026-12-26）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 第四十一轮收尾 | ✅ | `feat/cmp-r41-capture` 快进 `main`（`db51914`）；清理 `QuickParse.kt` / `QuickAddSheet.kt` 两条编译警告；回填 `PLAN-2026-12-25-round41`、PARITY/README/CHANGELOG 与 `parity-check` 4 项断言；定向复验 7/7（`356980e`/`0e7d779` → 合并 `e74e1ab`）。 |
| 共享元素展开转场增强 | ✅ | c001apk `FeedExpansion` 做法：`OrbitNavStack.orbitExpansionSourceKey(taskId)` 来源键（稳定唯一）；`OrbitTaskRow` 的 `navTransitionSource` 补 `sourceKey` 与 `containerColor`（卡片行 `colors.surface` / 扁平行 `colors.background`）；UI 用例 `taskExpansionReopensAfterBackWithStableSource` 覆盖同任务两轮开合。 |
| 按压高光与阻尼反馈 | ✅ | Melox `InteractiveHighlight` 思路：`data/PressHighlight.kt` 纯函数（中心/扩散半径/强度，`MAX_ALPHA=0.14`、`START_FRACTION=0.2`）+ `Modifier.orbitPressHighlight`（Initial 通道观察落点不消费手势、径向渐变近似、`orbitSpring(0.5, 300)` 扩散/收回、减弱动态直落）；`OrbitChip` / `OrbitIconButton` 接入，`orbitClickable` 支持共享 `interactionSource`。 |
| 设置项搜索 | ✅ | c001apk `SettingsSearchIndex` 做法：`navigation/SettingsSearch.kt` 17 条子页入口（标题/分组/关键词，空白分词全词命中、忽略大小写）；设置主页顶部 `OrbitTextField` 搜索框 + 清除钮 + 结果卡直达子页并清空查询，无匹配给可操作提示；`Round42InteractionTest` 3 例 + `Round42InteractionUiTest` 2 例。 |
| 功能清单逐项复核 | ✅ | Flutter 35 条 GoRoute / 35 个页面文件 / 6 弹层 / 4 列表视图逐项对照 CMP（42 个 Screen）→ **0 未登记缺口**（核对表见 `PLAN-2026-12-26-round42.md` 阶段三）；`parity-check` `PARITY_OK`、`parity-report` 10/10；边界维持 §二。 |
| 依赖最新稳定版核验 | ✅ | Maven Central / Google Maven 复核（2026-12-26）：kotlinx-datetime **0.9.0 → 0.9.1**（Android `TimeZone.toString` R8 警告/隐藏 API 的 bug-fix）升级并回归；coroutines 1.11.0 / serialization 1.13.0 / cryptography 0.6.0 / Ktor 3.6.3 / Miuix 0.9.5-rc06 / CMP 1.13.0 / Kotlin 2.5.0 / AGP 9.5.3 / Gradle 9.9.4 / androidx activity 1.13.1 / fragment 1.9.2 / biometric 1.4.0 均为最新稳定；`parity-check` 增 `datetime = "0.9.1"` 断言。 |
| 性能 A/B 与记分板 | ✅（A/B 边界） | 模拟器 `Pixel_10_Pro_XL`（`sdk_gphone16k_x86_64` API 37 / 16KB / SwiftShader）Release 0.1.5/11：冷启 p50 **618ms** / p95 **974ms**、热启 p50 **290ms** / p95 **591ms**、PSS 中位 **42.2MB**、jank software-gpu SKIP（`cmp-mobile --gate --allow-jank-skip --record` 通过并回写）；Flutter 参照 x86_64 release split APK 39,884,904 B 在同模拟器启动即 `libflutter.so` SIGSEGV（环境边界，不伪造 A/B）；`cmp-scorecard --run --gate` `SCORECARD_OK`（20k 单编辑 361B / **34,308.09×**、100k **172,014.18×**；2k 批量 2,881B / 4,298.93×、21,554.02×；结构变更 ≥30,505×；20k 搜索编辑后 3.107ms、统计 0.597ms）。 |
| 全量回归与发版彩排 | ✅ | `desktopTest --rerun-tasks` **447/447 ×2**（122 suites，0 fail / 0 skip，7m40s / 7m39s）；Debug APK **20,296,515 B** / Release unsigned **4,131,997 B** / AAB **8,944,155 B** / desktop app **136,263,082 B**（247 文件）；`aapt2` 确认 `cn.wait.orbit.cmp` / 0.1.5 / 11 / targetSdk 36；10 项静态/发版门禁 ×2 全绿；`parity-report` 10/10 → `docs/对齐报告-CMP-2026-12-26.md`；模拟器安装主路径冒烟通过。 |
| 同口径 A/B 补测（2026-12-26） | ✅ | 同机同脚本空库（`Pixel_9_Pro_XL` / `sdk_gphone16k_x86_64` API 37 / 16KB / SwiftShader）：CMP 冷启 p50 **546ms** / p95 **917ms**、热启 p50 **235ms** / p95 **882ms**、PSS **34.4MB**；Flutter x86_64 split（39,968,863 B，经 `pub get` 解析重建、lock 已还原）冷启 p50 **1369ms** / p95 **1777ms**、热启 p50 **502ms** / p95 **2213ms**、PSS **89.9MB**（原锁版 39,884,904 B 启动 SIGSEGV 边界保留）；CMP 冷启 p50 快 60.1%、PSS 低 61.7%；`$ab.sameDeviceAB` 留双方 runs/指纹/校验和。 |
| Rust 核心桥扩展（C-P1-1 阶段一） | ✅（分阶段） | `orbit-cmp-ffi` **48 → 64 op**：saved_filter 4 + template 4 + trash 8；Kotlin `OrbitCoreBridge` 补薄封装；Rust 单测 **9/9**；主路径仍 Kotlin `OrbitRepository`（未切主，§二 ⛔ 行保留）。 |
| 快照省默认值压缩（C-P2-1） | ✅ | `IncrementalJournal.storageJson` + `CmpScorecardTest` 改 `encodeDefaults=false`（`SnapshotV2.format` 无默认恒写出）；100k 快照 62.10MB → **19.04MB**（−69.3%）、decode 404.74 → **95.34ms**、冷加载 408.74 → **106.30ms**、堆 91 → **73MB**；20k 冷加载 63.31 → **25.31ms**；全量 `desktopTest` **447/447** 通过、`SCORECARD_OK` 回写 measured（写放大 20k 10,444.83× / 100k 52,736.13×，仍 ≥1000×）。 |

## 一之三十四、第四十四轮：运行时性能 1000× / 功能覆盖 / UI 表现力（2026-12-27）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 运行时 · 搜索二元组倒排剪枝 | ✅ | `SearchIndex.kt` 新增 `SearchGramIndex`（小写二元组→任务 id posting）、`LongHashSet`、`SearchCandidates`（`Sequential`/`None`/`Ids`）；`candidates()` 取最稀有 bigram posting，缺失 bigram 时 `None` 提前返回；文档文本未变（勾选/改截止等）跳过 overlay 与倒排追加；评论命中改缓存小写校验；`OrbitRepository.search` 接入候选剪枝并保持原按桶顺序/Top-K 语义。 |
| 运行时 · 结构桶增量与热路径 | ✅ | `SearchIndex.withChanges` 结构变更优先 `incrementalBuckets`（单元素插入/摘除 O(n) 平移 + 有序插入/移除，复杂变更回落 `buildBuckets`）；`OrbitRepository` 的 `taskList`/`stats`/`insights` 增 `@Volatile` 单槽快路径，`BoundedProjectionCache.get` 首项命中零分配。 |
| 运行时 · 记分板门禁 | ✅ | `CmpScorecardTest` 新增 `searchScanMs`/`searchMissMs`/`searchMissSpeedup`/`searchIndexBuildMs`/`searchIndexBytes`/`searchGramEntries`/`filterWarmAvgMs`/`filterWarmSpeedup` + 结构变更 JIT 预热；`cmp-scorecard.mjs` 新增自检 9/9 与源码守卫、基线扩 10 条 gate 并回写 measured。`--run --gate` → `SCORECARD_OK`：20k `searchMissSpeedup` **5,309×** / `filterWarmSpeedup` **5,995×**、100k **21,381×** / **22,554×**；倒排构建 46.7ms / 155.2ms、常驻 1.58MB / 8.19MB；100k 结构变更新建 **8.2ms** / 软删 **37.5ms** / 恢复 **41.8ms**；写放大维持 ≥1000×（100k 单编辑 53,761×、2k 批量 6,867×）。 |
| 功能覆盖 · 批量复制 | ✅ | `OrbitRepository.duplicateTasks(ids)` 单次 mutation 批量复制（标题「（副本）」、待办态重置、提醒/评论清空、子任务 id 重排且恢复未完成、置顶 position 递减），单条 `duplicateTask` 委托同一实现；列表批量工具条与批量操作菜单新增「复制」可撤销。 |
| 功能覆盖 · 搜索行内动作 | ✅ | 搜索结果行左侧 `OrbitCheckbox` 直接完成/恢复（语义「标记完成/恢复为待办」）、右侧删除按钮（进回收站+撤销）、长按打开 `showTaskActions` 动作菜单；操作后结果随 `tasksRevision` 自动刷新。 |
| 功能覆盖 · 命令面板 2.0 | ✅ | 命令 22 → **31**（新增分诊、回顾中心、标签管理、功能模块、编辑操作、通知历史、节假日管理、存储清理、关于直达）；最近命令持久化到 `AppSettings.recentCommands`（上限 6、未知 id 忽略、重启由 `OrbitAppState` 恢复）。 |
| UI 表现力 · 方向感知转场 | ✅ | 新增 `MotionDirection` 纯函数（枚举序/位移符号/符号值）；`Modifier.orbitDirectionalReveal` 方向感知揭示（前进自右/后退自左/原地淡入，首帧与减弱动态直落）；列表视图档切换按枚举方向、日历翻月/翻周/翻时间轴按位移符号、档位切换按枚举序揭示、今天/选日原地淡入。 |
| UI 表现力 · 完成反馈 | ✅ | 新增 `CompletionFeedback`（`flashAlpha` 二次缓出、`popScale` 单峰弹跳）与 `OrbitMotion.completionFlash=340`；`OrbitTaskRow` 完成行强调浅底闪退（drawBehind + Animatable 只重绘），`OrbitCheckbox` 弹跳接 `popScale`；取消完成/减弱动态直落终态。 |
| 用例与门禁 | ✅ | 新增 `Round44RuntimeTest` 4 例、`Round44FeatureTest` 3 例、`Round44ExpressionTest` 2 例、`Round44FeatureUiTest` 3 例、`Round44ExpressionUiTest` 2 例；`parity-check` 第四十四轮 3 组锚点；全量 `desktopTest --rerun-tasks` **461/461 ×2** 全绿；10 项静态/发版门禁 ×2 全绿；`parity-report` 10/10 → `docs/对齐报告-CMP-2026-12-27.md`。 |

## 一之三十五、第四十五轮：运行时性能 1000× 3.0 / 功能覆盖 2.0 / UI 表现力 3.0（2026-12-28）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 运行时 · 结构化搜索与关键词过滤倒排 | ✅ | 新增 `TaskFilterIndex.kt`（项目/标签/完成态/优先级/截止日/提醒附件子任务/完成日 posting + 128 次变更 overlay 折叠 + `NO_PROJECT∩OPEN` 分诊候选）；`OrbitRepository.searchQuery` 接 `filter.candidates`（None O(1) 早退 / Ids 最小候选 + active 位置排序），`taskList(options.keyword)` 接 `SearchIndex` 关键词候选与 `TaskQuery.filterWithCandidates`；定向语义对拍 3 例通过。 |
| 运行时 · 摘要直方图 O(1) | ✅ | `StatsAccumulator` 扩 `doneByYear`/`openDueByDay`/`openNoDue`/`openWithDue`/`openFavorite`/`openMyDayByDay`/`dueLoadByDay`，仓库新增 `todaySummary`/`quickViewCounts`/`doneCountInYear`/`ungroupedOpenCount`/`doneTasksOn`/`ungroupedOpenTasks`；`TodayStrip`、`TaskListScreen.doneToday`、`SidebarScreen`、`CalendarScreen.YearHead`、`TriageScreen` 改读 O(1) 摘要。 |
| 运行时 · 写路径与索引热路径 | ✅ | `DerivedIndexes` 懒定位表（同序复用/结构变化置空）；`updateTask`/`toggleDone` 单次数组拷贝替代全表 `map`；`SearchIndex.withChanges` 接收 `changedActiveIndex` 直接定位 `updateBuckets`。100k 单任务勾选 **8.496→1.474ms**，P95 **10.663→4.936ms**；写放大 ≥1000× 保持。 |
| 运行时 · 记分板 3.0 门禁 | ✅ | `CmpScorecardTest` 新增 17 指标（`searchStructured*`/`filterIndex*`/`filterKeyword*`/`summary*`/`writeLookup*`），`cmp-scorecard.mjs` 自检 14/14 + 源码守卫，基线 124 条 gate 并回写 measured；`--run --gate` → `SCORECARD_OK`：20k 结构化未命中 **13,441×** / 关键词未命中 **5,576×** / 摘要 **4,001×**，100k **76,396×** / **14,494×** / **18,422×**；过滤倒排构建 23.7/35.1ms、常驻 0.70/3.48MB；写定位加速 20k 684× / 100k 180×（按 ≥100× 防回退门禁，诚实记录）。 |
| 功能 · 搜索 2.0 | ✅ | `AppSettings.recentSearches` + `RecentSearches`（上限 8、大小写不敏感去重、换行清洗、120 截断）；搜索成功自动记入，空查询展示标题/语法提示 + 最近搜索（点击回填/单删/清空）+ `SearchQuickFilters` 7 个快捷筛选 chips（idempotent append）；结果区计数汇总。 |
| 功能 · 矩阵多选批量与四视图统一 | ✅ | `EisenhowerMatrixBoard`/`QuadrantCell`/`QuadrantRow` 接入 `selectionMode/selectedIds/onToggleSelect/onOpen/onLongPress`；长按 `showTaskActions` 入多选、点选/勾选切换、选中浅底与语义；修复 `TaskListScreen` 看板/表格/矩阵早退导致 `SelectionActionBar` 不可达（改 `if/else` 链）；四视图共用批量条。 |
| 功能 · 列表页内关键词筛选 | ✅ | 筛选弹层新增 `OrbitTextField` 关键词输入接线 `TaskListOptions.keyword`，即时过滤标题/描述（走倒排候选），启用计数、空态「清除筛选」与「清除全部筛选」均纳入关键词；保存筛选器沿用既有 keyword 映射。 |
| UI · 统一列表项动效原语 | ✅ | `LazyItemScope.orbitItemMotion`（`animateItem` 淡入/位置弹簧/退场 + `OrbitMotion` token；减弱动态直落）接入主列表/看板/表格/搜索/Logbook/回收站/矩阵，补齐 `contentType`；替换主列表 3 处裸 `Modifier.animateItem()`。 |
| UI · 完成反馈与按压反馈 3.0 | ✅ | 抽取 `rememberCompletionFlash(done)`（绘制层读取 Animatable、不触发逐帧重组），覆盖 `OrbitTaskRow`/`BoardCard`/`TableRow`/`SearchTaskResultRow`/`QuadrantRow`；四类行与任务行接 `orbitPressHighlight` + 共享 `MutableInteractionSource` 的 `orbitCombinedClickable`。 |
| UI · 触感策略 | ✅ | 新增 `HapticPolicy` 纯函数（12 动作 → TOGGLE_ON/TOGGLE_OFF/CONFIRM）+ `performOrbitHaptic`；接入任务行收藏/我的一天开关、`OrbitCheckbox` 完成/恢复、看板拖拽起落、滑动行阈值/提交、日历时间轴拖拽；无新增常驻 ticker。 |
| 用例与门禁 | ✅ | 新增 `Round45RuntimeTest` 3、`Round45FeatureTest` 3、`Round45FeatureUiTest` 3、`Round45ExpressionTest` 1、`Round45ExpressionUiTest` 2 例；`parity-check` 增补第四十五轮阶段一/二/三锚点并同步旧 `animateItem` 锚点；全量 `desktopTest --rerun-tasks` **479/479 ×2** 全绿；10 项静态/发版门禁 ×2 全绿；`parity-report` 10/10 → `docs/对齐报告-CMP-2026-12-28.md`。 |

## 一之三十六、第四十六轮：运行时性能 1000× 4.0 / 功能覆盖 3.0 / UI 表现力 4.0（2026-12-28）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 运行时 · 日历/Logbook/周回顾/保存筛选器/提醒/关联候选剪枝 | ✅ | `TaskFilterIndex` 扩 status/favorite/myDay/openSubtask/startDay/updatedDay posting 与 `listCandidates`/`conditionsCandidates`/`calendarDay`/`dueBetween`/`stalledOpenCandidates`/`combineAnd`/`intersect`；`OrbitRepository` 新增 `tasksDueOn/tasksDueBetween/tasksForCalendarDay/logbookTasks/savedFilterTasks/savedFilterCount/weeklyReview/pendingReminders/dueReminders` 与 `RelationIndex`（`relationsOf/relationCount` O(1)）；`CalendarScreen`/`LogbookScreen`/`SavedFiltersScreen`/`WeeklyReviewSheet`/`App.kt` 全部接入索引路径；`Round46RuntimeTest` 4 例随机 720 步变更逐项对拍旧全表扫描一致。 |
| 运行时 · 搜索命中与写路径定位替换 | ✅ | `OrbitRepository.search` 的 `Ids` 分支只校验候选 id（O(k) 排序保持 updatedAt 倒序+active 序）；`taskList` 关键词倒排先行早退 + 结构化视图/页内筛选/保存条件列表倒排候选和小候选任务集路径；单任务写（评论/子任务/提醒/附件/关联/表单/计划应用/冲突恢复）统一 `updateTaskInData` 定位表替换，`batchUpdate`/`reorderTasks`/`applyDayPlan`/`undoDayPlan` 用 `replaceTasksById` 单次拷贝。 |
| 运行时 · 记分板 4.0 门禁（154 条） | ✅ | `CmpScorecardTest` 新增 27 指标（搜索稀有命中扫描/命中/加速比、列表结构化未命中、保存筛选器未命中、日历空区间/命中、Logbook 未命中/命中、提醒未命中/命中、关联索引扫描/查找、周回顾延迟、评论写入平均/P95）；`cmp-scorecard.mjs` 自检 **23/23** + 第四十六轮源码守卫；基线扩 30 条 gate（共 **154 条**）`SCORECARD_OK`：搜索命中 20k **1,432×** / 100k **10,197×**（门禁 20k ≥500 / 100k ≥1000）、列表结构化未命中 **712×** / **4,215×**、保存筛选器未命中 **12,880×** / **22,078×**、日历空区间 **445×** / **2,389×**（命中 0.61/3.28ms）、Logbook 未命中 **7,973×** / **15,248×**（命中 0.23/0.96ms）、提醒未命中 **20,594×** / **21,826×**、关联查找 **12,469×** / **50,326×**；评论写 0.087/0.111ms（P95 0.135/0.136ms）、单勾选 0.232/1.029ms（P95 0.665/2.387ms）、写放大 10,652×/53,761×保持；过滤倒排 12.8/34.8ms 常驻 1.02/5.08MB、搜索倒排 33.2/124.9ms 常驻 1.58/8.19MB。 |
| 功能 · 拼音/首字母全局搜索 | ✅ | `scripts/gen-pinyin.mjs` 生成 `PinyinData.kt`（BMP U+3400..U+9FFF 27648 码位/26703 已录入/410 音节，`〇→ling`）；`Pinyin` 纯函数（首选音去声调小写、ü 保留、非汉字原样、首字母前缀/全拼子串）；`SearchIndex` 按需 `SearchPinyinCache`（parallel 标题投影 + 评论 map + 全语料 bigram 负向剪枝）与项目拼音缓存；`search` 精确命中优先、拼音任务/项目/评论去重追加、上限 20、标题更新重算；搜索空态补拼音说明。 |
| 功能 · 桌面列表键盘工作流 | ✅ | `ListKeyboard` 纯函数（j/↓ k/↑ 光标、Shift+j/k 锚点闭区间扩选、x 勾选、Enter 打开、Space 完成/恢复、Esc 多选清选否则 BACK、? 帮助、空列表安全）；`TaskListScreen` 页面根聚焦 + `onPreviewKeyEvent` 接线（键盘光标边框 + `bringIntoView` + 「键盘光标：标题」语义），`ListKeyboardGuard` 焦点感知 Esc 预拦截接桌面壳 `DesktopMain`；Alt+Shift+O 应用内快速捕捉（OS 级热键为平台边界，见 §二）；`showShortcutHelp` 供 `?` 与命令面板共用。 |
| 功能 · 桌面表格七列与排序 | ✅ | `TableSortColumn` 增 `PRIORITY("优先级")` 与 `START("开始")`，`sortTableTasks` 支持优先级（0 最低、同档回落创建时间）与开始日期+时刻复合键；`TaskTableView` 七列（优先级/标签/开始/截止/时长）、不足 640dp 横向滚动；`TableRow` 增优先级 `P1..P5` 与开始时间列。 |
| 功能 · 交互长尾 | ✅ | 批量动作条「加入我的一天/收藏」补 `overlay.dismiss()`；`showTextInputSheet` 接 `TextInputPolicy`（5000 字上限、多行 Ctrl/Cmd+Enter 提交、字数计数、保存截断）；保存筛选器删除改 `state.undoable` toast+撤销，展开零命中显示「当前条件下没有匹配任务」。 |
| UI · 动效 token 与减弱动态合规 | ✅ | `OrbitMotion` 新增 `orbitTransition<T>`；`OrbitStrikethrough`/`RowStateToggle`/`OrbitChip`/页头进度条/`DoneCardExpandedBody`/`OrbitToastHost`/`HomeShell` pager/`CalendarScreen` 议程与年视图翻年全部受 `LocalOrbitReduceMotion` 闸门；拖拽抬起缩放统一 `OrbitMotion.dragLiftScale`（TaskList/看板/日历时间轴）；Toast 移除 `folmeSpring`。 |
| UI · 无障碍语义补齐 | ✅ | `OrbitChip` 合并语义 `selected` + `Role.Button`；`OrbitActionRow` 合并按钮语义；`OrbitMonthGrid` 日格 `YYYY年M月D日`/`selected`/`Role.Button`；命令面板行 `selected` + `bringIntoViewRequester` 选中滚入 + 遮罩改兄弟层并 `clearAndSetSemantics`（不再吞行语义、卡面改 `pointerInput`）；Toast `LiveRegionMode.Polite` + 动作钮 48dp；`OrbitFab` `Role.Button`；`SwipeTaskRow` 隐藏动作层清语义。 |
| UI · 空态/触感统一与风格门禁 | ✅ | `OrbitEmptyState` 增 `compact` 档并统一矩阵/看板/表格空态；表格/矩阵收藏与我的一天补 `performOrbitHaptic`；桌面拖拽/侧栏/长按/FAB/`OrbitPressable` 全部改走 `performOrbitHaptic`，`HapticPolicy` 增 `LONG_PRESS`/`PRESS`（CONFIRM）；`style-check.mjs` 新增零基线裸触感规则（`haptic=0`）。 |
| 用例与门禁 | ✅ | 新增 `Round46RuntimeTest` 4、`Round46FeatureTest` 4、`Round46FeatureUiTest` 3、`Round46ExpressionTest` 1、`Round46ExpressionUiTest` 3 例；`parity-check` 增补第四十六轮阶段一/二/三锚点；全量 `desktopTest --rerun-tasks` **494/494 ×2**（138 suites，0 fail/0 skip）、10 项静态/发版门禁 ×2 全绿、`parity-report` 10/10 → `docs/对齐报告-CMP-2026-12-28.md`；满分验收矩阵 48/48 见 `docs/满分验收矩阵-CMP-2026-12-28-round46.md`（外部宿主边界如实登记）。 |

## 一之三十七、第四十七轮：参考项目交互升级 / 常态化自动对标 / 纯 Miuix 纯度（2026-12-29）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 外观 · 底栏样式三档（参考 c001apk `BarStyles`） | ✅ | `BottomBarStyle`（OS4 玻璃 / 悬浮 / 经典）+ `resolveBottomBarStyle` 容错 + `AppSettings.bottomBarStyle`（本机偏好、导入保留、旧数据回落 OS4）；外观页「底栏样式」`OrbitGlassDropdownPreference` 行；`HomeShell` 按档渲染 Miuix `GlassNavigationBar`（默认，几何不变）/ `FloatingNavigationBar` + `FloatingNavigationBarItem`（纯图标胶囊，读屏描述 + 今日角标）/ `NavigationBar` + `NavigationBarItem`（贴边实心栏 + 文案 + 角标），三档共用选中态与「更多」菜单。 |
| 滚动条 · Miuix 纵向滚动条原语（参考 Melox `UnindexedScrollBar`） | ✅ | 新增 `ui/components/OrbitScrollBar.kt` 的 `Modifier.orbitVerticalScrollBar(state, trackPadding)`（封装 Miuix `verticalScrollBar`，支持 `LazyListState`/`ScrollState`）；任务列表（列表态）/侧栏/设置主页/搜索页持有 `rememberLazyListState` 并接入滚动条，`trackPadding` 复用内容 padding 让开页头与底部导航净空区。 |
| 交互 · 列表激活筛选摘要条 | ✅ | 新增 `data/ListFilterSummary.kt`（`ListFilterKind` / `ActiveListFilter` / `activeListFilters` / `hasActiveListFilters` / `clearListFilter` / `clearAllListFilters`；关键词去空白、状态按枚举序、优先级升序、标签按 id 升序且缺名回退「标签#id」）；`TaskListScreen` 在 `TodayStrip` 下常驻 `ActiveFilterSummaryRow`（「筛选」+ 可点清除 chip + 「清除全部」），逐项清除只改对应维度。 |
| 常态化自动对标 · 夜间工作流与 13 门禁 | ✅ | 新增 `.github/workflows/mobile-cmp-nightly.yml`（每日 UTC 18:30 / 北京时间 02:30 定时 + 手动：全量静态/发版门禁 + 13 项对标报告 + `cmp-scorecard.mjs --run --gate`；始终上传 `orbit-cmp-nightly-report` artifact 并写 Job Summary）；`parity-report.mjs` 扩至 **13 门禁**（新增 `version-monotonic --self-test`、`cmp-mobile --self-test`、`cmp-scorecard --self-test`）；`release-readiness.mjs` 增夜间工作流/第四十七轮计划断言与负向自检（10→**11 项**）；`mobile-cmp.yml` 触发路径纳入夜间工作流。 |
| 纯 Miuix 纯度门禁 | ✅ | 删除 `OrbitComponents.kt` 未使用的 `BasicTextField` 导入；`style-check.mjs` 新增零基线规则禁止 `BasicTextField` 与平台原生对话框/Toast 回流（`basicText=0` / `nativeUi=0`）；依赖 2026-12-29 线上核验均仍为当前最新稳定线（Miuix 0.9.5-rc06 / CMP 1.13.0 / Kotlin 2.5.0 / AGP 9.5.3 / Gradle 9.9.4 / Ktor 3.6.3 / datetime 0.9.1 / coroutines 1.11.0 / serialization 1.13.0 / cryptography 0.6.0 / activity 1.13.1 / fragment 1.9.2 / biometric 1.4.0）。 |
| 用例与门禁 | ✅ | 新增/扩展 `Round47FeatureTest` 3 例、`Round47FeatureUiTest` 4 例；定向 24 例全绿；`style-check`（`basicText=0 nativeUi=0`）、`KTLINT_OK`、`PARITY_OK`、`release-readiness --self-test` 11 项、`parity-report` **13/13**；全量 `desktopTest --rerun-tasks` **501/501 ×2**（140 suites，0 fail/0 skip）；构建冒烟 Debug APK **20,509,566 B** / Release unsigned **4,230,301 B** / desktop app **136,580,555 B（247 文件）**；记分板 154 条 gate `SCORECARD_OK` 与自检 23/23。 |

## 一之三十八、第四十八轮：依赖最新线与新鲜度常态化巡检（2026-12-30，阶段一）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 依赖最新线（Miuix 0.9.5-rc07） | ✅ | Maven Central 2026-12-29 发布 0.9.5-rc07（7 模块同版本），由 rc06 升级：`gradle/libs.versions.toml`、`AboutContent` 开源组件 7 条、README/RELEASE 同步；`compileKotlinDesktop` 通过，定向回归（OrbitGlassTest / OrbitUiSmokeTest / SettingsSubpagesParityTest / Round47FeatureUiTest）全绿；其余依赖 2026-12-30 线上核验均为最新稳定线。 |
| 依赖新鲜度常态化巡检 | ✅ | 新增 `scripts/deps-check.mjs`：解析 `libs.versions.toml` + Gradle wrapper，对照 Maven Central / Google Maven / services.gradle.org 元数据；SemVer 预发布排序、稳定通道忽略预览版、预发布通道允许新 rc/正式版、Miuix 7 模块取版本交集、元数据失败 fail-closed；`--self-test` 18 项正/负向断言、`--check` 实跑 13 项依赖 `DEPS_LATEST_OK`。 |
| 门禁与夜间接线 | ✅ | `parity-report.mjs` 扩至 **14 项**（新增依赖新鲜度自检）；`mobile-cmp-nightly.yml` 每日实跑 `deps-check.mjs --check`；`release-readiness.mjs` 增脚本/夜间/文档/第 48 轮计划断言与负向自检（11→**12 项**）；`parity-check.mjs` 增第四十八轮阶段一锚点。 |
| 交互 · 触感反馈总开关（参考 c001apk `hapticFeedback`） | ✅ | `AppSettings.hapticFeedback = true`（本机外观偏好、导入保留、旧数据默认开启）；`gateHapticFeedback(system, enabled)` 门控工厂在 `OrbitRoot` 通过 `LocalHapticFeedback` 统一下发，`performOrbitHaptic`、组件内置触感与 `scrollEndHaptic` 全部门控；外观页「触感反馈」`OrbitSettingsSwitchRow` 行与设置搜索关键词（触感/震动/haptic/反馈）；`Round48FeatureTest` 3 例（往返/旧数据/门控/导入保留）+ `Round48FeatureUiTest` 切开关落库并跨重载保持。 |
| 交互 · 页头双击回顶与滚动尽头触感（参考 c001apk `TopBarScroll` / `scrollEndHaptic`） | ✅ | 新增 `ui/components/OrbitTopBarScroll.kt`（`OrbitTopBarScrollBus` / `OrbitTopBarScrollEffect` / `Modifier.orbitTopBarDoubleTap`）；`OrbitPageHeader` 非 `titleWidget` 标题区挂双击发射；任务列表/侧栏/设置主页/搜索页持有 `rememberLazyListState` 并接入 `animateScrollToItem(0)`；`orbitVerticalScrollBar` 叠加 Miuix `scrollEndHaptic()`；UI 用例「设置滚到底部→双击页头→顶部同步分组回到视口」通过。 |
| 运行时 · 根装配摘要 O(1) | ✅ | `HomeSummary` + `AppInsightsCalc.digestBody` 共享文案；`StatsAccumulator.homeSummary(today)` 直读 `openDueByDay`/`doneDays` 直方图（不扫描任务表），`OrbitRepository.homeSummary` 单槽快路径；`App.kt` 每日摘要/启动器角标、`HomeShell` 底栏与导航栏今日角标改吃 O(1)；`insights()` 保留小组件快照；`Round48RuntimeTest` 对拍 `AppInsightsCalc.compute` 覆盖新建/勾选/改期/归档/软删/恢复；记分板 20k **14,125×** / 100k **18,275×**、编辑后 0.11/0.35ms。 |
| 运行时 · 拼音检索倒排 | ✅ | `SearchPinyinCache` 增标题+评论全拼/首字母的字符与二元组 posting（`IntArray` 存 source 下标，4B/项），`candidates(queryLower)` 取最稀有二元组候选 / 单字符查字符 posting / 缺失即 `None` / 过大回落 `Sequential`；`OrbitRepository.search()` 拼音分支按候选 id 校验并保持 old-order 截断与排序；`Round48RuntimeTest` 10 组查询与旧全表拼音扫描逐项对拍 + 评论命中 + 大 posting 回落；记分板 20k **386×** / 100k **972×**（多次实测 972–1,058×；旧 1.86ms → 0.0019ms）、索引 13.15MB / 构建 385ms（按需懒建）。 |

## 一之三十九、第五十七轮：端到端可发布交付（2027-01-02）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 依赖最新线（Miuix 0.9.5-rc08） | ✅ | Maven Central 当前最新 `0.9.5-rc08`（7 模块同版本），`gradle/libs.versions.toml` 由 rc07 升级；`AboutContent` 组件清单 7 条与 README/RELEASE/PARITY 同步；`deps-check --check` **13/13 `DEPS_LATEST_OK`**（Kotlin 2.5.0 / CMP 1.13.0 / AGP 9.5.3 / coroutines 1.11.0 / serialization 1.13.0 / datetime 0.9.1 / Ktor 3.6.3 / cryptography 0.6.0 / AndroidX activity 1.13.1 / fragment 1.9.2 / biometric 1.4.0 / Gradle 9.9.4 均为最新）；`parity-check` 锚点同步 |
| 云同步一致性对齐（Flutter `43f2441`） | ✅ | 冲突记录清空按全表总数（含已处置）计数与启用（`SyncConflictsScreen`，待处理为空亦可清空）；`SyncConfig.effectiveIntervalMinutes` 旧版 0 回退默认 60（设置页/同步状态面板/自动调度/间隔下拉去重）；同步会话解锁态改 Compose 状态，侧栏云图标/设置/备份页即时刷新；`CloudSyncService` 进程级 `runGate` 串行化自动调度与手动同步；改密重传前备份云端旧密文，失败/取消时恢复本机旧密钥并把旧密文写回（无旧对象清理残留）；推送/拉取失败写 `lastError` 成功清除；`S3SyncClient.delete()` |
| 云同步回归用例 | ✅ | 新增 `Round57CloudSyncTest` 6 例（并发串行/改密失败回滚/空远端清理/改密成功/错误留档/短密码拒绝）、`Round57SyncHardeningUiTest` 2 例（仅已处置冲突清空/解锁即时刷新）、`SyncSettingsTest` +1、`SyncCryptoTest` +1；全量 `desktopTest` 与静态门禁读数见 `docs/PLAN-2027-01-02-round57.md` |
| 数据层审计修复 | ✅ | 增量日志字段差分改用带默认值编码（批量重置默认值/清空字段不再丢键，日志回放与重做不复活旧值）；远端项目两遍映射改写 `Project.parentId`（项目树不被拍平/误挂）；保存筛选器「今天」落 1 天半开窗口（原 0 天恒无命中）+ 摘要/回显口径；批量复制任务子任务 `parentId` 重映射保留嵌套层级；`Round57DataFixTest` 4 例 + `Round57DataFixUiTest` 1 例 |
| 交互审计修复 | ✅ | 确认弹层 `OrbitConfirmSheet` 增退场窗提交闸（连点/回车只执行一次且不二次摘下层弹层）；桌面启动立即送达关闭期间到期的提醒（弹窗/轻提示+通知历史+标记已通知，不再静默吞掉），随后 30s 轮询；`Round57InteractionFixUiTest` 2 例 |
| 端到端发版预演 | ✅ | 14 项静态/发版门禁 ×2 全 0；Debug/Release APK、AAB、桌面 distributable、MSI 构建与 `aapt2` 元数据核验、`cmp-scorecard --run --gate` 与 `parity-report` 见当轮计划；发布 `verify-version` 增 `deps-check --check` 门禁；纯 Miuix 纯度门禁（`style-check` `material=0/nativeUi=0/basicText=0`）保持 |

## 二、差距与平台边界（第三十五轮复核 2026-12-21）

| 项 | 状态 | 说明 |
| --- | --- | --- |
| Rust 全量业务桥与跨端格式 | ⛔ | Kotlin 本地仓库仍为主路径（ADR 0014/0017）；**`orbit-cmp-ffi` 已由 5 op 扩至 87 op（第四十二轮补 saved_filter 4 / template 4 / trash 8 至 64；第四十三轮阶段二再扩 23 op 覆盖活动流/附件/当日排程/项目回顾/诊断/通知日志/明文导出/ICS/节假日；Rust 单测 9/9）并具备 `OrbitCoreBridge` 门面与端到端测试（第三十五轮），但尚未切主路径**；**`.orfullsync` 备份容器已与 Flutter/core OFS2 双向互通并完成跨语言夹具验证**；CSV 14 列经 BOM + core 毫秒日期兼容可跨端导入，labels/percent_done 已在第三十四轮双向对齐；明文 JSON 全量格式、云同步协议/布局（core 分桶 chunk vs CMP 单文件快照）仍各端自有，彻底互通需全景 Rust 桥 |
| 残余体验/语义边界 | 🟡 | `updatedAt` 已于第四十三轮阶段一升为毫秒 `Long` 并做旧日戳归一化（同步 LWW/周回顾 7 天边界/搜索排序/导出映射统一毫秒）；附件上限已对齐 20 个 / 50MB（单文件 50MB）并补非图片系统「打开」端口（仍内嵌整库 JSON，Flutter 为独立文件表）；重复任务提醒生命周期/下一实例克隆字段已对齐；CSV/ICS 极端时区与重复字段差异另列审计报告 |
| 桌面 OS 级全局热键 | 🟡 | 第四十六轮已补窗口内 Alt+Shift+O 快速捕捉与列表键盘工作流（j/k/Shift 扩选/x/Enter/Space/Esc/?）；**OS 级全局热键注册**（Tauri 的 Alt+Shift+O 系统级钩子）仍需桌面壳原生扩展，属平台边界不伪报 |
| 应用商店灰度 / 回滚账号动作 | 🟡 | GitHub Release 稳定清单回滚 + **预览通道 `cmp-beta` 自动滚动构建/清单/回滚工具（第四十轮）** 已落地；Play Console 分档灰度 / Halt rollout 仍需商店账号人工操作 |
| 预览通道（beta canary） | ✅ | `.github/workflows/mobile-cmp-beta.yml`（main 推送自动构建签名 beta + 滚动 prerelease）、`latest-cmp-beta.json`、关于页更新通道切换、`release-rollback.mjs --tag cmp-beta`、`beta-version.mjs --self-test`（14 项）；真实签名发布需仓库配置 `ORBIT_CMP_*` Secrets（缺失时工作流显式 SKIP 并在本地/CI 以未签名构建与自检验证链路） |
| 真机 jank / 帧耗时 | 🟡 | 性能探针已 fail-closed（software-gpu 无有效样本默认 exit2 SKIP，不伪造通过）；第四十二轮同机同脚本两轮复采（`sdk_gphone16k_x86_64` API 37 / 16KB / SwiftShader，Release 0.1.5/11）：首轮 `Pixel_10_Pro_XL` 冷启 p50 **618ms** / p95 **974ms**、热启 p50 **290ms** / p95 **591ms**、PSS 中位 **42.2MB**；补测 `Pixel_9_Pro_XL` 空库冷启 p50 **546ms** / p95 **917ms**、热启 p50 **235ms** / p95 **882ms**、PSS 中位 **34.4MB**；Flutter x86_64 split 经 pub get 解析重建（39,968,863 B）成功启动并测得冷启 p50 **1369ms** / p95 **1777ms**、热启 p50 **502ms** / p95 **2213ms**、PSS 中位 **89.9MB**（原锁版 39,884,904 B 仍 SIGSEGV，16KB 模拟器对依赖/环境敏感）；两端 jank 5 场景均 `null` SKIP；真机帧耗时与 Android vitals 仍需真实设备/商店后台 |
| iOS Xcode 工程 / 真机打包 | 🟡 | K/N 平台能力与 SwiftUI/Widget 源码已备，CI macOS job 链接三套 framework；Xcode 工程/签名 IPA/TestFlight 需 macOS Xcode 人工落地 |
| 桌面/iOS 生物识别 | 🟡 | iOS 已接 LAContext + Keychain；桌面无等价系统闸门（显式边界） |
| 弹层容器 / 实时玻璃 | ✅ | `OrbitSheet` 承载 Miuix `OverlayBottomSheet`（ADR 0016）；页头/底栏走 Miuix `miuix-glass`（`GlassTopAppBar` / `GlassNavigationBar`），FAB/局部玻璃走官方 `miuix-blur`（`LayerBackdrop` + `Modifier.textureBlur`）；API<33 / 无 runtime shader / 模拟器软件 GPU（SwiftShader）回退实色面（ADR 0020） |
| 云端备份历史列表 | ✅ | WebDAV 按文件名倒序；S3 `ListObjectsV2` 按 key 倒序并排除 `latest` 槽，恢复可选具体副本；第三十轮起同时列出 CMP 与 Flutter/core 的 `.orfullsync`（无自身格式隔离），文件名对齐 `backupYYYY-MM-DD-device.orfullsync` |
| iOS 小组件 / 磁贴 | 🟡 | `WidgetPlatform.ios` 已接 App Group 共享 UserDefaults 快照/勾选队列；新增 `iosApp/OrbitWidget` SwiftUI WidgetKit 源码与 entitlements；需 macOS Xcode 建 target 验证 |
| ktlint / detekt 静态分析 | ✅ | 第十九轮接入 ktlint 1.6.0（`scripts/ktlint-check.mjs` + 基线零新增，CI 双工作流执行）；detekt 未接（以 ktlint + `style-check.mjs` + `OrbitA11yTest` 覆盖静态口径） |
| 导入进度 / 取消 | ✅ | 解析/映射/分批落库在后台任务（`ImportJob`），进度条 + 取消；20MB 字节预检；`CsvImportTest` 取消与分批用例 |
| 附件云端分片 / 孤儿 GC | ✅ 不适用 | 架构差异：附件随整份加密 JSON 同步，无独立对象/分片/孤儿概念（单文件 ≤50MB） |
| 日历月交互 | ✅ | 左右滑翻月（60dp 阈值）、长按日期新建（预填该日）、4+N 圆点、点圆点改期（今天/明天/下周/选日期，保留原时刻） |
| 同步设置 | ✅ | 自动同步/五档间隔/修改后立即同步（业务写序号去回环；推送期新写入下轮补推）/进与退前台强制同步/请求超时/跳过 TLS/断开同步；Android 与桌面实现 insecure TLS，iOS 显式边界 |
| 自动备份云端目标 | ✅ | 本机/云端双目标开关（至少保留一个）；云端目标产出 `.orfullsync` 异步上传，未解锁/未配置如实提示跳过 |
| 节假日管理 | ✅ | 每月自动更新开关、缓存年份列表、2013–明年按年补更、今年与次年一键更新 |
| 回收站手势 | ✅ | 永久保留/立即清理过期 + 行内右滑恢复/左滑彻底删除（二次确认+撤销） |
| 图片管理 | ✅ | 快速添加来源二选一（相册/拍照，Android FileProvider）、待挂图点按移除/一键清空、附件删除二次确认 |

| 同步删除墓碑（第十二轮关闭） | ✅ | 项目/标签/模板/筛选器加 `deletedAt` 软删墓碑，随整份 JSON 同步参与 LWW；同刻删除胜出、更新日编辑可复活；读路径/备份/搜索/诊断过滤；加载期 90 天过期回收（`Tombstones.prune`）；`TombstoneTest` 4 例 |
| 每日摘要任意时分与内容（关闭） | ✅ | 任意 0–23 时 / 0–59 分滚轮 + 正文预览；正文按 core `summary_body`（今日 N 项 · 逾期 M 项 · 已完成 K 项）；独立 `todo_digest` 渠道，权限未授予不排闹钟；`DigestLogicTest` 3 例 |
| 任务进度语义（关闭） | ✅ | 详情只读；仅子任务勾选/转独立时重算（对齐 core），新增/删除子任务不重算、完成不强制 100%；快速添加移除手动进度档 |
| 排序档（关闭） | ✅ | 新增「开始时间」档；截止/开始按日+分钟复合键（含时刻）；方向只翻主键、空值恒沉底、同值回 created 降序；priority/created 默认降序（baseSortDir）；`ResidualParityTest` |
| 搜索上限（关闭） | ✅ | 对齐 Flutter `globalSearch` 每类 20 条（任务 updatedAt 倒序/项目 sortOrder/评论 createdAt 倒序），结果改只读行 + Lazy 虚拟化（比 Flutter 全构建更省） |
| 热力图细节（关闭） | ✅ | 当前年滚动 365 天窗口、月份标签/周一三五标签/年份列、点选描边 + 「YYYY-MM-DD: N 个完成」、固定四档色阶（22/45/68/90%） |
| 诊断细节（关闭） | ✅ | 进程 PSS/JVM 堆峰值（进入页与刷新采样）+ 七档场景标签 + 软删墓碑计数；JSON 体积口径显式标注 |
| 启动器图标角标（关闭） | ✅ Android | `BadgePlatform` 广播原生/MIUI/EMUI；口径=今日截止含逾期的未完成数（排除归档项目）；桌面/iOS 无等价能力（空实现） |
| 同步/下载进度（关闭） | ✅ | 同步阶段回调（连接/下载/合并/上传）+ 进度条 + 取消（协程取消 Ktor 请求）；APK 下载进度条 + 取消（分块边界检查 + 关连接删半成品） |
| Miuix 原语 | ✅ 口径收口 | `PullToRefresh` / `Card` / `Checkbox` / `Switch` / `SwitchPreference` / ArrowPreference / `GlassDropdownPreference` / `GlassTopAppBar` / `GlassNavigationBar` 均已接入；分组标题/顶部轻提示/日历/热力图等保留 Miuix 无等价物的同语言自绘原语（吃 `OrbitTheme` token） |
| 纯 Compose + Miuix OS4 技术栈边界 | ✅ | 唯一 UI 组件库：Miuix 0.9.5-rc08 全家桶（`miuix-ui` / `miuix-blur` / `miuix-glass` / `miuix-nav` / `miuix-preference` / `miuix-material` / `miuix-icons-symbol`）；SaltUI / Material3 / shadcn / Haze 零依赖、平台原生 UI 控件零业务使用；`parity-check` / `release-readiness` 强制 Miuix-only 依赖并禁其余 UI 库（ADR 0020） |
| 设置数据操作（第二十二轮） | ✅ | 设置主页内联「数据导出（明文）」JSON/CSV/ICS（明文确认 + 排除已删除）、「数据库维护」（裁剪本地留档 + 规范重写快照，不改任务/同步数据）、「导入文件（迁移）」四档预设 + 后台预览（复用 `CsvImportPreviewSheet`）；`MaintenanceTest` 3 例 + `SettingsDataCardsTest` |
| 发版就绪 / 对标报告（第二十二轮；第三十二轮改 Miuix OS4 口径） | ✅ | `release-readiness.mjs` 校验版本/pubspec 同源/签名四件与未签名硬失败/APK+AAB 指纹/三端产物/发布 job/灰度回滚文档/Miuix 全家桶精确依赖（自带 8 项精确负向自检）；`parity-report.mjs` 汇总 9 项静态门禁 + PARITY 差距生成报告并上传 CI artifact |
| Flutter 现网逐屏 UI 1:1 | ✅ | 第二十七轮回退 Apple 风格偏离、恢复 Flutter v2 token（历史 `token-parity.mjs` 118/118）；逐屏对齐原语/任务行/今天/侧栏/四象限/看板/表格/矩阵/搜索/空态/快速添加/设置/备份/详情/日历/筛选器/同步账本。**第二十八/三十/三十一轮（2026-12-19/20）关闭最后登记的体验细项**：批量双向派生与快捷改期、计划内折叠持久化/行动画/已完成卡动画、议程切换自动滚今天、项目编辑四张视图预览卡与页头 ⋮、分享文本直接 NLP 建任务（图文保留文本）、Android 通知完成/推迟后台广播队列 + 解锁落库、关于页全量核心日志/真实依赖/许可全文 + 搜索、编辑操作与功能模块跨段连续拖拽 + 实时预览 + 禁用段排序、列表/表格/看板/四象限窗口化增量加载、OFS2 双向互通、云同步信息/取消面板、冲突恢复多表与附件保留；**第三十二轮切 Miuix OS4 主题/玻璃/偏好组件并将 token-parity 基线更新为 Miuix OS4 85 项**；平台/格式边界另列 §二 其余行 |
| 弹层层栈 | ✅ | 第二十三轮 `OrbitOverlayState` 层栈化：嵌套选择器保留父面板与草稿（图片/日期/优先级/标签/项目/模板回调不重开面板、收层后恢复输入焦点）；确认/选择先收本层再回调；`holdSeconds` 冷静期确认钮 |
| 调试测试数据页 | ✅ | 仅 debug 构建入口 + 页面（`isDebugBuild` 四端 expect/actual）；三档 300/1200/5,000 + 两步确认（3s 冷静期）+ 结果统计；dev-seed 前缀幂等生成/清理（`DevSeedAndHolidayTest` 3 例） |
| 启动性能与稳定性 | ✅ | 第十六轮修玻璃致 ANR + 启动门控异步化；第二十二轮玻璃改 Miuix `miuix-blur`（API<33 实色回退）；Android Debug 3 次 COLD 2.996–3.783s 全部 ok、无 FATAL；历史 Release 6 次 COLD 1.69–3.09s 中位 2.57s、PSS 31–39MB（Flutter 参考包 2.31–4.59s、90–97MB） |
| ktlint / detekt | ✅ | ktlint 1.6.0 基线零新增门禁已接入（CI）；detekt 由 ktlint + `style-check.mjs` 覆盖替代 |

| 第二十七轮跨模块返回历史 | ✅ | `OrbitAppState` 增模块访问历史（LIFO/相邻去重/上限 32）：栈底返回先回上一操作模块并保留其页面栈，仅无历史才交系统退出（`hasModuleHistory` + `PlatformBackHandler`），`Round27LogicTest` 覆盖 |
| 第二十七轮列表/表单 1:1（第二批） | ✅ | 今天页签统一走 `TaskListScreen(todayTab=true)`（标题即视图菜单 + 进度线 + 日期副标 + 全量 ⋮ 能力）；标准列表改「逾期置顶段 + 其余任务分隔行 + 已完成折叠卡（默认收起/展开态持久化/直显 ≤20 + 查看全部）」；筛选收敛到 ⋮ 筛选弹层（状态多选含未完成快捷、优先级 0–5 单选、标签单选、清除全部）；完整表单补标题 NLP 预览与保存应用、截止快捷胶囊（今天/明天/下周=下周一）、重复规则完整编辑器；`Round27ListUiTest` 3 例 |
| 第二十七轮交互/数据语义对齐 | ✅ | 「下周」统一 nextMonday；回收站过期「即将清除」；项目 10 色 + 无颜色 + 侧栏输入即建；项目回顾 `ReviewFormat` 元信息/逾期徽标/文案（第三批补周期开启起算/暂缓 max/关闭清暂缓）；项目列表聚合子孙任务；默认排序 manual + 看板分组 project；快速添加「更多」固定设置入口；节假日自动更新调度；同步冲突差异覆盖标签/模板/筛选器与任务扩展字段；`Round27LogicTest` 9 例 |
| 第二十七轮第三批：数据/交互/性能/发版加固（2026-12-19） | ✅ | 同步改密 5s 冷静期 + 新密钥全量重传 + 失败回滚（`changePasswordAndRekey`/`restoreSyncCrypto`，PBKDF2 结果缓存复用）；CSV 导出列对齐 core 14 列并兼容旧列名/毫秒日期/分号标签；详情行内子任务（进度/加子级/提顶层/转独立/删除）与评论（灰底块/相对时间/3 条限高/内联输入）、活动 30→100 有界；左滑删除二次确认；日历月历上滑收周条/时间轴比例块+车道+当前时刻红线+拖拽时刻预览+农历副标；保存筛选器三态/日期高亮/行内预览/预填构建器；编辑操作与功能模块实时预览+拖拽排序+横滑换段；同步历史筛选+账本诊断；TodayStrip 默认预算 null；快速添加模板进入完整表单；备份/恢复/自动备份/搜索/统计/通用列表后台化或单遍化；图标路径全局缓存；应用内更新 SHA-256 流式校验；发版门禁（未签名硬失败/APK+AAB 指纹/资产集合/性能门禁必拦/`--gate --record` 先判段/版本与日志精确解析） |
| 第二十八轮批量/列表/日历（2026-12-19） | ✅ | 批量九动作横向工具条 + 双向派生（完成/状态/我的一天/收藏）+ 重复任务批量完成推进下期 + 改期四档 18:00；计划内四段折叠持久化 `plannedCollapsed`；任务行 `animateItem` + 已完成折叠高度/淡入淡出动画；议程切档自动动画定位今天（`Round28LogicTest` / `Round28InteractionUiTest`） |
| 第二十八轮项目/分享/通知/关于（2026-12-19） | ✅ | 项目编辑四张线框预览卡 + 页头 ⋮ 归档/删除（删除保护单按钮告知）；分享文本直建任务（NLP 字段全解析/撤销）与图文同享保留文本；通知完成/推迟改广播接收器落 SharedPreferences 队列并即时续排闹钟，解锁/回前台幂等落库；关于页全量 core 日志 63 条 + 28 组件 + Apache/MIT/ISC 全文 + 搜索；编辑操作/功能模块跨段连续拖拽 + 预览实时跟随 + 禁用段排序持久化；大列表窗口化加载更多（`Round28ShareAndSpoolTest` / `SettingsSubpagesParityTest`） |

## 三、交互与数据

| 项 | 状态 |
| --- | --- |
| 长按任务操作 / 多选批量 / 撤销 | ✅ |
| 表格 / 看板内联编辑 | ✅ 不做（YAGNI，与 Flutter/桌面同口径；编辑走详情与长按菜单） |
| 快速添加 NLP | ✅ 今天/明天/周X/下周/M月D日/HH:mm/P1-P5/#项目/@标签/每天每周每月 |
| 主题三态/字号/字重/强调色 | ✅ 即时生效 |
| 各页签独立返回栈 / Android 返回键 | ✅ 先关弹层再退栈，栈底交系统 |
| 软删/回收站/TTL | ✅ 快照撤销 |
| 主密码加密 | ✅ 信封存储、解锁门、改密/关密 |
| 云同步加密 | ✅ 同步口令独立派生，远端密文（测试断言不含明文） |
| 数据模型 | ✅ 任务/项目/标签/子任务/评论/提醒/模板/筛选器/附件/节假日/同步配置 |
| Rust 核心（FRB） | ⛔ 本端为 Kotlin 本地仓库；DTO 语义与 Rust 对齐，可后续替换桥接；边界见 `docs/adr/0014` |

## 四、发版流程

| 环节 | 状态 |
| --- | --- |
| 版本单一来源 + sync-version | ✅ `apps/desktop-tauri/package.json` → androidApp/desktopApp |
| CI：版本门禁 + 对标门禁 + 单测 + APK + 日志同源 | ✅ `.github/workflows/mobile-cmp.yml`；第二十二轮起含 `release-readiness` 与 `parity-report` artifact |
| Release：AAB/APK + 桌面产物 + GitHub Release | ✅ `mobile-cmp-release.yml`：等主链 Release 就绪后 `gh release upload`，挂载 `latest-cmp.json` 与 `SHA256SUMS.cmp-*`；非 tag 禁正式发布 |
| 签名密钥环境变量注入 | ✅ 仓库不存密钥 |
| MSI/DMG/DEB | ✅ 配置完成；Windows MSI 本机产出 |
| iOS framework CI | ✅ macOS job：debug + release framework 链接 + iOS shell 文件断言（本机未跑） |
| 常态化对标报告 | ✅ `scripts/parity-report.mjs`（14 项门禁）生成 `docs/对齐报告-CMP-YYYY-MM-DD.md`；CI 上传 `orbit-cmp-parity-report` artifact；`.github/workflows/mobile-cmp-nightly.yml` 每日定时复跑静态门禁 + 14 项报告 + `deps-check --check` 依赖新鲜度巡检 + `cmp-scorecard --run --gate` 并上传 `orbit-cmp-nightly-report` |
| 灰度 / 回滚 | 🟡 文档定义，需商店账号执行 |

## 五、验证命令

```bash
cd apps/mobile-cmp
# 桌面任务与 CI 统一 JDK 25（项目口径）
./gradlew :composeApp:desktopTest           # 509/509 ×2（143 suites，0 fail / 0 skip；第四十八轮实测）
./gradlew :androidApp:assembleDebug      # Debug APK 24,963,129 B
./gradlew :androidApp:assembleRelease -PorbitCmpAllowUnsignedRelease=true  # Release unsigned 4,230,076 B（未传属性时默认硬失败；签名走发版密钥）
./gradlew :androidApp:bundleRelease -PorbitCmpAllowUnsignedRelease=true     # Release AAB（发版链构建）
./gradlew :desktopApp:createDistributable # app 目录 137,413,866 B（246 文件，runtime JDK 25）
./gradlew :desktopApp:packageMsi         # MSI（WiX 3.11；CI en-US 构建）
node scripts/sync-version.mjs --check    # VERSION_SYNC_OK 0.1.5 (11)
node scripts/version-monotonic.mjs       # VERSION_MONOTONIC_OK 11
node scripts/parity-check.mjs            # PARITY_OK（Compose + Miuix 全家桶，禁 SaltUI/Material3/shadcn）
node scripts/token-parity.mjs            # TOKEN_PARITY_OK（85/85：Miuix OS4 基线 + 功能色/间距/圆角/组件几何）
node scripts/style-check.mjs             # 0 裸 hex/Duration/println/TODO/Material/触感/BasicTextField/原生对话框
node scripts/ktlint-check.mjs            # KTLINT_OK（基线零新增）
node scripts/release-log-check.mjs       # RELEASE_LOG_OK 0.1.5（CHANGELOG + core + AboutContent 同源）
node scripts/release-readiness.mjs --self-test # RELEASE_READINESS_OK（12 项精确负向自检）
node scripts/release-rollback.mjs --self-test  # RELEASE_ROLLBACK_SELF_TEST_OK（18 项，含 beta 通道）
node scripts/beta-version.mjs --self-test # BETA_VERSION_SELF_TEST_OK（14 项）
node scripts/deps-check.mjs --self-test  # DEPS_SELF_TEST_OK（18 项正/负向断言）
node scripts/deps-check.mjs --check      # DEPS_LATEST_OK（13 项依赖均为当前通道最新）
node ../../perf-metrics/cmp-mobile.mjs --self-test # PERF_SELF_TEST_OK（14 项 fail-closed）
node ../../perf-metrics/cmp-scorecard.mjs --self-test # SELF_TEST_OK（27 项）
node scripts/parity-report.mjs           # PARITY_REPORT OK（14 项） → docs/对齐报告-CMP-2026-12-30.md
```

## 六、常态化对齐度校验机制

| 门禁 | 命令 / 位置 | 触发时机 | 判据 |
| --- | --- | --- | --- |
| Token/功能色基线 | `node scripts/token-parity.mjs`（CI `mobile-cmp.yml` / `ci.yml` / `mobile-cmp-release.yml`） | 每次改动 + CI | 校验 Miuix OS4 主题（`ThemeController` 默认色板/18 档种子色/语义色派生）+ Flutter 功能色（优先级六档/状态/四象限/快捷视图/10 色板）+ Dimens 27 项 + Shapes 5 项 + 组件几何，共 **85/85**；`TOKEN_PARITY_OK` |
| 功能面对标 | `node scripts/parity-check.mjs`（CI `mobile-cmp.yml`） | 每次改动 + CI | 页面/入口/模型/UI 依赖唯一性（仅 Compose + Miuix 全家桶，禁 SaltUI/Material3/shadcn/Haze）/OS4 玻璃与偏好组件接入/Google Play 上报关闭/版本/新功能逐项 `PASS` |
| 版本一致 | `node scripts/sync-version.mjs --check` | 每次发版 + CI | 输出 `VERSION_SYNC_OK X.Y.Z (N)` |
| versionCode 单调 | `node scripts/version-monotonic.mjs` | 发版 verify-version | 当前值严格大于上一含 CMP 的祖先 tag |
| 更新日志同源 | `node scripts/release-log-check.mjs` | 每次改动 + 发版 | `RELEASE_LOG_OK X.Y.Z`（CHANGELOG 与 core `ALL_VERSIONS` 同源） |
| 发版就绪 | `node scripts/release-readiness.mjs [--self-test]`（CI + release verify-version） | 每次改动 + 发版 | 版本同源/未签名硬失败/签名四件与 APK+AAB 指纹/三端产物/发布 job/灰度回滚文档/Miuix 全家桶精确依赖/预览通道工作流与文档/夜间工作流/依赖巡检/第三十四·四十七·四十八轮计划绑定逐项 `PASS`（12 项精确负向变异） |
| 对标报告 | `node scripts/parity-report.mjs [--out]`（CI 上传 artifact，`if: always()`） | 每轮收尾 + CI | 汇总 **14 项**静态/发版门禁（含 `version-monotonic --self-test`、`cmp-mobile --self-test`、`cmp-scorecard --self-test`、`deps-check --self-test`）+ PARITY §二 🟡/⛔ 差距；失败退出码 1 |
| 依赖新鲜度巡检 | `node scripts/deps-check.mjs --check`（夜间工作流；`--self-test` 进 parity-report） | 夜间 + 发版前 | 解析 `libs.versions.toml` + wrapper，对照 Maven Central / Google Maven / services.gradle.org；SemVer 预发布排序、稳定通道忽略预览版、预发布通道允许新 rc/正式版、Miuix 7 模块取交集、元数据失败 fail-closed；`DEPS_LATEST_OK`（第四十八轮 13 项全最新）/ `--self-test` 18 项 |
| 夜间常态化对标 | `.github/workflows/mobile-cmp-nightly.yml`（每日 UTC 18:30 / 北京时间 02:30 + 手动） | 定时 | 全量静态/发版门禁 + 14 项对标报告 + `deps-check --check` 依赖新鲜度巡检 + `cmp-scorecard --run --gate` 记分板夜间复跑；始终上传 `orbit-cmp-nightly-report` artifact 并写 Job Summary |
| 回滚工具 | `node scripts/release-rollback.mjs --self-test`（CI + release verify-version） | 每次改动 + 发版 | 18 项正/负向断言（版本严格低于当前、预发布与 beta 排序、`tag`/`version_code` 保留、APK 命名一致、SHA-256 合法、非法 JSON/字段拒绝）；回滚时生成 `latest-cmp.json`/`latest-cmp-beta.json` 并经 `gh release upload --clobber` 挂载 |
| UI token / 动效 | `node scripts/style-check.mjs` | 每次 UI 改动 + CI | 0 裸 hex、0 裸 `Duration`、0 println/TODO/Material、0 裸触感（`haptic=0`）、0 `BasicTextField` 与平台原生对话框/Toast（`basicText=0` / `nativeUi=0`），扫描全部生产源集 + desktopApp |
| 逻辑与 UI 回归 | `./gradlew :composeApp:desktopTest --rerun-tasks`（JDK 25） | 每次改动 + CI | 全绿（第四十八轮 **509/509 ×2**，143 suites，0 fail / 0 skip，11m51s / 11m32s） |
| 运行时记分板 | `node ../../perf-metrics/cmp-scorecard.mjs --run --gate`（`--self-test` 27 项、源码守卫） | 性能改动 + 收尾 | `SCORECARD_OK`（第四十八轮 **166 条 gate**，recordedAt 2026-12-29T22:23:36.339Z）：20k/100k 搜索命中 **2,654× / 21,876×**、结构化未命中 **3,433× / 144,639×**、关键词过滤未命中 **3,468× / 29,261×**、摘要 **7,000× / 23,474×**；拼音命中 **386× / 972×**（多次实测 972–1,058×）、摘要 O(1) **14,125× / 18,275×**、编辑后 0.11/0.35ms；单勾选 0.43 / 1.66ms、写放大 10,652× / 53,761×、heap 26 / 60MB；全部既可复算又在 `cmp-scorecard-baselines.json#measured` 留档 |
| 构建产物 | `:androidApp:assembleDebug` / `assembleRelease` / `bundleRelease` / `:desktopApp:createDistributable` / `packageMsi` | 每次发版 | 构建成功；第四十八轮实测 Debug **24,963,129 B** / Release unsigned **4,230,076 B** / desktop app **137,413,866 B（246 文件）**（runtime JDK 25；`aapt2`: `cn.wait.orbit.cmp` / 0.1.5 / versionCode 11 / minSdk 26 / targetSdk 36 / compileSdk 37）；MSI 由 CI en-US 构建（本机 zh-CN WiX 本地化输出限制）；未签名 release 默认硬失败（负向 exit 1） |
| 性能 | `node perf-metrics/cmp-mobile.mjs --gate --allow-jank-skip --record` | 发布前（有设备时） | 第四十二轮同机两轮复测（Release 0.1.5/11 / `sdk_gphone16k_x86_64` API 37 / SwiftShader）：首轮冷启 p50 **618ms** / p95 **974ms**、热启 p50 **290ms** / p95 **591ms**、PSS **42.2MB**；补测 `Pixel_9_Pro_XL` 空库冷启 p50 **546ms** / p95 **917ms**、热启 p50 **235ms** / p95 **882ms**、PSS **34.4MB**、jank software-gpu `null`；Flutter 同口径对照冷启 p50 **1369ms** / p95 **1777ms**、热启 p50 **502ms** / p95 **2213ms**、PSS **89.9MB**（`$ab.sameDeviceAB` 记录双方 runs/指纹/校验和）；默认 `--gate` 实测 exit 2 SKIP、`--allow-jank-skip` 才按冷/热/PSS 判定，不伪报通过；阈值 cold 3500/5000ms、warm 2500ms/5000ms、PSS 55MB、jank 3%；软件 GPU 关闭 RuntimeShader 玻璃回退实色面；阈值缺失/指标缺项 exit 1 fail-closed |
| 对标报告 | `docs/PARITY.md`（本文件） | 每轮收尾 | ✅/🟡/⛔ 逐项更新，边界显式登记 |

> 结论：第二十三轮按 Flutter 现网源码逐页复核设置子页并把视觉/交互语言统一到设置分组原语：外观（四行下拉偏好 +
> 10 色板 + 自定义取色弹层）、标签管理（行内色点改色/编辑/删除）、任务模板（点击编辑 + 不预填下拉 + 可空优先级）、
> 通知历史（两组 + 类型下拉 + 标题尾随清空）、节假日缓存独立页（概览/按年/范围补写/单年更新，修复只更一年缺陷）、
> 诊断/存储清理/同步冲突/云同步配置/关于/更新日志/开源组件/许可；修复弹层单槽丢草稿（层栈化 + 选择器先收本层再回调 +
> 快速添加收层恢复焦点）、完整表单状态丢弃、日历周/时间轴翻页；补齐调试测试数据页（dev-seed 前缀幂等生成/清理、
> 两步确认 3s 冷静期、`isDebugBuild` 四端）。终验 **236/236 ×2**、Debug/Release APK 与 desktop app 构建成功、
> 七门禁 + 对标报告 0。
>
> 结论：第二十二轮按用户「100% Compose Multiplatform + Miuix UI、禁止其他 UI 组件库」约束移除
> SaltUI（依赖/主题桥/Switcher 全清），玻璃改 Miuix 官方 `miuix-blur` 原生背景模糊、开关改 Miuix
> `Switch`，Android 以 `overrideLibrary` 保留 minSdk 26 并在低版本安全回退实色；设置主页补齐
> Flutter 同等明文导出（JSON/CSV/ICS + 明文确认 + 排除回收站）、数据库维护（仅裁剪本地留档并
> 规范重写快照）与导入迁移（四档预设 + 后台预览）；新增 `release-readiness` 与 `parity-report`
> 常态门禁。终验 **227/227 ×2**、Debug/Release APK、desktop app/MSI 构建成功、全部静态门禁 0。
>
> 结论：第十六轮先关掉第十五轮 A/B 暴露的 P0 启动超时（SaltUI 折射玻璃在软件 GPU 下
> 首帧 >15s 触发 ANR，切 Haze 模糊档后 1.42–2.46s 全成功；启动门控异步化），再把
> 侧栏项目卡/已归档/未分组独立卡与四象限 2×2 满视口版式对齐 Flutter 现网源码；
> 看板/表格/搜索/设置等页面的逐屏 1:1 与页头实时玻璃采样仍登记待续。
>
> 第十五轮在模拟器上运行 Flutter 参考包并逐屏对照，把 CMP 的勾选框、按钮、
> 页头几何、底栏选中胶囊、任务卡片行/今天页分段卡与侧栏快捷行对齐到 Flutter 现网
> 形态；矩阵/设置等剩余页面、侧栏项目卡与页头实时玻璃采样如实登记待续。
>
> 第十四轮用 SaltUI 3.1.0 原生玻璃落地底栏/FAB 实时采样（底栏几何按 Flutter
> 逐值对齐、内容铺底 + 全页净空），并补齐清单根页 OS4 居中页头与今天页头视图菜单；
> 页头实时玻璃采样与 iOS/平台边界仍显式登记，余下为平台边界与商店账号动作。
>
> 第十三轮接入 SaltUI 3.1.0（主题桥 + 开关融合 + JDK 25 发版口径），
> 并把 Miuix 自绘 Card/SmallTitle/Toast 从「未完成」改判为「Flutter 硬规格差异」。
>
> 第十二轮按 Flutter/core 参照**清零第十一轮登记的残余 P2**——删除墓碑（四表软删
> + LWW + 90 天回收）、每日摘要任意时分与计数正文、进度只读派生语义、开始时间排序与
> 截止含时刻、搜索每类 20 条（对齐 core 默认 limit）、热力图滚动年窗口/月份标签/点选信息、
> 诊断峰值与场景标签、启动器角标（Android）、同步与 APK 下载进度/取消；列表/统计接入
> Miuix 原生 `PullToRefresh`。终验 **210 例 ×2** 全绿、Debug/Release 可构建、五门禁 0。
> 剩余为**平台边界**（iOS 文件选择/提醒/备份/生物识别/WidgetKit，桌面/iOS 生物识别与角标）
> 与 Miuix Card/SmallTitle/SnackbarHost 三个自绘同风格原语（迁移需逐张截图回归，登记后续）。

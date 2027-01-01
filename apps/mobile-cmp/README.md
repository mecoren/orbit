# 循迹 Orbit · Compose Multiplatform 移动端

用 **Compose Multiplatform 1.13.0 + Miuix UI 0.9.5-rc08 全家桶**（`miuix-ui` / `miuix-blur` /
`miuix-glass` / `miuix-nav` / `miuix-preference` / `miuix-material` / `miuix-icons-symbol`）复刻 Orbit Flutter
移动端的原生多平台实现；**唯一 UI 组件库为 Miuix**，不引入 SaltUI、Material3、shadcn 或其它第三方
UI 组件库，也不使用平台原生 UI 组件（ADR 0018 / 0020）。
主题、OS4 玻璃顶栏/胶囊底栏、偏好设置行、勾选、开关、按钮、输入、弹层与导航全部由 Miuix 原语承载
（页面栈与转场走官方 `miuix-nav`：`NavDisplay` / 预测返回 / 边缘侧滑返回 / 卡片展开）；
外观页可切换底栏样式三档（OS4 玻璃 / 悬浮 / 经典，均为 Miuix 原生组件）与触感反馈总开关，任务列表/侧栏/设置主页/搜索页
接入 Miuix 纵向滚动条（叠加滚动尽头触感）与页头双击回顶，任务列表常驻激活筛选摘要条；
业务口径与数据语义对齐 `apps/mobile-flutter`（Flutter），数据层暂时为 Kotlin 本地仓库
（JSON 持久化），FRB/Rust 核心桥接见 `docs/PARITY.md` 的差距表。

## 技术栈（2026-12 稳定矩阵）

| 组件 | 版本 | 说明 |
| --- | --- | --- |
| Kotlin | 2.5.0 | KMP + Compose 编译器 |
| Compose Multiplatform | **1.13.0** | 最新稳定线（Android / Desktop JVM / iOS ARM64） |
| Miuix UI | **0.9.5-rc08** | Maven Central 最新发布版（2027-01-02 复核；0.9.4 为上一稳定，rc08 经编译/单测验证）：`miuix-ui` 组件主体 + `miuix-blur` 原生背景模糊 + `miuix-glass` OS4 玻璃顶栏/胶囊底栏/下拉偏好 + `miuix-nav` 原生页面栈/转场/预测返回/卡片展开 + `miuix-preference` 偏好行 + `miuix-material` ThemeController 色板 + `miuix-icons-symbol` |
| Gradle / AGP | **9.9.4** / **9.5.3** | AGP 9 新 KMP 库插件（`androidLibrary` + 独立应用壳） |
| JDK | **25** | 单测/桌面打包/CI 统一 25（项目口径；Android 单编可 21）；构建目标 JVM 21（`miuix-nav` 公开内联 API 要求） |
| Ktor | **3.6.3** | WebDAV 同步 / 节假日更新 |
| cryptography-kotlin | 0.6.0 | AES-256-GCM + PBKDF2（JDK/Apple provider） |
| kotlinx-datetime | **0.9.1** | 本地日界日期运算（`kotlin.time.Instant` + `TimeZoneContext` 新 API；2026-12-26 升最新稳定 patch） |
| kotlinx-serialization | 1.13.0 | 本机 JSON 持久化 |
| AndroidX | activity-compose 1.13.1 / fragment 1.9.2 / biometric 1.4.0 | 均为 Google Maven 最新稳定版 |

> AGP 9 起 `com.android.application` 不再与 KMP 插件同模块共存，本工程按官方口径拆为
> `composeApp`（KMP 库 + Compose UI/业务）、`androidApp`（Android 应用壳，仅 manifest/
> 资源/Java Activity）、`desktopApp`（JVM 桌面壳 + MSI）。`compileSdk = 37`（minor 1）。

## 目录

```
apps/mobile-cmp/
├── composeApp/           KMP 库：全部 UI/业务（androidLibrary + desktop + iOS）
│   ├── src/commonMain/kotlin/cn/wait/orbit/cmp/
│   │   ├── core/theme|time|ui     token / 日界 / 自绘 lucide 图标
│   │   ├── core/crypto|lunar|holiday|io|net|platform  加密/农历/节假日/文件/网络/提醒
│   │   ├── data/                  DTO、仓库、同步、筛选/分组/统计、种子
│   │   ├── navigation/            页面清单 + 每模块独立页面栈
│   │   └── ui/                    shell / screens / sheets / components
│   ├── src/commonTest/            41 个纯逻辑/仓库/加密/同步/导入单测文件
│   ├── src/androidMain/           SAF、闹钟调度、SharedPreferences
│   ├── src/desktopMain/           文件对话框、CIO、文件持久化
│   └── src/iosMain/               NSUserDefaults、Darwin、Apple crypto provider
├── androidApp/           Android 应用壳（manifest/图标/Java MainActivity/签名）
├── desktopApp/           JVM 桌面壳（Window 入口 + MSI/DMG/DEB 打包）
├── iosApp/               SwiftUI 薄壳说明（需 macOS/Xcode 落地工程）
├── scripts/              版本同步、功能对标、图标/农历/节假日数据生成
└── docs/                 功能差距表与发版流程
```

## 构建与运行

```bash
# 桌面运行（Windows / macOS / Linux）
./gradlew :desktopApp:run

# 单测（逻辑/仓库/加密/同步/导入/UI，569 例）
./gradlew :composeApp:desktopTest

# Android Debug APK
./gradlew :androidApp:assembleDebug
# 产物：androidApp/build/outputs/apk/debug/androidApp-debug.apk

# 桌面安装包（Windows，需 WiX；见 docs/RELEASE 的 chcp 65001 说明）
./gradlew :desktopApp:packageMsi

# iOS framework（需 macOS + Xcode）
./gradlew :composeApp:linkDebugFrameworkIosSimulatorArm64
```

本机若 `%TEMP%` 对 Gradle 子进程不可写，把 `TEMP/TMP` 指向仓库内目录后重跑。
**JDK 25**：`desktopTest` / `desktopApp:*` 与 CI 统一用 JDK 25 启动 Gradle（项目口径；Android 单编可用 21）。
**Android minSdk 26**：`miuix-blur` 清单声明 33（AGSL 需求），应用以 `tools:overrideLibrary` 保留 26；
API<33 自动跳过模糊并回退实色面（`OrbitGlass` 已内置回退层）。

## 已实现功能

- **视图**：今天（逾期/今天/进度线/轻提示撤销）、我的一天、计划内、近 7 天、全部/未完成/已完成/收藏/无日期；**今日上下文条**（今日已达成 + 每日容量超载提示）。
- **清单 / 列表**：9 个快捷视图、项目树、**看板（状态/优先级/项目/标签/截止分组，跨列拖拽改归属）**、**表格（五列表头排序）**、多选批量；**完成历史 Logbook**（「更多」菜单/已完成卡入口、项目与近 7/30/90 天筛选、恢复/删除撤销）。
- **规划今天 / 排程作息**（F3 / ADR 0013）：今天与列表 ⋮ 双入口；本地启发式预览（逾期 → 今日截止 EDF → 优先级 → 我的一天 → 未排期，午休挖段/粒度对齐/今日截止硬线），勾选应用写开始时刻 + 我的一天、**不改截止**，轻提示撤销；作息七项（工作窗/午休/粒度/无时长兜底/逾期开关）存本机。
- **筛选器**：条件构建器（状态/优先级/项目/标签/截止「N 天内」或绝对区间/创建/完成/收藏/我的一天/提醒/附件）+ 保存/编辑/应用。
- **周回顾**：三步向导（逾期/无日期/停滞），行内顺延/排期/唤醒/跳过与整组顺延；回顾中心可对项目直接开始回顾。
- **分诊**：收件箱一次一卡，归项目/定优先级/改日期/清日期/删除/跳过，全部带撤销。
- **日历**：月历 / 周 / 议程 / 时间轴四档（今日/选中/**农历+节气**/**休班标记**）、按日分组任务列表、24h 时段轴（1/3/7/14 天，长按拖拽 15 分钟吸附改期）、年视图；内置 2025–2026 节假日并可联网更新。
- **四象限 / 统计**：艾森豪威尔 2×2；5 概览 + 连续完成 + 年热力图（滚动 365 天窗口 / 月份标签 / 点选信息）+ 三类分布；列表与统计支持 Miuix 下拉刷新。
- **任务**：详情（标题/描述/优先级/状态/开始/截止/时长/进度/重复/项目/标签/子任务树/提醒/评论/活动/**附件**/**关联**）、复制、软删；关联为独立边表（单向可见、同步合并、行内徽标）。
  子任务支持加子级/提顶层/转独立任务/级联删除；图片附件缩略图与全屏预览；重复支持日/周/月/年+间隔+结束条件；提醒支持任意时分、编辑与持续间隔。
- **快速添加**：输入 + 8 档可配置工具栏（日期/提醒/优先级/标签/项目/图片/模板/全屏）+ 更多菜单 + 发送；
  任意日期/提醒时刻、多图待挂、模板预填、全屏完整表单；**NLP 2.0**（第四十一轮）：`!1-!5`、今晚/明晚、
  上午/下午 X点、12 小时制（`3pm`/`11am`）、时间段→起始+时长（`9:30-11:00`/`9点到11点半`）、提前提醒
  （需同时解析出日期与时刻）、重复增强（每 N 天/周/月、每周一三五、每月最后一个/第 N 个周 X、每月 N 号）、
  相对日期（`N 天后`/`下月 N 号`/`月末`）；实时解析预览 chips + 一键清除解析；工具栏手动选择锁定字段并优先于文本解析。
- **交互**：**右滑完成/恢复、左滑删除（确认+可撤销）、手动排序拖拽手柄**、长按操作、批量选择（完成/删除/优先级/改期/移项目/
  加标签/状态/我的一天/收藏/**复制**）、**四视图（列表/看板/表格/矩阵）统一批量条**、筛选弹层关键词输入、状态与标签筛选、逾期整组顺延、顶部轻提示撤销；统一列表项淡入/位置弹簧动效、完成行闪退、按压高光与 `HapticPolicy` 触感策略；**20 步撤销/重做中心**（轻提示重做、
  列表菜单、命令面板与 `Ctrl/Cmd+Z` / `Ctrl/Cmd+Shift+Z` / `Ctrl+Y`）；`SwipePhysics` 越界阻尼/阈值速度提交、
  勾选完成脉冲与行内强调闪退、拖拽抬升阴影与触感、日历时间轴时刻浮标；热力图长按擦洗选日；列表视图档/日历翻页
  方向感知揭示（前进自右/后退自左，减弱动态直落）；**命令面板 2.0**（31 条命令含设置子页直达、最近命令跨重启保留）。
- **加密**：主密码（PBKDF2 600k）→ AES-256-GCM 全库加密存储；启动解锁门；开启/修改/关闭；Android 指纹解锁（Keystore 保存主密码）。
- **云同步**：WebDAV / S3（含阿里云 OSS）单文件同步 + 同步口令端到端加密（AES-GCM / PBKDF2 210k），按 uuid 合并、远端密文校验，含本地假服务集成测试；真并发冲突本地留档，可恢复败方版本/忽略；云端加密备份历史可选具体副本恢复；同步阶段进度条与取消；项目/标签/模板/筛选器删除保留同步墓碑（90 天回收，旧设备不会复活）。
- **备份 / 导入导出**：`.orfullsync` 全量加密备份采用 Flutter/Rust core 同容器 **OFS2 v2**（PBKDF2 600k 随机盐 + 分帧 AES-256-GCM + 帧序号 AAD；11 张 core 表双向映射，`end` 后 CMP 扩展帧无损保留附件/回收站/设置，旧 CMP JSON 信封读兼容；云端列表同时列出两端备份，文件名对齐 `backupYYYY-MM-DD-device.orfullsync`）；JSON 全量（含附件 base64）、CSV 追加、ICS(VTODO)；**导入预设四档**（Orbit / Todoist / TickTick / ICS）带预览统计与跳过原因，项目/标签按名称自动创建；导入在后台任务执行并支持进度条/取消；Android SAF / 桌面文件对话框；**自动备份**六档频率（加密库写主密码可解信封，保留 10 份或仅 1 份，可恢复）。
- **提醒**：Android AlarmManager 闹钟 + 通知（完成/稍后 1 小时动作）+ 开机恢复；每日摘要任意时分闹钟（正文含今日/逾期/完成计数）；
  启动器三档快捷方式；ACTION_SEND 文本/图片分享；桌面前台轻提示；**通知历史**本地轨迹（到期/推迟/完成/跳过，
  可筛选/分页/清空，不进云同步）。
- **设置**：外观、标签、模板、功能模块排序、编辑操作、诊断、存储清理、安全、云同步、备份、节假日、
  回收站、通知历史、每日摘要、关于（更新日志/开源组件/许可）；**第二十二轮补齐主页内联**：
  数据导出（明文：JSON/CSV/ICS + 明文确认 + 排除已删除）、数据库维护（裁剪本地留档 + 规范重写快照，
  不改任务/同步数据）、导入文件（四档预设 + 后台解析预览）。
- **壳层玻璃与页头（第十四轮，第二十二轮改 Miuix 原生）**：Miuix 官方 `miuix-blur`
  （`LayerBackdrop` + `Modifier.textureBlur`，20dp 高斯 + 表面混合；运行时 shader 不可用回退实色）
  承载悬浮底栏、FAB 与 35 处页头（内容入采样源、页头为源外兄弟节点）；底栏几何 1:1 Flutter
  （54 高 / 左右 12 / 上 8 / 下 12+手势区 / 520 封顶、纯图标 24、角标 99+），页面内容铺底并补全滚动净空；
  清单根页 OS4 居中页头（左云同步、右设置），今天页头「今天 ▾ + 未完成计数 + 日期副标」。
- **Flutter 现网 UI 对齐（第十五轮）**：同机运行 Flutter 参考包后逐屏对照，勾选框改方角
  自绘（4dp 圆角/2dp 描边/优先级着色/48 热区）、按钮 48 高/14 圆角/17sp、页头 16 留白+
  主题色渐变、底栏加选中胶囊；任务行改 Flutter 卡片分段形态（`OrbitCardSegment`：左列标题+
  标签色点/项目/元信息图标，右列截止短标签+我的一天/收藏开关），今天页拼成
  「逾期头行 → 逾期行 → 今天分隔行 → 今天行」一张卡；侧栏快捷视图/功能行改彩色线性图标+
  灰底计数徽标+22 右箭头。
- **启动性能与现网对齐（第十六轮）**：修掉软件 GPU 首帧 >15s 导致的启动超时/ANR（冷启动 1.42–2.46s
  全部成功）；启动门控异步化（读取/反序列化/种子构建移出主线程）；第二十二轮玻璃切 Miuix `miuix-blur`
  （低版本实色回退）；侧栏对齐 Flutter 项目卡
  （折叠箭头/彩色 folder/待回顾点/计数徽标/拖拽把手/新建项目末段）、已归档段与未分组
  独立单段卡，分诊入口迁至列表 ⋮ 菜单；四象限改 2×2 满视口、着色圆徽标、行内截止/铃铛/
  星标与空态。
- **看板与表格对齐（第十七轮；第四十六轮补列）**：看板五档分组（按项目/状态/优先级/标签/截止日期；状态三列与
  优先级六列常驻、截止五桶、标签单归属+未贴标签）、列宽 264、卡片脚注（日期/铃铛+时刻/进度/
  标签色点/项目名）与 60 条窗口；表格七列（完成/标题含星标+我的一天+进度/项目/优先级/标签/开始/截止+铃铛/
  时长；第四十六轮补优先级与开始列，不足 640dp 横向滚动）表头 32 行高 56；视图档与看板分组落库；
  长按统一任务操作菜单；新增 `sunrise` 图标。
- **矩阵/搜索/空态/快速添加/设置（第十八/十九轮）**：列表新增矩阵视图档（共用四象限板）；
  搜索页自动聚焦+清除+300ms 防抖+结果三路对齐；**第四十四轮起搜索结果行内勾选完成/恢复、删除（可撤销）与长按动作菜单**；**第四十五轮起最近搜索跨重启持久化/清洗、7 个快捷筛选 chips 与结果计数汇总**；**第四十六轮起拼音/首字母搜索（`gzzj → 工作总结` / `gongzuo` 全拼子串，任务/项目/评论，精确命中优先）、桌面列表键盘工作流（j/k 光标、Shift 范围扩选、x/Enter/Space/Esc/?）、命令面板/月历日格无障碍语义、Toast 礼貌播报与紧凑空态**；
  `OrbitEmptyState` 56dp 图标对齐；快速添加
  面板去标题/预览，改输入框+42 工具栏+固定更多+40 发送；设置主页改 Flutter 分组卡行式
  （新增设置版式原语与 lock 图标）；接入 ktlint 1.6.0 基线零新增门禁（`KTLINT_OK`）。
- **页头实时玻璃 + iOS 平台能力（第二十轮，采样源第二十二轮改 Miuix）**：`OrbitGlassHeaderPage` 让滚动内容进入
  Miuix `LayerBackdrop` 采样源、页头作源外兄弟节点实时模糊（35 处页头全迁移）；iOS 补齐文件选择、
  提醒/每日摘要（UNUserNotificationCenter）、自动备份、Face ID/Touch ID + Keychain、
  App Group 小组件数据面，新增 `iosApp/OrbitWidget` WidgetKit 扩展源码与
  `iOSApp.swift` 前台通知 delegate；iOS 实际实现经 `kotlinc-native ios_simulator_arm64`
  类型检查通过。Rust/FRB 桥仍为架构边界（ADR 0014）。

## Miuix OS4 主题与玻璃布局体系（第三十二轮，现行口径）

- **唯一 UI 栈**：Compose Multiplatform 1.13.0 + Miuix 0.9.5-rc08 全家桶
  （`ui/blur/glass/preference/material/icons-symbol`）；无 SaltUI / Material3 / shadcn /
  其他第三方 UI 组件库，无平台原生 UI 控件（ADR 0020，取代 ADR 0019 的依赖口径）。
- **主题**：`ThemeController` 驱动（默认 `#3482FF` 原生亮/暗 + 18 档主题色种子 Monet 派生），
  Orbit 语义色全部由 Miuix 色板派生；外观页提供亮暗预览卡、主题色种子下拉与自定义取色。
- **壳层**：`GlassTopAppBar` 渐进模糊页头、`GlassNavigationBar` OS4 胶囊底栏（手势区让位、
  选中胶囊可拖动）、模块根页 `HorizontalPager` 弹簧左右滑动切页。
- **组件**：设置/外观页 `Card` + ArrowPreference / SwitchPreference / GlassDropdownPreference
  偏好行；勾选、开关、按钮、输入、弹层、导航统一 Miuix 原语；按压反馈走 `LocalIndication`
  （Miuix 主题提供）；玻璃继续使用 `miuix-blur`（无 shader 时实色回退）。
- **软件 GPU 回退**：`orbitNativeGlassSupported()` 在 Android API<33 或模拟器软件渲染
  （`ranchu/goldfish/sdk_gphone/generic/swiftshader`）关闭 RuntimeShader：底栏走
  `GlassNavigationBar(backdrop=null)` 库内 `surfaceContainer` 实色胶囊、FAB 实心强调色、
  页头纯色、`OrbitGlassPanel`/`orbitHeaderGlass` 跳过 `textureBlur`；真机 GPU 与桌面启用完整 OS4 玻璃。
- **去 SaltUI**：依赖/主题桥/Switcher/盐系 ripple 全部移除，`parity-check` / `release-readiness`
  / `token-parity` 固化 Miuix-only 断言与 OS4 基线。

## 纯 Miuix 技术栈与设置数据操作（第二十二轮）

> 沿革：第二十二轮首次移除 SaltUI（ADR 0018）；第二十六轮曾按当时用户口径恢复 SaltUI 3.1.0（ADR 0019，历史）；**第三十二轮再次并最终移除 SaltUI**，切换 Miuix OS4 纯栈（ADR 0020，现行口径）。本节保留为当时决策记录。

- **依赖收敛**：移除 SaltUI 3.1.0、`OrbitSaltTheme` 与全部 `com.moriafly.*`；仅保留 Compose 1.13.0 + Miuix 0.9.4
  （`miuix-ui` + 官方 `miuix-blur` + 传递的 `miuix-shader`/`miuix-squircle`）；`parity-check` / `release-readiness`
  把 SaltUI 列为禁用依赖（ADR 0018）。
- **原生玻璃与开关**：`OrbitGlass.kt` 改用 `LayerBackdrop` + `Modifier.layerBackdrop` + `Modifier.textureBlur`；
  `OrbitSwitch` 改用 Miuix `Switch` + `SwitchDefaults.switchColors`（11 处调用点零改动）；
  `OrbitGlassTest.miuixBlurGlassSamplesContentBehindBar` 验证玻璃像素采样（SD > 8）与底栏/FAB/页头几何。
- **低版本兼容**：Android 以 `tools:overrideLibrary="top.yukonga.miuix.kmp.blur"` 保留 minSdk 26；
  API<33 由库内 `isRuntimeShaderSupported()` 跳过模糊、`OrbitGlass` 实色回退（合并清单与 APK badging 复核）。
- **设置主页三卡**：`SettingsDataCards.kt` 新增明文导出（JSON/CSV/ICS + 明文确认弹层 + 排除已删除开关）、
  数据库维护（`OrbitRepository.maintainStorage()` 裁剪通知历史 500/同步历史 20/冲突留档 500 并规范重写快照，
  不改任务/同步数据）、导入迁移（四档预设 + 后台解析预览 + 复用 `CsvImportPreviewSheet`）。
- **发版治理**：`release-readiness.mjs` 校验版本同源/签名四件/apksigner/三端产物/发布 job/灰度回滚文档/纯 Miuix 依赖
  （`--self-test` 负向自检）；`parity-report.mjs` 汇总 9 项静态门禁与 PARITY §二差距生成报告并上传 CI artifact。
- **终验（2026-12-17）**：`desktopTest` **227/227 ×2**（0 fail / 0 skip）；Debug APK **18,384,209 B** /
  Release **3,602,835 B**；desktop app **126MB** / MSI **67,689,162 B**；`OrbitGlassTest`、`MaintenanceTest` 3 例、
  `SettingsDataCardsTest` 全绿；截图 `19-settings-data-cards.png` / `probe-miuix-glass.png`。

## 设置子页逐屏 1:1、弹层层栈与调试测试数据页（第二十三轮）

- **设置原语**：`OrbitSettingsTitle` 支持 subtitle/trailing；新增 `OrbitDropdownPreferenceRow`（行内当前值 +
  上下双箭头 + 摘要，点击经 Miuix `OverlayBottomSheet` 选择）；`OrbitColorSwatches`（36dp 色点/48 热区）；
  `OrbitConfirmSheet` 支持 `holdSeconds` 倒计时（「确认（3s）」禁用态）。
- **设置子页**：外观四行下拉偏好（10 色板 + 当前色补项 + 自定义取色弹层）、标签管理（行内色点改色/编辑/删除 +
  底部新建）、任务模板（点击编辑 + 不预填下拉 + 可空优先级）、通知历史（提醒设置/历史记录两组 + 类型下拉 +
  组标题尾随清空）、节假日缓存独立页（概览/按年/范围补写/单年更新，修复「更新今年与明年」只更一年）、诊断/存储清理、
  同步冲突（差异默认收起/载荷损坏态）、云同步配置（连接/调度/同步密码设置分组）、关于/更新日志（分类徽标）/
  开源组件（来源/排序下拉）/许可。
- **弹层层栈（P0 修复）**：`OrbitOverlayState` 单槽改层栈；快速添加上弹日期/提醒/优先级/标签/项目/模板/图片
  选择器不再销毁草稿，收层后焦点回输入框；确认弹层与选择器先收本层再回调；完整表单补传 `status`；
  日历周档/时间轴档翻页修复（49 天跳转 / 误走 `shiftMonth`）。
- **调试测试数据页**：仅 `isDebugBuild()` 显示入口（Android debuggable / 桌面 build 类路径 / iOS isDebugBinary）；
  三档 300/1200/5,000、两步确认 + 3 秒冷静期、`dev-seed-` 前缀幂等生成/清理、结果统计。
- **终验（2026-12-17）**：`desktopTest` **236/236 ×2**（0 fail / 0 skip）；Debug APK **17,752,182 B** /
  Release **3,635,603 B**；`:desktopApp:createDistributable` 成功；七门禁 + `parity-report` 全 0。

## 功能长尾对齐收口（第二十四轮）

- 快捷视图计数与列表共用口径（全部/未完成=未完成、计划内=有截止未完成、近 7 天含逾期）；重复任务下一实例
  无截止不派生、逾期快进、开始日期平移；筛选条件补优先级下限/仅已逾期/未完成子任务三态，保存筛选器带入列表条件。
- 快速添加 NLP 移植 Flutter v2（54 条共享向量）：时段/半点/点钟/全角冒号/组合时长/每月 N 号/`#` `@` 精确优先；
  提醒快捷档统一详情/工具栏/完整表单/长按菜单；长按任务菜单补编辑/多选/评论/日期快捷档，今天视图九档持久化。
- 完整表单持续提醒、内联新建标签、45/90/180 与自定义时长、评论删除确认、拍照附件；项目归档确认、日历紧凑
  时间线、垃圾箱 3 秒单条/两段清空与长按菜单；统计零数据空态/星期分布/下拉刷新、空态动作按钮、分诊与日历
  共用改期、周回顾停滞边界 `<= today-7`。

## 备份与恢复页 1:1、元数据与三段确认（第二十五轮）

- **四段卡片对齐 Flutter**（`BackupScreen.kt`）：备份（端到端加密说明、上次备份、本机设备标识、导出本地备份 /
  备份到云端、云端副本不可用提示）；恢复（从本地文件恢复 / 从云端副本恢复 + 份数）；自动备份；本机备份文件
  （整行恢复 + 删除二次确认）。明文 JSON/CSV/ICS 与导入迁移仍由设置主页数据卡承载。
- **自动备份下拉偏好行**：频率六档、每小时分钟（5 分步进）、小时 24 档、普通分钟 15 档、星期、日期 1–28、
  月 1–12 全走 `OrbitDropdownPreferenceRow` + 选择弹层；本机/云端目标至少保留一个；开关行整行可点对齐 Flutter；
  默认 `scheduleType=off`、双目标开启，`scheduleMinute` 可空兼容旧数据。
- **恢复预览 + 三段 5 秒冷静期**：本地文件/云端副本/本机备份统一 peek → 预览（来源、备份时间、来源设备、应用
  版本、任务统计：存活/已完成/回收站、抽样任务、破坏性说明；5s 倒计时）→ 最后确认（5s）→ schema 不一致追加
  「版本不一致仍要恢复」（5s）。确认后覆盖恢复并刷新。
- **元数据与数据安全**：`FullBackupEnvelope` 增 `deviceId/schemaVersion/appVersion`（旧信封兼容）；
  `FullBackupPreview` 增来源设备/版本/schema 比对/统计/抽样任务；`OrbitRepository.importJson` 保留本机
  `deviceId`、`masterAuth`、`syncConfig`、`syncCrypto`、`syncHistory`、`backup`，修复全量恢复清空同步校验器与
  云端配置的缺陷。
- **回归**：`FullBackupTest` 8 例、`BackupSchedulerTest` 6 例、`Round25BackupUiTest` 3 例（四段结构/下拉偏好、
  两段 5s + 设备身份保留、schema 第三段）；`desktopTest` **265/265 ×2**；离屏截图 `25-backup-*.png`。

## 恢复 SaltUI：Miuix 主体 + SaltUI Switcher 融合（第二十六轮，历史：第三十二轮已移除）

- **依赖**：`gradle/libs.versions.toml` 恢复 `saltui = "3.1.0"` 与 `io.github.moriafly:salt-ui`；
  commonMain 同时依赖 `miuix-ui` + `miuix-blur` + `salt-ui`，仅两套 UI 库，无 Material3/shadcn/其它框架。
- **主题桥**：`OrbitSaltTheme` 将 Orbit token 映射为 SaltUI 色板/字阶/间距/圆角/形状，只包 SaltUI 子树，
  不覆盖 Miuix 全局字色；按引用缓存避免多次重组。
- **开关融合**：`OrbitSwitch` 切回 SaltUI `Switcher(state, onChange)`（圆环→竖条形变、folme 弹簧拖拽）；
  其余按钮/勾选/输入/弹层/导航/玻璃继续由 Miuix 或同语言自绘原语承载。
- **玻璃不回退**：底栏/FAB/页头保持 Miuix `miuix-blur`（`textureBlur` + `LayerBackdrop`，API 26–32 实色回退），
  不恢复软件 GPU 下曾触发 ANR 的 SaltUI Haze 玻璃；Android `dependenciesInfo` 保持关闭（SaltUI 官方上架硬化）。
- **门禁/文档**：`parity-check`、`release-readiness` 同时强制 Miuix + SaltUI 依赖、主题桥/Switcher 接入与无 Haze 直用；
  `SettingsSubpagesParityTest` 断言关于页开源清单出现 SaltUI；新增 `docs/adr/0019-cmp-saltui-fusion.md`，
  ADR 0018 标注部分被取代。

## Flutter 1:1 回归、SaltUI 融合与最新依赖（第二十七轮，历史：第三十二轮已迁 OS4 纯 Miuix）

- **依赖最新线**：Gradle **9.9.4**、Miuix **0.9.5-rc08**（`miuix-ui` + `miuix-blur`）、Ktor **3.6.3**、
  kotlinx-datetime **0.9.1**（迁移 `kotlin.time.Instant` / `TimeZoneContext` / `month.number`；2026-12-26 升 0.9.1）、
  androidx.fragment **1.9.2**；R8 增 `-dontwarn java.time.zone.ZoneRulesProvider`。
- **视觉 1:1 回归**：回退 Apple-inspired 换血，恢复 Flutter 现网 v2 色板 / 6-10-14-20-28 圆角 / 18sp 页头 /
  16-12-24 间距与 OS4 玻璃页头；新增 `scripts/token-parity.mjs` 逐值对拍（118/118，接入全部 CI/发版门禁）。
- **SaltUI 融合**：`OrbitSaltTheme` 字阶/shapes/stroke 对齐 Flutter；设置分组卡改 SaltUI `RoundedColumn`；
  新增 `Modifier.orbitClickable` 统一 SaltUI `ripple()` 按压反馈；开关保留 `Switcher`。
- **列表/今天页签**：今天页签统一 `TaskListScreen(todayTab=true)`；标准列表 = 逾期置顶段 + 其余任务分隔行 +
  已完成折叠卡（默认收起/展开态持久化/≤20 条 + 查看全部）；筛选收进 ⋮ 筛选弹层（状态多选含未完成快捷、
  优先级 0–5 单选、标签单选、清除全部）；默认排序 manual / 看板默认分组 project；项目聚合子孙任务；
  跨模块返回历史。
- **语义对齐**：下周=下周一、回收站「即将清除」、项目 10 色 + 无颜色 + 侧栏输入即建、项目回顾 `ReviewFormat`、
  快速添加固定设置入口、节假日自动更新调度、同步冲突差异全覆盖、完整表单 NLP 预览/快捷胶囊/完整重复编辑器。
- **第三批审计差距清零（2026-12-19）**：同步改密 5s 冷静期 + 新密钥全量重传 + 失败回滚；CSV 导出对齐
  core 14 列并兼容旧列名/毫秒日期/分号标签；详情行内子任务（进度条/加子级/提顶层/转独立/删除）与行内评论
  （灰底块/相对时间/3 条限高/内联输入）、活动 100 条上限；左滑删除二次确认；日历月历上滑收周条、时间轴
  48dp 比例块+车道+当前时刻红线+拖拽时刻预览+农历副标；保存筛选器提醒/附件三态、日期高亮修复、行内 20 条
  预览、列表「保存为筛选器」预填构建器；编辑操作/功能模块实时预览 + 把手拖拽排序 + 横滑换段；同步历史
  类型筛选 + 单文件引擎账本诊断；TodayStrip 默认不设预算；项目回顾周期语义、子任务转独立继承+子树随迁；
  快速添加模板进入完整表单；应用内更新流式 SHA-256 校验。
- **性能与发版加固**：备份/恢复/自动备份/本地文件读后台化；派生索引单遍、搜索后台、统计单遍、图标路径
  全局缓存、热路径去无谓全表扫描、活动流有界；未签名 Release 硬失败、APK+AAB 双验签与 keystore 推导指纹、
  `aapt2`/资产集合/清单校验、性能门禁 CI 必拦且 `--gate --record` 先判段、回滚保留 `latest-cmp.json`。
- **验证**：`Round27LogicTest` 9 例 + `Round27ListUiTest` 3 例；全量双跑 / 三端构建 / 模拟器性能与截图见
  [docs/PLAN-2026-12-19-round27.md](docs/PLAN-2026-12-19-round27.md) §五。

## 剩余体验细项清零与全量收口（第二十八轮）

- **批量操作 1:1**：底部工具条改横向滚动九动作（完成/状态/我的一天/收藏/优先级/改期/移项目/加标签/删除）；
  完成/状态/我的一天/收藏按选中集双向派生；重复任务批量完成在同一次写库中推进下一期；批量改期四档
  （今天/明天/下周一 18:00/清除截止）；删除二次确认 + 单次快照撤销。
- **列表与日历**：计划内四段组头可折叠并持久化 `plannedCollapsed`；任务行接入 `animateItem` 入场/位移，
  已完成折叠卡带高度 + 淡入淡出动画；议程档切换自动动画定位今天分组。
- **项目编辑**：四张视图线框预览卡（列表/看板/表格/矩阵，选中描边 + 打勾 + 标签高亮）；页头 ⋮ 收纳
  归档/取消归档/删除，删除保护改单按钮告知未完成数；移除底部重复动作卡。
- **分享与通知后台队列**：分享文本直接走 NLP 建任务（标题剥离/日期时刻/优先级/项目/标签/时长/重复，带撤销）；
  图文同享保留文本；Android 通知「完成/推迟」改广播接收器落 SharedPreferences 队列并即时续排闹钟，
  解锁/回到前台消费落库，重复点完成幂等（不再重开已完成任务）。
- **关于页全量**：更新日志与 core `data.rs` 全量同源（5 版本 63 条 + 分类徽标）；开源组件 28 条覆盖实际
  Gradle 直接依赖与主要运行时传递依赖；Apache-2.0 / MIT / Lucide ISC 完整许可全文；组件页支持名称/说明搜索。
- **编辑操作 / 功能模块**：启用段与隐藏段连续拖拽（拖过边界即换段，空段可拖出/拖入）、拖拽中顶部预览
  与底栏预览实时跟随；功能模块未启用段可排序并持久化 `disabledModules`。
- **大列表窗口化**：列表/分组/表格首屏窗口 200 条并按页「加载更多」；看板每列与四象限每格初始 60 条，
  溢出改可点加载更多。
- **验证**：`Round28LogicTest` / `Round28InteractionUiTest` / `Round28ShareAndSpoolTest` / `BatchActionsTest` /
  `QuickActionsTest` 扩充；全量测试双跑、三端构建与门禁读数见
  [docs/PLAN-2026-12-19-round28.md](docs/PLAN-2026-12-19-round28.md) §四。

## Rust FFI 探针（第二十一轮）

数据层仍以 Kotlin `OrbitRepository` 为主路径；`crates/orbit-cmp-ffi` 是通往 `orbit-core`
的 FFI 桥探针（ADR 0017：`orbit-cmp-ffi`，JSON-over-JNI + C ABI；Android 与桌面 JVM
共用 JNI 符号，iOS 预留 `orbit_cmp_ffi_call/free`）：

```bash
# 构建原生库（JDK/NDK；产物落 build/ffi，不入库）
node scripts/build-ffi.mjs --android x86_64-linux-android
node scripts/build-ffi.mjs --desktop
# 桌面 JVM 探针单测（需 ORBIT_CMP_FFI_LIB 指向动态库；未设置时自动跳过）
ORBIT_CMP_FFI_LIB=build/ffi/desktop/orbit_cmp_ffi.dll ./gradlew :composeApp:desktopTest --tests "cn.wait.orbit.cmp.OrbitCoreFfiProbeTest"
```

## 性能设计

- 列表全部 `LazyColumn` + 稳定 key；统计热力图用 Canvas 单节点绘制（不给 371 个格子建组合节点）。
- 仓库用不可变快照 + Compose `mutableStateOf`；**写路径后台单飞合并落盘**（16ms 合批窗，同批多次勾选只写最后一次），
  派生索引（active/allActive/trash/project/taskById/openCount）以不可变对象 + `@Volatile` 整体发布、按业务列表引用复用（设置/主题写入不重建）；聚合视图排除归档项目任务。
- 搜索 300ms 防抖 + 每类 20 条上限（对齐 Flutter `globalSearch` 默认 limit，结果行 Lazy 虚拟化）；附件单任务 20 个/25MB、Android 缩略图 `inSampleSize` 降采样、冲突留档剥离附件。
- 图标运行期解析一次后缓存；玻璃由 Miuix `miuix-blur` 按绘制层采样（页头/底栏/FAB 同源兄弟节点；API<33 / 无 shader 回退实色面）。
- 启动/内存以模拟器 Release 实测为准（`perf-metrics/cmp-mobile.mjs`：第四十二轮复采冷启动 p50 **546ms**/p95 **917ms**、warm p50 **235ms**/p95 **882ms**、PSS 中位 **34.4MB**，区间约冷启 p50 0.5–2.0s、warm p50 0.2–1.0s、PSS 32–43MB；同机同脚本 Flutter x86_64 对照冷启 p50 **1369ms**/p95 **1777ms**、warm p50 **502ms**、PSS **89.9MB**，见 `$ab.sameDeviceAB`；阈值缺失/指标缺项 fail-closed exit 1，software-gpu 下 jank 记 null 并按门禁显式 SKIP，不伪造真机帧数据）；20k 纯逻辑探针（过滤/统计/JSON）纳入全量测试。
- 桌面性能记分板（第三十八轮）：`node ../../perf-metrics/cmp-scorecard.mjs --run --gate` 跑 1k/20k/100k 任务固定夹具并输出 `cmp-scorecard.json`；基线读数与 gates 存 `perf-metrics/cmp-scorecard-baselines.json`，fail-closed 防数量级回归。
- 快照 + 增量日志（第三十八轮）：生产存储支持日志的平台在单任务编辑时只追加一帧（20k 实测 355B，写放大 34,887×；原整库快照 12.4MB）；同序更新/首尾增删走增量，重排与恢复导入整库兜底；快照带序号、日志帧带 AAD，启动重放并修复坏尾，64 帧/256KB 自动压缩。
- **高阶检索与命令面板（第三十九轮）**：搜索页新增可组合查询语法——自由词/`"短语"`/`-排除词`、`project:名称`（含子项目）、`tag:名称`、`is:open|done`、`due:overdue|today|week|none`、`priority:>=N` / `p:N`、`has:reminder|attachment|subtask`；命中过滤显示可点删 chip 与「清除筛选」，未知项目/标签给出未命中提示，结果只高亮自由词；无操作符查询保持原三路全文搜索。新增全局命令面板（`Ctrl/Cmd+Shift+P` 或搜索页/宽屏导航轨入口）：模糊匹配与命中高亮、最近使用 6 项、命令/项目/最近任务分组、↑↓/Enter/Esc 与点击执行，并内置「快捷键与查询语法」帮助层。
- **宽屏主从工作区（第三十九轮）**：窗口按 Compact <840 / Medium 840–1199 / Expanded ≥1200 分级；Expanded 打开任务详情时左侧保留今天/列表/搜索/完成历史/日历/矩阵等主栏、右侧 360–480dp 嵌入详情（页头关闭钮、抢占布局保留导航轨与 FAB），点另一任务原地替换详情、返回/关闭收栏；主栏与详情用 `SaveableStateHolder` 跨缩窄/扩宽保持页面栈与滚动状态。任务行/图标按钮补指针 hover 与键盘 focus 环、页头动作行 48dp 热区；`Round39WideWorkspaceTest` 3 例 + `Round39AdaptiveLogicTest` 2 例 + 1200×800 浅/深色与 900×800 截图守卫。
- **增量运行时引擎（第三十九轮）**：搜索改为小写文档索引 + `updatedAt` 降序桶（命中 20 条提前结束，overlay 增量更新）；统计由增量累加器维护并按 revision + 年/日缓存摘要；列表投影/根装配摘要（底栏角标、每日摘要、桌面小组件）按 revision 做有界缓存并合并为一次扫描。`IncrementalJournal` v2 增加批量差分帧（共享字段列 + 短 id 编码 + 活动追加 + 重复任务派生项），2k 批量完成只追加 **2,881B** 单帧（20k 写放大 **4,299×**、100k **21,554×**），旧 v1 帧继续可读。
- 记分板 2.0（第三十九轮实测，Windows 11 / JDK 25）：100k 搜索热命中 **2.4ms**、编辑后 **3.2ms**（基线 56ms）；统计热命中 **0.001ms**、编辑后 **0.86ms**（基线 14.8ms）；列表投影缓存命中 **0.002ms**；100k 单条勾选 **4.4ms**、冷加载 **339ms**、堆 **117MB**；门禁阈值与实测见 `perf-metrics/cmp-scorecard-baselines.json`。

## 发版

```bash
node scripts/sync-version.mjs          # 从 apps/desktop-tauri/package.json 同步版本
node scripts/sync-version.mjs --check  # CI 校验
node scripts/parity-check.mjs          # 功能面静态对标（Compose + Miuix 全家桶依赖断言，禁 SaltUI/Material3）
node scripts/token-parity.mjs          # Miuix OS4 基线 + 功能色/间距/圆角/组件几何逐值校验（85 项）
node scripts/release-readiness.mjs --self-test # 发版就绪 + 负向自检（10 项精确变异）
node scripts/release-rollback.mjs --self-test  # 回滚清单校验/生成工具自检（18 项，含 beta 通道）
node scripts/beta-version.mjs --self-test      # 预览通道版本计算/改写/清单自检（14 项）
node ../../perf-metrics/cmp-mobile.mjs --self-test # 性能门禁自检（14 项 fail-closed）
node scripts/parity-report.mjs         # 生成 docs/对齐报告-CMP-YYYY-MM-DD.md（10 门禁）
```

**预览通道（第四十轮）**：`main` 命中路径推送由 `.github/workflows/mobile-cmp-beta.yml` 自动构建签名预览包
（`X.Y.(Z+1)-beta.<run>`，`versionCode` 保持 `+build`），滚动发布到 GitHub prerelease `cmp-beta`
（`Orbit-CMP_<ver>.apk` + `SHA256SUMS.cmp-beta` + `latest-cmp-beta.json`）；应用内「关于 → 更新通道」切到
「预览版」即可检查更新，切回「稳定版」只读正式 `latest-cmp.json`。缺失签名 Secrets 时工作流显式 SKIP，
不产出未签名 beta。预览回滚见 [docs/RELEASE.md](docs/RELEASE.md) §4.4。

完整流程（签名、分阶段灰度、回滚）见 [docs/RELEASE.md](docs/RELEASE.md)，功能差距见 [docs/PARITY.md](docs/PARITY.md)。

## 验证记录（2026-12-21 第三十四轮复核，本机）

| 项 | 证据 |
| --- | --- |
| 第五十七轮端到端可发布交付（2027-01-02） | 依赖最新线：Miuix 七模块 **0.9.5-rc08**（`deps-check --check` 13/13 `DEPS_LATEST_OK`）；云同步对齐 Flutter `43f2441`（冲突清空总数、间隔 0 回退、会话即时刷新、`runGate` 串行闸、改密云端备份回滚、短密码校验）；数据层审计修复 4 项（增量日志默认值差分、远端项目父级重映射、今天筛选半开窗口、复制子任务层级）；交互审计修复 2 项（确认弹层退场闸、桌面启动到期提醒送达）；新增 Round57 用例 17 例；全量 `desktopTest --rerun-tasks` **569/569（173 suites，0 fail / 0 skip，13m41s）**；14 项静态/发版门禁 ×2 全绿；`cmp-scorecard --run --gate` `SCORECARD_OK`（20k pinyinHitSpeedup **272.1×** / 100k **824.8×**）；Debug APK **20,968,092 B** / Release unsigned **4,246,460 B** / AAB **9,230,448 B** / desktop app **137,530,585 B（246 文件）** / MSI **73,613,740 B**；Release APK `aapt2` 复核 `cn.wait.orbit.cmp` / 0.1.5 / 11 / minSdk 26 / targetSdk 36；`parity-report` 14/14 → `docs/对齐报告-CMP-2027-01-02.md` |
| 第四十八轮端到端交付（2026-12-30） | 依赖最新线：Miuix **0.9.5-rc07**（7 模块同版本）+ 新增 `deps-check.mjs` 依赖新鲜度巡检（18 项自检、`--check` 13 项 `DEPS_LATEST_OK`、`parity-report` 14 项、夜间实跑、`release-readiness` 12 项）。交互 2：外观「触感反馈」总开关（`gateHapticFeedback` + `LocalHapticFeedback` 全链路门控）、页头双击回顶（`OrbitTopBarScrollBus`/`OrbitTopBarScrollEffect`，任务列表/侧栏/设置/搜索）、`scrollEndHaptic()` 滚动尽头触感。运行时 5.0：`HomeSummary` 直读 `StatsAccumulator` 直方图 O(1)（20k **14,125×** / 100k **18,275×**、编辑后 0.11/0.35ms）；`SearchPinyinCache` 字符/二元组 posting 候选剪枝（100k 命中 **972×**、多次实测 972–1,058×、索引 13.15MB/构建 385ms）；记分板 **166 条 gate**、`requiredMetrics` 110、自检 **27/27**；新增 `Round48FeatureTest` 3 + `Round48FeatureUiTest` 2 + `Round48RuntimeTest` 3 = 8 例；全量 `desktopTest --rerun-tasks` **509/509 ×2**（143 suites，0 fail / 0 skip，11m51s / 11m32s）；14 项静态/发版门禁 ×2 全绿；Debug APK **24,963,129 B** / Release unsigned **4,230,076 B** / desktop app **137,413,866 B（246 文件）**；`parity-report` 14/14 → `docs/对齐报告-CMP-2026-12-30.md`，满分验收矩阵 40/40 → `docs/满分验收矩阵-CMP-2026-12-30-round48.md` |
| 第四十六轮三线再跃升（2026-12-28） | 运行时 1000× 4.0：`TaskFilterIndex` 扩 status/favorite/myDay/openSubtask/startDay/updatedDay posting 与列表/条件/日历/提醒候选、`OrbitRepository` 新增日历/Logbook/保存筛选器/周回顾/提醒/关联索引接口与 `RelationIndex`、单任务写统一 `updateTaskInData`/`replaceTasksById`；记分板扩 27 指标 + 30 gate（共 **154 条**）`SCORECARD_OK`、自检 **23/23**：搜索命中 1,432×/10,197×、列表结构化未命中 712×/4,215×、保存筛选器 12,880×/22,078×、日历空区间 445×/2,389×、Logbook 7,973×/15,248×、提醒 20,594×/21,826×、关联 12,469×/50,326×，评论写 0.087/0.111ms、单勾选 0.232/1.029ms、写放大 10,652×/53,761×。功能覆盖 3.0：拼音/首字母全局搜索（`PinyinData.kt` 27648 码位/410 音节 + 按需 `SearchPinyinCache` + bigram 负向剪枝）、桌面列表键盘工作流（`ListKeyboard` + 光标/扩选/快捷键 + Esc 预拦截）、表格优先级/开始列（七列 640dp 横向滚动）、文本输入 5000 字/Ctrl+Enter、批量动作条 dismiss、保存筛选器删除撤销与空态。UI 表现力 4.0：`orbitTransition<T>` + 减弱动态合规（划线/星标/Chip/进度/折叠卡/Toast/pager/日历）、拖拽 `dragLiftScale` 统一、Chip/ActionRow/月历/命令面板/Toast/FAB/滑动行无障碍语义、`OrbitEmptyState compact` 统一空态、全路径 `performOrbitHaptic`（`HapticPolicy` 14 动作）与 `style-check` 裸触感零基线。新增 `Round46Runtime/Feature/FeatureUi/Expression/ExpressionUi*` 5 类 15 例；全量 `desktopTest --rerun-tasks` **494/494 ×2**（138 suites，0 fail/0 skip，9m19s/9m01s）；Debug APK **20,547,066 B** / Release unsigned **4,197,533 B** / desktop app **136,557,095 B（247 文件）**；10 项门禁 ×2 全绿，`parity-report` 10/10 → `docs/对齐报告-CMP-2026-12-28.md`，满分验收矩阵 48/48 → `docs/满分验收矩阵-CMP-2026-12-28-round46.md` |
| 第四十五轮三线再跃升（2026-12-28） | 运行时 1000× 3.0：`TaskFilterIndex` 结构化/关键词倒排剪枝（结构化未命中 13,441×/76,396×、关键词未命中 5,576×/14,494×）、`StatsAccumulator` 摘要直方图（4,001×/18,422×）、`DerivedIndexes` 定位表与 `SearchIndex` 桶定位提示（100k 单任务勾选 8.5→1.47ms）；记分板扩 19 条 gate（共 124 条）`SCORECARD_OK`、自检 14/14。功能覆盖 2.0：搜索 2.0（`recentSearches` 持久化/清洗/最近列表/7 个快捷筛选 chips/结果计数）、矩阵多选与四视图统一批量条、列表筛选关键词输入。UI 表现力 3.0：`orbitItemMotion` 统一列表项动效 + contentType、`rememberCompletionFlash` 四类行复用、`orbitPressHighlight` 覆盖、`HapticPolicy` 策略接入。新增 `Round45Runtime/Feature/Expression*` 5 个测试类 12 例；全量 `desktopTest --rerun-tasks` **479/479 ×2**（133 suites，0 fail/0 skip，17m32s/15m28s）；Debug APK **20,542,470 B** / Release unsigned **4,148,381 B** / desktop app **136,381,775 B（247 文件）**；10 项门禁 ×2 全绿，`parity-report` 10/10 → `docs/对齐报告-CMP-2026-12-28.md`，满分验收矩阵 40/40 |
| 第四十四轮三线跃升（2026-12-27） | 运行时 1000×：搜索二元组倒排剪枝 + 结构变更日期桶增量 + 热路径单槽快路径；`SCORECARD_OK`（20k `searchMissSpeedup` **5,309×** / `filterWarmSpeedup` **5,995×**、100k **21,381×** / **22,554×**；100k 结构变更新建 8.2ms / 软删 37.5ms / 恢复 41.8ms；写放大 ≥1000× 保持）；功能覆盖：批量复制、搜索行内完成/删除/长按菜单、命令面板 31 条 + 最近命令持久化；UI 表现力：方向感知揭示（列表视图档/日历翻页切档）、完成行闪退与勾选弹跳、`MotionDirection`/`CompletionFeedback` 纯函数；新增 Round44 五个测试类 14 例，全量 `desktopTest --rerun-tasks` **467/467 ×2**（128 suites，0 fail/0 skip）；Debug APK **20,606,888 B** / Release unsigned **4,131,997 B** / desktop app **136,312,932 B**；10 项门禁全绿，`parity-report` 10/10 → `docs/对齐报告-CMP-2026-12-27.md` |
| 第四十二轮端到端可发布交付（2026-12-26） | 参考开源交互升级（共享元素来源键+行底色、按压高光 `PressHighlight`、设置项搜索 `SettingsSearch`）；功能复核（Flutter 35 路由 / 35 页面 / 6 弹层 → CMP 0 未登记缺口）；依赖复核 kotlinx-datetime **0.9.0 → 0.9.1**；**`desktopTest` 447/447 ×2**（122 suites，0 fail / 0 skip，7m40s / 7m39s）；`cmp-scorecard --run --gate` `SCORECARD_OK`（20k 单编辑 361B / **34,308.09×**、100k **172,014.18×**、2k 批量 2,881B / 4,298.93× 与 21,554.02×）；模拟器同机同脚本 A/B：CMP 冷启 p50 **546ms** / p95 **917ms**、热启 p50 **235ms** / p95 **882ms**、PSS 中位 **34.4MB**；Flutter x86_64 split 经 pub get 解析重建（39,968,863 B）成功启动：冷启 p50 **1369ms** / p95 **1777ms**、热启 p50 **502ms** / p95 **2213ms**、PSS **89.9MB**；jank 两端 software-gpu SKIP；Debug APK **20,296,515 B** / Release unsigned **4,131,997 B** / AAB **8,944,155 B** / desktop app **136,263,082 B**；Release `aapt2` 确认 `cn.wait.orbit.cmp` / 0.1.5 / 11 / targetSdk 36；10 项门禁 ×2 全 0，`parity-report` **10/10** → `docs/对齐报告-CMP-2026-12-26.md` |
| 第四十轮可发布终验（2026-12-25） | Miuix 原生导航与转场（`miuix-nav 0.9.5-rc06`：`NavDisplay` + `MiuixDefault`/`expansion` + 预测返回/侧滑返回 + 卡片展开 + 减弱动态直落 + JVM 21）；应用内更新双通道 + `beta-version.mjs` + `mobile-cmp-beta.yml`（滚动 prerelease `cmp-beta`）+ `release-rollback --tag cmp-beta`；**`desktopTest` 423/423**（113 suites，0 fail/0 skip，10m32s）；`cmp-scorecard --run --gate` `SCORECARD_OK`（20k 单编辑 361B / **34,307.98×**、100k **172,014.07×**、2k 批量 2,881B / 4,298.92× 与 21,554.00×）；Debug APK **20,527,225 B** / Release unsigned **4,115,613 B** / AAB **8,893,930 B** / desktop app **136,182,494 B**；Release APK `aapt2` 确认 `cn.wait.orbit.cmp` / 0.1.5 / 11 / targetSdk 36；10 项门禁全 0，`parity-report` **10/10** → `docs/对齐报告-CMP-2026-12-25.md`；边界：MSI 本机 zh-CN WiX 本地化限制（CI en-US 构建）、无 adb 设备、真实签名 beta 需仓库 Secrets |
| 第三十四轮交互与数据语义收口（2026-12-21） | 表单编辑提醒只定位首条并保留其余提醒、快速添加纯触发词拒绝空标题/分享回退原文、编辑态隐藏标签/子任务保留原任务树；列表关键词含描述/标题码元序/计划内时刻排序/保存筛选器毫秒边界/活动回退/截止文案零点；项目编辑缺失态与空名校验/当前页签重按回根/拖拽按可见未完成序列/详情缺失任务空态；Rust core CSV 导入 labels+percent_done（标签自动建复用并关联）、CMP 小数进度/空行跳过/CR 转义、ICS UID `@orbit`/空描述/午夜归一与 core 同形 DUE；小组件 7 行、回收站自定义保留值、清理过期两段 3s 时停、自定义主题色显示、重复编辑器「下次」预览、详情提醒相对时间/重复徽标/预设编辑。**`desktopTest` 349/349 ×2**（4m41s / 4m47s，0 fail/0 skip，95 XML）；静态门禁 10 项全 0 + `bump:check` 0.1.5；Rust `csv_import` 28/28、`cmp_backup_interop` 2/2、changelog 2/2、`cargo fmt --check`；Debug APK **20,255,835 B** / Release unsigned **3,951,500 B** / AAB **8,478,134 B** / 调试签名 Release **3,994,179 B** / desktop app **135,007,948 B（242 文件）** / MSI **71,229,071 B**；模拟器 `--gate --allow-jank-skip --expect-version 0.1.5 --expect-code 11 --record`：冷启 p50 **1076ms** / p95 **1883ms**、热启 p50 **279ms** / p95 **1026ms**、PSS 中位 **33.5MB**、jank software-gpu `null` SKIP；截图 `r34-final-today.png` 目检通过 |
| 第三十三轮数据语义对齐（2026-12-21） | 对齐 core 完成/重复任务提醒生命周期：完成实例清空提醒（仅下一实例继承平移副本）、`dueReminders` 过滤已完成僵尸行、`ToggleResult.task` 返回完成态；下一实例只克隆 core 同口径字段（不复制标签/附件，嵌套子任务 `parentId` 全量重映射，子任务标题重置完成态）；Orbit CSV 导入解析 `percent_done` 并落库（14 列导出往返保留进度）；新增/扩展 `FeatureTests` / `CsvImportTest` 断言，**`desktopTest` 331/331 ×2**（0 fail / 0 skip）；Debug APK **19,673,228 B** / Release unsigned **3,951,064 B** / AAB **8,473,392 B** / 调试签名 Release **3,994,179 B** / desktop app **134,997,383 B（242 文件）** / MSI **71,216,785 B**；Rust `cmp_backup_interop` 2/2 + changelog 2/2、`release-consistency.test.ts` 12/12；隔离模拟器 `--gate --allow-jank-skip --expect-version 0.1.5 --expect-code 11 --record` 通过：冷启 p50 **736ms** / p95 **943ms**、热启 p50 **304ms** / p95 **993ms**、PSS 中位 **36.0MB**、jank software-gpu `null` SKIP；静态门禁 9/9 + `bump:check` 全 0；`docs/对齐报告-CMP-2026-12-21.md` 9/9 通过；截图 `r33-final-today.png` 目检通过 |
| 第三十二轮可发布终验（2026-12-21） | **纯 Miuix OS4 + 去 SaltUI**：Miuix 0.9.5-rc06 全家桶为唯一 UI 栈，ADR 0020；软件 GPU/模拟器回退实色玻璃（修复 SwiftShader `Shader compilation error 'w' : memory exhausted` 启动慢帧）；**版本 0.1.5**（versionCode 11 / build 11）三处日志同源；**`desktopTest` 330/330 ×2**（5m43s / 5m38s，0 fail / 0 skip）；Debug APK **20,105,399 B** / Release unsigned **3,951,064 B** / AAB **8,473,357 B** / 调试签名 Release **3,994,179 B** / desktop app **134,996,709 B（242 文件）** / MSI **71,220,881 B**；Rust `cmp_backup_interop` 2/2 + changelog 2/2、`release-consistency.test.ts` 12/12；模拟器 `--gate --allow-jank-skip --expect-version 0.1.5 --expect-code 11 --record`：冷启 p50 **1126ms** / p95 **1761ms**、热启 p50 **374ms** / p95 **588ms**、PSS 中位 **33.4MB**、jank software-gpu `null` SKIP；静态门禁 9 项 + `bump:check` 全 0；截图 `r32-final-today.png` 目检通过 |
| 第三十轮 OFS2 备份互通 + 对齐/门禁收口（2026-12-20） | **OFS2 v2 双向互通**：`CoreBackupCodec` 11 表映射 + PBKDF2 600k/分帧 AES-GCM/帧序号 AAD + `end` 后 CMP 扩展帧无损往返；旧 JSON 信封读兼容；跨语言夹具 `fixtures/cross-shell/{core_v2_backup,cmp_core_v2_backup}.orfullsync.b64` + Rust `cmp_backup_interop` 2/2；**UI/数据**：搜索三态、日期选择器日/月/年+节假日、保存筛选器自定义天数、已完成左滑「恢复」、日历描述标记、活动流 30/100 分页+格式化、子对象变更回写父任务 updatedAt、云合并远端 ID 重映射、CSV 只匹配存活项、统计/快速解析/项目回顾排序修正；**门禁**：style-check 先扫描后判定+覆盖全生产源集、cmp-mobile 阈值缺失 exit1/自检 10 项/`--record` 防污染、version-monotonic fail-closed、预发布版本支持、ktlint 覆盖 desktopApp、rollback 11 项、工作流补自检/双跑/versionCode/latest.json 等待/dry-run 不误拦；`desktopTest` **318/318 ×2**（4m39s / 4m18s，0 fail/0 skip）；Debug APK **35,264,798 B** / Release unsigned **4,061,571 B** / AAB **8,374,144 B** / desktop app **147,477,451 B**（254 文件）/ MSI **82,958,050 B**；模拟器 Release：冷启动 p50 **964ms** / p95 **1200ms**、热启动 p50 **570ms**、PSS **37.1MB**、jank software-gpu `null` SKIP（`--gate --allow-jank-skip --record` 通过）；静态门禁 10 项 + `pnpm bump:check` 全 0 |
| 第二十九轮可发布终局（2026-12-20） | 日期敏感测试修复 + `activity-compose 1.13.1`；派生索引 `@Volatile` 单对象发布 + 按业务列表引用复用、看板/日历/保存筛选器单遍、列表修订号键；审计 8 项 P1 清零（重复完成派生/表单重复字段/归档项目排除/推迟动作时刻/同步业务写序号+前后台强制/回收站 TTL 自动清理/磁贴 context/CSV BOM+core 毫秒日期+ICS 完成态时区+同步凭据剥离+云端备份隔离+文案）与 P2（平台能力门控、摘要精确闹钟、小组件排序/整行点击、通知关闭记历史）；新增 `release-rollback.mjs`（9 项自检）并接入 9 门禁；性能探针 fail-closed + warmStart/设备指纹/自检 9 项；`desktopTest` **305/305 ×2**；Debug **35,264,798 B** / Release unsigned **4,028,803 B** / AAB **8,273,821 B** / desktop app **147,376,434 B**（254 文件）；模拟器 Release：冷启动 p50 **1535ms** / p95 **2323ms**、热启动 p50 **587ms** / p95 **1133ms**、PSS **39.7MB**，jank software-gpu `null` SKIP（默认 `--gate` 实测 exit 2 SKIP，`--gate --allow-jank-skip --record` 通过）；静态门禁 9/9 全 0，Rust CSV 解析测试通过 |
| 第二十八轮剩余体验细项清零 | 批量九动作/双向派生/改期四档；计划内折叠持久化+行动画+已完成卡动画；议程自动定位今天；项目编辑四张预览卡+页头 ⋮；分享文本直建任务 + 通知完成/推迟后台广播队列；关于页 5 版本 63 条日志 + 28 组件 + Apache/MIT/ISC 全文 + 搜索；跨段拖拽 + 实时预览；列表/表格/看板/四象限窗口化加载更多；`desktopTest` **296/296 ×2**（3m00s / 2m53s）；Debug APK **28,199,465 B** / Release unsigned **4,028,803 B** / AAB **8,263,511 B** / desktop app **147,357,223 B**（254 文件）；模拟器 Release 性能冷启动 p50 **1273ms** / p95 **1550ms** / PSS **32.2MB**（Flutter 参照 2.31–4.59s / 90–97MB），`cmp-mobile.mjs --gate --record` 通过；静态门禁 8/8 全 0，PARITY §二仅余 iOS/桌面平台边界 |
| 第二十七轮 Flutter 1:1 回归 + SaltUI 融合 + 最新依赖 | Gradle 9.9.4 / Miuix 0.9.5-rc06 / Ktor 3.6.3 / datetime 0.9.0 / fragment 1.9.2；回退 Apple 风格、恢复 Flutter v2 token 并新增 `token-parity.mjs`（118/118）；SaltUI `RoundedColumn` 分组卡 + `ripple` 按压 + `Switcher`；今天页签统一 `TaskListScreen`（逾期置顶/已完成折叠卡/筛选弹层/完整表单 NLP 与重复编辑器/跨模块返回历史）；第三批清零同步改密重传回滚/CSV 跨端/详情行内/日历收周条与时间轴比例/拖拽预览/同步账本/性能热路径/发版门禁；`desktopTest` **282/282 ×2**（8m22s / 9m29s）；Debug APK **27,169,230 B** / Release unsigned **3,996,007 B** / AAB **8,183,231 B** / desktop app **147,261,946 B**（254 文件）；模拟器性能冷启动 p50 **1572ms** / p95 **2683ms** / PSS **39.9MB**（Flutter 参照 2.31–4.59s / 90–97MB；p50/PSS 优于参照，p95 在参照区间内，jank software-gpu SKIP），`cmp-mobile.mjs --gate --record` 通过；静态门禁全 0 |
| 第二十六轮恢复 SaltUI | 依赖 `salt-ui 3.1.0` + `miuix-ui/miuix-blur 0.9.4`；`OrbitSaltTheme` + SaltUI `Switcher`；`desktopTest` **265/265**（0 fail / 0 skip，本机 20m06s；较慢为测试时钟等待 SaltUI 开关弹簧，CI 超时 45m 内）；Debug APK **26,051,996 B** / Release **3,889,785 B**；desktop app **144,978,748 B**（252 文件）；`OrbitGlassTest` 玻璃仍 Miuix `miuix-blur`；`SettingsSubpagesParityTest` 开源清单含 SaltUI；全部静态门禁 + `parity-report` 全 0；ADR 0019 入库；截图 `25-backup-top.png` 复核 SaltUI 开关形态 |
| 第二十五轮备份与恢复页 1:1 | `FullBackupTest` 8 例 + `BackupSchedulerTest` 6 例 + `Round25BackupUiTest` 3 例全绿；`desktopTest` **265/265 ×2**（0 fail / 0 skip）；`sync-version` / `version-monotonic` / `parity-check` / `style-check` / `ktlint` / `release-log` / `release-readiness --self-test` / `parity-report` / `bump:check` 全 0；离屏截图 `25-backup-top.png` / `25-backup-auto.png` / `25-backup-restore-preview.png` 目检 |
| 第二十四轮功能长尾 | 快捷视图计数/重复任务/筛选器/NLP/提醒档/长按菜单/表单/日历/垃圾箱/统计/分诊/空态/周回顾收口；`Round24LogicTest` 5 例 + `Round24ParityTest` 3 例 + `SavedFilterConditionsTest` 5 例 + `ReminderPresetsTest` 4 例 + `QuickParseVectorsTest` 54 向量全绿；终验并入第二十五轮结果 |
| 桌面编译 | `:composeApp:compileKotlinDesktop` BUILD SUCCESSFUL（CMP 1.13 / Kotlin 2.5.0 / AGP 9.5.3；JDK 25） |
| 第二十三轮设置子页 + 弹层层栈 + 测试数据页 | `DevSeedAndHolidayTest` 3 例 + `SettingsSubpagesParityTest` 6 例全绿；`desktopTest` **236/236 ×2**（2m55s / 3m24s，0 fail / 0 skip）；Debug **17,752,182 B** / Release **3,635,603 B**；`:desktopApp:createDistributable` 成功；`sync-version` / `version-monotonic` / `parity-check` / `style-check`（35/95 文件 0 裸 hex）/ `ktlint`（基线随新源集重建后 `KTLINT_OK`）/ `release-log` / `release-readiness --self-test` / `parity-report` 全 0 |
| 第二十二轮纯 Miuix + 设置数据卡 + 发版门禁 | 依赖仅 Compose + Miuix（`miuix-ui` + `miuix-blur 0.9.4`，SaltUI 清零）；`OrbitGlassTest` 4 例 + `MaintenanceTest` 3 例 + `SettingsDataCardsTest` 全绿；`desktopTest` **227/227 ×2**；Debug **18,384,209 B** / Release **3,602,835 B**；desktop app **126MB** / MSI **67,689,162 B**；`release-readiness --self-test` 负向检出 2 项、`parity-report` 7/7 通过；截图 `19-settings-data-cards.png`/`probe-miuix-glass.png` |
| 历史：第十四轮玻璃壳层（第二十二轮已迁 Miuix） | `OrbitGlass.kt` 接 SaltUI `GlassSource`/`Modifier.glass`（Haze）；底栏/FAB 玻璃实时采样，内容铺底；`OrbitGlassTest` 3 例（栏区像素标准差 > 8、底栏/FAB 几何、OS4 页头居中）；模拟器截图 `android-round14-today-final.png`/`android-round14-sidebar.png`/`android-round14-stats.png` 复核 |
| 第十五轮 UI 对齐 | Flutter 参考包 x86_64 release 38.1MB 在同模拟器运行并截图（`flutter-round15-*.png`）；`OrbitTaskRowTest` 2 例（卡片分段枚举、右列截止短标签+双开关回调）；`OrbitGlassTest` 4 例（含非 OS4 页头 16/64 起点）；`01-today`/`02-sidebar`/`android-round15-today.png` 目检通过 |
| 第十六轮启动/侧栏/四象限 | 玻璃切 `GlassEffect.Blur` + 启动门控异步化后模拟器冷启动 **1.42–3.09s 全部成功**（异步门控后 6 次 1.42–2.46s、最终构建 6 次 COLD 1.69–3.09s 中位 2.57s；原 4.33–9.41s + 1 次 timeout）；`SidebarParityTest` 2 例（功能卡 4 行/项目卡把手/未分组独立卡/重排落 `sortOrder`）+ `MatrixParityTest` 2 例（空矩阵 2×2 无整页滚动/勾选/星标）；`OrbitGlassTest` 4 例仍绿；模拟器截图 `android-r16-sidebar.png`/`android-r16-matrix.png` 目检 |
| 第十七轮看板/表格 | `ViewModesParityTest` 1 例（看板状态三列常驻、按截止日期五桶、表格五列头、视图/分组持久化落库、表格星标 +1）；模拟器截图 `android-r17-board.png`/`android-r17-board-due.png`/`android-r17-table.png` 目检（修复表头 64dp 占位与行同宽对齐问题）；`desktopTest **221/221 ×2**` |
| 第十八/十九轮 | `ViewModesParityTest` 补列表矩阵与搜索链路；搜索/空态/快速添加/设置主页对齐 Flutter（`android-r19-settings*.png`/`android-r19-quickadd.png` 目检）；ktlint 1.6.0 门禁接入（`KTLINT_OK`，基线 182 文件）；`desktopTest **222/222 ×2**`，Debug **25,835,458 B** / Release **3,979,266 B** |
| 第二十轮页头玻璃/iOS | 35 处页头迁 `OrbitGlassHeaderPage`（源与页头兄弟节点，Haze 实时采样；模拟器 `android-r20-header-glass.png` 侧栏滚动目检）；iOS 6 个平台实际文件经 `kotlinc-native -target ios_simulator_arm64 -produce library` 类型检查通过；新增 WidgetKit Swift 扩展源码/entitlements/前台通知 delegate；`desktopTest **222/222 ×2**`，Debug **25,839,601 B** / Release **3,979,266 B**，`KTLINT_OK`（基线重建） |
| 第二十一轮 Rust FFI 探针 | `crates/orbit-cmp-ffi`（JSON-over-JNI + C ABI）Rust 单测 **3/3**；Android x86_64 `.so` **24,361,696 B**（ELF Android 26/NDK r29）+ Windows DLL **11,262,976 B** 均含 JNI/C 符号；Kotlin `OrbitCoreFfiProbeTest` 挂 `ORBIT_CMP_FFI_LIB` 实跑通过（1.24s）；`desktopTest **223/223 ×2**`，Debug **25,839,601 B** / Release **3,979,266 B**；六门禁 0 |
| 单测 | `:composeApp:desktopTest` **236/236 通过 ×2**（第十四至二十三轮新增 `OrbitGlassTest` 4 例 + `OrbitTaskRowTest` 2 例 + `SidebarParityTest` 2 例 + `MatrixParityTest` 2 例 + `ViewModesParityTest` 2 例 + `MaintenanceTest` 3 例 + `SettingsDataCardsTest` 1 例 + `DevSeedAndHolidayTest` 3 例 + `SettingsSubpagesParityTest` 6 例；前序覆盖删除墓碑/摘要正文/搜索排序/日期/NLP/筛选/统计/仓库/加密/导入导出/合并/冲突/S3/自动备份/日历/农历/节假日/WebDAV/通知历史/附件/容量/周回顾/排程/解锁门） |
| 第十轮功能 | 项目树折叠/横滑改层级（`ProjectTreeTest`）、年视图横向翻年/干支生肖、时间轴车道/项目色、模板编辑/备注/子任务、日历横滑翻月/长按新建/圆点改期、图片拍照与待挂图管理、同步调度/超时/TLS/断开、自动备份云镜像、节假日按年补更、回收站滑动恢复/彻底删除 |
| 规划今天 | 时间轴建议 + 未排入原因 + 超载警示；勾选应用写 `startDate + startTime + myDayDate`（不改 `dueDate`），撤销回写 prev 快照；作息钳制与持久化有仓库用例，弹层选档/应用链路有 `PlanDaySheetTest` |
| 导入预设 | Orbit/Todoist/TickTick/ICS 四档；CSV 引号/BOM、ICS 续行/转义、预览统计与跳过原因；`CsvImportTest` 8 例 + `CsvImportSheetTest` 1 例；ICS 导出优先级/DTSTART/CATEGORIES 修正后可往返 |
| 安全 | `allowBackup=false` + `fullBackupContent=false` + `dataExtractionRules` 全量排除；APK manifest 与 parity-check 双断言 |
| S3 备份历史 | `ListObjectsV2`（SigV4 query 签名 + XML 解析 + 分页游标）；假服务用例验证历史倒序与指定 key 恢复 |
| 应用内更新 | 关于页「检查更新」：模拟器实测 `latest.json` 拉取 + 版本比较 + 「已是最新版本（0.1.4）」轻提示；下载/FileProvider 安装链路已编码，待发布更高版本后真机复验 |
| 性能门禁 | `perf-metrics/cmp-mobile.mjs --gate --allow-jank-skip --record` 通过：Release 冷启动 p50 **1535ms** / p95 **2323ms**、热启动 p50 **587ms** / p95 **1133ms**、PSS **39.7MB**（无头 swiftshader，已回写 `measured` 与设备/GPU/版本指纹）；jank 5 场景 software-gpu 记 `null`，默认 `--gate` 实测 exit 2 SKIP（不伪报通过） |
| UI token/a11y | `scripts/style-check.mjs`：36/151 文件，0 裸 hex / 5 白 / 1 黑 / 0 裸 Duration / 0 println / 0 TODO / 0 Material；`OrbitA11yTest` 48dp；快速添加弹层关闭后输入焦点回归 |
| 弹层 | `OrbitSheet` 承载 Miuix `OverlayBottomSheet`（根 `Miuix Scaffold` 提供宿主）：原生遮罩/folme 弹簧/拖拽下滑/返回键；离屏截图 `01a-quick-add-sheet` 验证拖拽柄与 16dp 横向留白（ADR 0016） |
| 跨端契约 | `fixtures/cross-shell/` + `TaskBridgeMapperTest`；ADR 0014 明确 Kotlin 仓库与 Rust 核心边界 |
| 桌面真实会话 | Windows 真实会话启动并截图（今天页，`docs/screenshots/cmp/desktop-session-2026-12-14.png`，本机 gitignore），不再只依赖离屏渲染 |
| Android | 第二十二轮 `assembleDebug` **18,384,209 B** / `assembleRelease` **3,602,835 B**（R8/lintVital 通过）；`aapt2 badging` 复核 minSdk **26**/versionName 0.1.4/versionCode 10；Debug 安装冷启动 3 次 COLD **2.996–3.783s** 全部 ok、无 FATAL；历史第二十轮 Release 6 次 COLD 1.69–3.09s 中位 2.57s、PSS 31–39MB vs Flutter 90–97MB |
| 桌面 | 第二十二轮 `:desktopApp:createDistributable` 成功（app 目录 **126MB**，runtime JDK 25）；`:desktopApp:packageMsi` 产出 **Orbit CMP-0.1.4.msi 67,689,162 B**（jpackage + WiX 3.11，WiX 解压到 `$GRADLE_USER_HOME/compose-jb/wix311` + `WIX_PATH`；与 Tauri 桌面壳同名会互相覆盖，故独立命名） |
| UI 验收 | 离屏 **21 张**（今天/清单/日历四档/统计/设置/外观/备份/云同步 S3/详情/看板/表格/分诊/快速添加 + 编辑操作/诊断/存储清理/更新日志/版本明细）+ Android 模拟器：今天/更多/快速添加面板截图 |
| 交互链路 | 右滑完成、快速添加 NLP、看板/表格切换、日历四档切换、分诊空态、附件预览开关、重复编辑器、分诊撤销均自动化/模拟器断言 |
| 同步 | WebDAV + S3 假服务双向合并（远端密文断言、SigV4 scope 断言）；AWS 官方向量签名校验；同步口令只存校验器（`SyncCryptoTest`） |
| 加密备份 | `.orfullsync` OFS2 v2 导出/预览/覆盖恢复、错误口令/篡改/截断/弱 KDF 拒绝、跨设备同口令恢复、11 表映射与 CMP 扩展帧无损往返（`CoreBackupInteropTest` / `CoreBackupFixtureTest`）；Rust core 直接导入 CMP 夹具（`cmp_backup_interop`）；云端 WebDAV/S3 同时列出两端备份 + latest 槽 |
| Android 小组件 | RemoteViews 今日截止/逾期 7 行 + 勾选广播入队 + 回前台落库（`WidgetSnapshotTest`）；磁贴副标题计数与「今天」跳转 |
| 自动备份 | 六档排期纯函数断言 + 加密信封恢复（主密码）；本机产出备份文件并从列表恢复 |
| 生物识别 | Android BiometricPrompt + Keystore 编译/打包通过；真机指纹待人工验收 |
| Android 加密 | 模拟器实测：开启加密 → 重启出现解锁门 → 错误密码提示 → 正确密码进入 |
| Android 提醒 | `dumpsys alarm` 确认 `cn.wait.orbit.cmp/.core.platform.ReminderReceiver` RTC_WAKEUP 已注册 |
| 20k 性能 | 过滤排序 **7ms** / 统计 22ms / JSON 编码 27ms·解码 25ms / 堆 32MB（后台合并落盘 + 派生索引缓存后） |
| Flutter A/B | 同机同脚本（2026-12-26，`Pixel_9_Pro_XL` → `sdk_gphone16k_x86_64` API 37 / 16KB / SwiftShader，空库）：CMP Release **4,131,997 B** 冷启 p50 **546ms** / p95 **917ms**、热启 p50 **235ms**、PSS **34.4MB** vs Flutter x86_64 split **39,968,863 B**（Flutter 3.50.2，经 pub get 解析重建，`pubspec.lock` 已还原）冷启 p50 **1369ms** / p95 **1777ms**、热启 p50 **502ms**、PSS **89.9MB**；CMP 冷启 p50 快 60.1%、PSS 低 61.7%；jank 两端 software-gpu `null`；原锁版 Flutter 构建 39,884,904 B 在同模拟器启动即 `libflutter.so` SIGSEGV（16KB 模拟器对依赖/环境敏感，保留边界）；universal APK 95,658,288 B / per-ABI 30.9–38.0MB 为旧记录；完整 runs/指纹/校验和见 `perf-metrics/cmp-mobile-baselines.json#$ab.sameDeviceAB` |

> 结论（第二十二轮）：依赖收敛为纯 Compose + Miuix，玻璃/开关改 Miuix 原生（`miuix-blur`/`Switch`），
> 设置主页补齐全量数据操作三卡，新增发版就绪与对标报告门禁；227 例双跑、双 APK、桌面 app/MSI 全绿。
> 遗留边界保持为 Rust 全量业务桥（ADR 0014/0017）、iOS 完整链接/Xcode（需 macOS）、商店灰度账号动作与设置子页细项。
>
> 结论：第九轮以「数据安全 + 用户体验」为主轴：修复损坏文件被种子覆盖与后台合批失效，
> 导入改后台任务（进度/取消），补齐提醒编辑/持续间隔、完整重复规则、任务关联、
> 计划内四组、统计双段、Markdown 描述、任意时分、云端备份列表、列表显示偏好等；
> 同时对齐 Android Manifest 恢复动作、扩展静态审计并把 iOS/多平台桌面产物接入发版链。
> desktopTest 200/200（连跑两遍）、Debug/Release APK、parity/style/version/release-log/version-monotonic 门禁全绿。
> 剩余为日历月交互、时间轴细节、项目树、模板编辑、同步/备份高级设置、节假日管理、
> 图片管理、年视图与 iOS 平台能力，逐条见 `docs/PARITY.md` §二。

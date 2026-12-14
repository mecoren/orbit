# 循迹 Orbit · Compose Multiplatform 移动端

用 **Compose Multiplatform 1.13.0 + Miuix UI 0.9.4** 复刻 Orbit Flutter 移动端的原生多平台实现。
业务口径、版式、色彩 token 与 `apps/mobile`（Flutter）逐值对齐；数据层暂时为 Kotlin 本地仓库
（JSON 持久化），FRB/Rust 核心桥接见 `docs/PARITY.md` 的差距表。

## 技术栈（2026-12 稳定矩阵）

| 组件 | 版本 | 说明 |
| --- | --- | --- |
| Kotlin | 2.4.21 | KMP + Compose 编译器 |
| Compose Multiplatform | **1.13.0** | 最新稳定线（Android / Desktop JVM / iOS ARM64） |
| Miuix UI | **0.9.4** | 最新稳定版（0.9.5 仅 RC），唯一 UI 组件来源 |
| Gradle / AGP | 9.8.1 / **9.5.3** | AGP 9 新 KMP 库插件（`androidLibrary` + 独立应用壳） |
| Ktor | 3.6.2 | WebDAV 同步 / 节假日更新 |
| cryptography-kotlin | 0.6.0 | AES-256-GCM + PBKDF2（JDK/Apple provider） |
| kotlinx-datetime | 0.8.0 | 本地日界日期运算 |
| kotlinx-serialization | 1.13.0 | 本机 JSON 持久化 |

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
│   ├── src/commonTest/            29 个纯逻辑/仓库/加密/同步单测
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

# 单测（逻辑/仓库/加密/同步/UI，86 例）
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

## 已实现功能

- **视图**：今天（逾期/今天/进度线/轻提示撤销）、我的一天、计划内、近 7 天、全部/未完成/已完成/收藏/无日期；**今日上下文条**（今日已达成 + 每日容量超载提示）。
- **清单 / 列表**：9 个快捷视图、项目树、**看板（状态/优先级/项目分组）**、**表格**、多选批量。
- **筛选器**：条件构建器（状态/优先级/项目/标签/截止「N 天内」或绝对区间/创建/完成/收藏/我的一天/提醒/附件）+ 保存/编辑/应用。
- **周回顾**：三步向导（逾期/无日期/停滞），行内顺延/排期/唤醒/跳过与整组顺延；回顾中心可对项目直接开始回顾。
- **分诊**：收件箱一次一卡，归项目/定优先级/改日期/清日期/删除/跳过，全部带撤销。
- **日历**：月历 / 周 / 议程 / 时间轴四档（今日/选中/**农历+节气**/**休班标记**）、按日分组任务列表、24h 时段轴（1/3/7/14 天，长按拖拽 15 分钟吸附改期）、年视图；内置 2025–2026 节假日并可联网更新。
- **四象限 / 统计**：艾森豪威尔 2×2；5 概览 + 连续完成 + Canvas 年热力图 + 三类分布。
- **任务**：详情（标题/描述/优先级/状态/开始/截止/时长/进度/重复/项目/标签/子任务树/提醒/评论/活动/**附件**）、复制、软删；
  子任务支持加子级/提顶层/转独立任务/级联删除；图片附件缩略图与全屏预览。
- **快速添加**：输入 + 8 档可配置工具栏（日期/提醒/优先级/标签/项目/图片/模板/全屏）+ 更多菜单 + 发送；
  任意日期/提醒时刻、多图待挂、模板预填、全屏完整表单；NLP 兼容 `!1-!5`、今晚/明晚、上午/下午 X点、半小时、每周X。
- **交互**：**左滑完成、右滑顺延明天、手动排序拖拽手柄**、长按操作、批量选择（完成/删除/优先级/改期/移项目/
  加标签/状态/我的一天/收藏）、状态与标签筛选、逾期整组顺延、顶部轻提示撤销。
- **加密**：主密码（PBKDF2 600k）→ AES-256-GCM 全库加密存储；启动解锁门；开启/修改/关闭；Android 指纹解锁（Keystore 保存主密码）。
- **云同步**：WebDAV / S3（含阿里云 OSS）单文件同步 + 同步口令端到端加密（AES-GCM / PBKDF2 210k），按 uuid 合并、远端密文校验，含本地假服务集成测试；真并发冲突本地留档，可恢复败方版本/忽略。
- **备份 / 导入导出**：JSON 全量（含附件 base64）、CSV 追加、ICS(VTODO)；Android SAF / 桌面文件对话框；**自动备份**六档频率（加密库写主密码可解信封，保留 10 份或仅 1 份，可恢复）。
- **提醒**：Android AlarmManager 闹钟 + 通知（完成/稍后 1 小时动作）+ 开机恢复；每日摘要六档闹钟；
  启动器三档快捷方式；ACTION_SEND 文本/图片分享；桌面前台轻提示；**通知历史**本地轨迹（到期/推迟/完成/跳过，
  可筛选/分页/清空，不进云同步）。
- **设置**：外观、标签、模板、功能模块排序、编辑操作、诊断、存储清理、安全、云同步、备份、节假日、
  回收站、通知历史、每日摘要、关于（更新日志/开源组件/许可）。

## 性能设计

- 列表全部 `LazyColumn` + 稳定 key；统计热力图用 Canvas 单节点绘制（不给 371 个格子建组合节点）。
- 仓库用不可变快照 + Compose `mutableStateOf`；**写路径后台单飞合并落盘**（16ms 合批窗，同批多次勾选只写最后一次），
  派生索引（active/trash/project/taskById/openCount）按快照身份缓存，侧栏九视图单遍计数。
- 搜索 250ms 防抖 + 单次渲染上限；附件单任务 20 个/25MB、Android 缩略图 `inSampleSize` 降采样、冲突留档剥离附件。
- 图标运行期解析一次后缓存；无位图模糊、无每帧背景采样。
- 种子数据 ~600 条历史完成记录，冷启动仍在百毫秒级；20k 过滤 15–19ms / 统计 15–17ms / JSON 30–39ms（性能探针）。

## 发版

```bash
node scripts/sync-version.mjs          # 从 apps/desktop/package.json 同步版本
node scripts/sync-version.mjs --check  # CI 校验
node scripts/parity-check.mjs          # 功能面静态对标
```

完整流程（签名、分阶段灰度、回滚）见 [docs/RELEASE.md](docs/RELEASE.md)，功能差距见 [docs/PARITY.md](docs/PARITY.md)。

## 验证记录（2026-12-14，本机）

| 项 | 证据 |
| --- | --- |
| 桌面编译 | `:composeApp:compileKotlinDesktop` BUILD SUCCESSFUL（CMP 1.13 / AGP 9.5.3） |
| 单测 | `:composeApp:desktopTest` **105/105 通过**（第五轮新增同步口令会话/同步历史/加密全量备份/项目视图档/小组件快照 17 例；覆盖日期/NLP/筛选/统计/仓库/加密/导入导出/合并/冲突/S3/自动备份/日历/农历/节假日/WebDAV/通知历史/附件/容量/周回顾/解锁门） |
| Android | `assembleDebug` **17.2MB**（第五轮含小组件/磁贴，manifest 注册通过）；历史 Release R8 **3.27MB**（debug-key 签名 3.31MB）；Pixel_9_Pro_XL 模拟器：Release **PSS 38.5MB**、冷启动 2.1–3.9s（软件 GPU） |
| 桌面 | `:desktopApp:createDistributable` 成功（app 目录 120MB）；`:desktopApp:packageMsi` 产出 **Orbit-0.1.4.msi 62MB**（jpackage + WiX 3.11，`chcp 65001`） |
| UI 验收 | 离屏 **21 张**（今天/清单/日历四档/统计/设置/外观/备份/云同步 S3/详情/看板/表格/分诊/快速添加 + 编辑操作/诊断/存储清理/更新日志/版本明细）+ Android 模拟器：今天/更多/快速添加面板截图 |
| 交互链路 | 左滑完成、快速添加 NLP、看板/表格切换、日历四档切换、分诊空态、附件预览开关均自动化断言 |
| 同步 | WebDAV + S3 假服务双向合并（远端密文断言、SigV4 scope 断言）；AWS 官方向量签名校验；同步口令只存校验器（`SyncCryptoTest`） |
| 加密备份 | `.orfullsync` 密文信封导出/预览/覆盖恢复、错误口令拒绝、跨设备同口令恢复（`FullBackupTest`）；云端 WebDAV 时间戳副本 + latest 槽 |
| Android 小组件 | RemoteViews 今日截止/逾期 5 行 + 勾选广播入队 + 回前台落库（`WidgetSnapshotTest`）；磁贴副标题计数与「今天」跳转 |
| 自动备份 | 六档排期纯函数断言 + 加密信封恢复（主密码）；本机产出备份文件并从列表恢复 |
| 生物识别 | Android BiometricPrompt + Keystore 编译/打包通过；真机指纹待人工验收 |
| Android 加密 | 模拟器实测：开启加密 → 重启出现解锁门 → 错误密码提示 → 正确密码进入 |
| Android 提醒 | `dumpsys alarm` 确认 `cn.wait.orbit.cmp/.core.platform.ReminderReceiver` RTC_WAKEUP 已注册 |
| 20k 性能 | 过滤排序 **7ms** / 统计 22ms / JSON 编码 27ms·解码 25ms / 堆 32MB（后台合并落盘 + 派生索引缓存后） |
| Flutter A/B | APK 体积：CMP Release **3.27MB** vs Flutter Release **91.4MB**（2026-12-13 构建记录）。Flutter Android 本轮因本机 Gradle 9.1 < 3.50 要求 9.3.1 与目录执行权限未重建，冷启动/PSS 直接对比待 Flutter 工具链升级后补测 |

> 结论：第五轮把云同步安全流程（口令会话/同步历史/加密全量备份）、项目默认视图档、
> Android 桌面小组件与快捷磁贴落地；desktopTest 105/105、Debug APK 与 parity/version
> 门禁全绿。剩余项为 iOS 平台能力（本机无 macOS 运行时）、S3 云端备份列表（单槽 latest）、
> Kotlin 本地仓库替代 FRB Rust 核心的架构边界、弹层容器与静态分析的登记项，见 `docs/PARITY.md`。

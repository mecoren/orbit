# 循迹 Orbit · Compose Multiplatform 移动端

用 **Compose Multiplatform 1.11.1 + Miuix UI 0.9.3** 复刻 Orbit Flutter 移动端的原生多平台实现。
业务口径、版式、色彩 token 与 `apps/mobile`（Flutter）逐值对齐；数据层暂时为 Kotlin 本地仓库
（JSON 持久化），FRB/Rust 核心桥接见 `docs/PARITY.md` 的差距表。

## 技术栈（2026-12 稳定矩阵）

| 组件 | 版本 | 说明 |
| --- | --- | --- |
| Kotlin | 2.4.21 | KMP + Compose 编译器 |
| Compose Multiplatform | 1.11.1 | Android / Desktop(JVM) / iOS(ARM64) |
| Miuix UI | 0.9.3 | 唯一 UI 组件来源（HyperOS 风格） |
| Gradle / AGP | 9.4.1 / 8.13.2 | 与 Compose 1.11 的 AAR 元数据兼容 |
| kotlinx-datetime | 0.8.0 | 本地日界日期运算 |
| kotlinx-serialization | 1.13.0 | 本机 JSON 持久化 |

> 版本钉死为**相互兼容的最新稳定组合**：Miuix 0.9.4 与 Compose 1.12 要求 AGP ≥ 9.1，
> 而 AGP 9 不再兼容 KMP 应用模块（官方要求拆 `androidLibrary` + 应用壳）。为保持单模块
> 可构建，本工程取 1.11.1 / 0.9.3 稳定线。升级步骤见 `docs/RELEASE.md` §6。

## 目录

```
apps/mobile-cmp/
├── composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/
│   ├── core/theme/       Orbit token（颜色/间距/圆角）+ Miuix 主题桥
│   ├── core/time/        本地日界日期工具（epochDay / 相对日期）
│   ├── core/ui/          自绘 lucide 线性图标（无第三方图标依赖）
│   ├── data/             DTO、仓库、筛选/分组/统计纯函数、种子数据
│   ├── navigation/       页面清单 + 每模块独立页面栈
│   └── ui/               shell / screens / sheets / components 原语层
├── composeApp/src/commonTest/   26 个纯逻辑 + 仓库单测
├── composeApp/src/androidMain/  Activity + SharedPreferences 持久化
├── composeApp/src/desktopMain/  Window 入口 + 文件持久化
├── composeApp/src/iosMain/      PlatformBack + NSUserDefaults 持久化
├── scripts/             版本同步、功能对标、图标生成
└── docs/                功能差距表与发版流程
```

## 构建与运行

```bash
# 桌面运行（Windows / macOS / Linux）
./gradlew :composeApp:run

# 单测（纯逻辑 + 仓库，26 例）
./gradlew :composeApp:desktopTest

# Android Debug APK
./gradlew :composeApp:assembleDebug
# 产物：composeApp/build/outputs/apk/debug/composeApp-debug.apk

# iOS（需 macOS + Xcode）
./gradlew :composeApp:linkDebugFrameworkIosSimulatorArm64
```

本机若 `%TEMP%` 对 Gradle 子进程不可写，把 `TEMP/TMP` 指向仓库内目录后重跑。

## 已实现功能

- **视图**：今天（逾期/今天/进度线/轻提示撤销）、我的一天、计划内、近 7 天、全部/未完成/已完成/收藏/无日期。
- **清单**：9 个快捷视图计数、项目树（层级缩进/归档/删除保护/颜色）、项目编辑页、回收站。
- **日历**：月历（今日强调/选中描边/任务圆点）、选中日任务列表、年中视图。
- **四象限**：重要=优先级≥高、紧急=截止≤今天，2×2 分组卡片。
- **统计**：5 张概览、连续完成、年热力图（Canvas 单次绘制）、项目/优先级/星期分布。
- **任务**：详情（标题/描述/优先级/状态/日期/重复/项目/标签/子任务/提醒/评论/活动）、复制、软删。
- **快速添加**：NLP 子集（今天/明天/周X/下周/M月D日/HH:mm/P1-P5/#项目/@标签/每天·每周·每月）+ 就地改日期/优先级/项目/标签。
- **设置**：外观（主题三态/字号/字重/强调色）、标签管理、任务模板（FAB 长按使用）、功能模块排序、回收站保留期、关于/更新日志/开源组件。
- **交互**：长按任务操作、多选批量完成/删除、顶部轻提示 + 撤销、返回键先关弹层再退栈。

## 性能设计

- 列表全部 `LazyColumn` + 稳定 key；统计热力图用 Canvas 单节点绘制（不给 371 个格子建组合节点）。
- 仓库用不可变快照 + Compose `mutableStateOf`，写路径整体替换，避免深观察开销；撤销为快照回滚。
- 图标运行期解析一次后缓存；无位图模糊、无每帧背景采样。
- 种子数据 ~600 条历史完成记录，冷启动仍在百毫秒级；`OrbitRepository` 单次落盘 < 5ms（千级任务）。

## 发版

```bash
node scripts/sync-version.mjs          # 从 apps/desktop/package.json 同步版本
node scripts/sync-version.mjs --check  # CI 校验
node scripts/parity-check.mjs          # 功能面静态对标
```

完整流程（签名、分阶段灰度、回滚）见 [docs/RELEASE.md](docs/RELEASE.md)，功能差距见 [docs/PARITY.md](docs/PARITY.md)。

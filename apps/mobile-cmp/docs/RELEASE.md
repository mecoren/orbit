# CMP 端发布与更新流程（对齐 Flutter / 仓库发版口径）

> 版本真值仍只取 `apps/desktop/package.json#version`；Android `versionCode` 取
> `apps/mobile/pubspec.yaml` 的 `+build`（两个壳共享同一版本序列）。
> 本文是 `apps/mobile-cmp` 的可执行发版清单，流程口径与 `docs/08` 一致。

## 1. 六步发版

1. **同步版本**
   ```bash
   node apps/mobile-cmp/scripts/sync-version.mjs
   ```
   写入：`androidApp/build.gradle.kts` 的 `versionName` / `versionCode`、`desktopApp/build.gradle.kts`
   的 `packageVersion` 与 `composeApp/.../BuildInfo.kt`（`VERSION` / `VERSION_CODE`）。
   `+build` 缺失或非正数时脚本直接失败，不再静默回落 `1`。
   只校验不写入：`node apps/mobile-cmp/scripts/sync-version.mjs --check`（CI 必跑）。
2. **提炼变更**：`git log <上一 tag>..HEAD --oneline`，按功能合并，忽略 docs/chore 噪声。
3. **三处日志同版本**：`CHANGELOG.md`（`[Unreleased]` 归档为本版）＋
   `crates/orbit-core/src/models/changelog/data.rs`（`ALL_VERSIONS` 头部同版本条目）＋
   `composeApp/.../AboutContent.kt` 的 `changelog` **首条**（CMP 关于页日志数据源，与 core
   同版本口径；`release-log-check.mjs` 与 `release-consistency.test.ts` 双门禁校验）。
   CMP 关于页显示的当前版本号来自 `BuildInfo` 构建期常量，不在 UI 里写死。
4. **本地等价检查**
   ```bash
   cd apps/mobile-cmp
   ./gradlew :composeApp:desktopTest :androidApp:assembleDebug
   node scripts/parity-check.mjs
   ```
5. **不主动提交**：保持工作区交用户确认；提交信息 `chore(release): 版本 X.Y.Z`。
6. **打 tag 并推送**：`vX.Y.Z`（与清单版本一致，`version-monotonic.mjs` 校验 versionCode 严格递增）。
   主仓 `release.yml` 先创建 Release 并合成桌面 `latest.json`；`.github/workflows/mobile-cmp-release.yml`
   由同一个 `v*` tag 触发，**等待 Release 就绪**后用 `gh release upload` 挂载 APK/AAB/MSI、
   `SHA256SUMS.cmp-*` 与 `latest-cmp.json`（不抢跑创建/公开、不另造 `cmp-v*` 序列）。

## 2. CI 门禁

| Job | 内容 | 失败即拦停 |
| --- | --- | --- |
| mobile-cmp / build-test | `desktopTest`（≥265 例：纯逻辑/仓库/同步/UI，CI 连跑门禁口径） | 版本漂移、逻辑回归 |
| mobile-cmp / build-test | `assembleDebug` + `assembleRelease`（R8 规则） | Android 运行期依赖/元数据/R8 不兼容 |
| mobile-cmp / build-test | `parity-check.mjs` + `token-parity.mjs` + `style-check.mjs` + `ktlint-check.mjs` + `release-log-check.mjs`（CHANGELOG + core + AboutContent 首条） | 功能面/依赖唯一性（仅 Compose + Miuix + SaltUI）/Flutter token 逐值对拍/样式/静态风格/日志同源 |
| mobile-cmp / build-test | `release-readiness.mjs`（CI 含 `--self-test` 负向自检） | 版本同源/签名四件/apksigner/三端产物/发布 job/灰度回滚文档缺项即拦停 |
| mobile-cmp / build-test | `parity-report.mjs --out build/parity-report.md` + artifact 上传 | 汇总 7 项静态门禁与 PARITY 差距，产出可追溯对标报告 |
| mobile-cmp / build-test | `sync-version.mjs --check` | 版本与主清单漂移 |
| 上传产物 | `androidApp-debug.apk` | 供真机验收 |

发布流水线（`mobile-cmp-release.yml`）在 tag 触发时额外强制：
`desktopTest` → `assembleDebug/Release` → 签名四件齐全 → `apksigner verify` →
APK/AAB/MSI + `SHA256SUMS`；任一环节失败不会产出 Release。

## 3. 签名（Android）

仓库**不存密钥**。CI/本机通过环境变量注入：

| Secret | 含义 |
| --- | --- |
| `ORBIT_CMP_KEYSTORE_BASE64` | keystore 文件 base64（CI 解码到临时文件） |
| `ORBIT_CMP_STORE_PASSWORD` | keystore 口令 |
| `ORBIT_CMP_KEY_ALIAS` | key alias |
| `ORBIT_CMP_KEY_PASSWORD` | key 口令 |

本地冒烟可缺省（产物未签名）；**tag 发布/dry_run=false 时四件缺一即失败**，并在构建后用
`apksigner verify --print-certs` 复核签名。
**轮换密钥等价于所有用户重装**（与桌面 updater 同性质），改动前先评估。

## 4. 灰度发布与回滚（Google Play + 桌面 + GitHub Release）

### 4.1 放量节奏与退出门槛

| 阶段 | 对象 | 停留 | 进入条件 | 退出门槛（任一不达标即停） |
| --- | --- | --- | --- | --- |
| Internal testing | 内部 ≤10 人 | ≥1 天 | tag 构建完成 + 签名四件校验 + `VERSION_MONOTONIC_OK` + `desktopTest` 全绿 + `parity/style/ktlint/release-log/release-readiness` 全 0 | 今天/清单/日历/统计/搜索/详情/快速添加/同步/恢复备份主路径无 P0/P1 |
| Closed testing（Alpha） | 10–50 人 | ≥48h | Internal 通过 | crash-free sessions ≥ 99.5%、ANR ≤ 0.5%、冷启动 p50 ≤ 1.5s（中端真机）、无数据损坏反馈 |
| Production 1% → 5% → 20% → 50% → 100% | 全量分档 | 每档 ≥24h | 上档全部指标达标 | crash-free sessions ≥ 99.5%、ANR ≤ 0.5%、无同步/备份兼容投诉 |
| 桌面 MSI/DMG/DEB | GitHub Release | 与 Android 同批 | `desktop-unix`/`desktop` 作业成功 + `SHA256SUMS.cmp-*` 齐全 | 安装/升级/卸载冒烟通过 |

**观测口径**：Play Console Android vitals（崩溃、ANR、启动时间）；有设备时跑
`node perf-metrics/cmp-mobile.mjs --gate --record` 采冷启动 p50/p95、TOTAL PSS 与 jank
（无设备退出码 2 是 SKIP，不读成通过）；每档结束把 Android vitals 与性能读数写进
CHANGELOG 备注/当轮计划，超过 24h 未回写视为未验收。

**桌面端**：MSI/DMG/DEB 上传 GitHub Release。CMP Android 端接**手动检查更新**（设置 → 关于与更新）：读自有 `latest-cmp.json`，不轮询、不上报设备标识；下载 APK 后交系统安装器。
本机 `createDistributable` 会因 Compose 插件下载 WiX 3.11 中断而失败（`~/.gradle/compose-jb/wix311.zip`
不完整），属环境网络问题；CI 的 windows runner 预置/可重复下载 WiX，按 `mobile-cmp-release.yml` 构建。
若本机需要出 MSI，先完整下载 WiX 或安装 WiX Toolset 后重跑。

### 4.2 回滚触发标准

满足任一条立即暂停放量并启动回滚：

- crash-free sessions < 99.5%（任一档）或新增崩溃导致无法进入主界面；
- ANR > 0.5%，或冷启动 p50 较基线退化 > 2 倍/出现启动超时；
- 数据损坏/丢失信号（主文件损坏、备份无法恢复、同步把远端数据覆盖成空）；
- 核心链路阻断：任务无法勾选/创建、快速添加不可用、备份恢复失败、加密库无法解锁。

### 4.3 回滚动作（按端）

1. **Google Play**：Play Console → Release → Production → **Halt rollout**（立即停量）→
   在 Releases 里只能暂停已发布档位，**平台不支持 versionCode 降级**（不要尝试把上一稳定版
   重新设为 100%）。修正后必须递增 versionCode 重新走 4.1 灰度，不能直接跳 100%；已升级用户
   通过修复版升级，未升级用户暂停期间不会被投放坏版本。
2. **GitHub Release / 应用内更新**：
   - 在坏版本 Release 说明前加 `[withdrawn]`，从资产撤下安装包（或移动到 `withdrawn/`），
     并删除/替换该 Release 的 `latest-cmp.json`：
     `gh release delete-asset vX.Y.Z latest-cmp.json --yes`
   - 不要将 `latest-cmp.json` 指回旧版本：`UpdateService` 只升不降，已升级用户不会降级；
     正确做法是发布的修复版（更高 versionCode）并更新 `latest-cmp.json`：
     `gh release upload vX.Y.(Z+1) latest-cmp.json --clobber`
   - 已安装坏版本的用户：先导出备份；Android 系统安装器**拒绝 versionCode 降级**
     （`INSTALL_FAILED_VERSION_DOWNGRADE`），普通用户只能等更高 versionCode 修复版；
     高级用户/测试机可卸载后重装上一稳定版（会丢本机数据，须先导出备份/同步），
     或用 `adb install -d`（仅调试场景）。
3. **桌面 MSI/DMG/DEB**：在 Release 标注 `[withdrawn]`，资产保留上一稳定版包；桌面包
   **未签名/未公证**（完整性与来源以 Release 的 `SHA256SUMS.cmp-*` 为准），本端不写 updater
   清单，用户从 Release 页面下载上一版安装包手动覆盖安装。
4. **数据**：回滚前先提醒导出 JSON 或 `.orfullsync` 全量备份。`OrbitData` 反序列化
   保持 `ignoreUnknownKeys` 读旧兼容，但旧版写回会丢弃未知字段——回滚安装包只作最后手段，
   优先热修复；同步冲突页可恢复被覆盖的本地版本。
5. **热修复流程**：从 `main` 切 fix 分支 → 修复 + 回归用例 → 升 patch
   （`pnpm bump X.Y.Z` 同步主清单，再 `node apps/mobile-cmp/scripts/sync-version.mjs`）→
   两份更新日志 → `desktopTest` ×2 + 五门禁 → tag `vX.Y.(Z+1)` 推送 → 重新按 4.1 放量。
6. **回滚后验证**：采样冷启动/PSS（`cmp-mobile.mjs --gate`）、冒烟主路径
   （今天勾选→撤销、快速添加 NLP、搜索、同步、恢复备份），Play vitals 连续观察 24h；
   把事故原因、影响版本、回滚时间与验证结果写入当轮计划文档。

## 5. 发布检查单

- [ ] `sync-version.mjs --check`（`VERSION_SYNC_OK`）与 `version-monotonic.mjs`（`VERSION_MONOTONIC_OK`）通过
- [ ] `desktopTest` 全绿（连跑两遍）；`parity-check` / `style-check` / `ktlint-check` / `release-log-check` / `release-readiness --self-test` 全 0；`parity-report` 生成并归档
- [ ] `:androidApp:assembleDebug` / `assembleRelease` / `bundleRelease` 成功，`apksigner verify` 通过
- [ ] 真机/模拟器冒烟：今天勾选→撤销、快速添加 NLP、日历四档、详情改期、四象限勾选/星标、
      侧栏项目重排、回收站恢复、通知历史、自动备份、S3/WebDAV 连接、指纹解锁（Android）
- [ ] 冷启动/PSS 采样（`perf-metrics/cmp-mobile.mjs --gate` 有设备时）不劣于基线
- [ ] `docs/PARITY.md` 差距表与当轮计划回写（新做/回退/边界）
- [ ] `CHANGELOG.md` 与 `data.rs` 两份日志同版本
- [ ] 预演：`workflow_dispatch` + `dry_run=true` 通过后，再打 `vX.Y.Z`（tag 名 = 清单版本）
- [ ] Release 附 APK/AAB/MSI/DMG/DEB + `SHA256SUMS.cmp-*` + `latest-cmp.json`
- [ ] 灰度放量按 4.1 执行，每档记录指标；异常按 4.2/4.3 暂停或回滚

## 6. 当前版本矩阵与模块结构（AGP 9 迁移已完成）

**CMP 1.13.0 + Miuix 0.9.5-rc06（`miuix-ui` + 官方 `miuix-blur 0.9.5-rc06`）+ SaltUI 3.1.0 + Kotlin 2.5.0 + AGP 9.5.3 + Gradle 9.9.4 + compileSdk 37.1**。

> **Compose + Miuix + SaltUI 技术栈（ADR 0019）**：第二十六轮按用户要求恢复 SaltUI 3.1.0 与
> `OrbitSaltTheme` 主题桥；依赖只允许 Compose Multiplatform + Miuix（`miuix-ui` / `miuix-blur`）
> + SaltUI（`salt-ui`，Apache-2.0），禁止 Material3/shadcn 等其它 UI 框架。玻璃仍走
> `LayerBackdrop` + `Modifier.textureBlur`（不恢复软件 GPU ANR 的 SaltUI Haze 玻璃），
> 开关走 SaltUI `Switcher`（Miuix 主体 + SaltUI 择优融合）。
> **Android minSdk 26**：`miuix-blur-android` 清单声明 33（AGSL 需求），本端用
> `tools:overrideLibrary="top.yukonga.miuix.kmp.blur"` 保留 26；API<33 库内
> `isRuntimeShaderSupported()` 返回 false，`OrbitGlass` 提前铺实色回退面，不触发 API 33 调用。
> **JDK 25**：单测、桌面打包与 CI 统一用 JDK 25（项目口径；Android 单编仍可用 21）；
> `androidApp` 继续关闭 `dependenciesInfo` 上报（Google Play 上架硬化口径）。

AGP 9 起 `com.android.application` 不能再与 KMP 插件同模块，结构固定为：

| 模块 | 插件 | 职责 |
| --- | --- | --- |
| `composeApp` | `org.jetbrains.kotlin.multiplatform` + `com.android.kotlin.multiplatform.library` | 全部 UI/业务、Android/iOS/Desktop 共享代码与测试 |
| `androidApp` | `com.android.application` | manifest、图标、Java `MainActivity : OrbitActivity`、签名/R8 |
| `desktopApp` | `org.jetbrains.kotlin.jvm` + Compose Desktop | Window 入口与 MSI/DMG/DEB |

升级时只改版本目录与 Gradle，三者保持一致；`compileSdkMinor = 1`（Compose 1.13 AAR 要求
37.1）。验证：`desktopTest`（227 例 ×2）、`androidApp:assembleDebug/Release`、
`desktopApp:createDistributable/packageMsi`、Android 模拟器冒烟。
Android 指纹解锁依赖 `androidx.biometric:1.4.0` + `androidx.fragment:1.9.2`（`OrbitActivity`
继承 `FragmentActivity`），改这两个版本需同步重跑 `assembleRelease` 验证 R8。
Compose 1.13 的 AAR 声明 `minCompileSdk=37.1`，而 AGP 9 的 KMP 库 DSL 尚未暴露
`compileSdkMinor`；应用壳按 37.1 编译，`gradle.properties` 用
`android.experimental.disableCompileSdkChecks=true` 关闭库侧元数据检查（否则 release
变体的 `checkAndroidMainAarMetadata` 会拦停）。

**MSI 中文控制台注意**：jpackage 解析 WiX `light.exe -?` 的中文输出会乱码并报
"version ?? required 3.0"。用 `chcp 65001` 的批处理调用 jpackage 即可（本机已验证，
产物 `Orbit CMP-0.1.4.msi` 67,689,162 B）。本机若提示找不到 WiX：把
`%GRADLE_USER_HOME%/compose-jb/wix311.zip` 解压到同级 `wix311/` 并设 `WIX_PATH` 指向该目录
（或加入 PATH）。CI 的 windows runner 为 en-US，不受影响。

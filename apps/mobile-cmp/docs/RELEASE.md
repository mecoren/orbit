# CMP 端发布与更新流程（对齐 Flutter / 仓库发版口径）

> 版本真值仍只取 `apps/desktop/package.json#version`；Android `versionCode` 取
> `apps/mobile/pubspec.yaml` 的 `+build`（两个壳共享同一版本序列）。
> 本文是 `apps/mobile-cmp` 的可执行发版清单，流程口径与 `docs/08` 一致。

## 1. 六步发版

1. **同步版本**
   ```bash
   node apps/mobile-cmp/scripts/sync-version.mjs
   ```
   写入：`composeApp/build.gradle.kts` 的 `versionName` / `versionCode` / `packageVersion`。
   只校验不写入：`node apps/mobile-cmp/scripts/sync-version.mjs --check`（CI 必跑）。
2. **提炼变更**：`git log <上一 tag>..HEAD --oneline`，按功能合并，忽略 docs/chore 噪声。
3. **两份日志**：`CHANGELOG.md`（`[Unreleased]` 归档为本版）＋
   `crates/orbit-core/src/models/changelog/data.rs`（`ALL_VERSIONS` 头部同版本条目）。
   CMP 端关于页版本号来自构建期常量，不另写死。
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
| mobile-cmp / build-test | `desktopTest`（200 例：纯逻辑/仓库/同步/UI） | 版本漂移、逻辑回归 |
| mobile-cmp / build-test | `assembleDebug` + `assembleRelease`（R8 规则） | Android 运行期依赖/元数据/R8 不兼容 |
| mobile-cmp / build-test | `parity-check.mjs` | NavModule/QuickView 功能面被删 |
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

## 4. 分阶段灰度（Google Play）

1. **Internal testing**：上传 AAB → 内部测试轨道，真机验证今天/清单/日历/统计/搜索/详情/快速添加主路径。
2. **Closed testing（Alpha）**：10–50 人，观察 48h：崩溃率 < 0.5%、ANR < 0.1%、启动 < 1s（中端机）。
3. **Production 分阶段**：1% → 5% → 20% → 50% → 100%，每档观察 24h；指标异常立即暂停。
4. **桌面端**：MSI/DMG/DEB 上传 GitHub Release。CMP Android 端接**手动检查更新**（设置 → 关于与更新）：读自有 `latest-cmp.json`，不轮询、不上报设备标识；下载 APK 后交系统安装器。
   本机 `createDistributable` 会因 Compose 插件下载 WiX 3.11 中断而失败（`~/.gradle/compose-jb/wix311.zip`
   不完整），属环境网络问题；CI 的 windows runner 预置/可重复下载 WiX，按 `mobile-cmp-release.yml` 构建。
   若本机需要出 MSI，先完整下载 WiX 或安装 WiX Toolset 后重跑。

**回滚预案**

- Play：Halt rollout → 将上次稳定版从「已发布」重新提为 100%（不要回滚版本号）。
- 桌面：Release 标注 `(withdrawn)`，把 `latest` 指回上一版；本端不写 updater 清单。
- CMP 产物：`mobile-cmp-release.yml` 上传 AAB/APK/MSI 与校验和；tag `vX.Y.Z` 与清单校验，
  正式发布（非 dry-run）缺签名或未跑测试会直接失败。
- 数据：本端只做只读兼容升级；若 schema 变更，必须在 `OrbitData` 上保 `ignoreUnknownKeys` 并提供迁移函数。

## 5. 发布检查单

- [ ] `sync-version.mjs --check` 通过；`versionCode` 单调递增
- [ ] `desktopTest`、`parity-check`、`assembleDebug`、`assembleRelease` 全绿
- [ ] Debug APK 真机冒烟：今天勾选→撤销、快速添加 NLP、日历四档切换、详情改期、回收站恢复、通知历史、自动备份、S3/WebDAV 测试连接、指纹解锁（Android）
- [ ] `docs/PARITY.md` 差距表更新（新做/回退项）
- [ ] `CHANGELOG.md` 与 `data.rs` 两份日志同版本
- [ ] tag 名 = 清单版本；Release 附 APK/AAB 与校验和

## 6. 当前版本矩阵与模块结构（AGP 9 迁移已完成）

**CMP 1.13.0 + Miuix 0.9.4 + SaltUI 3.1.0 + Kotlin 2.5.0 + AGP 9.5.3 + Gradle 9.8.1 + compileSdk 37.1**。

> **JDK 25**：SaltUI 3.1.0 的桌面产物编译为 Java 25 字节码（class 69），
> `desktopTest`、`desktopApp:*` 与 CI 必须用 JDK 25；Android 单编仍可运行在 21。
> SaltUI 使用 ART 内部 API（AndroidHiddenApiBypass），`androidApp` 已关闭
> `dependenciesInfo` 上报以满足 Google Play 上架要求。

AGP 9 起 `com.android.application` 不能再与 KMP 插件同模块，结构固定为：

| 模块 | 插件 | 职责 |
| --- | --- | --- |
| `composeApp` | `org.jetbrains.kotlin.multiplatform` + `com.android.kotlin.multiplatform.library` | 全部 UI/业务、Android/iOS/Desktop 共享代码与测试 |
| `androidApp` | `com.android.application` | manifest、图标、Java `MainActivity : OrbitActivity`、签名/R8 |
| `desktopApp` | `org.jetbrains.kotlin.jvm` + Compose Desktop | Window 入口与 MSI/DMG/DEB |

升级时只改版本目录与 Gradle，三者保持一致；`compileSdkMinor = 1`（Compose 1.13 AAR 要求
37.1）。验证：`desktopTest`（200 例）、`androidApp:assembleDebug/Release`、
`desktopApp:createDistributable/packageMsi`、Android 模拟器冒烟。
Android 指纹解锁依赖 `androidx.biometric:1.4.0` + `androidx.fragment:1.9.1`（`OrbitActivity`
继承 `FragmentActivity`），改这两个版本需同步重跑 `assembleRelease` 验证 R8。
Compose 1.13 的 AAR 声明 `minCompileSdk=37.1`，而 AGP 9 的 KMP 库 DSL 尚未暴露
`compileSdkMinor`；应用壳按 37.1 编译，`gradle.properties` 用
`android.experimental.disableCompileSdkChecks=true` 关闭库侧元数据检查（否则 release
变体的 `checkAndroidMainAarMetadata` 会拦停）。

**MSI 中文控制台注意**：jpackage 解析 WiX `light.exe -?` 的中文输出会乱码并报
"version ?? required 3.0"。用 `chcp 65001` 的批处理调用 jpackage 即可（本机已验证，
产物 `Orbit CMP-0.1.4.msi`）。CI 的 windows runner 为 en-US，不受影响。

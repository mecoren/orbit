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
   ./gradlew :composeApp:desktopTest :composeApp:assembleDebug
   node scripts/parity-check.mjs
   ```
5. **不主动提交**：保持工作区交用户确认；提交信息 `chore(release): 版本 X.Y.Z`。
6. **打 tag 并推送**：`vX.Y.Z`（与清单版本一致）。公开 Release 由 `release.yml` 处理；
   CMP 产物由 `.github/workflows/mobile-cmp-release.yml` 另行上传。

## 2. CI 门禁

| Job | 内容 | 失败即拦停 |
| --- | --- | --- |
| mobile-cmp / build-test | `desktopTest`（26 例纯逻辑/仓库） | 版本漂移、逻辑回归 |
| mobile-cmp / build-test | `assembleDebug` | Android 运行期依赖/元数据不兼容 |
| mobile-cmp / build-test | `parity-check.mjs` | NavModule/QuickView 功能面被删 |
| mobile-cmp / build-test | `sync-version.mjs --check` | 版本与主清单漂移 |
| 上传产物 | `composeApp-debug.apk` | 供真机验收 |

## 3. 签名（Android）

仓库**不存密钥**。CI/本机通过环境变量注入：

| Secret | 含义 |
| --- | --- |
| `ORBIT_CMP_KEYSTORE` | keystore 文件路径（CI 先解码 base64 到临时文件） |
| `ORBIT_CMP_STORE_PASSWORD` | keystore 口令 |
| `ORBIT_CMP_KEY_ALIAS` | key alias |
| `ORBIT_CMP_KEY_PASSWORD` | key 口令 |

缺省时 release 构建不启用签名（仅供本地冒烟）；正式 Release 必须四件齐全。
**轮换密钥等价于所有用户重装**（与桌面 updater 同性质），改动前先评估。

## 4. 分阶段灰度（Google Play）

1. **Internal testing**：上传 AAB → 内部测试轨道，真机验证今天/清单/日历/统计/搜索/详情/快速添加主路径。
2. **Closed testing（Alpha）**：10–50 人，观察 48h：崩溃率 < 0.5%、ANR < 0.1%、启动 < 1s（中端机）。
3. **Production 分阶段**：1% → 5% → 20% → 50% → 100%，每档观察 24h；指标异常立即暂停。
4. **桌面端**：MSI/DMG/DEB 上传 GitHub Release；CMP 端不接应用内自动更新（与主仓「手动检查」口径一致）。
   本机 `createDistributable` 会因 Compose 插件下载 WiX 3.11 中断而失败（`~/.gradle/compose-jb/wix311.zip`
   不完整），属环境网络问题；CI 的 windows runner 预置/可重复下载 WiX，按 `mobile-cmp-release.yml` 构建。
   若本机需要出 MSI，先完整下载 WiX 或安装 WiX Toolset 后重跑。

**回滚预案**

- Play：Halt rollout → 将上次稳定版从「已发布」重新提为 100%（不要回滚版本号）。
- 桌面：Release 标注 `(withdrawn)`，把 `latest` 指回上一版；本端不写 updater 清单。
- 数据：本端只做只读兼容升级；若 schema 变更，必须在 `OrbitData` 上保 `ignoreUnknownKeys` 并提供迁移函数。

## 5. 发布检查单

- [ ] `sync-version.mjs --check` 通过；`versionCode` 单调递增
- [ ] `desktopTest`、`parity-check`、`assembleDebug` 全绿
- [ ] Debug APK 真机冒烟：今天勾选→撤销、快速添加 NLP、日历选日、详情改期、回收站恢复
- [ ] `docs/PARITY.md` 差距表更新（新做/回退项）
- [ ] `CHANGELOG.md` 与 `data.rs` 两份日志同版本
- [ ] tag 名 = 清单版本；Release 附 APK/AAB 与校验和

## 6. 升级路线（Compose / AGP）

当前钉死 **CMP 1.11.1 + Miuix 0.9.3 + AGP 8.13.2**，原因：Compose 1.12 / Miuix 0.9.4 的
AAR 要求 `minCompileSdk=37` 且要求 AGP ≥ 9.1，而 AGP 9 与 `org.jetbrains.kotlin.multiplatform`
同模块应用**不再兼容**。升级到最新线需要先做结构迁移：

1. `composeApp` 改为 `com.android.kotlin.multiplatform.library`（AGP 9 新 KMP 库插件）；
2. 新增 `androidApp`（`com.android.application`）与 `desktopApp`（JVM）两个薄壳模块；
3. `OrbitActivity` 留在共享层，应用壳只声明 `class MainActivity : OrbitActivity()`；
4. 全链路重跑 `assembleDebug` + `desktopTest` + 真机截图后再升 CMP 1.12 / Miuix 0.9.4。

未完成该迁移前不要单独升任何一个版本（AAR 元数据会在 Android 构建期直接拦停）。

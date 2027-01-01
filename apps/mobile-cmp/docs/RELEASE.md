# CMP 端发布与更新流程（对齐 Flutter / 仓库发版口径）

> 版本真值仍只取 `apps/desktop-tauri/package.json#version`；Android `versionCode` 取
> `apps/mobile-flutter/pubspec.yaml` 的 `+build`（两个壳共享同一版本序列）。
> 本文是 `apps/mobile-cmp` 的可执行发版清单，流程口径与 `docs/08` 一致。

## 1. 六步发版

0. **先升主清单版本（根仓库）**
   ```bash
   pnpm bump X.Y.Z
   ```
   根脚本同步版本真值、`apps/mobile-flutter/pubspec.yaml` 的 `X.Y.Z+N`、CMP 的 Gradle/BuildInfo
   与各 Cargo.lock；`sync-version.mjs` 会强校验 `pubspec` 的 `X.Y.Z` 与主清单一致。
1. **同步版本（CMP 侧复核/写入）**
   ```bash
   node apps/mobile-cmp/scripts/sync-version.mjs
   ```
   写入：`androidApp/build.gradle.kts` 的 `versionName` / `versionCode`、`desktopApp/build.gradle.kts`
   的 `packageVersion` 与 `composeApp/.../BuildInfo.kt`（`VERSION` / `VERSION_CODE`）。
   `+build` 缺失/非正数或 `pubspec` 版本与主清单不一致时直接失败；字段缺失或重复匹配也直接失败。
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
   ./gradlew :composeApp:desktopTest --rerun-tasks   # 两遍（发布前口径）
   ./gradlew :androidApp:assembleDebug :androidApp:assembleRelease -PorbitCmpAllowUnsignedRelease=true
   ./gradlew :desktopApp:createDistributable
   node scripts/sync-version.mjs --check
   node scripts/version-monotonic.mjs
   node scripts/token-parity.mjs
   node scripts/parity-check.mjs
   node scripts/style-check.mjs
   node scripts/ktlint-check.mjs
   node scripts/release-log-check.mjs
   node scripts/release-readiness.mjs --self-test
   node scripts/parity-report.mjs
   ```
   `assembleRelease` 未注入签名环境变量时默认硬失败；本地未签名 R8 校验必须显式传
   `-PorbitCmpAllowUnsignedRelease=true`。
5. **不主动提交**：保持工作区交用户确认；提交信息 `chore(release): 版本 X.Y.Z`。
6. **打 tag 并推送**：`vX.Y.Z`（与清单版本一致，`version-monotonic.mjs` 校验 versionCode 严格递增）。
   主仓 `release.yml` 先创建 Release 并合成桌面 `latest.json`；`.github/workflows/mobile-cmp-release.yml`
   由同一个 `v*` tag 触发，**等待 Release 就绪**后用 `gh release upload` 挂载 APK/AAB/MSI/DMG/DEB、
   `SHA256SUMS.cmp-*` 与 `latest-cmp.json`（不抢跑创建/公开、不另造 `cmp-v*` 序列）。
   预演需分别运行主 `release.yml` 与 `mobile-cmp-release.yml`（均为 `workflow_dispatch` +
   `dry_run=true`）：`dry_run=true` 不创建/上传 Release；若四个签名 Secrets 齐全，
   仍会执行 keystore 校验、APK/AAB 验签与证书指纹复核，缺 Secrets 时只构建未签名产物并给出告警。

## 2. CI 门禁

| Job | 内容 | 失败即拦停 |
| --- | --- | --- |
| mobile-cmp / build-test | `desktopTest`（全量逻辑/仓库/同步/UI，连跑门禁口径） | 版本漂移、逻辑回归 |
| mobile-cmp / build-test | `assembleDebug` + `assembleRelease -PorbitCmpAllowUnsignedRelease=true`（R8 规则） | Android 运行期依赖/元数据/R8 不兼容 |
| mobile-cmp / build-test | `parity-check.mjs` + `token-parity.mjs` + `style-check.mjs` + `ktlint-check.mjs` + `release-log-check.mjs`（CHANGELOG + core + AboutContent 首条） | 功能面/依赖唯一性（仅 Compose + Miuix 全家桶，禁 SaltUI/Material3/shadcn）/OS4 基线与功能 token 校验/样式/静态风格/日志同源 |
| mobile-cmp / build-test | `release-readiness.mjs --self-test`（负向自检） | 版本同源/签名门禁/三端产物/发布 job/灰度回滚文档/依赖口径缺项即拦停 |
| mobile-cmp / build-test | `parity-report.mjs --out build/parity-report.md` + artifact 上传（`if: always()`） | 汇总 14 项静态/发版门禁（含单调/回滚/预览/性能/记分板/依赖新鲜度自检）与 PARITY 差距，产出可追溯对标报告 |
| mobile-cmp / build-test | `cmp-mobile.mjs --self-test` + `--gate`（fail-closed：阈值/指标缺项 exit 1 必拦；exit 0 通过 / exit 2 无设备或 jank 无有效样本显式 SKIP；软件 GPU 模拟器需显式 `--allow-jank-skip` 才按冷/热启动与 PSS 判定；`--record` 仅允许 CMP 包，禁止 `--label flutter` 污染基线） | 冷启动 p50/p95、热启动 p50、PSS 超阈值即失败；jank 需有效设备帧样本，缺项不伪报通过（已移除 `continue-on-error`） |
| mobile-cmp / build-test | `sync-version.mjs --check` | 版本与主清单/pubspec 漂移 |
| mobile-cmp-nightly / parity-and-perf（`.github/workflows/mobile-cmp-nightly.yml`） | 每日 UTC 18:30（北京时间 02:30）定时 + 手动：全量静态/发版门禁 + 14 项对标报告 + `deps-check.mjs --check` 依赖新鲜度巡检 + `cmp-scorecard.mjs --run --gate` 运行时记分板夜间复跑；始终上传 `orbit-cmp-nightly-report` artifact 并写入 Job Summary | 夜间静态回归/性能门禁/依赖过期回退即失败并留档可追溯报告 |
| 上传产物 | `orbit-cmp-debug-apk` | 供真机验收 |

触发路径覆盖 Flutter token 真值（`apps/mobile-flutter/lib/core/theme/**` 等）、CMP 全套源码、`perf-metrics/cmp-mobile-baselines.json`、夜间工作流与相关 workflow 文件。

发布流水线（`mobile-cmp-release.yml`）在 tag 触发时额外强制：
`verify-version`（版本/单调/对标/token/样式/ktlint/日志/就绪自检）→ `desktopTest` →
`assembleDebug/Release` → 签名四件齐全 → keystore 推导期望证书 SHA-256 → APK `apksigner verify` +
AAB `keytool -printcert -jarfile` 双向指纹比对 → `aapt2 dump badging` 校验包名/versionName/minSdk →
版本化 APK/AAB/MSI/DMG/DEB + `SHA256SUMS.cmp-*` + `latest-cmp.json`（版本/资产名/哈希自检 + 资产集合完整检查）→
等主 Release 后 `gh release upload --clobber`；任一环节失败不会挂载 CMP 资产。

## 3. 签名（Android）

仓库**不存密钥**。CI/本机通过环境变量注入：

| Secret | 含义 |
| --- | --- |
| `ORBIT_CMP_KEYSTORE_BASE64` | keystore 文件 base64（CI 解码到临时文件） |
| `ORBIT_CMP_STORE_PASSWORD` | keystore 口令 |
| `ORBIT_CMP_KEY_ALIAS` | key alias |
| `ORBIT_CMP_KEY_PASSWORD` | key 口令 |

本地冒烟/CI 未签名 R8 校验可缺省签名（必须显式 `-PorbitCmpAllowUnsignedRelease=true`）；
**tag 发布/dry_run=false 时四件缺一即失败**。构建成功后从还原的 keystore 直接推导期望
SHA-256 指纹，分别用 `apksigner verify --print-certs`（APK）与 `keytool -printcert -jarfile`（AAB）
无条件复核（`dry_run=true` 且 Secrets 齐全时同样执行）；不再依赖可选的
`ORBIT_CMP_CERT_SHA256`（历史名称保留兼容说明，**不作为复核开关**）。
主 `release.yml` 的 audit job 也会提前检查四个 `ORBIT_CMP_*` Secrets 是否就位。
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
`node perf-metrics/cmp-mobile.mjs --gate --allow-jank-skip --record` 采冷启动 p50/p95（10 次）、
热启动 p50/p95（5 次）、TOTAL PSS（3 次中位）与 jank（脚本先判门禁，fail-closed：**阈值缺失或指标缺项
一律 exit 1**（不得 SKIP）或超阈值 exit 1 且不覆盖基线；无设备或 jank 无有效样本默认 exit 2 是 SKIP，
不读成通过；软件 GPU 模拟器显式 `--allow-jank-skip` 才允许以冷/热启动与 PSS 判定通过，jank 记 `null` SKIP，
不等同 0% jank）；通过后写 `measured` 与设备/GPU/版本指纹。**`--record` 只允许 CMP 包**，用 `--label flutter`
测量 Flutter 参照时禁止回写 CMP 基线。CI 每次跑 `--self-test`（10 项正/负向断言），单测/发版作业均连跑两遍。
`measured` 是环境参考读数，回归拦截以 `thresholds` 为准；每档结束把 Android vitals 与性能读数
写进 CHANGELOG 备注/当轮计划，超过 24h 未回写视为未验收。

**桌面端**：MSI/DMG/DEB 上传 GitHub Release。CMP Android 端接**手动检查更新**（设置 → 关于与更新）：读自有 `latest-cmp.json`，不轮询、不上报设备标识；下载 APK 后交系统安装器。
`:desktopApp:createDistributable` 本身不依赖 WiX（CI 与本机均可直接成功）；只有 `:desktopApp:packageMsi`
需要 WiX 3.11（本机缺 WiX 时把 `$GRADLE_USER_HOME/compose-jb/wix311.zip` 解压到同级 `wix311/` 并设
`WIX_PATH`，或安装 WiX Toolset；CI 的 windows runner 预置/可重复下载 WiX，按 `mobile-cmp-release.yml` 构建）。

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
   - 在坏版本 Release 说明前加 `[withdrawn]`，撤下/替换该版本的坏安装包资产，**不要删除
     `latest-cmp.json`**（删除会让存量客户端检查更新得到 HTTP 404）。
   - 将 `latest-cmp.json` 替换为指向**上一稳定版本**的清单（保留旧 tag Release 与旧 APK 资产，
     仅改 `version/pub_date/notes/apk/sha256` 并指向旧版本号/旧资产名）；`UpdateService`
     只在清单版本严格大于当前版本时才提示更新，因此已升级用户不会被降级、未升级用户也不会
     被推坏版本，检查更新返回「已是最新」。
     ```bash
     gh release download v0.1.3 -p latest-cmp.json --dir /tmp/stable-cmp
     node apps/mobile-cmp/scripts/release-rollback.mjs \
       --previous-manifest /tmp/stable-cmp/latest-cmp.json \
       --current-version X.Y.Z \
       --out /tmp/stable-cmp/rollback/latest-cmp.json \
       --apply --tag vX.Y.Z
     ```
     脚本先强校验上一稳定版清单（版本严格低于当前、APK 命名与版本一致、SHA-256 合法），
     再生成回滚清单并 `gh release upload --clobber`；本地/CI 可用
     `node scripts/release-rollback.mjs --self-test` 执行 18 项正/负向断言（含预发布与 beta 通道排序）。
   - 正确修复路径仍是发布更高 versionCode 的修复版并上传新 `latest-cmp.json`：
     `gh release upload vX.Y.(Z+1) latest-cmp.json --clobber`。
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
6. **回滚后验证**：采样冷启动/PSS（`cmp-mobile.mjs --gate --allow-jank-skip`）、冒烟主路径
   （今天勾选→撤销、快速添加 NLP、搜索、同步、恢复备份），Play vitals 连续观察 24h；
   把事故原因、影响版本、回滚时间与验证结果写入当轮计划文档。

### 4.4 预览通道（beta canary）灰度与回滚（第四十轮）

- **通道与构建**：`.github/workflows/mobile-cmp-beta.yml` 在命中路径的 `main` 推送（或手动
  `workflow_dispatch`）触发；先跑与正式发版同口径的静态门禁（同步/单调/对标/token/样式/ktlint/
  日志/`release-readiness --self-test`/`release-rollback --self-test`/`beta-version --self-test`），
  再检查 `ORBIT_CMP_*` 签名四件（缺 secrets 显式 SKIP，绝不产出未签名 beta）。通过后
  `node scripts/beta-version.mjs --apply --run <run_number>` 把构建期版本改写为下一补丁
  `X.Y.(Z+1)-beta.<run>`（`versionCode` 保持 pubspec `+build`，正式版升版后自然高于 beta），
  构建签名 Release APK、`apksigner` 验签并用 `aapt2` 校验包名与 `versionName`，滚动发布到
  GitHub prerelease tag **`cmp-beta`**（不占用正式 `v*` 序列）：`Orbit-CMP_<ver>.apk`、
  `SHA256SUMS.cmp-beta`、`latest-cmp-beta.json`（`version`/`version_code`/`tag=cmp-beta`/
  `pub_date`/`notes`/`apk`/`sha256`）。
- **应用内获取**：设置 → 关于 → 「更新通道」选「预览版」后，「检查更新」读
  `latest-cmp-beta.json`（`https://github.com/mecoren/orbit/releases/download/cmp-beta/latest-cmp-beta.json`），
  版本名按 SemVer（预发布数字序）比较、同版本名再比 `version_code`；切回「稳定版」只读正式
  `latest-cmp.json`，不会向预览版用户推荐更旧稳定版。
- **预览回滚**：坏 beta 不删 `latest-cmp-beta.json`，把 `cmp-beta` 的清单替换为指向上一预览包
  （保留 `tag=cmp-beta` 与 `version_code`）：
  ```bash
  gh release download cmp-beta -p latest-cmp-beta.json --dir /tmp/stable-cmp
  node apps/mobile-cmp/scripts/release-rollback.mjs \
    --previous-manifest /tmp/stable-cmp/latest-cmp-beta.json \
    --current-version X.Y.Z-beta.N \
    --out /tmp/stable-cmp/rollback/latest-cmp-beta.json \
    --apply --tag cmp-beta
  ```
  脚本校验上一预览版本严格低于当前、资产名/哈希合法且保留 `tag/version_code`，并先从 `cmp-beta`
  下载旧 APK 复核 SHA-256 再 `gh release upload --clobber`。
- **退出门槛**：预览包仅作 canary 早期验证（不替代 4.1 的正式分档灰度）；发现崩溃/启动超时/
  数据损坏立即执行上述回滚并修复后重新构建；正式发布仍以 4.1/4.2/4.3 为准。

## 5. 发布检查单

- [ ] `pnpm bump X.Y.Z` 已执行；`sync-version.mjs --check`（`VERSION_SYNC_OK`）与 `version-monotonic.mjs`（`VERSION_MONOTONIC_OK`）通过；`git tag --list vX.Y.Z` 为空
- [ ] `desktopTest --rerun-tasks` 全绿（连跑两遍）；`parity-check` / `token-parity` / `style-check` / `ktlint-check` / `release-log-check` / `release-readiness --self-test` / `release-rollback --self-test`（18 项）/ `beta-version --self-test`（14 项）/ `cmp-mobile --self-test`（10 项）全 0；`parity-report` 生成并归档
- [ ] `:androidApp:assembleDebug` / `assembleRelease` / `bundleRelease` 成功（未签名校验显式 `-PorbitCmpAllowUnsignedRelease=true`；正式发布注入签名四件），APK/AAB 证书指纹与 keystore 一致
- [ ] 真机/模拟器冒烟：今天勾选→撤销、快速添加 NLP、日历四档、详情改期、四象限勾选/星标、
      侧栏项目重排、回收站恢复、通知历史、自动备份、S3/WebDAV 连接、指纹解锁（Android）
- [ ] 冷启动/热启动/PSS 采样（`perf-metrics/cmp-mobile.mjs --gate --allow-jank-skip --record`，有设备时 exit 0；阈值缺失/指标缺项 exit 1 必拦；无设备或 jank 无有效样本默认 exit 2 显式 SKIP；`--record` 仅 CMP 包）不劣于阈值
- [ ] `docs/PARITY.md` 差距表与当轮计划回写（新做/回退/边界）
- [ ] `CHANGELOG.md` 与 `data.rs` 两份日志同版本；`release-log-check` 校验版本标题与首条一致
- [ ] 预演：分别对主 `release.yml` 与 `mobile-cmp-release.yml` 跑 `workflow_dispatch + dry_run=true` 通过后，再打 `vX.Y.Z`（tag 名 = 清单版本）
- [ ] Release 附 APK/AAB/MSI/DMG/DEB + `SHA256SUMS.cmp-*` + `latest-cmp.json`（含版本/资产名/哈希）
- [ ] 灰度放量按 4.1 执行，每档记录指标；异常按 4.2/4.3 暂停或回滚（回滚保留 `latest-cmp.json` 200 可用）

## 6. 当前版本矩阵与模块结构（AGP 9 迁移已完成）

**CMP 1.13.0 + Miuix 0.9.5-rc08 全家桶（`miuix-ui` / `miuix-blur` / `miuix-glass` / `miuix-nav` / `miuix-preference` / `miuix-material` / `miuix-icons-symbol`）+ Kotlin 2.5.0 + AGP 9.5.3 + Gradle 9.9.4 + compileSdk 37.1**（构建目标 JVM 21，供 `miuix-nav` 公开内联 API）。

> **纯 Compose + Miuix OS4 技术栈（ADR 0020）**：唯一 UI 组件库为 Miuix，第二十六轮曾恢复的
> SaltUI 已在第三十二轮彻底移除（依赖/主题桥/Switcher/盐系 ripple 清零）；禁止 SaltUI、Material3、
> shadcn 等其它 UI 框架与平台原生 UI 控件。主题走 Miuix `ThemeController`（默认 `#3482FF` 原生
> 亮/暗 + 18 档种子色 Monet 派生），页头/底栏走 `GlassTopAppBar` / `GlassNavigationBar`，
> 设置/外观页走 `Card` 与 ArrowPreference / SwitchPreference / GlassDropdownPreference 偏好行；
> FAB/局部玻璃继续使用 `miuix-blur`（`LayerBackdrop` + `textureBlur`，无 shader 时实色回退）。
> **软件渲染回退**：Android API<33 或模拟器软件 GPU（`ranchu/goldfish/sdk_gphone/generic/swiftshader`）
> 由 `orbitNativeGlassSupported()` 关闭 RuntimeShader（底栏 `GlassNavigationBar(backdrop=null)` 实色胶囊 /
> FAB 实心强调色 / 页头纯色），避免 SwiftShader 编译失败拖慢启动；真机 GPU 与桌面保留完整 OS4 玻璃。
> **Android minSdk 26**：`miuix-blur-android` 清单声明 33（AGSL 需求），本端用
> `tools:overrideLibrary="top.yukonga.miuix.kmp.blur"` 保留 26；API<33 库内
> `isRuntimeShaderSupported()` 返回 false，`OrbitGlass` 提前铺实色回退面，不触发 API 33 调用。
> **JDK 25**：单测、桌面打包与 CI 统一用 JDK 25（项目口径；Android 单编仍可用 21）；
> `androidApp` 继续关闭 `dependenciesInfo` 上报（Google Play 上架硬化口径）。
> **外观与交互（第四十七轮）**：外观页新增「底栏样式」三档（OS4 玻璃 / 悬浮 / 经典，均 Miuix 原语：
> `GlassNavigationBar` / `FloatingNavigationBar` / `NavigationBar`）；任务列表/侧栏/设置主页/搜索页接入
> Miuix `VerticalScrollBar` 滚动条（`OrbitVerticalScrollBar` 原语）；任务列表常驻激活筛选摘要条
> （`ListFilterSummary` 纯函数 + 可逐个清除 chip）。
> **依赖复核（2027-01-02，第五十七轮续）**：Maven Central 已发布 Miuix **0.9.5-rc08**（7 模块同版本），
> 已由 rc07 升级并通过编译/回归；上一版 rc07（2026-12-29）复核记录保留如下。
> **依赖复核（2026-12-30，第四十八轮）**：Maven Central 已发布 Miuix **0.9.5-rc07**（2026-12-29，7 模块同版本），
> 已从 rc06 升级并通过编译/定向回归；CMP 1.13.0、Kotlin 2.5.0、AGP 9.5.3、Gradle 9.9.4、Ktor 3.6.3、
> kotlinx-datetime 0.9.1、coroutines 1.11.0、serialization 1.13.0、cryptography 0.6.0 与 AndroidX 三件
> 仍为当前最新稳定线（更高版本均为 alpha/beta/rc）。新增 `scripts/deps-check.mjs` 依赖新鲜度巡检
> （稳定通道忽略预览版、预发布通道允许新 rc/正式版、多模块取交集、元数据失败 fail-closed），
> 夜间工作流每日实跑 `--check`，常态报告跑 `--self-test`（18 项正/负向断言）。
> **交互与性能（第四十八轮）**：外观页新增「触感反馈」总开关（`gateHapticFeedback` + `LocalHapticFeedback` 全链路门控），
> 页头双击回顶（任务列表/侧栏/设置主页/搜索页）与 Miuix `scrollEndHaptic()` 滚动尽头触感；根装配摘要
> `HomeSummary` 直读 `StatsAccumulator` 直方图 O(1)（20k **14,125×** / 100k **18,275×**、编辑后 0.11/0.35ms）；
> 拼音检索 `SearchPinyinCache` 增字符/二元组 posting 候选剪枝（100k 命中 **972×**、索引 13.15MB / 构建 385ms）；
> 记分板扩至 **166 条 gate**（requiredMetrics 110、自检 27/27）。

AGP 9 起 `com.android.application` 不能再与 KMP 插件同模块，结构固定为：

| 模块 | 插件 | 职责 |
| --- | --- | --- |
| `composeApp` | `org.jetbrains.kotlin.multiplatform` + `com.android.kotlin.multiplatform.library` | 全部 UI/业务、Android/iOS/Desktop 共享代码与测试 |
| `androidApp` | `com.android.application` | manifest、图标、Java `MainActivity : OrbitActivity`、签名/R8 |
| `desktopApp` | `org.jetbrains.kotlin.jvm` + Compose Desktop | Window 入口与 MSI/DMG/DEB |

升级时只改版本目录与 Gradle，三者保持一致；`compileSdkMinor = 1`（Compose 1.13 AAR 要求
37.1）。验证：`desktopTest`（全量双跑）、`androidApp:assembleDebug/Release`、
`desktopApp:createDistributable/packageMsi`、Android 模拟器冒烟。
Android 指纹解锁依赖 `androidx.biometric:1.4.0` + `androidx.fragment:1.9.2`（`OrbitActivity`
继承 `FragmentActivity`），改这两个版本需同步重跑 `assembleRelease` 验证 R8。
Compose 1.13 的 AAR 声明 `minCompileSdk=37.1`，而 AGP 9 的 KMP 库 DSL 尚未暴露
`compileSdkMinor`；应用壳按 37.1 编译，`gradle.properties` 用
`android.experimental.disableCompileSdkChecks=true` 关闭库侧元数据检查（否则 release
变体的 `checkAndroidMainAarMetadata` 会拦停）。

**MSI 中文控制台注意**：jpackage 解析 WiX `light.exe -?` 的中文输出会乱码并报
"version ?? required 3.0"。用 `chcp 65001` 的批处理调用 jpackage 即可（本机已验证，
产物 `Orbit CMP-<版本>.msi`，大小见当轮验证记录）。本机若提示找不到 WiX：把
`%GRADLE_USER_HOME%/compose-jb/wix311.zip` 解压到同级 `wix311/` 并设 `WIX_PATH` 指向该目录
（或加入 PATH）。CI 的 windows runner 为 en-US，不受影响。

## 7. 第二十七轮发版加固记录（2026-12-19）

- **未签名硬门禁**：`androidApp/build.gradle.kts` 对 `assembleRelease`/`bundleRelease` 检查
  `signingConfigs["release"]`，缺失且未显式 `-PorbitCmpAllowUnsignedRelease=true` 时直接失败；
  日常 CI 与 release 的 `test` job 显式带该属性做未签名 R8 校验，正式 `android` job 必须走签名。
- **双产物验签**：从还原 keystore 用 `keytool -list -v` 提取 SHA-256，APK 用 `apksigner`、AAB 用
  `keytool -printcert -jarfile` 逐一比对；`dry_run=true` 注入 Secrets 时同样执行。
- **元数据/资产清单**：`aapt2 dump badging` 校验包名 `cn.wait.orbit.cmp`、`versionName`、`minSdk 26`；
  publish 前校验 ≥4 份 SHA256SUMS、`latest-cmp.json` 的 `version`/`apk`/`sha256` 与资产集合
  （APK/AAB/MSI/DMG/DEB + 校验和 + manifest）。
- **性能门禁**：CI 去掉 `continue-on-error`（退出码 1 必拦、2 显式 SKIP）；`--gate --record` 先判
  thresholds 再写 `measured`；软件 GPU 下 jank 记 `null`；触发路径覆盖 Flutter token 源码、基线与 workflow。
- **版本/日志精确门禁**：`sync-version` 校验 `pubspec X.Y.Z == package.json` 且替换字段唯一；
  `release-log-check` 校验 CHANGELOG 版本标题、core `ALL_VERSIONS` 首条、AboutContent 首条；
  `release-readiness` 的断言同步到新门禁并自带负向自检。
- **回滚语义修正**：坏版本不删 `latest-cmp.json`，改挂指向上一稳定版的清单（200 可用、只升不降）。
- **仍属外部/架构边界（未伪造）**：主 `release.yml` 创建 Release 即公开，CMP 签名包由同 tag
  `mobile-cmp-release.yml` 等待主链 `latest.json` 就绪后挂载，仍存在短暂窗口（彻底原子化需改草稿发布）；
  Google Play 分档灰度/Halt rollout 需商店账号与 Play Console 人工操作；iOS framework 链接/真机需 macOS
  （无 Xcode 工程/签名 IPA）；`.orfullsync` 第三十轮已与 Flutter/Rust core OFS2 v2 双向互通（CMP 扩展帧
  无损保留附件/回收站，core 忽略尾帧），但**云同步协议/明文 JSON 格式仍各端自有**（彻底互通需全景 Rust 桥）；
  应用内更新下载安装链路待更高版本发布后真机复验。

## 8. 第三十二轮收尾验证记录（2026-12-21，版本 0.1.5 / versionCode 11）

- **静态门禁**：`sync-version --check` 0.1.5 (11)、`version-monotonic` 11、`token-parity` 85/85、
  `parity-check` PASS、`style-check` 0（material=0）、`ktlint-check` KTLINT_OK、
  `release-log-check` 0.1.5、`release-readiness --self-test` 8 项精确变异全检出、
  `release-rollback --self-test` 13 项、`cmp-mobile --self-test` 14 项、`bump:check` 0.1.5 全 0。
- **回归**：`desktopTest --rerun-tasks` **330/330 ×2**（5m43s / 5m38s，0 fail / 0 skip）；
  Rust `cmp_backup_interop` 2/2、changelog 2/2；Tauri `release-consistency.test.ts` 12/12。
- **产物**：Debug APK **20,105,399 B** / Release unsigned **3,951,064 B** / AAB **8,473,357 B** /
  调试证书签名 Release **3,994,179 B**（`aapt2` 复核包名/版本/minSdk 26）；desktop app
  **134,996,709 B（242 文件）** / MSI **71,220,881 B**。
- **性能**：`cmp-mobile --gate --allow-jank-skip --expect-version 0.1.5 --expect-code 11 --record`
  exit 0：冷启 p50 **1126ms** / p95 **1761ms**、热启 p50 **374ms** / p95 **588ms**、PSS 中位
  **33.4MB**、jank software-gpu `null` SKIP（`sdk_gphone16k_x86_64` API 37 / SwiftShader）；
  基线 `measured` 已写 0.1.5/11 指纹。
- **本机环境注记**：MSI 由 `jpackage` + WiX 3.11 产出；本机 Windows Installer ICE 服务对子进程
  不可访问（`LGHT0217 / Error 1719`），本地以 `light.exe -sval` 包装器跳过 ICE 校验构建成功
  （CI 标准 Windows runner 走正常 `packageMsi`）；Rust 构建改用本机 Strawberry Perl 后完成。

## 9. 第三十三轮数据语义对齐验证记录（2026-12-21，版本 0.1.5 / versionCode 11）

- **修复**：完成重复/普通任务时清空已完成实例提醒（对齐 core 软删旧行）、`dueReminders` 过滤已完成
  僵尸行、`ToggleResult.task` 返回完成态；重复下一实例只克隆 core 同口径字段（不复制标签/附件，
  嵌套子任务 `parentId` 全量重映射）；Orbit CSV 导入解析 `percent_done` 并落库。
- **回归**：`desktopTest --rerun-tasks` **331/331 ×2**（0 fail / 0 skip，93 XML）；Rust
  `cmp_backup_interop` 2/2、changelog 2/2；Tauri `release-consistency.test.ts` 12/12。
- **产物**：Debug APK **19,673,228 B** / Release unsigned **3,951,064 B** / AAB **8,473,392 B** /
  调试证书签名 Release **3,994,179 B**；desktop app **134,997,383 B（242 文件）** / MSI
  **71,216,785 B**（本机 `packageMsi` 直接成功）。
- **性能**：隔离模拟器 `emulator-5580`（`sdk_gphone16k_x86_64` API 37 / 16KB / SwiftShader）上
  `cmp-mobile --gate --allow-jank-skip --expect-version 0.1.5 --expect-code 11 --record` exit 0：
  冷启 p50 **736ms** / p95 **943ms**、热启 p50 **304ms** / p95 **993ms**、TOTAL PSS 中位
  **36.0MB**、jank software-gpu `null` SKIP；基线 `measured` 已回写 0.1.5/11 指纹。
- **门禁**：静态门禁 9/9（含重建 ktlint 基线）、`cmp-mobile --self-test` 14 项、
  `pnpm bump:check` 与 `parity-report` 9/9 全通过；详见 `docs/PLAN-2026-12-21-round33.md` §四。

## 10. 第三十四轮交互与数据语义收口验证记录（2026-12-21，版本 0.1.5 / versionCode 11）

- **P1 修复**：表单编辑提醒只定位首条（清空仅删该条/变更原地更新/未动跳过，保留详情页另加提醒）；
  `QuickParse` 纯触发词返回空标题（快加拒绝提示「请输入任务标题」，分享回退原文并统一分钟口径）；
  编辑态隐藏标签/子任务并保留任务树与标签；项目编辑缺失态空态 + 空名校验 + 保存/删除前提示与回侧栏根；
  重复点击当前页签回模块根；手动排序拖拽按可见未完成列表重排；任务详情缺失任务空态。
- **语义/互通**：列表关键词含描述、标题排序码元序、计划内按日+时刻排序、保存筛选器毫秒边界、
  活动文案回退与截止日期文案对齐 Flutter；Rust core CSV 导入支持 labels/percent_done（标签自动建/复用
  并关联），CMP 小数进度四舍五入、跳过全空行、CR 转义；ICS UID `@orbit`/空描述/午夜归一与 core 同形。
- **P2 对齐**：小组件 7 行、回收站自定义保留值、清理过期两段 3s 时停、自定义主题色显示、
  重复编辑器「下次」预览、详情提醒相对时间/重复徽标/预设编辑。
- **回归**：`desktopTest --rerun-tasks` **349/349 ×2**（4m41s / 4m47s，0 fail / 0 skip，95 XML）；
  Rust `csv_import` 28/28、`cmp_backup_interop` 2/2、changelog 2/2、`cargo fmt --check` 0；
  `pnpm bump:check` 0.1.5。
- **产物**：Debug APK **20,255,835 B** / Release unsigned **3,951,500 B** / AAB **8,478,134 B** /
  调试证书签名 Release **3,994,179 B**；desktop app **135,007,948 B（242 文件）** / MSI **71,229,071 B**
  （本机 `WIX_PATH=D:\DevTools\tools\.gradle\compose-jb\wix311` + 新 env 构建成功）。
- **性能**：`emulator-5554`（`sdk_gphone16k_x86_64` API 37 / 16KB / SwiftShader）上
  `cmp-mobile --gate --allow-jank-skip --expect-version 0.1.5 --expect-code 11 --record` exit 0：
  冷启 p50 **1076ms** / p95 **1883ms**、热启 p50 **279ms** / p95 **1026ms**、TOTAL PSS 中位
  **33.5MB**、jank software-gpu `null` SKIP；基线已回写 0.1.5/11 指纹。
- **门禁**：静态门禁 10 项全 0（ktlint 基线随行号位移重建）、`parity-report` 9/9；
  详见 `docs/PLAN-2026-12-21-round34.md` §四。

## 11. 第四十二轮端到端可发布交付验证记录（2026-12-26，版本 0.1.5 / versionCode 11）

- **交互升级**：共享元素展开来源键 + 行底色容器（c001apk `FeedExpansion`）、按压高光
  `PressHighlight` + `orbitPressHighlight`（Melox `InteractiveHighlight`）、设置项搜索
  `SettingsSearch` 17 条子页直达（c001apk `SettingsSearchIndex`）；`Round42InteractionTest`
  3 例 + `Round42InteractionUiTest` 2 例。
- **功能复核**：Flutter 35 条 GoRoute / 35 个页面文件 / 6 弹层 / 4 列表视图逐项对照 CMP
  → 0 未登记缺口；`parity-check` `PARITY_OK`、`parity-report` 10/10；边界维持 `docs/PARITY.md` §二。
- **依赖复核**：kotlinx-datetime **0.9.0 → 0.9.1**（Android `TimeZone.toString` R8/隐藏 API bug-fix）
  升级并回归；其余依赖锁版均经 Maven Central / Google Maven元数据核验为最新稳定。
- **回归**：`desktopTest --rerun-tasks` **447/447 ×2**（122 suites，0 fail / 0 skip，7m40s / 7m39s）；
  `cmp-scorecard --run --gate` `SCORECARD_OK`（20k 单编辑 361B / **34,308.09×**、100k
  **172,014.18×**、2k 批量 2,881B / 4,298.93× 与 21,554.02×、结构变更 ≥30,505×）；
  基线回写 `perf-metrics/cmp-scorecard-baselines.json`。
- **产物**：Debug APK **20,296,515 B** / Release unsigned **4,131,997 B** / AAB **8,944,155 B** /
  desktop app **136,263,082 B（247 文件）**；`aapt2` 确认 `cn.wait.orbit.cmp` / 0.1.5 / 11 /
  targetSdk 36 / compileSdk 37；MSI 由 CI en-US 构建（本机 zh-CN WiX 本地化限制）。
- **性能**：`Pixel_10_Pro_XL` → `sdk_gphone16k_x86_64` API 37 / 16KB / SwiftShader，Release 0.1.5/11
  上 `cmp-mobile --gate --allow-jank-skip --expect-version 0.1.5 --expect-code 11 --record` exit 0：
  冷启 p50 **618ms** / p95 **974ms**、热启 p50 **290ms** / p95 **591ms**、TOTAL PSS 中位
  **42.2MB**、jank software-gpu `null` SKIP；基线已回写 0.1.5/11 指纹。Flutter 参照 x86_64
  release split APK（39,884,904 B）在同模拟器启动即 `libflutter.so` SIGSEGV，同口径 A/B 不可得
  （环境边界，不伪造对比）。
- **门禁**：静态/发版门禁 10 项 ×2 全 0、`parity-report` 10/10 →
  `docs/对齐报告-CMP-2026-12-26.md`；详见 `docs/PLAN-2026-12-26-round42.md` 阶段三/四。

## 12. 第四十七轮端到端发版验证记录（2026-12-29，版本 0.1.5 / versionCode 11）

- **参考项目交互**：外观页「底栏样式」三档（OS4 玻璃 / 悬浮 / 经典，均 Miuix 原语）；`OrbitScrollBar`
  Miuix 纵向滚动条接入任务列表/侧栏/设置主页/搜索；`ListFilterSummary` 列表激活筛选摘要条（可逐个清除
  chip + 清除全部）。
- **常态化自动对标**：`.github/workflows/mobile-cmp-nightly.yml`（每日 UTC 18:30 / 北京时间 02:30 定时 +
  手动：全量静态门禁 + 13 项对标报告 + `cmp-scorecard --run --gate`，始终上传 `orbit-cmp-nightly-report`
  artifact 与 Job Summary）；`parity-report` 13 门禁；`release-readiness --self-test` 11 项；`style-check`
  增 `basicText=0` / `nativeUi=0` 纯度规则。
- **回归**：`desktopTest --rerun-tasks` **501/501 ×2**（140 suites，0 fail / 0 skip，16m05s / 10m33s）；
  13 项静态/发版门禁 ×2 全绿；`cmp-scorecard --run --gate --record` → `SCORECARD_OK`（154 gate，
  recordedAt 2026-12-28T21:51:11.832Z）；`--self-test` 23/23；`parity-report` 13/13 →
  `docs/对齐报告-CMP-2026-12-29.md`。
- **产物**：Debug APK **20,509,566 B** / Release unsigned **4,230,301 B** / desktop app
  **136,580,555 B（247 文件）**；`aapt2`：`cn.wait.orbit.cmp` / 0.1.5 / 11 / minSdk 26 / targetSdk 36 /
  compileSdk 37；MSI 由 CI en-US 构建（本机 zh-CN WiX 本地化输出限制）。
- **性能复采**：20k/100k 搜索命中 **2,422× / 11,910×**、结构化未命中 **13,905× / 42,529×**、关键词过滤
  未命中 **3,351× / 44,483×**、摘要 **7,176× / 17,901×**、单勾选 0.226 / 1.23ms、写放大 10,652× / 53,761×、
  heap 27 / 78MB（汇总值见 `perf-metrics/cmp-scorecard-baselines.json`）。
- **宿主边界**：无在线 Android 设备（真机 jank / Android vitals 未测）、Play Console 灰度/Halt 与真实签名
  Secrets、iOS Xcode/TestFlight、OS 级全局热键、Rust 全景桥主路径如实登记（`docs/PARITY.md §二`、满分
  验收矩阵 §五）。

## 13. 第五十七轮端到端发版预演验证记录（2027-01-02，版本 0.1.5 / versionCode 11）

- **依赖最新线**：Miuix 七模块 `0.9.5-rc07 → 0.9.5-rc08`（Maven Central 当前最新），`deps-check --check`
  13/13 `DEPS_LATEST_OK`；发布 `verify-version` 增 `deps-check --check` 门禁（过期依赖同样拦停 tag 发布）。
- **一致性与容错修复**：云同步对齐 Flutter `43f2441`（冲突清空全量计数、`effectiveIntervalMinutes` 旧 0 回退 60、
  会话解锁态可观察、`CloudSyncService` 进程级串行闸、改密云端备份回滚、推送/拉取 `lastError`）；数据层审计修复
  （增量日志默认值回退、远端项目父级重映射、保存筛选器今天半开窗口、复制子任务层级）；交互审计修复
  （`OrbitConfirmSheet` 退场窗提交闸、桌面启动到期提醒即时送达）。
- **静态/发版门禁 ×2**：`sync-version --check` 0.1.5 (11)、`version-monotonic` 11 + 自检、`parity-check`
  `PARITY_OK`、`token-parity` 85/85、`style-check` 通过（`hex=0 duration=0 material=0 basicText=0 nativeUi=0`）、
  `ktlint-check` `KTLINT_OK`、`release-log-check` 0.1.5、`release-readiness` + 自检 12 项（检出 13 项）、
  `release-rollback --self-test` 18 项、`beta-version --self-test` 14 项、`cmp-mobile --self-test` 14 项、
  `cmp-scorecard --self-test`、`deps-check --self-test` 18 项与 `--check` 13/13 全绿。
- **回归**：全量 `:composeApp:desktopTest --rerun-tasks` **569/569（173 suites，0 fail / 0 skip，13m41s）**；`cmp-scorecard --run --gate`
  `SCORECARD_OK`（20k `pinyinHitSpeedup` 272.1× / 824.8×）。
- **产物**：Debug APK **20,968,092 B** / Release unsigned **4,246,460 B** / AAB **9,230,448 B** /
  desktop app **137,530,585 B（246 文件）** / MSI **73,613,740 B**（`Orbit CMP-0.1.5.msi`）；`aapt2` 复核 Release APK：
  `cn.wait.orbit.cmp` / 0.1.5 / versionCode 11 / minSdk 26 / targetSdk 36；未签名 Release 默认硬失败策略不变。
- **本机环境注记**：MSI 由 JDK 25 `jpackage` + `WIX_PATH=<gradle>/compose-jb/wix311` 在 UTF-8 控制台
  （`chcp 65001`）下构建成功；Android/iOS 真机、Play Console 分档灰度、真实签名 Secrets、iOS Xcode 工程仍属
  外部宿主边界（与 §7 同口径），本轮不伪造；`cmp-mobile --gate --allow-jank-skip` 无在线设备按脚本约定显式 SKIP。

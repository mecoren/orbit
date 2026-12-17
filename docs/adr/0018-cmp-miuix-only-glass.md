# ADR 0018：CMP 端纯 Miuix 技术栈与 miuix-blur 原生玻璃

- 状态：Superseded in part by ADR 0019（2026-12-17）——依赖口径恢复 Compose + Miuix + SaltUI；玻璃底座仍沿用本 ADR 的 `miuix-blur`
- 相关：`apps/mobile-cmp`、ADR 0015、ADR 0016
- 取代：2026-12-15 第十三/十四轮引入的 SaltUI 3.1.0 依赖与 `OrbitSaltTheme` 主题桥

## 背景

用户本轮明确技术栈硬约束：**全程只允许 Compose Multiplatform 与 Miuix UI，禁止任何其他
UI 框架或第三方 UI 组件库**。CMP 第十三轮曾为开关与实时玻璃引入 SaltUI，虽功能可用，
但违反该约束；同时 Miuix 0.9.4（当前最新稳定版，0.9.5 仍为 RC）已发布官方稳定模块
`top.yukonga.miuix.kmp:miuix-blur:0.9.4`，提供：

- `rememberLayerBackdrop()` / `Modifier.layerBackdrop(...)`：把内容录制进 `GraphicsLayer`；
- `Modifier.textureBlur` / `Modifier.drawBackdrop`：基于 `miuix-shader` 的原生背景模糊
  （含降采样高斯、颜色混合与噪声抖动，runtime shader 不可用时自动跳过）。

开关方面 Miuix 0.9.4 自带 `Switch`（胶囊轨道 + 可拖拽弹簧滑块）。

Android 侧一个实现约束：`miuix-blur-android` 的清单声明 `minSdk=33`（AGSL RuntimeShader
需要 API 33），而本工程与 Flutter 参考端保持 `minSdk=26`（Flutter 默认 24，本端历史口径 26）。
检查 0.9.4 源码：`isRuntimeShaderSupported()` 在 API < 33 返回 false，`drawBackdrop` 的
`effectiveEnabled = enabled && isRuntimeShaderSupported()` 为 false 时只走 `drawContent()`；
其余非 shader 路径（`rememberLayerBackdrop` / `layerBackdrop`）只用 Compose 通用 API。

## 决策

1. **依赖唯一性**：CMP 依赖仅保留 Compose Multiplatform + Miuix（`miuix-ui` + 官方
   `miuix-blur` 及其传递的 `miuix-shader`/`miuix-squircle`）。删除 `salt-ui` 依赖、
   `OrbitSaltTheme` 主题桥、全部 `com.moriafly.*` 引用；`parity-check` 与
   `release-readiness` 均把 SaltUI 列为禁用依赖。
2. **玻璃底座换 Miuix**：`OrbitGlass.kt` 的 `LocalOrbitGlassSource` 类型改为
   `LayerBackdrop?`；`OrbitGlassPanel` 用 `Modifier.clip(shape).background(回退面).textureBlur(...)`；
   `OrbitPageHeader` 用 `Modifier.orbitHeaderGlass(source, tint)`（`textureBlur` 整宽矩形）；
   `OrbitGlassHeaderPage` / `HomeShell` / `TodayScreen` 统一接 `rememberOrbitGlassSource()`
   + `Modifier.layerBackdrop`。采样源与消费方仍是兄弟节点。
3. **低版本安全回退**：AndroidManifest 增加
   `<uses-sdk tools:overrideLibrary="top.yukonga.miuix.kmp.blur" />`，保留 `minSdk 26`。
   API 33+ 走 Miuix 原生模糊；API 26–32 `textureBlur` 自动跳过，面板/页头由提前铺好的
   实色 `background` 兜底，不黑屏、不调用 API 33 符号。合并清单与 APK `aapt2 badging`
   复核 `minSdkVersion:'26'`。
4. **开关换 Miuix 原生**：`OrbitSwitch` 改 `top.yukonga.miuix.kmp.basic.Switch` + 从 Orbit
   token 派生的 `SwitchDefaults.switchColors(...)`；保留原函数签名，11 处调用点零改动。
5. **不升级 RC**：不引入 `miuix-glass`（当前仅 0.9.5-rc06）；待其发布稳定版后再评估用
   `GlassNavigationBar`/`GlassCard`/`GlassBottomSheet` 直接替换自绘承载，本轮保持稳定版口径。

## 后果

- 依赖面收敛为单一 UI 体系，消除「第二套库」升级/合规风险；Debug APK 由 25,839,601 B
  降至 **18,384,209 B**，Release（未签名）由 3,979,266 B 降至 **3,602,835 B**；
  MSI 由 79,987,874 B 降至 **67,689,162 B**。
- `OrbitGlassTest` 探针改用 Miuix `textureBlur`（`probe-miuix-glass.png`），像素标准差
  仍 > 8（实时采样有效）；底栏/FAB 几何断言与页头几何断言全部通过。
- API 26–32 玻璃为实色回退（视觉降级但功能/布局一致）；真机低版本行为需后续在设备上
  复核，若未来要求全版本玻璃，需提升 minSdk 至 33 或自实现非 AGSL 模糊。
- 历史文档中 SaltUI 相关轮次记录保留为沿革，当前口径以本 ADR 与 `PARITY.md` 第二十二轮
  记录为准。

## 验证

- `:composeApp:desktopTest --rerun-tasks` **227/227 ×2**（0 fail / 0 skip，含
  `OrbitGlassTest`、`MaintenanceTest` 3 例、`SettingsDataCardsTest`）；
- `:androidApp:assembleDebug` / `assembleRelease` 成功，APK `aapt2 dump badging` 复核
  package `cn.wait.orbit.cmp`、versionName `0.1.4`、versionCode `10`、minSdk `26`；
- `:desktopApp:createDistributable` 与 `packageMsi` 成功（WiX 3.11 解压到
  `$GRADLE_USER_HOME/compose-jb/wix311` + `WIX_PATH`）；
- `parity-check` / `style-check` / `ktlint-check` / `release-log-check` /
  `release-readiness --self-test` / `parity-report` 全部退出码 0。

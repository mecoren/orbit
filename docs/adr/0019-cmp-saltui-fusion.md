# ADR 0019：CMP 端恢复 SaltUI —— Miuix 主体 + SaltUI Switcher 融合

- 状态：Accepted（2026-12-17）
- 相关：`apps/mobile-cmp`、ADR 0015、ADR 0016、ADR 0018
- 修订：部分取代 ADR 0018 中「仅 Compose + Miuix、禁止 SaltUI」的依赖口径；玻璃底座继续沿用 ADR 0018 的 Miuix `miuix-blur`

## 背景

用户明确要求技术栈必须包含 **Compose Multiplatform + Miuix UI + SaltUI**，且仅允许这两套 UI 库。
ADR 0018 曾按当时的「纯 Miuix」解释移除 SaltUI 3.1.0，导致开关回到 Miuix `Switch`。
用户最新口径要求把 SaltUI 作为正式依赖与组件来源重新纳入；同时需要保留第十六/二十二轮已验证的
启动性能与玻璃稳定性结论：SaltUI 玻璃（Haze 采样/折射）在软件 GPU 下首帧 >15s，不能换回整壳玻璃。

## 决策

1. **依赖恢复且精确锁版**：`gradle/libs.versions.toml` 增回 `saltui = "3.1.0"`
   （Maven Central 最新稳定版，Apache-2.0）与 `io.github.moriafly:salt-ui`；
   `composeApp` commonMain 同时依赖 `miuix-ui`、`miuix-blur`、`salt-ui`。
   不直接声明/使用 Haze 或第三套 UI 库；SaltUI 的传递依赖不进入业务源码。
2. **主题桥恢复**：`OrbitTheme.kt` 增回 `OrbitSaltTheme`，将 Orbit token 映射成
   `SaltColors/SaltConfigs/SaltDynamicColors/SaltTextStyles/SaltDimens/SaltShapes`；
   只包 SaltUI 子树，避免 `SaltTheme` 覆盖 Miuix 组件的全局字色/字阶。色板按引用缓存。
3. **组件择优融合**：`OrbitSwitch` 使用 SaltUI `Switcher(state, onChange)`——未选中圆环在选中时
   形变为竖条，拖拽/回弹走库内 folme 弹簧；`OrbitSettingsSwitchRow` 保留整行可点；
   按钮/勾选/输入/弹层/导航/玻璃仍由 Miuix 或同语言自绘原语承载。
4. **玻璃不回退**：底栏/FAB/页头实时玻璃继续走 Miuix 官方 `miuix-blur`（`LayerBackdrop` +
   `textureBlur`，API 26–32 自动实色回退）；不再使用 `Modifier.glass` / `GlassEffect` / Haze。
5. **上架硬化**：Android 壳保持 `dependenciesInfo { includeInApk = false; includeInBundle = false }`，
   按 SaltUI 官方口径关闭依赖上报（SaltUI 动画使用 ART 内部 API 兜底）。
6. **门禁同步**：`parity-check` 与 `release-readiness` 改为强制同时存在 Miuix + SaltUI 精确依赖，
   仍禁止 Material3/shadcn 等其它 UI 框架；主题桥与 Switcher 接入、无 Haze 直用进入断言；
   开源组件清单「关于页」新增 SaltUI 3.1.0 条目。

## 后果

- 应用恢复 SaltUI 3.1.0 依赖（含其传递的 Haze 运行库，但业务代码不直接依赖），APK/安装包体积
  将比纯 Miuix 版本增大；以本轮实测构建字节数为准。
- 开关视觉由 Miuix 胶囊切为 SaltUI 的圆环→竖条形变，是用户要求的 SaltUI 原生体验；
  其余页面几何、颜色 token 与业务逻辑不变。
- 玻璃性能保持第二十二轮结论，不重新引入已定位的软件 GPU 启动/ANR 风险。

## 验证

- `:composeApp:compileKotlinDesktop` 通过；
- `:composeApp:desktopTest --rerun-tasks` **265/265**（0 fail / 0 skip，81 suites；本机 20m06s，
  含 `SettingsSubpagesParityTest` 开源组件 SaltUI 断言、`OrbitGlassTest` 玻璃采样、备份/设置等开关交互）；
- `:androidApp:assembleDebug` / `:androidApp:assembleRelease`（6m36s）与 `:desktopApp:createDistributable`（1m54s）通过：
  Debug APK **26,051,996 B**、Release unsigned **3,889,785 B**、desktop app **144,978,748 B**（252 文件）；
- `parity-check` / `style-check` / `ktlint-check` / `release-log-check` /
  `release-readiness --self-test` / `parity-report` / `bump:check` 全部退出码 0。

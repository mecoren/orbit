# ADR 0020：CMP 端 Miuix OS4 纯栈收口 —— 移除 SaltUI、主题与组件全面归 Miuix

- 状态：Accepted（2026-12-21）
- 相关：`apps/mobile-cmp`、ADR 0015、ADR 0016、ADR 0018、ADR 0019
- 修订：取代 ADR 0019 关于 SaltUI 依赖与 `OrbitSaltTheme`/`Switcher` 的口径；扩写 ADR 0018 的纯 Miuix 约束到 OS4 主题与全套组件。

## 背景

用户明确要求 `apps/mobile-cmp` 全程 100% 采用 Compose Multiplatform + Miuix UI，不引入第三方 UI
组件库、不使用平台原生组件；同时要求所有动效以 Miuix 原生实现为基准。仓库曾在第二十六轮
按当时用户口径恢复 SaltUI 3.1.0（ADR 0019），但它与当前「唯一 UI 库 = Miuix」及最新
Miuix 0.9.5-rc06 已提供的 OS4 能力（`miuix-glass` / `miuix-preference` / `miuix-material` /
`miuix-icons-symbol`）重复且带来额外传递依赖与体积。

## 决策

1. **唯一 UI 栈**：依赖只允许 Compose Multiplatform 1.13.0 + Miuix 0.9.5-rc06 全家桶
   （`miuix-ui` / `miuix-blur` / `miuix-glass` / `miuix-preference` / `miuix-material` /
   `miuix-icons-symbol`）；删除 `salt-ui`、`OrbitSaltTheme`、SaltUI `Switcher`、盐系 ripple 与
   Haze 传递依赖，禁止 Material3/shadcn 或其它第三方 UI 组件库。
2. **主题走 Miuix ThemeController**：默认 #3482FF 原生亮/暗色板，18 档主题色种子经 Monet
   （`ThemePaletteStyle.TonalSpot`）派生整套 Material 3 色板；Orbit 语义色全部由当前 Miuix
   `Colors` 角色派生，外观页保留亮暗预览卡、主题色种子下拉与自定义取色。
3. **壳层走 OS4 玻璃原语**：`GlassTopAppBar` 渐进模糊页头、`GlassNavigationBar` 胶囊底栏
   （手势区让位、选中胶囊可拖动）、模块根页 `HorizontalPager` 弹簧左右滑动切页；
   FAB/局部玻璃继续使用 `miuix-blur`（`LayerBackdrop` + `textureBlur`，无 shader 时实色回退）。
4. **组件统一 Miuix 原语**：设置/外观页走 `Card` + ArrowPreference / SwitchPreference /
   `GlassDropdownPreference`；勾选、开关、按钮、输入、弹层、下拉、导航均走 Miuix 组件；
   按压反馈统一 `LocalIndication`（Miuix 主题提供）；自绘仅限 Miuix 无等价物且属产品规格的
   日历/热力图/轻提示等原语层组件。
5. **软件渲染回退**：新增 `orbitNativeGlassSupported()`——Android API<33 或软件渲染环境
   （`ranchu` / `goldfish` / `sdk_gphone` / `generic` / `swiftshader`）关闭 RuntimeShader：
   底栏走 `GlassNavigationBar(backdrop = null)` 库内 `surfaceContainer` 实色胶囊、
   FAB 回退实心强调色、页头纯色、`OrbitGlassPanel` / `orbitHeaderGlass` 跳过 `textureBlur`；
   避免 SwiftShader 编译 RuntimeShader 失败（`memory exhausted`）导致数秒启动慢帧。
   真机 GPU 与桌面仍启用完整 OS4 玻璃。
6. **上架硬化沿用**：`dependenciesInfo` 保持关闭（APK/Bundle 均不写依赖元数据块）；
   Android minSdk 26 通过 `tools:overrideLibrary="top.yukonga.miuix.kmp.blur"` 保留，
   API<33 自动回退实色。
7. **门禁固化**：`parity-check` / `release-readiness` / `token-parity` 强制上述 Miuix 模块与
   禁 SaltUI/Material3/shadcn；开源组件清单同步 Miuix Blur/Glass/Preference/Material/Icons Symbol
   条目，不再列 SaltUI。

## 后果

- UI 依赖收敛为单一 Miuix 生态，APK/安装包不再携带 SaltUI/Haze 传递依赖；设置分组卡改由
  Miuix `Card`（`surfaceContainer`）承载，开关改 Miuix `Switch`/`SwitchPreference`，
  视觉语言与 HyperOS 4 / 参考项目 c001apk、Melox 一致。
- 强调色默认值由 Flutter 旧 token `#4E8CFF` 改为 Miuix 原生 `#3482FF`（可由 18 档种子色或
  自定义色覆盖）；`token-parity.mjs` 改为校验 Miuix OS4 基线与功能色/间距/圆角逐值，
  不再逐值对拍已弃用的 Flutter 色板常量。
- 业务逻辑、数据口径与 Flutter 对齐结论不变；历史轮次文档中的 SaltUI 记录保留为沿革，
  不再代表现行技术栈。

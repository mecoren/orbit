# iOS 壳（需 macOS + Xcode）

`apps/mobile-cmp/iosApp` 是薄壳工程说明；Kotlin 侧入口
`composeApp/src/iosMain/.../MainViewController.kt` 已导出
`MainViewController()`，依赖 Gradle 产出的 `ComposeApp.framework`。

## 在 macOS 上落地 Xcode 工程

1. 生成框架：
   ```bash
   ./gradlew :composeApp:linkDebugFrameworkIosSimulatorArm64
   # 真机：linkDebugFrameworkIosArm64
   ```
2. 用 Xcode 新建 iOS App（SwiftUI，Bundle id `cn.wait.orbit.cmp`），把本目录
   `iosApp/iOSApp.swift`、`Info.plist` 加入工程。
3. Build Settings：
   - `Framework Search Paths` 指向
     `composeApp/build/bin/iosSimulatorArm64/debugFramework`
   - `Other Linker Flags` 加 `-framework ComposeApp`
4. Run（模拟器或真机）。数据落 NSUserDefaults（见 `OrbitStorage.ios.kt`）。

> 本仓开发机为 Windows，iOS 目标只做编译矩阵登记；框架与 Swift 入口在
> macOS 上需按上面步骤验证一次。

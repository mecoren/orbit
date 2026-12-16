# iOS 壳（需 macOS + Xcode）

`apps/mobile-cmp/iosApp` 是薄壳工程说明；Kotlin 侧入口
`composeApp/src/iosMain/.../MainViewController.kt` 已导出
`MainViewController()`，依赖 Gradle 产出的 `ComposeApp.framework`。

## 已实现的 iOS 平台能力（Kotlin/Native `iosMain`）

| 端口 | 实现 |
| --- | --- |
| 文件导入/导出（`IosFileIO.kt`） | `UIDocumentPickerViewController`（asCopy 导入 / 临时文件 forExportingURLs 导出）；拍照回落选图 |
| 自动备份（`BackupStore.ios.kt`） | `Application Support/backups` 读写删列表（NSData 原子写） |
| 系统提醒（`ReminderPlatform.ios.kt`） | `UNUserNotificationCenter`：单次 `UNTimeIntervalNotificationTrigger`、持续提醒 ≥60s 重复、重排/取消按 `orbit-reminder-` 前缀 |
| 每日摘要（`DigestPlatform.ios.kt`） | `UNCalendarNotificationTrigger` 每日重复（`orbit-digest`） |
| 生物识别（`BiometricVault.ios.kt`） | `LAContext` Face ID/Touch ID 闸门 + Keychain（ThisDeviceOnly）保存主密码；Info.plist 已配 `NSFaceIDUsageDescription` |
| 小组件数据面（`WidgetPlatform.ios.kt`） | App Group `group.cn.wait.orbit.cmp` 共享 UserDefaults 写快照/消费勾选队列 |
| 前台通知展示（`iOSApp.swift`） | `AppDelegate` 设置 `UNUserNotificationCenterDelegate`，前台同样弹横幅 |

> 以上 Kotlin/Native 文件已用 `kotlinc-native -target ios_simulator_arm64 -produce library`
> 做过平台 API 类型检查；完整 framework 链接/真机运行仍需 macOS + Xcode（CI `ios-framework` job）。

## 在 macOS 上落地 Xcode 工程

1. 生成框架：
   ```bash
   ./gradlew :composeApp:linkDebugFrameworkIosSimulatorArm64
   # 真机：linkDebugFrameworkIosArm64
   ```
2. 用 Xcode 新建 iOS App（SwiftUI，Bundle id `cn.wait.orbit.cmp`），把本目录
   `iosApp/iosApp/iOSApp.swift`、`Info.plist`、`Orbit.entitlements` 加入工程。
3. Build Settings：
   - `Framework Search Paths` 指向
     `composeApp/build/bin/iosSimulatorArm64/debugFramework`
   - `Other Linker Flags` 加 `-framework ComposeApp`
   - Signing & Capabilities 添加 App Group `group.cn.wait.orbit.cmp`
4. 小组件扩展：Xcode 新建 Widget Extension target（Bundle id
   `cn.wait.orbit.cmp.widget`），加入 `iosApp/OrbitWidget/OrbitWidget.swift`、
   `Info.plist`、`OrbitWidget.entitlements`（同一 App Group）。
   Kotlin 侧 `WidgetPlatform.refresh` 写共享 UserDefaults 快照；
   扩展勾选写 `orbit_widget_toggles`，应用启动/回前台由 `consumeToggles` 落库。
5. Run（模拟器或真机）。本机数据落 NSUserDefaults（见 `OrbitStorage.ios.kt`）。

> 本仓开发机为 Windows，完整 framework 与 Swift 壳需在 macOS 上验证一次。

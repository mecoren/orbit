plugins {
    alias(libs.plugins.kotlinJvm)
    alias(libs.plugins.composeCompiler)
    alias(libs.plugins.composeMultiplatform)
}

java {
    sourceCompatibility = JavaVersion.VERSION_21
    targetCompatibility = JavaVersion.VERSION_21
}

kotlin {
    compilerOptions {
        jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_21)
    }
}

dependencies {
    implementation(project(":composeApp"))
    implementation(compose.desktop.currentOs)
}

compose.desktop {
    application {
        mainClass = "cn.wait.orbit.cmp.DesktopMainKt"
        nativeDistributions {
            // 与 Tauri 主桌面壳（packageName=Orbit）区分：两者同 Release 分发，
            // 同名会互相覆盖安装目录/开始菜单，故 CMP 壳固定带 CMP 后缀。
            packageName = "Orbit CMP"
            packageVersion = "0.1.5"
            description = "循迹 Orbit（CMP 壳）—— 本地优先的任务管理"
            vendor = "cn.wait"
            targetFormats(
                org.jetbrains.compose.desktop.application.dsl.TargetFormat.Msi,
                org.jetbrains.compose.desktop.application.dsl.TargetFormat.Dmg,
                org.jetbrains.compose.desktop.application.dsl.TargetFormat.Deb,
            )
            macOS {
                bundleID = "cn.wait.orbit.cmp"
            }
            windows {
                menuGroup = "Orbit CMP"
                upgradeUuid = "6E7F1B52-3F6C-4A8E-9E7A-2F5D1C8B9A10"
            }
        }
    }
}

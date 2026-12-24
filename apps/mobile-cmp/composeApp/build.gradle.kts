import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    alias(libs.plugins.kotlinMultiplatform)
    alias(libs.plugins.kotlinSerialization)
    alias(libs.plugins.composeCompiler)
    alias(libs.plugins.composeMultiplatform)
    id("com.android.kotlin.multiplatform.library")
}

kotlin {
    android {
        namespace = "cn.wait.orbit.cmp.shared"
        // Compose 1.13 依赖声明 minCompileSdk=37.1，但 AGP 9 的 KMP 库 DSL
        // 尚未暴露 compileSdkMinor；应用壳已按 37.1 编译，库侧关闭该元数据检查
        // （gradle.properties: android.experimental.disableCompileSdkChecks）。
        compileSdk = 37
        minSdk = 26
        // miuix-nav 的公开内联导航 API 以 JVM 21 字节码发布，消费端统一 JVM 21。
        compilerOptions {
            jvmTarget.set(JvmTarget.JVM_21)
        }
    }
    jvm("desktop") {
        compilerOptions {
            jvmTarget.set(JvmTarget.JVM_21)
        }
    }
    iosArm64()
    iosSimulatorArm64()

    sourceSets {
        commonMain.dependencies {
            implementation(libs.compose.runtime)
            implementation(libs.compose.foundation)
            implementation(libs.compose.ui)
            implementation(libs.compose.animation)
            implementation(libs.miuix.ui)
            implementation(libs.miuix.blur)
            implementation(libs.miuix.glass)
            implementation(libs.miuix.preference)
            implementation(libs.miuix.material)
            implementation(libs.miuix.nav)
            implementation(libs.miuix.icons.symbol)
            implementation(libs.kotlinx.coroutines.core)
            implementation(libs.kotlinx.serialization.json)
            implementation(libs.kotlinx.datetime)
            implementation(libs.ktor.client.core)
            implementation(libs.cryptography.core)
        }
        commonTest.dependencies {
            implementation(kotlin("test"))
        }
        androidMain.dependencies {
            implementation(libs.androidx.activity.compose)
            implementation(libs.ktor.client.okhttp)
            implementation(libs.cryptography.provider.jdk)
            implementation(libs.androidx.fragment)
            implementation(libs.androidx.biometric)
        }
        val desktopMain by getting {
            dependencies {
                implementation(libs.ktor.client.cio)
                implementation(libs.cryptography.provider.jdk)
            }
        }
        iosMain.dependencies {
            implementation(libs.ktor.client.darwin)
            implementation(libs.cryptography.provider.apple)
        }
        getByName("desktopTest").dependencies {
            implementation(compose.desktop.currentOs)
            implementation(libs.compose.ui.test.junit4.desktop)
            implementation("junit:junit:4.13.2")
        }
    }
}

// 100k 任务记分板同时保留两份快照与落盘字符串，默认测试堆会 OOM；统一给桌面测试 1.5G。
tasks.withType<org.gradle.api.tasks.testing.Test>().configureEach {
    maxHeapSize = "1536m"
}

import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    alias(libs.plugins.kotlinMultiplatform)
    alias(libs.plugins.kotlinSerialization)
    alias(libs.plugins.composeCompiler)
    alias(libs.plugins.composeMultiplatform)
    alias(libs.plugins.androidApplication)
}

kotlin {
    androidTarget {
        compilerOptions {
            jvmTarget.set(JvmTarget.JVM_17)
        }
    }
    jvm("desktop") {
        compilerOptions {
            jvmTarget.set(JvmTarget.JVM_17)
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
            implementation(libs.kotlinx.coroutines.core)
            implementation(libs.kotlinx.serialization.json)
            implementation(libs.kotlinx.datetime)
        }
        commonTest.dependencies {
            implementation(kotlin("test"))
        }
        androidMain.dependencies {
            implementation(libs.androidx.activity.compose)
        }
        val desktopMain by getting {
            dependencies {
                implementation(compose.desktop.currentOs)
            }
        }
        val desktopTest by getting {
            dependencies {
                implementation(compose.desktop.currentOs)
                implementation("org.jetbrains.compose.ui:ui-test-junit4-desktop:1.11.1")
                implementation("junit:junit:4.13.2")
            }
        }
    }
}

android {
    namespace = "cn.wait.orbit.cmp"
    compileSdk = 37

    defaultConfig {
        applicationId = "cn.wait.orbit.cmp"
        minSdk = 26
        targetSdk = 36
        versionCode = 10
        versionName = "0.1.4"
    }

    signingConfigs {
        // 正式签名从环境变量注入（CI Secrets），本地缺省时不启用 release 签名。
        val keystore = System.getenv("ORBIT_CMP_KEYSTORE")
        if (keystore != null) {
            create("release") {
                storeFile = file(keystore)
                storePassword = System.getenv("ORBIT_CMP_STORE_PASSWORD")
                keyAlias = System.getenv("ORBIT_CMP_KEY_ALIAS")
                keyPassword = System.getenv("ORBIT_CMP_KEY_PASSWORD")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro",
            )
            signingConfig = signingConfigs.findByName("release")
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

compose.desktop {
    application {
        mainClass = "cn.wait.orbit.cmp.MainKt"
        nativeDistributions {
            packageName = "Orbit"
            packageVersion = "0.1.4"
            description = "循迹 Orbit —— 本地优先的任务管理"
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
                menuGroup = "Orbit"
                upgradeUuid = "6E7F1B52-3F6C-4A8E-9E7A-2F5D1C8B9A10"
            }
        }
    }
}

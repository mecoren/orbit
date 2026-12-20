plugins {
    alias(libs.plugins.androidApplication)
}

android {
    namespace = "cn.wait.orbit.cmp"
    compileSdk = 37
    compileSdkMinor = 1

    defaultConfig {
        applicationId = "cn.wait.orbit.cmp"
        minSdk = 26
        targetSdk = 36
        versionCode = 10
        versionName = "0.1.4"
    }

    signingConfigs {
        // 正式签名从环境变量注入（CI Secrets），四件齐全才创建配置：缺任一项按未签名
        // 处理，由下方 release 硬门禁给出可读失败信息，空字符串环境变量不会误建配置。
        val keystore = System.getenv("ORBIT_CMP_KEYSTORE")?.takeIf { it.isNotBlank() }
        val storePassword = System.getenv("ORBIT_CMP_STORE_PASSWORD")?.takeIf { it.isNotBlank() }
        val keyAlias = System.getenv("ORBIT_CMP_KEY_ALIAS")?.takeIf { it.isNotBlank() }
        val keyPassword = System.getenv("ORBIT_CMP_KEY_PASSWORD")?.takeIf { it.isNotBlank() }
        if (keystore != null && storePassword != null && keyAlias != null && keyPassword != null) {
            create("release") {
                storeFile = file(keystore)
                this.storePassword = storePassword
                this.keyAlias = keyAlias
                this.keyPassword = keyPassword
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

    // CMP 端仅使用 Compose + Miuix + SaltUI。SaltUI 动画依赖 ART 内部 API 兜底路径
    // （AndroidHiddenApiBypass）；按 SaltUI 官方口径关闭依赖信息上报，避免依赖元数据
    // 被 Google Play 拒收（APK/Bundle 均不写入 dependencies 块）。
    dependenciesInfo {
        includeInApk = false
        includeInBundle = false
    }
}

dependencies {
    implementation(project(":composeApp"))
    implementation(libs.androidx.activity.compose)
    // MainActivity 继承 OrbitActivity(FragmentActivity)，编译期需要 fragment 类。
    implementation(libs.androidx.fragment)
}

// 发版安全门禁：正式 release 必须注入签名环境变量；本地/CI 仅做 R8 校验时
// 显式传 -PorbitCmpAllowUnsignedRelease=true，避免无意产出“看起来可发”的未签名包。
tasks.matching { it.name == "assembleRelease" || it.name == "bundleRelease" }.configureEach {
    doFirst {
        if (android.signingConfigs.findByName("release") == null && !project.hasProperty("orbitCmpAllowUnsignedRelease")) {
            throw GradleException(
                "Release 构建缺少签名配置：请注入 ORBIT_CMP_KEYSTORE / ORBIT_CMP_STORE_PASSWORD / " +
                    "ORBIT_CMP_KEY_ALIAS / ORBIT_CMP_KEY_PASSWORD；仅做本地或 CI 未签名 R8 校验时显式传 " +
                    "-PorbitCmpAllowUnsignedRelease=true",
            )
        }
    }
}

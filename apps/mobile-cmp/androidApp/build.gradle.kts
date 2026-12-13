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

dependencies {
    implementation(project(":composeApp"))
    implementation(libs.androidx.activity.compose)
    // MainActivity 继承 OrbitActivity(FragmentActivity)，编译期需要 fragment 类。
    implementation("androidx.fragment:fragment:1.7.1")
}

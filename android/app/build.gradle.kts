plugins {
    id("com.android.application")
}

android {
    namespace = "id.neyhra.chat"
    compileSdk = 34

    defaultConfig {
        applicationId = "id.neyhra.chat"
        minSdk = 26
        targetSdk = 34
        versionCode = 3
        versionName = "2.0.1"
        ndk { abiFilters += listOf("arm64-v8a") }
    }

    val ksPath: String? = System.getenv("NEYHRA_KS_PATH")
    signingConfigs {
        if (ksPath != null) {
            create("release") {
                storeFile = file(ksPath)
                storePassword = System.getenv("NEYHRA_KS_PASS")
                keyAlias = System.getenv("NEYHRA_KEY_ALIAS")
                keyPassword = System.getenv("NEYHRA_KEY_PASS")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            signingConfig = if (ksPath != null) signingConfigs.getByName("release")
                            else signingConfigs.getByName("debug")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    // .so Rust sudah di-strip oleh cargo; jangan minta AGP memakai NDK lagi
    packaging {
        jniLibs { keepDebugSymbols += "**/*.so" }
    }

    lint { checkReleaseBuilds = false; abortOnError = false }
}

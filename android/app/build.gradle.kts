plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
}

android {
    namespace = "ing.observ.app"
    compileSdk {
        // The photo picker's location metadata API needs SDK extension 23.
        version = release(37) {
            minorApiLevel = 1
        }
    }

    defaultConfig {
        applicationId = "ing.observ.app"
        minSdk = 28
        targetSdk = 36
        versionCode = 1
        versionName = "0.1.0"
        // Every device Android 9+ runs on that matters is 64-bit.
        ndk {
            abiFilters += listOf("arm64-v8a", "x86_64")
        }
        // The observ.ing server to talk to. Build against another one, such
        // as a local appview, with -PobservingUrl=http://127.0.0.1:3000 (or
        // OBSERVING_URL with make).
        val observingUrl = (findProperty("observingUrl") as String?)
            ?.trim()?.trimEnd('/')?.takeIf { it.isNotEmpty() }
            ?: "https://observ.ing"
        buildConfigField("String", "OBSERVING_URL", "\"$observingUrl\"")
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_11
        targetCompatibility = JavaVersion.VERSION_11
    }
    buildFeatures {
        compose = true
        buildConfig = true
    }
    // The map styles the app ships, which the iOS app shares.
    sourceSets {
        getByName("main") {
            assets.directories.add("../../maps")
        }
    }
}

dependencies {
    implementation(project(":shared"))
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.lifecycle.runtime.ktx)
    implementation(libs.androidx.activity.compose)
    implementation(platform(libs.androidx.compose.bom))
    implementation(libs.androidx.compose.ui)
    implementation(libs.androidx.compose.ui.tooling.preview)
    implementation(libs.androidx.compose.material3)
    implementation(libs.androidx.compose.icons)
    implementation(libs.androidx.navigation.compose)
    implementation(libs.androidx.exifinterface)
    implementation(libs.androidx.photopicker.activity)
    implementation(libs.coil.compose)
    implementation(libs.coil.network)
    implementation(libs.maplibre)
}

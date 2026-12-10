import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

// Release signing comes from CI secrets (one fixed key, so every new APK installs over the last one);
// without them the release build is signed with the debug key.
val ks = System.getenv("ZENKO_KEYSTORE")?.takeIf { it.isNotBlank() }?.let { file(it) }

android {
    namespace = "zenko.phone"
    compileSdk = 36
    defaultConfig {
        applicationId = "app.zenko.phone"
        minSdk = 28
        targetSdk = 35
        versionCode = (System.getenv("ZENKO_VERSION_CODE") ?: "1").toInt()
        versionName = System.getenv("ZENKO_VERSION_NAME") ?: "1.0.0"
    }
    signingConfigs {
        if (ks != null && ks.exists()) {
            create("zenko") {
                storeFile = ks
                storePassword = System.getenv("ZENKO_KEYSTORE_PASSWORD")
                keyAlias = System.getenv("ZENKO_KEY_ALIAS") ?: "zenko"
                keyPassword = System.getenv("ZENKO_KEY_PASSWORD") ?: System.getenv("ZENKO_KEYSTORE_PASSWORD")
            }
        }
    }
    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            signingConfig = signingConfigs.findByName("zenko") ?: signingConfigs.getByName("debug")
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures { compose = true }
    testOptions {
        unitTests.isIncludeAndroidResources = true
        // Compose's captureToImage needs Robolectric's hardware renderer for PixelCopy
        unitTests.all { it.systemProperty("robolectric.pixelCopyRenderMode", "hardware") }
    }
    packaging { resources.excludes += "/META-INF/{AL2.0,LGPL2.1}" }
}

kotlin { compilerOptions { jvmTarget.set(JvmTarget.JVM_17) } }

dependencies {
    implementation(project(":core"))
    implementation("androidx.core:core-ktx:1.16.0")
    implementation("androidx.activity:activity-compose:1.10.1")
    implementation(platform("androidx.compose:compose-bom:2025.05.01"))
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.9.0")
    implementation("androidx.lifecycle:lifecycle-service:2.9.0")
    implementation("androidx.work:work-runtime-ktx:2.10.1")
    implementation("androidx.health.connect:connect-client:1.1.0")
    implementation("com.google.android.gms:play-services-code-scanner:16.1.0")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.10.2")

    // screenshots of the real screens on the JVM (Robolectric native graphics), see src/test
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.robolectric:robolectric:4.14.1")
    testImplementation("androidx.test.ext:junit:1.2.1")
    testImplementation(platform("androidx.compose:compose-bom:2025.05.01"))
    testImplementation("androidx.compose.ui:ui-test-junit4")
    debugImplementation("androidx.compose.ui:ui-test-manifest")
}

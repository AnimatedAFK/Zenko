import java.util.Properties
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

// one place for the version: raise both numbers for every release (website/app/version.json carries the same)
val appVersion = Properties().apply { rootProject.file("version.properties").inputStream().use { load(it) } }

// Release signing comes from the environment (one fixed key, so every new APK installs over the last one);
// without it the release build is signed with the debug key.
val ks = System.getenv("ZENKO_KEYSTORE")?.takeIf { it.isNotBlank() }?.let { file(it) }

android {
    namespace = "zenko.phone"
    compileSdk = 36
    defaultConfig {
        applicationId = "app.zenko.phone"
        minSdk = 26
        targetSdk = 35
        versionCode = appVersion.getProperty("code").toInt()
        versionName = appVersion.getProperty("version")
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
    buildFeatures { compose = true; buildConfig = true }
    testOptions {
        unitTests.isIncludeAndroidResources = true
    }
    sourceSets["main"].assets.srcDir(layout.buildDirectory.dir("site"))
    packaging { resources.excludes += "/META-INF/{AL2.0,LGPL2.1}" }
}

// the app shows the website itself: website/ goes into the APK as it is, minus what only the web needs
val site = tasks.register<Sync>("site") {
    from(rootProject.file("../website")) { exclude("app/**", "sw.js", "vercel.json", "manifest.webmanifest", "icons/maskable-512.png", "icons/icon-512.png", "favicon.ico", "img/og*") }
    into(layout.buildDirectory.dir("site/web"))
}
tasks.named("preBuild") { dependsOn(site) }

kotlin { compilerOptions { jvmTarget.set(JvmTarget.JVM_17) } }

dependencies {
    implementation(project(":core"))
    implementation("androidx.core:core-ktx:1.16.0")
    implementation("androidx.fragment:fragment:1.8.6") // Play services brings an old one that breaks permission results
    implementation("androidx.webkit:webkit:1.13.0")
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

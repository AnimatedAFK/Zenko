// The Android plugin only loads where there is an Android SDK (CI); :core is plain Kotlin and builds anywhere.
buildscript {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
    dependencies {
        classpath("org.jetbrains.kotlin:kotlin-gradle-plugin:2.1.21")
        classpath("org.jetbrains.kotlin:compose-compiler-gradle-plugin:2.1.21")
        val sdk = System.getenv("ANDROID_HOME") ?: System.getenv("ANDROID_SDK_ROOT")
        if (sdk != null || file("local.properties").exists()) classpath("com.android.tools.build:gradle:8.10.1")
    }
}

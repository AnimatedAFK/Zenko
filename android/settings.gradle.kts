pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}
dependencyResolutionManagement {
    repositories {
        google()
        mavenCentral()
    }
}
rootProject.name = "ZenkoPhone"
include(":core")
// the Android app needs the Android SDK; without one (e.g. a plain JVM box) only :core builds and tests
val sdk = System.getenv("ANDROID_HOME") ?: System.getenv("ANDROID_SDK_ROOT")
if (sdk != null || file("local.properties").exists()) include(":app")

// Only to test the plugin by itself (`just test-install-referrer`): in the
// app, its own settings take the plugin in.
pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
    // As the app's own project.
    plugins {
        id("com.android.library") version "9.5.2"
        id("org.jetbrains.kotlin.android") version "2.2.10"
    }
}

dependencyResolutionManagement {
    repositories {
        google()
        mavenCentral()
    }
}

rootProject.name = "tauri-plugin-install-referrer"

include(":tauri-android")
project(":tauri-android").projectDir = file(System.getenv("TAURI_ANDROID_DIR"))

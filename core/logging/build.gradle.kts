import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    alias(libs.plugins.kotlinMultiplatform)
    alias(libs.plugins.androidLibrary)
}

kotlin {
    jvmToolchain(25)
    androidTarget {
        compilerOptions {
            jvmTarget.set(JvmTarget.JVM_21)
        }
    }
    jvm {
        compilerOptions {
            jvmTarget.set(JvmTarget.JVM_21) // Android uses these classes
        }
    }
    iosX64()
    iosArm64()
    iosSimulatorArm64()

    sourceSets {
        commonMain.dependencies {
            api(libs.kermit)
        }
        androidMain.dependencies {
            // The GitLive libraries leave out the version of Firebase that they compile against.
            implementation(project.dependencies.platform(libs.firebase.bom))
            implementation(libs.gitlive.firebase.app)
            implementation(libs.gitlive.firebase.crashlytics)
        }
    }
}

android {
    namespace = "com.controldesk.logging"
    compileSdk = libs.versions.android.compileSdk.get().toInt()
    defaultConfig {
        minSdk = libs.versions.android.minSdk.get().toInt()
    }
}

import org.jetbrains.kotlin.gradle.dsl.JvmTarget
import java.util.Properties
plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}
val signingPropsFile = file((System.getenv("HOME") ?: System.getProperty("user.home")) + "/.aether-transfer-android-signing.properties")
val signingProps = Properties().apply { if (signingPropsFile.exists()) signingPropsFile.inputStream().use { load(it) } }
android {
    namespace = "com.leunami.aethertransfer"
    compileSdk = 36
    defaultConfig {
        applicationId = "com.leunami.aethertransfer"
        minSdk = 26
        targetSdk = 36
        versionCode = 3
        versionName = "0.1.2"
        ndk { abiFilters += "arm64-v8a" }
    }
    signingConfigs {
        create("release") {
            if (signingPropsFile.exists()) {
                storeFile = file(signingProps.getProperty("storeFile"))
                storePassword = signingProps.getProperty("storePassword")
                keyAlias = signingProps.getProperty("keyAlias")
                keyPassword = signingProps.getProperty("keyPassword")
            }
        }
    }
    buildTypes {
        release {
            isMinifyEnabled = false
            if (signingPropsFile.exists()) signingConfig = signingConfigs.getByName("release")
        }
    }
    compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
    buildFeatures { compose = true }
    lint { checkReleaseBuilds = false }
}
kotlin { compilerOptions { jvmTarget.set(JvmTarget.JVM_17) } }
configurations.all {
    exclude(group = "androidx.compose.ui", module = "ui-jvmstubs")
    exclude(group = "androidx.compose.foundation", module = "foundation-jvmstubs")
    exclude(group = "androidx.compose.material", module = "material-ripple-jvmstubs")
    exclude(group = "androidx.compose.material3", module = "material3-desktop")
    exclude(group = "androidx.compose.foundation", module = "foundation-layout-jvmstubs")
    exclude(group = "androidx.compose.material", module = "material-icons-core-desktop")
    exclude(group = "androidx.compose.ui", module = "ui-desktop")
    exclude(group = "androidx.compose.ui", module = "ui-text-jvmstubs")
    exclude(group = "androidx.compose.ui", module = "ui-graphics-jvmstubs")
    exclude(group = "androidx.compose.ui", module = "ui-unit-jvmstubs")
    exclude(group = "androidx.compose.ui", module = "ui-geometry-jvmstubs")
    exclude(group = "androidx.compose.ui", module = "ui-util-jvmstubs")
    exclude(group = "androidx.compose.animation", module = "animation-jvmstubs")
    exclude(group = "androidx.compose.animation", module = "animation-core-jvmstubs")
    exclude(group = "androidx.compose.runtime", module = "runtime-jvmstubs")
    exclude(group = "androidx.compose.runtime", module = "runtime-saveable-jvmstubs")
    exclude(group = "androidx.compose.material3", module = "material3-jvmstubs")
    exclude(group = "androidx.lifecycle", module = "lifecycle-runtime-compose-desktop")
    resolutionStrategy {
        force("androidx.compose.material:material-icons-core:1.7.6")
        force("androidx.compose.material:material-ripple:1.7.6")
        force("androidx.compose.animation:animation:1.7.6")
        force("androidx.compose.animation:animation-core:1.7.6")
    }
}
dependencies {
    implementation("androidx.core:core-ktx:1.13.1")
    implementation("androidx.activity:activity-compose:1.9.3")
    implementation("androidx.compose.ui:ui:1.7.6")
    implementation("androidx.compose.foundation:foundation:1.7.6")
    implementation("androidx.compose.material3:material3:1.3.1")
    testImplementation("junit:junit:4.13.2")
}

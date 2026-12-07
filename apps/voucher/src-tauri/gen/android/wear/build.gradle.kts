import java.util.Properties
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

// Voucher on the Galaxy Watch. It shares the phone app's id and signing key,
// which Wear OS requires before the two can talk, and gets everything it shows
// from the phone (watchlink/'s Glance); it never reaches the Ledger itself.
plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

// Release builds are signed with Voucher's own key, kept outside the repo: the
// file named by VOUCHER_SIGNING_PROPERTIES, or ~/.config/voucher/
// android-signing.properties (storeFile, storePassword, keyAlias, keyPassword).
// The phone and the watch must share this key, or Wear OS won't let them talk.
// Without the file a release build comes out unsigned.
val releaseSigning = Properties().apply {
    val path = System.getenv("VOUCHER_SIGNING_PROPERTIES")
        ?: "${System.getProperty("user.home")}/.config/voucher/android-signing.properties"
    val f = file(path)
    if (f.exists()) f.inputStream().use { load(it) }
}

// The watch app carries the phone app's version (tauri.conf.json), and the
// same version code Tauri gives the phone app, so an updater that follows
// GitHub releases sees both move together.
val appVersion = Regex("\"version\"\\s*:\\s*\"(\\d+)\\.(\\d+)\\.(\\d+)\"")
    .find(rootDir.resolve("../../tauri.conf.json").readText())!!.groupValues

android {
    compileSdk = 37
    namespace = "io.github.comprehensivejason.voucher.wear"
    defaultConfig {
        applicationId = "io.github.comprehensivejason.voucher"
        minSdk = 33
        targetSdk = 36
        versionCode = appVersion[1].toInt() * 1_000_000 + appVersion[2].toInt() * 1_000 + appVersion[3].toInt()
        versionName = "${appVersion[1]}.${appVersion[2]}.${appVersion[3]}"
    }
    signingConfigs {
        if (releaseSigning.getProperty("storeFile") != null) {
            create("release") {
                storeFile = file(releaseSigning.getProperty("storeFile"))
                storePassword = releaseSigning.getProperty("storePassword")
                keyAlias = releaseSigning.getProperty("keyAlias")
                keyPassword = releaseSigning.getProperty("keyPassword")
            }
        }
    }
    buildTypes {
        getByName("release") {
            signingConfigs.findByName("release")?.let { signingConfig = it }
        }
    }
    buildFeatures { compose = true }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

kotlin {
    compilerOptions { jvmTarget = JvmTarget.JVM_17 }
}

dependencies {
    implementation(project(":watchlink"))
    implementation("androidx.wear.tiles:tiles:1.6.2")
    implementation("androidx.wear.protolayout:protolayout:1.4.2")
    implementation("androidx.concurrent:concurrent-futures:1.2.0")
    implementation("com.google.android.gms:play-services-wearable:20.0.1")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-play-services:1.10.2")
    // The app's screens: Compose for Wear OS.
    implementation(platform("androidx.compose:compose-bom:2026.09.00"))
    implementation("androidx.activity:activity-compose:1.12.4")
    implementation("androidx.wear.compose:compose-material3:1.7.2")
    implementation("androidx.wear.compose:compose-foundation:1.7.2")
    implementation("androidx.wear.compose:compose-navigation:1.7.2")
    testImplementation("junit:junit:4.13.2")
}

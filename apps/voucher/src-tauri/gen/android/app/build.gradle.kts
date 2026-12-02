import java.util.Properties
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("rust")
}

val tauriProperties = Properties().apply {
    val propFile = file("tauri.properties")
    if (propFile.exists()) {
        propFile.inputStream().use { load(it) }
    }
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

// The Samsung Health Data SDK, for reading Samsung Health's goals. Samsung's
// license doesn't allow passing it on, so the repository never holds it: put
// the AAR you downloaded in app/libs/samsung-health/ (ignored by git) and the
// build uses it with src/samsung; without it the build uses src/nosamsung's
// stub, and the "Samsung Health goals" switch stays hidden (README, "Samsung
// Health goals").
val samsungHealthSdk = fileTree("libs/samsung-health") { include("*.aar") }
val withSamsungHealth = !samsungHealthSdk.isEmpty

android {
    compileSdk = 37
    namespace = "io.github.comprehensivejason.voucher"
    defaultConfig {
        // The Ledger is plain HTTP inside Tailscale, which already encrypts the
        // link (ADR 0006), so release builds allow it too.
        manifestPlaceholders["usesCleartextTraffic"] = "true"
        applicationId = "io.github.comprehensivejason.voucher"
        minSdk = 33
        targetSdk = 37
        versionCode = tauriProperties.getProperty("tauri.android.versionCode", "1").toInt()
        versionName = tauriProperties.getProperty("tauri.android.versionName", "1.0")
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
        getByName("debug") {
            manifestPlaceholders["usesCleartextTraffic"] = "true"
            isDebuggable = true
            isJniDebuggable = true
            isMinifyEnabled = false
            packaging {
                jniLibs.keepDebugSymbols.add("*/arm64-v8a/*.so")
                jniLibs.keepDebugSymbols.add("*/armeabi-v7a/*.so")
                jniLibs.keepDebugSymbols.add("*/x86/*.so")
                jniLibs.keepDebugSymbols.add("*/x86_64/*.so")
            }
        }
        getByName("release") {
            signingConfigs.findByName("release")?.let { signingConfig = it }
            optimization {
               enable = true
            }
            proguardFiles(
                *fileTree(".") {
                  include("**/*.pro")
                  exclude("build/**")
                }.files.toTypedArray()
            )
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_1_8
        targetCompatibility = JavaVersion.VERSION_1_8
    }
    buildFeatures {
        buildConfig = true
    }
    sourceSets.getByName("main").java.srcDir(if (withSamsungHealth) "src/samsung/java" else "src/nosamsung/java")
}

kotlin {
    compilerOptions {
        jvmTarget = JvmTarget.JVM_1_8
    }
}

rust {
    rootDirRel = "../../../"
}

dependencies {
    implementation("androidx.webkit:webkit:1.14.0")
    implementation("androidx.appcompat:appcompat:1.7.1")
    implementation("androidx.activity:activity-ktx:1.10.1")
    implementation("com.google.android.material:material:1.12.0")
    implementation("androidx.lifecycle:lifecycle-process:2.10.0")
    // Ed25519 checks of the Ledger's signed Unlocks (see LedgerClient.verifyUnlock).
    implementation("org.bouncycastle:bcprov-jdk18on:1.82")
    // Workout zone minutes from heart rate (see Health.kt).
    implementation("androidx.health.connect:connect-client:1.1.0")
    // The color tokens and the Glance, shared with the watch app (watchlink/).
    implementation(project(":watchlink"))
    // Sends the watch its Glance over Wear OS's phone-to-watch link (WatchLink.kt).
    implementation("com.google.android.gms:play-services-wearable:20.0.1")
    // Samsung Health's goals, only when its SDK is in app/libs (see the top of this file).
    if (withSamsungHealth) implementation(samsungHealthSdk)
    testImplementation("junit:junit:4.13.2")
    androidTestImplementation("androidx.test.ext:junit:1.1.4")
    androidTestImplementation("androidx.test.espresso:espresso-core:3.5.0")
}

apply(from = file("tauri.build.gradle.kts"))

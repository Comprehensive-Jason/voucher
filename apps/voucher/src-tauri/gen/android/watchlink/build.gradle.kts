import org.jetbrains.kotlin.gradle.dsl.JvmTarget

// What the phone app and the watch app share: the launcher icon, the color
// tokens, and the Glance, the few numbers the phone sends the watch.
plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.android")
}

android {
    compileSdk = 37
    namespace = "io.github.comprehensivejason.voucher.watchlink"
    defaultConfig { minSdk = 33 }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_1_8
        targetCompatibility = JavaVersion.VERSION_1_8
    }
}

kotlin {
    compilerOptions { jvmTarget = JvmTarget.JVM_1_8 }
}

dependencies {
    testImplementation("junit:junit:4.13.2")
    // Android's org.json is only a stub in unit tests.
    testImplementation("org.json:json:20240303")
}

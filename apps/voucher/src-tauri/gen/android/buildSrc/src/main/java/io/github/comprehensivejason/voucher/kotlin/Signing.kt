import com.android.build.api.dsl.ApplicationExtension
import java.util.Properties
import org.gradle.api.Project

/**
 * Signs release builds with Voucher's own key, kept outside the repo: the file
 * named by VOUCHER_SIGNING_PROPERTIES, or ~/.config/voucher/
 * android-signing.properties (storeFile, storePassword, keyAlias, keyPassword).
 * The phone and the watch must share this key, or Wear OS won't let them talk.
 * Without the file a release build comes out unsigned.
 */
fun ApplicationExtension.signReleases(project: Project) {
    val path = System.getenv("VOUCHER_SIGNING_PROPERTIES")
        ?: "${System.getProperty("user.home")}/.config/voucher/android-signing.properties"
    val key = Properties().apply { project.file(path).takeIf { it.exists() }?.inputStream()?.use { load(it) } }
    val store = key.getProperty("storeFile") ?: return
    val signing = signingConfigs.create("release") {
        storeFile = project.file(store)
        storePassword = key.getProperty("storePassword")
        keyAlias = key.getProperty("keyAlias")
        keyPassword = key.getProperty("keyPassword")
    }
    buildTypes.getByName("release").signingConfig = signing
}

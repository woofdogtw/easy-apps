import java.security.MessageDigest

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
    alias(libs.plugins.aboutlibraries.android)
}

android {
    namespace = "tw.idv.woofdog.easyhealthrecord"
    compileSdk {
        version = release(37) { minorApiLevel = 2 }
    }

    defaultConfig {
        // The same id as the old version, so that it updates in place.
        applicationId = "tw.idv.woofdog.easyhealthrecord"
        minSdk = 29
        targetSdk = 37
        // The same version as the desktop one: both are released together.
        versionName = cargoVersion()
        versionCode = codeOf(versionName!!)
        buildConfigField(
            "String",
            "HIDDEN_MICROSOFT_ID",
            "\"${hidden("SYNC_MICROSOFT_CLIENT_ID")}\"",
        )
    }

    signingConfigs {
        // The upload key of Google Play, which CI gives: see .github/workflows/release.yaml.
        val keystore = providers.environmentVariable("ANDROID_KEYSTORE").orNull?.ifEmpty { null }
        if (keystore != null) {
            create("upload") {
                storeFile = file(keystore)
                storePassword = providers.environmentVariable("ANDROID_STORE_PASSWORD").get()
                keyAlias = providers.environmentVariable("ANDROID_KEY_ALIAS").get()
                keyPassword = providers.environmentVariable("ANDROID_KEY_PASSWORD").get()
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                rootProject.file("proguard-rules.pro"),
            )
            // Without the upload key, the debug key: for testing only, and the OAuth clients of
            // Google know it by its SHA-1 too.
            signingConfig = signingConfigs.findByName("upload") ?: signingConfigs.getByName("debug")
        }
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    // The languages of the app in the settings of the system.
    androidResources {
        generateLocaleConfig = true
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_21
        targetCompatibility = JavaVersion.VERSION_21
    }
}

// The open source licenses in About: the plugin collects those of the dependencies into
// res/raw/aboutlibraries.json, and ../licenses adds the Lucide icons.
aboutLibraries { collect { configPath = file("../licenses") } }

dependencies {
    implementation(project(":easyhealthrecord-core"))
    implementation(libs.coroutines.android)
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.material3)
    implementation(libs.compose.ui)
    implementation(libs.compose.ui.tooling.preview)
    implementation(libs.activity.compose)
    implementation(libs.core.ktx)
    implementation(libs.lifecycle.runtime.compose)
    implementation(libs.lifecycle.viewmodel.compose)
    implementation(libs.appcompat)
    implementation(libs.documentfile)
    implementation(libs.work.runtime)
    implementation(libs.play.auth)
    implementation(libs.browser)
    implementation(libs.aboutlibraries.compose.m3)
    // Ed25519 and Curve25519 for SFTP: the Java of Android does not have them for JSch.
    runtimeOnly(libs.bouncycastle)
    debugImplementation(libs.compose.ui.tooling)
    testImplementation(libs.junit)
}

/** The version in rust/apps/easyhealthrecord/Cargo.toml, the first one: the one of the package. */
fun cargoVersion(): String {
    val file = rootProject.file("../rust/apps/easyhealthrecord/Cargo.toml")
    val line = Regex("""^version = "(.+)"$""")
    return file.readLines().firstNotNullOfOrNull { line.find(it)?.groupValues?.get(1) }
        ?: error("There is no version in $file")
}

/**
 * The version for Google Play, which must grow with every upload: 2.1.0 becomes 20100. It needs the
 * minor and patch numbers to be under 100.
 */
fun codeOf(version: String): Int {
    val numbers = version.split('.').map { it.toInt() }
    require(numbers.size == 3 && numbers[1] < 100 && numbers[2] < 100) {
        "The version $version does not make a version code"
    }
    return numbers[0] * 10000 + numbers[1] * 100 + numbers[2]
}

/**
 * The client ID for OneDrive, from the same place as the desktop version, see
 * rust/apps/easyhealthrecord/oauth/README.md. Google needs none here: the system logs in. The value
 * is hidden from searches in the program, which is no real protection. Empty when it is not set.
 */
fun hidden(name: String): String {
    val file = rootProject.file("../rust/apps/easyhealthrecord/oauth/clients.env")
    val inFile =
        if (!file.exists()) null
        else
            file
                .readLines()
                .map { it.split('=', limit = 2) }
                .find { it.size == 2 && it[0].trim() == name }
                ?.get(1)
                ?.trim()
                ?.trim('"')
    val value =
        providers.environmentVariable(name).orNull?.ifEmpty { null } ?: inFile?.ifEmpty { null }
    if (value == null) return ""
    val key = MessageDigest.getInstance("SHA-256").digest(name.toByteArray())
    return value
        .toByteArray()
        .mapIndexed { i, byte -> (byte.toInt() xor key[i % key.size].toInt()) and 0xff }
        .joinToString("") { "%02x".format(it) }
}

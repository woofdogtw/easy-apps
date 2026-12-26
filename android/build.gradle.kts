plugins {
    alias(libs.plugins.android.application) apply false
    alias(libs.plugins.kotlin.compose) apply false
    alias(libs.plugins.kotlin.jvm) apply false
    alias(libs.plugins.ktfmt) apply false
    alias(libs.plugins.aboutlibraries.android) apply false
}

// Every Kotlin file goes through ktfmt in the Kotlin style (100 columns), like rustfmt for Rust:
// `./gradlew ktfmtFormat` to format, `./gradlew ktfmtCheck` to check.
subprojects {
    apply(plugin = "com.ncorti.ktfmt.gradle")
    extensions.configure<com.ncorti.ktfmt.gradle.KtfmtExtension> { kotlinLangStyle() }
}

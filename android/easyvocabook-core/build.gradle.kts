// The words, without Android, so that the tests run on the JVM.
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    alias(libs.plugins.kotlin.jvm)
}

java {
    sourceCompatibility = JavaVersion.VERSION_21
    targetCompatibility = JavaVersion.VERSION_21
}

kotlin {
    compilerOptions {
        jvmTarget = JvmTarget.JVM_21
    }
}

// The rules of the conjugation are shared with the desktop version.
sourceSets.main {
    resources.srcDir("../../rust/apps/easyvocabook/data")
}

// And so are the cases of the tests.
sourceSets.test {
    resources.srcDir("../../rust/apps/easyvocabook/tests/data")
}

dependencies {
    // Resolves to the JVM variant here and to the Android variant in the app.
    implementation(libs.sqlite.bundled)
    // The books are merged by a synchronization of their own, on the remotes of the shared one.
    api(project(":sync"))
    implementation(libs.serialization.json)
    testImplementation(libs.junit)
}

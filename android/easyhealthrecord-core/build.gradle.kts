// The records, without Android, so that the tests run on the JVM.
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

dependencies {
    // Resolves to the JVM variant here and to the Android variant in the app.
    implementation(libs.sqlite.bundled)
    // The format of the records is part of the synchronization, which the app uses too.
    api(project(":sync"))
    testImplementation(libs.junit)
    testImplementation(testFixtures(project(":sync")))
}

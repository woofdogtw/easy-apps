// Synchronization with FTP, FTPS, SFTP, Google Drive and OneDrive, for all the apps. Without
// Android, so that the tests run on the JVM; each app brings its file format.
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    alias(libs.plugins.kotlin.jvm)
    // The setup that the tests of each app share, with their own databases.
    `java-test-fixtures`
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
    implementation(libs.commons.net)
    implementation(libs.jsch)
    implementation(libs.okhttp)
    implementation(libs.serialization.json)
    testFixturesImplementation(libs.junit)
    testImplementation(libs.junit)
    testImplementation(libs.mockwebserver)
    testImplementation(libs.ftpserver)
    testImplementation(libs.sshd.sftp)
    testRuntimeOnly(libs.slf4j.nop)
}

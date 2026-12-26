pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}
dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
    }
}
rootProject.name = "easy-apps"
include(":easycashaccount")
include(":easycashaccount-core")
include(":easyhealthrecord")
include(":easyhealthrecord-core")
include(":easyvocabook")
include(":easyvocabook-core")
include(":sync")

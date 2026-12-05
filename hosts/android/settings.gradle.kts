// Hearth for Android: the WebView host for Hearth's page (ui/index.html). See docs/ANDROID.md.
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
rootProject.name = "hearth-android"
include(":app")
// Hearth Truck: the head unit app for the truck (truck/README.md), its own app beside Hearth for Android.
include(":truck")

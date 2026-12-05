// Versions: Android Gradle Plugin 8.11 needs Gradle 8.13 or newer (CI uses 8.14.3, see gradle-wrapper.properties).
plugins {
    id("com.android.application") version "8.11.1" apply false
    id("org.jetbrains.kotlin.android") version "2.2.0" apply false
    // Compose, for Hearth Truck (truck/).
    id("org.jetbrains.kotlin.plugin.compose") version "2.2.0" apply false
}

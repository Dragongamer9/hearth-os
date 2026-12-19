import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

// The app's version is in VERSION in this folder (the owner's MAJOR.SMALL.N: the Hearth OS version it's for, then this
// app's update count on it). The owner picks it; nothing here changes it.
val appVersion: String = project.file("VERSION").readText().trim()
// 1.18.1 -> 1018001: always higher for a newer version.
val appVersionCode: Int = appVersion.split(".").map { it.toInt() }.let { (a, b, c) -> a * 1_000_000 + b * 1_000 + c }

// Release signing: the owner's key when CI has it (ANDROID_KEYSTORE_* secrets), otherwise the debug key.
val releaseKeystore: String? = System.getenv("HEARTH_KEYSTORE")?.takeIf { it.isNotBlank() && file(it).exists() }

android {
    namespace = "dev.hearthos.truck"
    compileSdk = 35

    defaultConfig {
        applicationId = "dev.hearthos.truck"
        minSdk = 26
        targetSdk = 35
        versionCode = appVersionCode
        versionName = appVersion
        // Which CI run made it (a test release's tag carries the same number), so Test updates know what's newer.
        buildConfigField("int", "BUILD_NUMBER", (System.getenv("GITHUB_RUN_NUMBER")?.toIntOrNull() ?: 0).toString())
    }

    signingConfigs {
        if (releaseKeystore != null) {
            create("release") {
                storeFile = file(releaseKeystore)
                storePassword = System.getenv("HEARTH_KEYSTORE_PASSWORD")
                keyAlias = System.getenv("HEARTH_KEY_ALIAS")
                keyPassword = System.getenv("HEARTH_KEY_PASSWORD")
            }
        }
    }

    buildTypes {
        getByName("debug") {
            applicationIdSuffix = ".debug"
            versionNameSuffix = "-debug"
        }
        getByName("release") {
            isMinifyEnabled = false
            signingConfig = signingConfigs.findByName("release") ?: signingConfigs.getByName("debug")
        }
    }

    // Moonlight's streaming core for the Laptop and Xbox pages (tools/fetch-moonlight.sh puts it in moonlight/; GPL-3.0).
    // Hearth Stream's player, shared with Hearth TV (hosts/android-shared/hearth-stream), with its tests; and Theater's
    // viewer, ad blocker and catalog reader, shared with Hearth TV too (hosts/android-shared/hearth-theater).
    sourceSets {
        getByName("main") { java.srcDir("moonlight/java"); java.srcDir("../../android-shared/hearth-stream/src/main/java"); java.srcDir("../../android-shared/hearth-theater/src/main/java") }
        getByName("test") { java.srcDir("../../android-shared/hearth-stream/src/test/java"); java.srcDir("../../android-shared/hearth-theater/src/test/java") }
    }
    ndkVersion = "27.2.12479018"
    externalNativeBuild { ndkBuild { path = file("moonlight/jni/Android.mk") } }
    defaultConfig { ndk { abiFilters += listOf("arm64-v8a", "armeabi-v7a", "x86_64") } }
    packaging {
        resources { excludes += listOf("/META-INF/*.md", "/META-INF/versions/9/OSGI-INF/MANIFEST.MF") }
        // Hearth Link for Android (lib/<abi>/libhearthlink.so, built by CI from hosts/hearth-link) runs as its own
        // program, so it's unpacked into the app's native library folder at install.
        jniLibs { useLegacyPackaging = true }
    }

    buildFeatures {
        buildConfig = true
        compose = true
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    lint {
        abortOnError = false
        checkReleaseBuilds = false
    }

    testOptions { unitTests.isReturnDefaultValues = true }
}

kotlin { compilerOptions { jvmTarget.set(JvmTarget.JVM_17) } }

// Theater's two files from elsewhere in the repository, put into the APK when it's built (one copy of each in git):
// the PC Theater's catalog reader (hosts/hearth-theater/src/reader.js) and the ad list (CI builds the full one with
// hosts/android-shared/hearth-theater/adblock/build-list.sh into build/adblock.txt; without it, Hearth's own list).
abstract class CopyTheater : DefaultTask() {
    @get:InputFiles
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val sources: ConfigurableFileCollection

    @get:Internal
    abstract val repo: DirectoryProperty

    @get:Internal
    abstract val built: RegularFileProperty

    @get:OutputDirectory
    abstract val outputDir: DirectoryProperty

    @TaskAction
    fun copy() {
        val out = outputDir.get().asFile.resolve("theater")
        outputDir.get().asFile.deleteRecursively()
        out.mkdirs()
        val r = repo.get().asFile
        val reader = r.resolve("hosts/hearth-theater/src/reader.js")
        if (!reader.exists()) throw GradleException("hosts/hearth-theater/src/reader.js is missing: Theater reads sites with it")
        reader.copyTo(out.resolve("reader.js"), overwrite = true)
        val full = built.get().asFile
        if (full.exists() && full.length() > 0) full.copyTo(out.resolve("adblock.txt"), overwrite = true)
        else r.resolve("hosts/android-shared/hearth-theater/adblock/curated.txt").copyTo(out.resolve("adblock.txt"), overwrite = true)
    }
}

val copyTheater = tasks.register<CopyTheater>("copyTheater") {
    val r = rootProject.layout.projectDirectory.dir("../..")
    repo.set(r)
    built.set(layout.buildDirectory.file("adblock.txt"))
    sources.from(r.file("hosts/hearth-theater/src/reader.js"), r.file("hosts/android-shared/hearth-theater/adblock/curated.txt"), layout.buildDirectory.file("adblock.txt"))
}

androidComponents {
    onVariants { variant ->
        variant.sources.assets?.addGeneratedSourceDirectory(copyTheater, CopyTheater::outputDir)
    }
}

dependencies {
    val bom = platform("androidx.compose:compose-bom:2025.06.00")
    implementation(bom)
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.activity:activity-compose:1.10.1")
    implementation("androidx.core:core-ktx:1.16.0")
    implementation("androidx.webkit:webkit:1.13.0")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.10.2")
    // Moonlight's connection code needs these (its pairing certificates and its web requests to Sunshine). OkHttp 4:
    // 5.x needs a newer compileSdk than Hearth for Android's 35; Moonlight's Java uses only what both have.
    implementation("org.bouncycastle:bcprov-jdk18on:1.85.2")
    implementation("org.bouncycastle:bcpkix-jdk18on:1.85")
    implementation("com.squareup.okhttp3:okhttp:4.12.0")
    // The bridge's ADB layer: Shizuku (Apache-2.0), started once from the stereo's Wireless debugging.
    implementation("dev.rikka.shizuku:api:13.1.5")
    implementation("dev.rikka.shizuku:provider:13.1.5")
    // Shizuku with no Wi-Fi (ShizukuStart): talks to the stereo's own adb on 127.0.0.1 (dadb by mobile.dev, Apache-2.0).
    implementation("dev.mobile:dadb:1.2.9")
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.json:json:20250517")
}

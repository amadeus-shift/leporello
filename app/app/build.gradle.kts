import java.security.MessageDigest

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

android {
    namespace = "ch.familyalbum"
    compileSdk {
        version = release(37) { minorApiLevel = 2 }
    }
    defaultConfig {
        // Provisional: must be final before the first release, it can never change afterwards.
        applicationId = "io.github.amadeus_shift.leporello"
        // The generated Kotlin of the Rust half needs 28.
        minSdk = 28
        // Holochain runs on 64 bits only.
        ndk { abiFilters += listOf("arm64-v8a", "x86_64") }
        targetSdk = 37
        versionCode = 7
        versionName = "0.1.6"
    }
    // Lies outside of the project, never in the repository. Without it a release stays unsigned.
    val signing = File(System.getProperty("user.home"), ".config/leporello-signing")
    if (File(signing, "leporello.p12").exists()) signingConfigs.create("release") {
        storeFile = File(signing, "leporello.p12")
        storePassword = File(signing, "passwort.txt").readText().trim()
        keyAlias = "leporello"
        keyPassword = storePassword
    }
    buildTypes {
        debug { applicationIdSuffix = ".debug" }
        release {
            signingConfig = signingConfigs.findByName("release")
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "keep.pro")
        }
        // As small and fast as the release, but only talks to a server on this computer, like debug.
        create("trial") {
            initWith(getByName("release"))
            applicationIdSuffix = ".trial"
            signingConfig = signingConfigs.getByName("debug")
            matchingFallbacks += "release"
        }
    }
    sourceSets.getByName("trial") {
        java.directories += "src/debug/java"
        kotlin.directories += "src/debug/java"
        manifest.srcFile("src/debug/AndroidManifest.xml")
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    // Swiss spelling has no ß.
    lint { disable += "Typos" }
    // The languages for the settings of Android, one for each values folder.
    androidResources { generateLocaleConfig = true }
    buildFeatures {
        compose = true
        buildConfig = true
    }
}

// The release fetches Holochain at the first start, see HolochainPart.kt. `-Psmall` does the same for the trial app, `-Pwhole` keeps it inside.
val apart = if (hasProperty("whole")) emptySet() else setOfNotNull("release", "trial".takeIf { hasProperty("small") })
androidComponents.onVariants { variant ->
    val small = variant.buildType in apart
    val sums = if (!small) "" else fileTree("src/main/jniLibs") { include("*/libfamily_album_node.so") }.files.sorted().joinToString(";") { lib ->
        val sum = MessageDigest.getInstance("SHA-256").digest(lib.readBytes()).joinToString("") { "%02x".format(it) }
        "${lib.parentFile.name}=$sum"
    }
    variant.buildConfigFields!!.put("PART", com.android.build.api.variant.BuildConfigField("String", "\"$sums\"", null))
    if (small) variant.packaging.jniLibs.excludes.add("**/libfamily_album_node.so")
}

kotlin {
    compilerOptions.optIn.addAll(
        "androidx.compose.animation.ExperimentalSharedTransitionApi",
        "androidx.compose.animation.core.ExperimentalTransitionApi",
        "androidx.compose.foundation.layout.ExperimentalLayoutApi",
        "androidx.compose.material3.ExperimentalMaterial3Api",
        "androidx.compose.material3.ExperimentalMaterial3ExpressiveApi",
    )
}

dependencies {
    implementation(platform("androidx.compose:compose-bom:2026.12.00"))
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.activity:activity-compose:1.13.1")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.11.1")
    implementation("androidx.camera:camera-camera2:1.7.0")
    implementation("androidx.camera:camera-compose:1.7.0")
    implementation("androidx.camera:camera-lifecycle:1.7.0")
    implementation("androidx.core:core-ktx:1.20.0")
    implementation("net.java.dev.jna:jna:5.19.1@aar")
    implementation("org.rustls:rustls-platform-verifier:0.2.0")
    implementation("com.google.zxing:core:3.6.0")
    implementation("org.tukaani:xz:1.13")
    implementation("com.caverock:androidsvg-aar:1.4")
    testImplementation("junit:junit:4.13.2")
    // The real one; android.jar only has stubs for unit tests.
    testImplementation("org.json:json:20261213")
}

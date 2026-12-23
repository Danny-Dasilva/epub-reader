plugins { id("com.android.application") }
// VERSION holds major.minor. The release workflow supplies the build number;
// a local build has none, so that any release counts as newer.
val release = rootDir.resolve("../../../VERSION").readText().trim().split(".").map(String::toInt)
val build = providers.environmentVariable("NARRATOR_BUILD").orNull?.toInt() ?: 0
check(release.size == 2 && release[1] <= 99 && build in 0..99_999) { "Unsupported version" }
val stageParadeeAssets by tasks.registering(Sync::class) {
    inputs.property("g2pArchiveAsset", "g2p.json.gz.bin")
    from(layout.projectDirectory.dir("../../../../assets/android/models/paradee-8m-v1.3")) {
        into("paradee-8m-v1.3")
        // AAPT transparently expands assets ending in .gz. Preserve pinned bytes.
        rename("g2p\\.json\\.gz", "g2p.json.gz.bin")
    }
    into(layout.buildDirectory.dir("generated/paradee-assets"))
}
val stageKaleAssets by tasks.registering(Sync::class) {
    from(layout.projectDirectory.dir("../../../../assets/android/models/kale-tts-1-nano")) {
        into("kale-tts-1-nano")
    }
    into(layout.buildDirectory.dir("generated/kale-assets"))
}
val stageMesmAssets by tasks.registering(Sync::class) {
    from(layout.projectDirectory.dir("../../../../assets/android/models/mesm-tts")) {
        into("mesm-tts")
    }
    into(layout.buildDirectory.dir("generated/mesm-assets"))
}
tasks.matching { it.name == "preBuild" }.configureEach { dependsOn(stageParadeeAssets, stageKaleAssets, stageMesmAssets) }
dependencies {
    implementation("com.microsoft.onnxruntime:onnxruntime-android:1.23.2")
    implementation("androidx.media3:media3-session:1.11.1")
    implementation("androidx.media3:media3-common:1.11.1")
}
android {
    namespace = "app.narrator.reader"
    compileSdk = 36
    defaultConfig {
        applicationId = "app.narrator.reader"
        minSdk = 26
        targetSdk = 36
        // AppVersion.java derives the same code from a release name.
        versionCode = release[0] * 10_000_000 + release[1] * 100_000 + build
        versionName = release.joinToString(".") + if (build > 0) ".$build" else ".0-dev"
        ndk { abiFilters += "arm64-v8a" }
    }
    // Android only updates an app signed with the same key, so releases use the
    // key of the installed app. Without it, a local release build is debug-signed.
    val releaseKey = providers.environmentVariable("NARRATOR_KEYSTORE").orNull
    if (releaseKey != null) signingConfigs.create("release") {
        storeFile = file(releaseKey)
        storePassword = providers.environmentVariable("NARRATOR_KEYSTORE_PASSWORD").get()
        keyAlias = providers.environmentVariable("NARRATOR_KEY_ALIAS").get()
        keyPassword = providers.environmentVariable("NARRATOR_KEYSTORE_PASSWORD").get()
    }
    buildTypes.getByName("release") {
        signingConfig = signingConfigs.getByName(if (releaseKey != null) "release" else "debug")
    }
    lint { checkReleaseBuilds = false }
    sourceSets.getByName("main").jniLibs.srcDirs("src/main/jniLibs")
    // Reuse the web model assets without duplicating the 37 MB model in source.
    sourceSets.getByName("main").assets.srcDir("../../../../../public/models/inflect")
    sourceSets.getByName("main").assets.srcDir(layout.buildDirectory.dir("generated/paradee-assets").get().asFile)
    sourceSets.getByName("main").assets.srcDir(layout.buildDirectory.dir("generated/kale-assets").get().asFile)
    sourceSets.getByName("main").assets.srcDir(layout.buildDirectory.dir("generated/mesm-assets").get().asFile)
    // The Rust eSpeak frontend dlopens the file in nativeLibraryDir. Ensure
    // Android extracts it on install instead of keeping libraries only in the APK.
    packaging { jniLibs { useLegacyPackaging = true } }
}

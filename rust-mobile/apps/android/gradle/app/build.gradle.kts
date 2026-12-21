plugins { id("com.android.application") }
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
val stageChotuAssets by tasks.registering(Sync::class) {
    from(layout.projectDirectory.dir("../../../../assets/android/models/chotu-tts-v0.3")) {
        into("chotu-tts-v0.3")
    }
    into(layout.buildDirectory.dir("generated/chotu-assets"))
}
tasks.matching { it.name == "preBuild" }.configureEach { dependsOn(stageParadeeAssets, stageKaleAssets, stageChotuAssets) }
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
        versionCode = 1
        versionName = "0.1.0"
        ndk { abiFilters += "arm64-v8a" }
    }
    sourceSets.getByName("main").jniLibs.srcDirs("src/main/jniLibs")
    // Reuse the web model assets without duplicating the 37 MB model in source.
    sourceSets.getByName("main").assets.srcDir("../../../../../public/models/inflect")
    sourceSets.getByName("main").assets.srcDir(layout.buildDirectory.dir("generated/paradee-assets").get().asFile)
    sourceSets.getByName("main").assets.srcDir(layout.buildDirectory.dir("generated/kale-assets").get().asFile)
    sourceSets.getByName("main").assets.srcDir(layout.buildDirectory.dir("generated/chotu-assets").get().asFile)
    // The Rust eSpeak frontend dlopens the file in nativeLibraryDir. Ensure
    // Android extracts it on install instead of keeping libraries only in the APK.
    packaging { jniLibs { useLegacyPackaging = true } }
}

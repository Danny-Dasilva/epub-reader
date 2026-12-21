# Sky three-digit highlight on Android

On a disposable, silent Android 15 x86_64 emulator with ARM translation and a 320 × 640 dp viewport, the normal APK played the [synthetic sentence](book.json) `She counted 125 stars.` using local Sky, eSpeak and the unsigned CTC model. Three successive sampled frames show the complete original `125` range highlighted ([first](frame-03.png), [second](frame-04.png), [third](frame-05.png)); a later frame shows the following word highlighted, and the [final screen](after.png) shows playback completion. The sampled crash buffer was empty.

An initial video-recording attempt lost ADB before the recording could be retrieved; the direct-screenshot retry above completed. This is one silent visual check, not a measure of word boundaries against speech, natural pronunciation or behavior on a physical device. The [host probe](../sky-hundreds-alignment/README.md) includes the accepted and rejected pronunciation samples.

The normal Android release and offline Gradle builds passed, as did APK asset verification, ZIP integrity and signature checks. APK SHA-256: `4a99363a55b13fba5bd5a5c0c6268e9dc9312a0e26493abbe83c3a6a000618fc`. No Moto was visible to ADB, so it was not installed there.

# Grouped-number highlight on Android

A disposable silent Android 15 x86_64 emulator with ARM translation and a 320 × 640 dp viewport ran the normal APK with local Sky, eSpeak and unsigned CTC models. The synthetic sentence was `She counted 1,234 stars.` After preparation, five successive sampled frames showed the entire original `1,234` highlighted ([example](frame-03.png)); a later frame showed the next word, and the [final screen](after.png) showed playback completion. The sampled crash buffer was empty.

An earlier run used a shorter preparation window and ended before the final build began playback; this run used a longer window. It is a silent visual test, not a measurement of pronunciation, acoustic boundary accuracy or physical-device performance. The [host probe](../sky-grouped-numbers/README.md) records the frontend, PCM and alignment checks.

The normal Android release and offline Gradle builds, APK asset verification, ZIP integrity and signature checks passed. APK SHA-256: `51a115141b21edc4f8f21f57fa08811d103ddc7373a68464aaf381c72b10c33e`. No Moto was visible to ADB during the test.

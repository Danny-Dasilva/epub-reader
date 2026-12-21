# Compact reader notice cue

The shared notice area now keeps a swipe cue visible when more than one notice is present. When the reader is already showing the actionable word-timing warning, its Sky installation confirmation is shortened to “Sky installed”; settings retain the full confirmation. Failure and restart messages are unchanged.

On a disposable Android 15 x86_64 emulator with ARM translation at 320 × 640 dp, a synthetic book showed the [short confirmation and notice cue during playback preparation](playback.png). Tapping “Download word timing” started the download and exposed its progress and cancel action ([capture](tapped.png)). The sampled crash buffer was empty. The notices in this fixture fit, so the swipe did not demonstrate overflow scrolling; dismissal, cancellation, larger text, other notice combinations, audible playback and physical-device behavior remain unverified.

Four installer-message tests passed. The Android release and offline Gradle builds, APK asset verification, ZIP integrity and signature checks passed. APK SHA-256: `bf079d64848d911c232632762d617448d953e10c1cba8b6b52bba09eb00ebae9`. Existing compiler caches were reused; the APK was not installed on the Moto.

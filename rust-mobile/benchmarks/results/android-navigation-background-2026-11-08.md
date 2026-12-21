# Android navigation and background smoke test

An isolated Android 15 x86_64 Google APIs emulator ran the ARM64 app using
native translation, KVM, a virtual display and the host graphics renderer.
Audio output was disabled. This is a functional smoke test, not a phone
performance, audible-quality, word-timing or battery test.

The debug-signed `app-benchmark-sentence-navigation.apk` SHA-256 was
`e12daa2e56e546e66a915db1e7cf2b5f1e518b6ae212881e358b3450b20671ff`.
The synthetic `e2e/fixtures/sample.epub` SHA-256 was
`95852307fe00567b0ddb1b7cfea0c574490cb0fdb94028ad2b5f6eccdc05a583`.
The emulator had locally staged Leokani model and eSpeak assets. These tests
were manual ADB input and state inspection, not an automated regression suite.

- Opened the EPUB through the system file picker. Tapping Next twice and
  Previous once persisted sentence indices 1 → 2 → 1. The first advance skips
  the duplicated synthetic title and selects the real heading.
- With Leokani playing, tapping Next initiated a new foreground service start
  (Android service start ID changed from 2 to 3). The persisted position later
  advanced. This confirms a new service start, not the absence of audible gaps.
- After pressing Home, Android reported the media playback service as a
  foreground service. The stored test position advanced from chapter 2,
  sentence 7 to chapter 3, sentence 7 while the activity was backgrounded.
- The app visibly highlighted a word during playback. No audio was captured,
  so the highlight's alignment and animation smoothness were not assessed.

The tested APK showed `Loading voice…` even after playback and highlighting
began. A subsequent source change transitions that status after the output
clock advances within the current timeline; standalone host tests and Android
compilation cover the change, but this APK predates it. Test the rebuilt APK on
an Android device, including silence, paused state, output interruptions,
warnings, background playback and restoration.

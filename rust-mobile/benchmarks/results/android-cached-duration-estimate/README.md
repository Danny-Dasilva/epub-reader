# Android timeline estimates from cached audio

The timeline now uses the durations of retained audio in the current chapter before playback starts and during playback. Remaining sentences with no usable duration are estimated from measured playback pace, the available cached durations, or the existing five-second fallback. Conflicting cached variants use the fallback. Chapter remaining time, book remaining time and the finish projection share this calculation. The estimate refers to listening time at the selected speed and excludes synthesis delays.

The 11 pace tests passed, including mixed known and unknown durations, conflicting variants, seek, elapsed time and playback speed. The 82 timeline tests passed. The Android ARM64 default and no-default-feature checks passed. [Default check](default-check.log) · [No-default-feature check](minimal-check.log)

The standard APK ran on a disposable, silent Android 15 emulator at 320 × 640 with 1.75× text. With all 24 Leokani sentences retained, the stopped reader reported 27 seconds at 1× and 14 seconds at 2×. Both readings used the cached duration without the rough fallback marker. The crash buffer was empty. The Moto was absent from ADB. [Test output](estimate-result.txt) · [Screenshot](estimate.png)

The workspace disk was below the build floor. The ARM64 build and Gradle packaging ran on a separate temporary filesystem after storage and memory checks. The APK passed archive, signature, native-library and bundled asset checks. The verified APK is in the normal workspace output location. [Package hash](apk.sha256) · [Build script](build-scratch.sh) · [Emulator runner](run.py)

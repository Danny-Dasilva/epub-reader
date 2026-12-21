# Retained-euro Android smoke: not run

A synthetic fixture was prepared by replacing `A $ B.` with `A € B.` in the
prior dollar-trace EPUB, retaining the ordinary following sentence. The fixture
SHA-256 is `738c455fea53ca812cb3d0b21fbe36db60788acb0c18fde531901776055d1fd4`.
The intended normal-feature APK was `/tmp/narrator-current52/gradle/app/build/outputs/apk/debug/app-debug.apk`,
SHA-256 `aa6e602a26802ed66f5f65b29bd5defbdba1e4f9d6d02e84ec846cea43f8ca5c`.
This artifact predates any subsequent Android source edits.

A fresh Android 15 x86-64 emulator with ARM64 translation booted on a dedicated
ADB server. A 1.5 GiB real temporary allocation succeeded before boot, but a
1 GiB real allocation failed after boot due to temporary-storage quota. After
another process reclaimed 395 MiB of a confirmed idle Cargo cache, the 1 GiB
reservation failed again. Each failed reservation file was removed. No APK,
fixture, or model files were installed on the emulator; no playback or
highlighting result was produced. The private emulator, display and ADB server
were stopped and only the test's own AVD and Android configuration directories
were removed. No physical device or pre-existing AVD was targeted.

The previous [dollar-sign trace](../android-phonon-dollar-trace-2026-11-09/README.md)
used an earlier instrumented APK and establishes recovery after `$` in that
specific synthetic run; it does not establish runtime behavior of `€` in the
current APK. Host tests and the separately rebuilt web WASM exercise the
retained-symbol policy, but none establish pronunciation or acoustic timing.

# Explicit web appearance restoration

The web-backup importer still preserves the original preferences and does not
change native appearance automatically. The Android reader offers an explicit
`Apply imported appearance` control, showing the recognized theme and text
size before applying them. Only the current exported Zustand shape under
`preferences.epub-reader-ui.state` is read. Accepted themes are `dark`,
`light`, and `sepia`; integer text sizes must be between 14 and 30. A missing,
invalid, or unrecognized field leaves the corresponding current native value
unchanged. The two chosen values are applied in one SharedPreferences editor
operation; Android's `apply()` persists asynchronously and does not report a
later disk-write failure. PWA `autoScroll` and `scrollPosition` are preserved
but not mapped: Android's follow behavior has different semantics.

The following checks passed on the local development host:

```sh
# From rust-mobile/; 12 library tests, including malformed values, partial
# appearance, backup persistence and failed-backup preservation.
CARGO_TARGET_DIR=/tmp/narrator-desktop-30 CARGO_BUILD_JOBS=2 \
  cargo +1.97.1 test --offline -p reader-library --lib

# From the repository root. This browser integration sets a real Zustand-shaped
# localStorage value, invokes the actual export script, then imports the exact
# downloaded backup through the native library test.
BENCH_CHROMIUM_PATH=/tmp/epub-reader-playwright/chromium-1208/chrome-linux64/chrome \
  CARGO_TARGET_DIR=/tmp/narrator-desktop-30 CARGO_BUILD_JOBS=2 \
  node rust-mobile/tools/test-web-export.mjs

# Java bridge source compilation against Android API 36.
mkdir -p /tmp/narrator-appearance35-java
javac -cp /home/danny/Documents/personal/assistant/apps/client/.android-sdk/platforms/android-36/android.jar \
  -d /tmp/narrator-appearance35-java \
  rust-mobile/apps/android/gradle/app/src/main/java/dev/gpui/mobile/ReaderPreferences.java
```

With Rust 1.97.1, NDK 27.1.12297006, the aarch64 Android linker and an
isolated `/tmp/narrator-rtl-app-check.U02vRz/target`, the following checks also
passed from `rust-mobile/apps/android`:

```sh
export ANDROID_HOME=/home/danny/Documents/personal/assistant/apps/client/.android-sdk
export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/27.1.12297006"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android26-clang"
export CC_aarch64_linux_android="$CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER"
export AR_aarch64_linux_android="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-ar"
export CARGO_TARGET_DIR=/tmp/narrator-rtl-app-check.U02vRz/target CARGO_BUILD_JOBS=2
cargo +1.97.1 check --offline --locked --profile benchmark --target aarch64-linux-android
cargo +1.97.1 check --offline --locked --profile benchmark --target aarch64-linux-android --features benchmark-sentence-tap
```

The browser test used a synthetic library and did not modify a real PWA
library. It required local Chromium socket access outside the sandbox. At that
stage no APK had been built or installed. The UI, preferences write, remeasurement,
system-bar colors and app restart behavior have not been exercised on Android;
these checks do not establish mobile performance or physical-device behavior.

## Isolated normal-feature APK

An optimized normal-feature aarch64 Rust library and the copied Java sources
were built offline and packaged in a separate debug Gradle project. The
candidate APK is at
`/tmp/narrator-appearance35-apk/gradle/app/build/outputs/apk/debug/app-debug.apk`
with SHA-256
`33f3ac856523fbc159cdb8b14b0791c30253c5b5e52e1dd08982db06d993f47d`.
Its packed, stripped narrator library has SHA-256
`899cc5adf967074ab7cbe9e652b7beae3d2db1032d9adb6fd09b882730e81142`;
its bytes match the freshly built library copied into the isolated project.
The asset verifier passed; the packaged native library contains the explicit
appearance control string, and the APK dex files contain the Java
`setAppearance` method name. These string checks are not runtime tests.

A manifest of 333 selected Rust sources and Cargo files matched before and
after the build, and the copied `ReaderPreferences.java` matched the workspace
source. This is not an exhaustive dependency provenance check. The workspace
APK remained SHA-256
`5ce0da8b053faa816ff8d85a028609be56bf4976c91fd772fc03236a4d6b6f1d`,
and its staged narrator JNI library remained
`d5faf045a0b36832ccf945c2a1eae8cd37122d772fd970001f2a77b7f03a8afd`.
The candidate has not been installed or run. The `/tmp` artifact may not persist.

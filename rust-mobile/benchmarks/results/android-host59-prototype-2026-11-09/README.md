# Isolated Android process-lived host prototype

This is a **prototype**, not the production entrypoint. The separate
`app.narrator.host59` debug APK uses a copied reader/service, Java
SurfaceView activity, and the pinned gpui-mobile process-lived render host.
It installs alongside the normal app and uses separate private storage. The
native-activity production failure is recorded in the [prior investigation](../android-activity-recreate-2026-11-09/README.md).

The first prototype compiled but failed to load because the linked
android-activity glue required `android_main`; a prototype-only stub resolved
that link failure. With the unchanged upstream host, the full empty-library
reader rendered and a tap opened More controls. A clear-task/new-task
recreation retained PID 4082 and showed the old frame, but a subsequent tap
did not visibly redraw. The [log](untagged-log.txt) shows the new surface was
reattached, followed by the outgoing activity's destroy unconfiguring it. This
confirmed the host's stale-destroy ordering issue in this particular run.

An isolated vendored copy of gpui-mobile then received an experimental
activity-generation fence and per-destroy acknowledgment. The Java bridge
assigns a monotonic generation to each Activity and tags its surface events.
With the revised APK, the reader rendered, More controls opened, and after the
same forced recreation the panel remained visible in PID 4330. A subsequent
tap closed the panel and redrew the reader. The [log](tagged-log.txt) records
the newer surface attachment followed by an ignored stale destroy for the old
generation. Screenshots: [before](tagged-initial.png),
[after recreation](tagged-recreated.png), [after tap](tagged-after-tap.png).

For a separate playback check, a verified synthetic book and four Phonon
assets were copied into the prototype's private storage. After the book began
playing, the same forced recreation preserved the foreground service in PID
4460 ([before](service-before.txt), [after](service-after.txt)); the reader
remained open and its viewport later showed subsequent sentences. A tap on
Pause after recreation changed the control to Resume. Screenshots:
[before](play-before.png), [after](play-after.png), [paused](play-paused.png).
The [guest book/model hashes before](guest-before.sha256) and
[after](guest-after.sha256) matched each other and the host assets. The
installed APK matched SHA-256
`e507920c45377ea6ca136271d62f649aba9f13677dde5a1c3c1c0127be07f731`.
The existing APK verifier also passed the bundled runtime, eSpeak data and font checks.
The emulator had audio disabled; this does not establish audible continuity,
word-boundary accuracy, natural transitions or phone performance.

Important remaining risks: generation tags identify Activities rather than
individual surface lifetimes; old pause/resume events are not tagged; the
upstream host's release wait can time out after two seconds, after which
Android may destroy a still-used surface. The prototype returns/logs a failed
acknowledgment but **does not resolve that teardown hazard**. Rapid recreation,
surface-create/destroy overlap, IME composition, picker callbacks, process
death, accessibility, rotation, physical devices and Bluetooth were not
tested. These results are insufficient to replace the production host.

The prototype lives at `rust-mobile/prototypes/android-host59/apps/android`.
It contains a copied app and vendored gpui-mobile with original notices; its
`crates` and `assets` links point to the live workspace, so it is not a fully
frozen source snapshot. [Selected hashes](tagged-sha256.txt) record the APK,
native library, Java bridge and modified host source used for the tagged run.
An ARM64 release library was built offline with Rust 1.97.1, NDK 27.1.12297006,
API 26 clang and `CARGO_TARGET_DIR=rust-mobile/target-android-current48`;
the prototype-only JNI was stripped and packaged by offline Gradle. The
production staged APK and JNI were not replaced. A debug APK under the
prototype build directory is an ephemeral local artifact.

From the repository root, with a locally installed Android SDK/NDK and
offline Gradle cache, adapt these paths to rebuild the prototype:

```sh
task_repo="$PWD"
task_android="$task_repo/rust-mobile/prototypes/android-host59/apps/android"
task_sdk=/path/to/android-sdk
task_ndk="$task_sdk/ndk/27.1.12297006/toolchains/llvm/prebuilt/linux-x86_64/bin"
task_target="$task_repo/rust-mobile/target-android-host59-rebuild"
cd "$task_android"
CARGO_TARGET_DIR="$task_target" \
CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$task_ndk/aarch64-linux-android26-clang" \
CC_aarch64_linux_android="$task_ndk/aarch64-linux-android26-clang" \
AR_aarch64_linux_android="$task_ndk/llvm-ar" \
  cargo +1.97.1 build --locked --offline --release --target aarch64-linux-android
cp "$task_target/aarch64-linux-android/release/libnarrator_android.so" \
  gradle/app/src/main/jniLibs/arm64-v8a/libnarrator_android.so
"$task_ndk/llvm-strip" --strip-unneeded gradle/app/src/main/jniLibs/arm64-v8a/libnarrator_android.so
cd gradle
ANDROID_HOME="$task_sdk" GRADLE_USER_HOME=/path/to/offline-gradle-cache ./gradlew --offline assembleDebug
```

The copied prototype Gradle project also needs the separately provisioned
eSpeak/ONNX assets described by the Android app. These commands modify only
the prototype's staged JNI.

Both trials used a fresh private Android 15 x86-64 emulator with ARM64
translation, private Xvfb and disabled audio. Real temporary allocations of
1.5 GiB before boot and 1 GiB after boot succeeded. The dedicated emulator,
display and ADB server were stopped, and only this test's AVD/configuration
were removed. No physical device or pre-existing AVD was used.

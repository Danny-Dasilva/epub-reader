# Android model and runtime provisioning

**Leokani 7M is licensed CC BY-NC 4.0: noncommercial use only.** Its [model card](https://huggingface.co/milliwattlabs/leokani-tts-7M) also has use terms. The Android installer must show this notice; choosing Install is the user’s explicit action to proceed. eSpeak NG is GPL-3.0; packaging it has source and license obligations. Phonon 31M model is Apache-2.0; verify the terms of its default voice separately. Check the aligner conversion and runtime licenses before distribution. These are development instructions, not a license grant.

From the repository root, install the Android SDK/NDK, CMake, Git, unzip, curl, Java, Rust and cargo-ndk. Create an isolated Python environment containing `onnx==1.23.2`. The NDK used for verification was 27.1.12297006. Android libraries are arm64 only.

```sh
python3 -m venv /tmp/reader-onnx-venv
/tmp/reader-onnx-venv/bin/pip install onnx==1.23.2
export ONNX_PYTHON=/tmp/reader-onnx-venv/bin/python
export ANDROID_NDK_HOME=/path/to/android-sdk/ndk/27.1.12297006
rust-mobile/scripts/provision-android-assets.sh
```

The script downloads SHA-256-verified Phonon, Leokani and wav2vec2 alignment models, and the official ORT Android 1.23.2 AAR. It builds eSpeak NG at pinned commit `c644946a0f59c7d21a120d220aba475d6916e1f1` with the Android NDK, compiles the matching voice data on the host, and instruments the exact pinned Leokani ONNX model with its existing phoneme duration output. The generated output is checked against a fixed SHA-256. `ESPEAK_SOURCE=/path/to/clean/checkout` skips cloning; it must be at the pinned revision. `BUILD_JOBS` limits parallel compilation. Generated artifacts and a SHA-256 manifest covering every eSpeak data file, assets, notices, model files and native binaries are under ignored `rust-mobile/assets/android/`.

To stage the eSpeak native library and deterministic voice-data ZIP as APK inputs, run the same command with `--stage-jni`. This copies generated files to `apps/android/gradle/app/src/main/jniLibs/arm64-v8a/` and `apps/android/gradle/app/src/main/assets/`; it does not modify Android source. Gradle obtains the same pinned ORT AAR through its existing dependency. Do **not** copy a second ORT library into jniLibs: Gradle packages it from the AAR.

```sh
rust-mobile/scripts/provision-android-assets.sh --stage-jni
cd rust-mobile/apps/android
cargo +1.97.1 ndk -t arm64-v8a -o gradle/app/src/main/jniLibs build --release
cd gradle
./gradlew assembleDebug
cd ../../../..
rust-mobile/scripts/verify-android-apk.sh rust-mobile/apps/android/gradle/app/build/outputs/apk/debug/app-debug.apk
adb install -r rust-mobile/apps/android/gradle/app/build/outputs/apk/debug/app-debug.apk
```

The verifier checks the complete staged manifest, then requires the APK's ORT and eSpeak arm64 libraries and eSpeak asset ZIP/checksum to match the verified inputs. A failure may indicate missing packaging, native library stripping, or a different dependency; inspect the APK before proceeding. Host graph-patch regression without a device:

```sh
export ANDROID_HOME=/path/to/android-sdk
rust-mobile/scripts/test-android-installer.sh
```

The explicit in-app installer downloads only the user's chosen model over HTTPS to app-private `filesDir/models`, validates pinned SHA-256 values and promotes completed files after verification. The Leokani installer additionally extracts eSpeak data from the signed APK asset. Cancellation is cooperative; no model is downloaded at startup. Android requires INTERNET permission and UI integration must call the installer on a worker thread. See `ModelInstaller.java` for callbacks. Staged archives, local APK assets and downloaded model files are ignored by Git; do not commit model weights inadvertently.

For the pinned Leokani graph, the Android reader verifies the installed file, reconstructs the integer projection graph in memory, and verifies the result before opening it. The original model file stays on disk. Other model versions and runtimes that cannot open the integer graph use the installed file. The Android build embeds the small graph delta. Its generator accepts the pinned aligned ONNX source, the candidate ONNX output, and an optional delta output path. [Graph generator](../benchmarks/rewrite-leokani-integer-projections.py)

Saved narration identifies the eSpeak library by its content. An APK update can move the package and still reuse cached audio and word timings when the voice and eSpeak contents are unchanged. Records made by older path-based builds can need one round of preparation after the first such update.

For **development manual provisioning**, install the app first, then copy staged model files to the legacy external app-specific path supported by the existing Android bridge. The app prefers private installer storage when present. Android storage policy varies by device:

Check the staged alignment bytes before pushing. The historical filename
`model_int8.onnx` must contain the pinned **unsigned** model; an older staging
directory can contain the incompatible signed model even if its old local
checksum manifest still matches. If this check fails, re-run the provisioning
script before continuing. The in-app installer separately verifies the unsigned
model it downloads.

```sh
stage=rust-mobile/assets/android
if bash rust-mobile/scripts/check-android-aligner-stage.sh "$stage"; then
  remote=/sdcard/Android/data/app.narrator.reader/files/models
  adb shell mkdir -p "$remote/phonon-31m-en" "$remote/leokani-tts-7m" "$remote/wav2vec2-ctc" "$remote/espeak-ng"
  adb push "$stage/models/phonon-31m-en/." "$remote/phonon-31m-en/"
  adb push "$stage/models/leokani-tts-7m/." "$remote/leokani-tts-7m/"
  adb push "$stage/models/wav2vec2-ctc/." "$remote/wav2vec2-ctc/"
  adb push "$stage/models/espeak-ng/." "$remote/espeak-ng/"
fi
```

Do not treat local filesystem checks as device verification. Validate on a real Android device: installation cancellation, process interruptions, storage exhaustion, offline playback, audio output, highlight timing, and library loading. If the user triggers installation while an existing model is in use, coordinate replacement with the playback service; the installer stages downloads and backs up the old directory during promotion, but replacement across a process crash is not a fully journaled transaction.

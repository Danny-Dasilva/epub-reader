# GLES-only drain checkpoint retry: incomplete

This single private API 35 x86-64 emulator retry attempted the same synthetic
checkpoint test and the same test-only APK as [speech80](../android-speech80-drain-checkpoint-2026-11-09/README.md).
The local and copied APK SHA-256 was `3f7310e4a73c6aadbd3fcd403d7a1ed9b575f26618723b97cf7326913cb1545b`,
matching speech80's recorded diagnostic APK. The [fixture hashes](hashes.txt)
also match the source fixture. The copied APK's temporary path in that file
was removed during cleanup.

The earlier run lost ADB immediately after Vulkan/SwiftShader initialization,
but did not establish the cause. This retry adds `-feature -Vulkan` to the
private emulator command to isolate that rendering path; [Android's emulator
troubleshooting guide](https://developer.android.com/studio/run/emulator-troubleshooting)
documents the option. The pinned GPUI backend requests both Vulkan and GL.
The [emulator log](emulator.log) reports the Vulkan feature disabled. The app
never started, so no app graphics backend was verified, and the result does
not prove the cause of the earlier failure.

The runner booted a fresh AVD and successfully wrote and removed real 1.5 GiB
before boot and 1 GiB after boot. `adb install -r` then exited **1**. The
captured standard output was `Performing Streamed Install`; standard error was
`adb: failed to install [private path]/candidate.apk:` with no reason after the
colon. The path is redacted here. The emulator child was still alive when
cleanup began ([status](emulator-status-before-cleanup.txt)); no app was
installed or launched, no model files were staged, and no playback, drain,
saved progress, or checkpoint marker was observed. It is unknown why install
failed. No further attempt was made without a concrete corrective change.

The [runner](run-emulator.py) is adapted from speech80 with distinct private
ports, display, AVD and output directory, a 300-second absolute boot deadline,
the Vulkan flag, and a pre-cleanup process-status record. Its inherited
docstring incorrectly labels it an IME test. After its terminal failure, the
runner's cleanup stopped its own emulator, ADB server and display and removed
its own temporary AVD; the private display socket and AVD directory were
absent on inspection. Existing AVDs, staged APKs, and crash data were not
removed. This retry adds no runtime evidence for the checkpoint fix, audio
quality, or physical devices.

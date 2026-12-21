# Non-streamed APK installation and checkpoint retry

This private retry used the same synthetic synthesis-error diagnostic APK as
[speech80](../android-speech80-drain-checkpoint-2026-11-09/README.md) and the
same synthetic book and Leokani/eSpeak assets. Its local and installed APK
hash matched `3f7310e4a73c6aadbd3fcd403d7a1ed9b575f26618723b97cf7326913cb1545b`;
the fixture and all 391 guest voice files also matched their host hashes. The
test-only APK injects synthetic PCM, an error, and suppressed tracker polls;
it is not a normal reader build and must not be distributed.

The previous [GLES-only retry](../android-speech81-gl-drain-2026-11-09/README.md)
booted but its streamed install failed without an explanatory error. This run
used `adb install --no-streaming` and a private workspace-backed temporary
directory. It also changed the emulator to `-no-window` rather than an Xvfb
display, while retaining SwiftShader, disabled Vulkan, disabled crash reporting,
API 35 x86-64 with ARM64 translation, and disabled audio. Real allocations of
1.5 GiB before boot and 1 GiB after boot succeeded. The [install](install.txt)
succeeded and guest `/data` had about 9.36 GB available
[before installation](data-before-install.txt).

The app launched and Android's [activity dump](activities-during-stall.txt)
identified it as top-resumed. Both [initial](initial.png) and [book](book.png)
screenshots showed a black reader area, and its [filtered log](logcat.txt)
repeatedly reported `init_done=false, active=false` through the fixed checkpoint
deadline. No synthetic playback, synthesis-error checkpoint marker, or saved
progress result was observed. The emulator process was alive immediately
before cleanup; its private AVD and ADB server were removed and their ports
were released. The [runner](run-emulator.py), [fixture/APK hashes](hashes.txt),
and [host](host-model.sha256) and [guest](guest-model.sha256) model manifests
record the test setup. Temporary paths in the hash file no longer exist.

This run shows that a non-streamed installation can succeed in this private
environment; it does not establish why the earlier streamed install failed,
because the window setup and private temporary directory also differed. It
does not establish why the reader failed to initialize, or validate the
checkpoint fix, acoustic quality, or physical-device behavior. Further retry
needs an identified surface or renderer setup correction; do not infer that
the app's playback is at fault from this run.

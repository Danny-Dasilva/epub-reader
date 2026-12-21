# Service-owned Leokani word snapshot across renderer death

On 2026-11-09, a private API 35 x86-64 emulator with ARM64 translation,
SwiftShader and **audio disabled** ran the isolated [Binder86 diagnostic](../../../prototypes/android-binder86-timing/README.md).
A foreground service used the shared Rust EPUB parser and SpeechCursor,
contextual G2P with eSpeak fallback, and the aligned Leokani model to synthesize
75,000 finite nonzero 24 kHz PCM frames. The service submitted the PCM to its
own AudioTrack. A Binder request sampled the current playback head, clamped it
to submitted frames, and returned an active model-estimated word interval.

The renderer paused on an active word and was deliberately killed. The service
remained PID 2424; renderer PID 2245 was replaced by PID 4361. Before and after
reconnection, the same service returned sentence-relative UTF-8 bytes `0..4`
and model frames `9000..15000` for the fixture sentence. The replacement
TextView showed [“This” highlighted](reader.png), then resumed; the output
head reached the 75,000 submitted frames. After a test Seek, a word query for
the old session was rejected. [Result](result.txt), [before](word-before.txt),
[after](word-after.txt), and [log](logcat.txt) retain the observations. The
exact sampled head at the word queries was not logged.

This is one deliberately paused and resumed synthetic sentence. The displayed
word is a *single frozen snapshot*, not continuously following or animated
highlighting. The fixture text is ASCII and hardcoded into the diagnostic
renderer; byte offsets cannot generally be used as Android UTF-16 indices.
The test-only AudioTrack head is not the production timestamp clock and does
not establish speaker/Bluetooth presentation latency, audible output, correct
acoustic word boundaries, sentence transitions, or phone performance. The
model intervals remain estimates and require independent human labels. The
service uses a test-specific IPC protocol, lacks real library/session recovery,
audio focus, accessibility and production GPUI integration, and has no safe
GPU-retirement solution. Do not ship this APK as a production service.

The installed APK, fixture, JNI library, Leokani/eSpeak/ONNX assets and five
G2P assets matched their source hashes; all 383 extracted eSpeak data files
matched the host manifest. See [hashes](hashes.txt) and [voice manifest](voice-data.sha256).
Selected source hashes were taken after building and matched after the test;
this is not a hermetic build or a full dependency manifest. The host real-model
test passed with nine mapped source words; this count is not an accuracy score.
Four pure Rust tests passed (one additional model-dependent test is ignored by
default). A private AVD, ADB server and workspace scratch were removed after the
run. Real 1.5 GiB preboot and 1 GiB postboot reservations passed while retaining
at least 10 GiB free. No existing AVDs, staged APKs or model files were removed.

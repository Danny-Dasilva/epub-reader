# Synthesis-error drain checkpoint diagnostic

The production change retains the latest queued sentence as the checkpoint
after a synthesis error only if output was started, a drain was requested and
succeeded, and every frame declared by the sentence events was accepted by the
output writer. The synthesis error remains reportable. Failed or partial drains
fall back to the latest tracker observation; cancellation cannot save an old
session's progress. Eleven host tests and an offline Android ARM64 release
`cargo check` passed. These checks do not establish a runtime outcome.

## Incomplete Android attempt

A separately built, **test-only** APK used the ordinary reader, PCM queue,
AudioTrack drain and progress persistence. Its [private source patch](diagnostic.patch)
was guarded by the synthetic `Follow Return Test` book title. It replaced two
sentences with 12,000 and 1,000 silent frames, injected a synthesis error
after the second sentence, suppressed the tracker observations to model missed
polls, and logged the drain/checkpoint decision. This setup was designed to
distinguish the new final-sentence checkpoint from the earlier sampled-only
behavior; it does not test real synthesis or audible sound.

The private API 35 x86-64 emulator used ARM64 translation, SwiftShader and
disabled audio. It passed real 1.5 GiB preboot and 1 GiB postboot allocations.
The installed APK and synthetic book/library fixtures matched their host
hashes; [391 eSpeak and Leokani files](host-model.sha256) matched the
[guest manifest](guest-model.sha256). After launching the app, ADB returned
`error: device offline` on the first screenshot request. The runner therefore
never tapped the book or started the diagnostic playback. No checkpoint
marker, persisted post-playback state, or runtime conclusion was obtained.
The private emulator, ADB server, display and AVD were cleaned. The
[emulator log](emulator.log) ends near Vulkan/SwiftShader initialization and
includes a SPIR-V warning, but it does not establish why ADB went offline.
No retry was made without evidence of a corrective change.

The [runner](run-emulator.py), [fixture and APK hashes](hashes.txt),
[artifact hashes](artifacts.sha256) and selected [source hashes](sources-before.sha256)
are retained. The same selected production sources passed the recorded
[post-build hash check](sources-after-verify.txt). The diagnostic Android
source was copied, while shared crates were live symlinks; toolchain and all
dependencies were not independently frozen. The test-only library used the
benchmark profile without the benchmark feature, in the shared benchmark
target; the normal release library and staged normal APK were not changed.
The diagnostic APK at `/tmp/narrator-speech80/gradle/app/build/outputs/apk/debug/app-debug.apk`
is temporary and must not be distributed as a reader build.

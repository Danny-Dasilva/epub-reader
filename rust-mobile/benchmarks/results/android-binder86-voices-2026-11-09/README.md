# Selectable service voices across renderer recreation

On 2026-11-09, a private API 35 x86-64 emulator with ARM64 translation,
SwiftShader and **audio disabled** ran the isolated [Binder86
prototype](../../../prototypes/android-binder86-voices/README.md). The
service used the shared EPUB parser and sentence cursor to synthesize one
sentence using the selected voice, then sent bounded PCM chunks to its own
AudioTrack. This is a diagnostic, not the production reader.

The first renderer started session 1 with Leokani. The service generated
75,000 finite nonzero 24 kHz frames. At playback-head frame 1,088, renderer
PID 2493 terminated itself. The foreground service remained PID 2648 and a new
renderer PID 4221 reconnected with the same service epoch. The second renderer
verified exact START replay did not start a duplicate job and waited for all
75,000 Leokani frames to drain. It then selected Phonon in session 2. Phonon
produced 61,440 finite nonzero frames and the same service reported its
AudioTrack head reaching 61,440. A stale Stop for session 1 was rejected;
Seek created session 3 and retained the Phonon selection, a stale Stop for
session 2 was rejected, and current Stop canceled session 3. Session 3 was
stopped without waiting for another synthesis, so this does not demonstrate
completed playback after Seek.

[First markers](first-logcat.txt), [second markers](logcat.txt),
[service snapshot](service-after-death.txt), [result](result.txt),
[package/asset hashes](hashes.txt), and [all extracted eSpeak file
hashes](voice-data.sha256) are retained. The installed APK, bundled fixture,
JNI, both model/config sets, ORT and eSpeak libraries, voice-data archive, and
all 383 extracted eSpeak files were hash-checked against local staged inputs.
The four extracted Phonon model files and extracted Leokani model/config also
matched. Real 1.5 GiB preboot and 1 GiB postboot workspace reservations passed
while retaining at least 10 GiB free. The private AVD, emulator, ADB server and
scratch were cleaned up. The runner records its unique private ports and test
procedure. Selected Rust and Java sources were hashed after build and before
runtime and matched after runtime; this is not a hermetic build or a complete
compiler/dependency manifest. The inherited copied source manifest files from
the previous prototype are not provenance for this build.

The Rust host test also generated valid nonzero PCM from the fixture in the
sequence Leokani → Phonon → Leokani using system eSpeak and a host ONNX Runtime;
its [test output](../../../prototypes/android-binder86-voices/test-output/host-real.log)
is retained. It is a separate host run with different libraries, not device
performance evidence. Standalone Java tests checked invalid voice rejection,
exact replay, voice selection, same-voice Seek and stale Stop; basic Rust session
and bounded PCM tests and the ARM64 release build passed.

Each diagnostic job synthesizes only one bounded sentence, buffers it in full,
and may retain an uninterruptible inference after cancellation. The models and
frontend differ from the normal app in details, including direct eSpeak rather
than its contextual-first path. There is no CTC alignment, word highlight,
voice auto-selection, audio focus, pause/resume, route handling, resilient
client ownership, or production integration. The output is not recorded or
heard: head progress and frame counts do not establish audible continuity,
correct word timing, natural sentence transitions, thermal behavior, or phone
performance. Physical devices, cancellation during inference, rapid voice
switches, and service death remain untested. Do not ship this diagnostic APK.

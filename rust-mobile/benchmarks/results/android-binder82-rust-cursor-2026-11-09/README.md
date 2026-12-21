# Service-owned Rust cursor across renderer death

On 2026-11-09 UTC, one private API 35 x86-64 emulator with ARM64 translation,
SwiftShader and **audio disabled** ran the isolated `android-binder82` test
APK. A started service parsed the bundled synthetic EPUB using the shared Rust
EPUB crate and traversed it with `SpeechCursor` in one service-owned worker.
The worker delays cursor steps as synthetic work: no TTS model, PCM, real
playback job, foreground media service or GPUI reader was exercised.

The [log](logcat.txt) records service PID 2204 and renderer PID 2088. The first
renderer received `FIRST_OK` only after the Rust job had processed one cursor
item and the native start counter was one, then killed its own process. A new
renderer PID 2471 connected to the same service PID and epoch. Its
`SECOND_OK` marker follows assertions that the existing Rust job still had a
processed item; replaying the same START did not create a second job; SEEK
created the second job; stale STOP could not stop it; and STOP for the current
job removed it. These tests are one synthetic interleaving, not proof of
durable recovery, all races or audible playback.

The installed APK matched its local SHA-256. Before installation, the runner
verified that its packaged fixture and arm64 JNI library matched the local
inputs. The service independently checked the fixture SHA-256 before parsing.
[Artifact hashes](hashes.txt), [post-build source hashes](source-after.sha256),
[runner](../../../prototypes/android-binder82/run-headless.py), and the
[prototype source](../../../prototypes/android-binder82/) are retained. Source
hashes were recorded after the build and do not prove a hermetic build or cover
every dependency. The APK is test-only and may be ignored by Git.

The private AVD, ADB server and emulator were cleaned up. The runner performed
real 1.5 GiB preboot and 1 GiB postboot workspace allocations before continuing.
Rust host tests covered invalid EPUBs, cursor progress, replacement and stale
stop; they do not prove Android audio behavior. See the prototype README for
open IPC, lifecycle, audio, security and production-integration requirements.

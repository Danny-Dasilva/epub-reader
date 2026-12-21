# Prototype Android search submission with hardware Enter

In the isolated SurfaceView host, a focused hidden EditText previously consumed
hardware Enter without notifying GPUI's search input. The prior
[input trial](../android-host60-input-2026-11-09/README.md) observed that Enter
did not visibly submit; this run uses the same synthetic book and a new APK.
The prototype routes Enter as an IME-session-tagged GPUI key event on the
existing ordered IME queue. It preserves hardware modifier bits, and accepts
the analogous `InputConnection` key event, single newline commit and
SEARCH/GO/SEND editor actions. `IME_ACTION_DONE` retains its prior dismiss
behavior. These changes affect only the isolated prototype, not the production
Android host.

On a disposable Android 15 x86-64 emulator with ARM64 translation and audio
disabled, the [focused search field](typed.png) contained `lantern`. Without
tapping Find, `adb shell input keyevent 66` produced the [search results](enter-key.png)
showing 24 matches. In a second freshly created isolated emulator with the
same APK, tapping the on-screen keyboard's [Return key](soft-run/typed.png)
also produced [24 search results](soft-run/enter-key.png) without tapping Find.
The test does not determine which InputConnection method that keyboard used.
Other keyboard implementations and action buttons, composing text, modifier
combinations, real physical keyboards, stale callbacks across Activity
replacement and physical Android devices were not tested here.

The candidate APK SHA-256 was
`8ee5762feb1a995ec2aa55239833d0bca2b51175859fb70cb06eb42d1358c869`.
Its embedded JNI matched the staged native library
`0f57eb6eef09015a9e7f5ef62b1b11ecbd5fb0a5af8a446456c1f8235e8798d2` and
bundled assets passed the repository verifier. [Selected source hashes](source-before.sha256)
matched before and after the build. These do not constitute an exhaustive
source snapshot; the prototype references live workspace crates and assets.
The installed APK and synthetic book/index matched their host hashes at
installation, and the [book hash](book-after.sha256) was unchanged after
playback-free testing. Real 1.5 GiB pre-boot and 1 GiB post-boot allocations
succeeded on both runs. The [runner](run.py) stopped each private emulator,
display and dedicated ADB server and removed only its own AVD/configuration.
The second run used `IME61_MODE=soft` and a separate output directory; its
[fixture hash](soft-run/book-after.sha256) matched afterward.

The first ARM64 compile overlapped an unrelated prototype renderer edit, so
that artifact was discarded; a fresh manifest and second build were used.
The first Gradle package attempt failed because sandbox networking disallowed
its file-lock socket; an offline retry with local sockets succeeded. The added
Rust unit test for session-fenced Enter is present in the source but was not
executed in this run. Neither this result nor the native build establishes
safe GPU/WSI teardown, accessibility, audio timing or production readiness.

## Outstanding IME ordering risk

The existing IME event queue uses a text-input session token, while the new
SurfaceView host can retain the same GPUI session through Activity replacement.
An old Activity's late IME callback can therefore still carry the current
session token. Rejecting every old-Activity event without first defining the
handoff could also discard a legitimate edit queued just before replacement.
This run did not exercise either ordering. A future fix needs an explicit
handoff policy and tests for both a committed pre-replacement edit and a late
old-Activity callback; it must not silently claim that an Activity-generation
check alone preserves both.

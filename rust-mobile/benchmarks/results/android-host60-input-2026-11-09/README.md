# Isolated Android host input and JNI-reference check

This is a **prototype-only** SurfaceView host test, not a production Android
host migration. The candidate APK SHA-256 was
`52af4820681fa22fe75c286133163cfcaacf21469ba45472fcbcadbe815ee054`;
the installed APK matched. Its embedded JNI matched the staged candidate
library, and the bundled speech/runtime/font asset verifier passed. The prior
prototype staged APK/JNI remained unchanged. The [258 selected source hashes](source-before.sha256)
matched before and after packaging; they are not an exhaustive dependency or
asset manifest. The prototype still references some live workspace sources.

The host path now creates an owned JNI **local** Activity reference while
holding the same mutex used to replace the global reference. A real desktop
OpenJDK 21 `-Xcheck:jni` concurrency test used the exact helper: it retained
the local reference while current and previous globals were replaced twice,
then successfully compared the held object. The full prototype passed offline
ARM64 `cargo check`. See [the test source and limits](../../../prototypes/android-activity-ref-test/README.md).
This does not test Android ART or guarantee the safety of the legacy raw
`activity_as_ptr()` API, which remains unsafe across replacements.

The prototype also tags touch and hardware-key events with their Activity and
Surface generations. It checks both on enqueue and render-thread dispatch, so
an event that becomes stale while queued is dropped. Five pure Rust lifecycle
predicate tests passed, including replacement between enqueue and dispatch;
Java SDK compilation and the surface-token tests passed. The Android run below
demonstrated ordinary taps, but did **not** inject a deliberately delayed stale
event. It does not establish gesture-cancel behavior, multi-touch, hardware-key
ordering or input safety across all lifecycle races.

One fresh Android 15 x86-64 emulator with ARM64 translation, a private display,
dedicated ADB server and disabled audio ran this APK against a synthetic
[book](../android-follow-return-2026-11-09/fixture.json). Real 1.5 GiB
pre-boot and 1 GiB post-boot temporary allocations succeeded. The guest book
hash matched the host before and after. Tapping search and focusing its field
showed the [keyboard](keyboard.png); injected text appeared as
[“lantern”](typed.png). Rotating to [landscape](landscape-keyboard.png) and
back to [portrait](portrait-after-rotation.png) retained the text and keyboard,
with the same process PID before and after. Tapping **Find** displayed
[24 results](search.png). The document picker [opened](picker.png), and
Back returned to the [reader](picker-cancel.png) with a cancellation message.
The test did not select or import a document. It used only ASCII text and did
not test composing IMEs, deletion, the keyboard's action button, screen-reader
accessibility, physical keyboards, multi-touch or physical devices. An injected
hardware Enter key produced no visible search submission; this does not prove
how the IME's own action button behaves. Audio and word timing were not tested.

The first setup attempt failed before creating an emulator because the AVD
manager's hardware-profile prompt was given closed stdin. A later emulator was
stopped during boot when the initial harness incorrectly treated one ADB
connect timeout as terminal; no APK was installed in that attempt. Its
[emulator log](first-attempt-emulator.log) is retained. The corrected harness
polls the same live process through transient ADB timeouts. A subsequent retry
stopped before boot because a previously used port was unavailable; no other
server was contacted. An initial successful UI run opened search but did not
focus its field; its [captures](initial-capture/) are not IME or picker evidence.
The later [focused run](focus-capture/) demonstrated typing and picker cancel;
the final run added rotation and Find. The [runner](run.py) stopped its private
emulator, display and ADB server and removed only its own AVD/configuration.

This test does not resolve the host's GPU/WSI teardown guarantees, its
service-killing timeout policy, process recovery, accessibility, or real-device
performance. Production remains on the previous host.

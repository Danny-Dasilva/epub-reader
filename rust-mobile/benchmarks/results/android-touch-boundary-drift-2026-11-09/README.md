# Sentence-boundary touch drift on a disposable emulator

On a newly created Android 15/API 35 x86-64 AVD, ARM64 translation and host
software graphics ran the default-off, instrumented `benchmark-sentence-tap`
APK SHA-256 `8bebd3ff57768334ad25819b29f42c9ab9efdc62c6be67fb565547b081bb0c10`.
Its installed bytes matched before each test. The emulator's physical display
was 1080×1920 at density 420; no audio or model assets were staged. The
synthetic [parsed-book fixture](fixture.json) contains `Alpha. Beta. Gamma.`
in a single paragraph and has SHA-256
`3e00d22101e22911e589bb452741ff8ad274d1d802deda8b50e930fe93632c76`.
The initial selected sentence was `Gamma.` (index 2).

On the displayed line, same-position [control taps](control-alpha/result.json)
at (181,430) and [at (200,430)](control-beta/result.json) were recognized,
explicitly allowed, and selected `Alpha.` (index 0) and `Beta.` (index 1),
respectively. Those controls establish distinct targets in this layout. A
[DOWN→UP sample](edge-attempt1/result.json) from the first coordinate to the
second was recognized and explicitly rejected by the guard; progress remained
index 2. After the controls, a further [DOWN→MOVE→UP sample](edge-move/result.json)
from the first coordinate to the second was recognized and explicitly rejected;
progress remained index 1. Its [log](edge-move/touch-probe.log) records the
snapshot, matching start/end touch ID, recognized tap and guard decision. The
19-pixel displacement corresponds to approximately 7.24 dp at the reported
density, below the GPUI recognizer's 8-logical-pixel default touch slop.

The MOVE injection command completed successfully, but this existing diagnostic
APK deliberately does not log raw MOVE events; therefore the log does not
independently prove that event's delivery. The saved runner reports its older
generic `DOWN/UP` gesture label despite the added MOVE command; inspect
[runner.py](runner.py) for the actual command. The two same-position controls
and observed rejection make this evidence for the particular coordinate pair,
not a complete boundary, long-press, multitouch, accessibility or physical-phone
validation. The tap prototype remains disabled by default.

The initial launcher tap and all test input targeted `emulator-5662` explicitly
on a dedicated local ADB server. That server automatically listed a wireless
physical device through mDNS, but no command addressed, queried, installed on,
or modified that device. The new AVD and display were stopped afterward, and
only this test's own AVD data was removed. No earlier AVD or backup was used.

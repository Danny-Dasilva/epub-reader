# Pan and held touch on the gated sentence-tap prototype

A unique, empty Android 15/API 35 x86-64 AVD ran the instrumented, default-off
`benchmark-sentence-tap` debug APK with ARM64 translation, software host
graphics, and audio disabled. The APK SHA-256 was
`8bebd3ff57768334ad25819b29f42c9ab9efdc62c6be67fb565547b081bb0c10`.
The synthetic 24-sentence [parsed-book fixture](../android-touch-programmatic-scroll-2026-11-09/fixture.json)
had SHA-256 `246a43532287513c5275c6116ce4c8fd8a5e50f1fa3533c7134e896f7b054b10`.
The installed APK and guest fixture hashes matched those values after the swipe
and before the follow-up gestures. One initial host-side APK transfer hash
check returned a mismatch; immediate on-device SHA-256 and a repeated transfer
matched the expected hash, as did the runner's checks on both follow-up taps.
The cause of that transient discrepancy is unknown.

A 700 ms touchscreen swipe from (160,495) to (160,225) moved the reader from
the opening lines to later sentences ([before](before-swipe.png),
[after](after-swipe.png)). [The log](swipe.log) records a snapshot and raw
start/end for `TouchId(1)` but no recognized-tap marker for that ID; the
[synthetic saved progress](swipe-progress.json) remained sentence index 0.
The preceding `TouchId(0)` lines are from opening the book, not the swipe.

A subsequent 200 ms touch at (110,345) logged a snapshot, matching raw start,
end and recognized tap, followed by guard `allow`; synthetic progress changed
from 0 to 6 ([result](post-pan-tap.json), [log](post-pan-tap.log)). A 1.2-second
held touch at (110,420) similarly logged `allow` and changed the selected index
from 6 to 7 ([result](long-hold.json), [log](long-hold.log), [screen](after-long-hold.png)).
The diagnostic did not log the long-press offer or whether it was claimed, so
this is only a held-touch observation, not proof of long-press semantics. The
runner records, but does not itself assert, expected progress; the saved result
values were inspected separately.

These are isolated samples on one translated emulator and one synthetic book.
They do not establish multi-touch, claimed long press, accessibility, physical
phone behavior, audio continuity, or acoustic word timing. Sentence tapping
remains disabled in normal builds. No audio model was staged. The emulator and
virtual display were stopped, the dedicated ADB server was stopped, and only
this test's new AVD directory was removed. No prior AVD, backup, or physical
device was used.

# Android raw-touch retry

An isolated test of the default-off `benchmark-sentence-tap` prototype ran on
the existing API 35 x86-64 emulator with ARM64 translation, no audio, and
software-rendered host graphics. The instrumented debug APK SHA-256 was
`8bebd3ff57768334ad25819b29f42c9ab9efdc62c6be67fb565547b081bb0c10`.
The test temporarily added a synthetic parsed book; the normal app remains
different and does not enable sentence tapping.

A 200 ms `input touchscreen motionevent DOWN` / `UP` at the same coordinates
on the visible second sentence returned the same `TouchId(1)` for raw Started,
Ended, snapshot and recognized tap, and the guard logged `decision=allow`.
The fixture's saved sentence changed from 0 to 1. [Before](before.png),
[after](after.png), [result](result.json), and [probe log](touch-probe.log)
record this single positive sample. This does not test a highlight transition,
accurate word timing, speech, arbitrary text, or a physical phone.

For a held-touch/scroll attempt, the fixture was replaced temporarily with
24 synthetic sentence rows. The script injected mouse-wheel scrolling after
raw touch Started and before touch UP, expecting the guard to reject. Android
sent `raw=Cancelled` instead of Ended/recognized tap. The fixture stayed on
sentence 0, but the guard decision was not observed; this is **inconclusive**
about scrolling, retargeting, or guard correctness. See [result](scroll-result.json)
and [probe log](scroll-touch-probe.log). Auto-follow scroll while a finger is
held, highlight redraw during a hold, touch-slop boundaries, multiple pointers,
long press, accessibility, and physical hardware remain untested. Keep the
feature disabled.

Before changes the installed APK and all `files/` and `shared_prefs/` were
backed up. After both attempts the fixture and temporary device files were
removed and the original APK and full app data were restored. The complete
before/after app-data tar hashes matched
`1b1225dfdefa81fced012f9818036b660d600864e08a48c60bedf0855484cd9b`;
the before/after APK hashes matched
`5ce0da8b053faa816ff8d85a028609be56bf4976c91fd772fc03236a4d6b6f1d`.
The emulator was not wiped and was stopped after verification.

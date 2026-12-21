# Sentence-tap prototype

This is gated by the `benchmark-sentence-tap` Cargo feature and is not enabled
in normal builds. It maps visible row-local UTF-8 sentence ranges to existing
sentence indices, excluding inter-sentence spaces, images and duplicate
synthetic headings. It routes selection through the same playback restart,
sleep timer and progress path as adjacent-sentence navigation. A feature-gated
Android-scoped GPUI change installs text down/up listeners in the same frame;
Android dispatches the synthetic events for a tap synchronously.

On Android 15/API 35 emulator-5580, a tap on “The reader should be able to move
forward and backward” selected and persisted that exact sentence. A vertical
swipe left the selected progress unchanged. A tap while playing changed the
state to “Loading voice…”, consistent with a restart, but acoustic output and
continuity were not measured. A later paused/stopped tap selected the visible
“When set to end of chapter…” sentence and left playback stopped
(`paused-selection.png`). The original APK, staged JNI, and library/progress
JSON were restored; the restored JSON matched the backup by SHA-256.

Seven reader-row tests passed, covering UTF-8 offsets, combining marks, an
emoji sequence, mixed Hebrew/Latin text, sentence-space boundaries, images and
duplicate headings. Four existing navigation tests passed. The default and
prototype Android cargo checks, optimized prototype build and APK packaging
passed. A fresh real Cosmic mixed-bidi hit-test run was attempted but host
linking failed with `rust-lld` signal 7 (bus error); prior RTL experiment
results are not a fresh validation of this prototype.

Do not promote yet. Actual bidi/grapheme taps and ambiguous visual cluster
edges, TalkBack, device-specific touch slop, timers, rapid repeated taps,
active-highlight animation, physical audio continuity, memory/performance and
physical devices need dedicated checks. Sentence ranges are source-byte ranges;
the tests do not establish that every shaped cluster or ligature maps to the
intended sentence. A prior prototype highlight test call was updated to match
the current three-argument transition API so the bidi harness can build.

## Mixed-direction follow-up

The same emulator opened the temporary existing mixed-direction fixture
(`mixed-bidi-fixture.png`). Taps on the Arabic run and its left edge persisted
the Arabic sentence `سلام عالم.` (index 3); tapping the adjacent English run
persisted `The lighthouse shines.` (index 2); tapping the heading persisted the
visible `Coast` heading (index 1). The fixture was then removed and the
original library JSON restored with matching SHA-256. This tests one unwrapped
Arabic/Latin line on one emulator, not arbitrary bidi boundaries, grapheme
clusters or ligatures.

An active word highlight was captured (`active-before.png`). A later tap while
playback was running produced `Loading voice…` (`active-later-tap.png`), but
the screen advanced between capture and tap; the test does not prove that the
tap occurred during the 120 ms highlight transition or that its exact visual
target was selected. Audio continuity and the sleep timer were not measured.

The constrained-CPU retry of the real shaped bidi host tests failed while
writing a GPUI archive with `Disk quota exceeded`, so there is still no fresh
host shaping pass for this change. Earlier manual testing established one
drag did not select a sentence, and the existing navigation tests exercise
the shared restart/paused decision; they do not cover rapid taps or prove
timer behavior end to end.

Keep the feature gated: ambiguous RTL/LTR cluster edges, composed characters,
emoji and wrapped runs could still resolve to the wrong byte range; the tap
prototype also adds per-row interaction and animation allocations whose impact
has not been measured. TalkBack, real-device touch, audio continuity, timers,
and OEM behavior remain unverified. No claim of production readiness follows
from this small fixture.

## Wrapped bidi follow-up

A temporary long paragraph wrapped across several lines and mixed decomposed
`café`, Arabic, Hebrew, and emoji sequences (`wrapped-fixture.png`). On the
Android 15 emulator, sampled taps on the accented word and Arabic run selected
the first sentence; a sampled tap on the Hebrew run selected the second.
The emoji sequences rendered as missing-glyph boxes, so their visual hit
behavior was not validated. This small sample does not establish correctness
at all grapheme, ligature, bidi and wrap boundaries.

The paragraph shifted after a selection. Skipping the explicit row reveal in
the tap path did not fully prevent the shift: the newly visible one-line status
also changed the available reading height (`wrapped-before-tap.png`,
`wrapped-after-shift.png`). The opt-in candidate now reserves a minimum 24
logical pixels for status, without clipping longer messages; sentence-button
navigation still requests row reveal. The candidate compiled, but its test APK
failed to install with `INSTALL_FAILED_INTERNAL_ERROR` during native-library
extraction (`res=-110`). Its on-device effect and the planned boundary, rapid
tap and drag rechecks therefore remain unverified. Do not promote it.

A constrained-CPU retry of the fresh host mixed-bidi tests failed with `Disk
quota exceeded` while writing a GPUI archive. Seven row-mapping tests and the
prototype Android check passed. The original APK and staged JNI/APK were
restored, the temporary EPUB removed, and the original library JSON restored
with matching SHA-256. No device data was cleared.

## Reserved-status recheck

On a subsequent API 35 emulator run, the optimized gated candidate installed
successfully. A newly generated wrapped fixture with accented Latin, Arabic,
Hebrew and emoji selected the intended second sentence on a sampled Hebrew tap,
and the intended first sentence on a sampled accented-word tap. A sampled tap
between the first two sentences and a vertical swipe did not change the saved
selection. These are isolated samples, not comprehensive cluster-edge tests.

For the first tap, the rendered reader region from y=350 through y=974 was
pixel-identical before and after selection; the status appeared in its reserved
space below it (`reserved-before.png`, `reserved-after.png`). This confirms the
specific previously observed shift did not occur in that fixture, not that all
screen sizes and longer statuses are stable. Emoji remained missing-glyph boxes.
The temporary book was removed, the original library JSON was restored with a
matching SHA-256, and the normal APK was reinstalled. Keep the feature gated
pending the broader interaction, accessibility, device and audio checks above.

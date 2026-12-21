# Timeline with a hidden duplicate heading

A silent Android 35 x86-64 emulator with ARM translation ran experimental Sky
and accessibility APK SHA-256
`c2a85ce8bb9d17f905ec885e37d71519bc210c46e0d784cd736c39d94f953f77`.
The synthetic EPUB from `../emulator-chapter-fence-races/fixture.epub` has
ten stored entries in its first chapter, including one duplicate synthetic
title that the reader hides and narration skips. No voice model was installed.

The [initial reader](reader.png) showed sentence 1 of 9, 0% progress and
0/9 prepared. The [UI Automator test](TimelineTest.java) observed a 1–9 slider
range and selected 1 → 2 → 9 → 1; see [output](test-result.txt). After the
last selection, the emulator's saved progress recorded source sentence index
1, the first visible heading. The [post-seek screen](after.png) shows the
missing-model state. The sampled [event buffer](events.txt) had no crash or ANR.

This checks a synthetic stopped reader and accessibility set-value actions.
It does not validate touch dragging, live audio, accurate highlighting,
TalkBack, ordinary chapters without a duplicate heading on device, or the
physical Moto. The accessibility bridge remains disabled in the standard
build. The candidate was not installed on the Moto.

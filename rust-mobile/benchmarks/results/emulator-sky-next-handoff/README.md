# Sky next-sentence handoff after the change

On 2026-11-12 a disposable Android 15 x86-64 emulator with ARM translation,
silent output and a 320 × 640 viewport ran diagnostic APK SHA-256
`53c59c0383066d29e253512b7108aa13b9028964ecd4191cdbe1605d89a45cec`.
It used the same synthetic parsed [book](book.json), local Sky, eSpeak and
unsigned Android CTC model, and precise-timing setting as the
[baseline](../emulator-sky-next-contention/README.md). The controller pressed
Play during synthesis of the second sentence, while the first was selected.
The [trace](events.log) shows the second preload completing synthesis and
alignment, cache hits for both sentences with three word timings each, and
first audio submission 23.095 seconds after the Play marker. The sampled crash
buffer was empty.

The candidate waited longer for first submission in these two unpaired runs
(23.095 versus 21.284 seconds), while preserving the next prepared sentence.
The test stopped after the initial cache and submission markers; it did not
measure the audible sentence boundary or prove uninterrupted playback. It is
not a physical-phone benchmark, and cancellation, cache eviction, model changes
and other races need further testing. The private emulator and ADB server were
stopped afterward.

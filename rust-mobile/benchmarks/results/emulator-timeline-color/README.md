# Timeline preparation and colors smoke test

On 2026-11-11, a disposable Android 15 x86-64 emulator with ARM translation,
audio disabled and 720×1604 / 280 dpi screen overrides ran experimental Sky
APK SHA-256 `dd9ab7f13e47803c5be76f279e9c77b9eeb8b872fc52e7b802771868ed512c3e`.
It imported a synthetic chapter with 40 numbered sentences. The installed
Leokani model, pronunciation assets and eSpeak data were staged for this test.

The collapsed timeline showed [2 prepared, 2 retained, 38 queued, and sentence
4 preparing](queue-with-g2p.png). The queued region was orange, with a purple
current position. The expanded panel later showed [7 prepared, 7 retained,
33 queued, and sentence 9 preparing](details-ready.png), while the track and
player remained visible. Preparation continued between captures; counts are
snapshots and do not establish cache-hit behavior or playback quality.

Initially the optional pronunciation assets had not been staged. Both numbered
and plain-text fixtures then showed 40 not prepared; after adding those assets
and restarting the app, the numbered fixture progressed as described above.
That observation does not establish that numbered text is unsupported. No
audio was played; physical-phone rendering, accessibility, large font sizes,
all queue transitions, timing accuracy, and audible continuity remain untested.
The private emulator, temporary model copies and ADB server were removed.

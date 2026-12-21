# Linking sound in “hour”

The eSpeak provenance mapper now accepts the observed extra final `ɹ` in
“hour” only when the source words are adjacent and the next phoneme group
starts with a vowel. It preserves the sentence's phoneme stream, requires the
other words to reconcile, and leaves model-token timing validation in place.
Other words and unverified pronunciations remain unchanged.

In the [native before/after comparison](after.json), “The 11th hour arrived”
changed from no complete provenance to four mapped words with identical PCM.
Eight other fixture sentences had identical PCM and complete mappings both
before and after, mostly through the preferred contextual frontend. The native
suite passed 115 tests with 49 ignored; a real-model regression for three
phrases passed separately and checked audio equality and valid word ranges.

A silent Android 15 x86-64 emulator with ARM translation ran the same
synthetic passage on both APKs. The [old build](../emulator-linking-hour/baseline/frame-10.png)
showed an incomplete-highlighting warning; the [updated build](../emulator-linking-hour/candidate/frame-03.png)
showed a mark on “hour,” and another [capture](../emulator-linking-hour/candidate/frame-10.png)
showed “11th.” Both crash buffers were empty. The ARM64 release build,
no-default-feature check, bundled assets and v2 signature passed; updated APK
SHA-256 `72a483d79e8400acbc47724a94528905f5cad8f99b5e9e1085e0154c5c493189`.

In three real Chromium WASM comparisons, mapped word counts improved from
2→4, 0→3 and 1→4, with identical PCM hashes; see [before](web-before.json)
and [after](web-after.json). Frontend, timing, chunking, offline, reader and
v11 fallback checks passed. The shell cache is v103. The desktop suite passed
212 tests with 12 ignored.

These results do not independently measure acoustic word boundaries, audible
quality, timing smoothness or physical-device behavior. The Moto was absent.

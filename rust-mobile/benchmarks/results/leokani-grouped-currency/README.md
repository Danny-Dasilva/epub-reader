# Leokani currency source mapping

The native and web eSpeak frontends now treat bounded `$` and `€` amounts as complete displayed source ranges. A candidate is accepted only if its full independent pronunciation matches the contextual spoken groups; malformed, mixed or unmatched forms fail closed. The source symbol stays in the highlighted span. This changes mapping, not synthesis.

| Input | Word ranges before | Word ranges after |
| --- | ---: | ---: |
| He has $1,000. | 0 | 3 |
| It cost €5. | 0 | 3 |
| They paid $1,000, then left. | 2 | 5 |

The [before](before.json) and [after](after.json) real-model runs produced identical phonemes and byte-identical WAV files for all three cases. The reader-tts suite passed 112 tests (45 ignored), and the separately enabled real-model currency test passed. Web provenance, timing, chunking, service-worker, real WASM playback, cached v7 fallback, and offline-shell tests passed. The worker requests frontend v8 and the shell cache is v94. The normal Android APK passed staged-asset and v2-signature checks; SHA-256 `7f5c4b5651de43fb1eb55cbaa0eb734b7219873f560322fb796f76c1aed6664f`.

A silent [emulator comparison](../emulator-currency-mapping/README.md) showed the full dollar amount highlighted. The result does not prove acoustic word-boundary accuracy, natural sentence transitions, smooth animation, all currency formats or physical-device behavior. The Moto was absent from ADB.

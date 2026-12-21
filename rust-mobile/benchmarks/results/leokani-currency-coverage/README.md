# Percentage highlighting

The Leokani frontend now maps supported bounded percentage forms back to the complete displayed source, including `%`, only when the whole spoken expansion matches. Malformed forms and unsupported contexts continue to fail closed. The native and web frontends both implement the same constraint; the web worker uses frontend v7, falls back to cached v6, and the offline shell cache is v93.

The real model produced identical phonemes and byte-identical WAV files before and after for these inputs:

| Input | Mapped words before | Mapped words after |
| --- | ---: | ---: |
| The rate is 2.5%. | 0 | 4 |
| It was 2.5%, then fell. | 2 | 5 |
| The fee is 1,000%. | 0 | 4 |

See [before](speech-before.json) and [after](speech-after.json) for timings and hashes. The native reader-tts suite passed 111 tests (44 ignored), and the separately enabled real-model percentage test passed. Web provenance, timing, chunking and service-worker tests passed, as did real WASM playback with both v7 and cached v6 and the offline-shell test. The updated Android debug APK passed staged-asset and v2 signature checks, SHA-256 `32902f68f18aaefac46d4ec5910ae17ecfb47463040e0daa786a7983bdb792f9`.

This is source mapping, not an independent measurement of audible word-boundary accuracy or sentence transitions. Currency values such as `$1,000` remain outside this change. Physical-device performance and playback remain unverified: the Moto was absent from ADB.

A silent [before-and-after Android emulator comparison](../emulator-percent-mapping/README.md) showed the full percentage highlighted and the previous untimed-word warning removed. Both captures had empty crash logs.

Follow-up: bounded `$` and `€` amounts, including `$1,000`, are now mapped when the complete pronunciation matches; see [currency evidence](../leokani-grouped-currency/README.md).

# Numeric range word highlighting

The native and web Leokani eSpeak mappers now treat bounded integer ranges such as `101–103` and `1-5` as one displayed source span. They accept a range only when both endpoints have a canonical bounded shape and the standalone pronunciation reconciles with the sentence phonemes, allowing the existing stress-only equivalence. Model-token validation still decides whether the span can be timed. Signed, malformed, decorated and mixed ranges remain unsupported. The pronunciation passed to the model is unchanged.

In the real-model native [before](before.json) and [after](after.json) comparison, all six range examples gained complete mapped words, and all eight PCM hashes matched. A model test checked complete source ranges and bit-identical PCM for three examples, including an altered-phoneme rejection. The native library suite passed 116 tests with 50 ignored; the rebuilt desktop suite passed 215 tests with 13 ignored.

The real Chromium worker comparison gained complete ranges in four examples with identical PCM hashes: [before](web-before.json), [after](web-after.json). Its earlier-frontend run also checks the v13 fallback when v14 is unavailable. Frontend guard, recovery, timeline and offline voice-cache regressions passed; the shell cache is v106.

A silent Android 15 x86-64 emulator with ARM translation showed an incomplete-highlighting warning with the [baseline APK](../emulator-range-highlight/baseline/frame-10.png) and highlighted the complete `101–103` span with the [updated APK](../emulator-range-highlight/candidate/frame-18.png). Both crash buffers were empty. The normal ARM64 release build, no-default-feature check, APK assets and v2 signature passed. The updated APK SHA-256 is `a8b6c69329fe4c1c3fb484cb13f9e8069aefc702316ebc624525a39de99687cd`. The temporary baseline APK was removed after the comparison to save space.

These ranges use model-derived timings and have not been checked against independently annotated speech. The tests do not establish audible quality, smoothness, physical-device behavior or general support for all numeric expressions.

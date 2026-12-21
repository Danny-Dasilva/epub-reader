# Ordinal word highlighting

The Leokani eSpeak provenance scanner now accepts bounded, canonical English
ordinal forms such as `3rd`, `12th` and `21st` as a single displayed source
range. It still requires the entire isolated pronunciation to reconcile with
the sentence phonemes; malformed suffixes, mixed expressions and unsupported
contexts fail closed. This changes source mapping, not synthesis input.

In a seven-sentence current-source host comparison, six previously unmapped
examples gained complete word provenance with identical float PCM hashes.
“The 11th hour arrived” remained unmapped because its whole sentence did not
pass reconciliation. See [before](ordinal-before.json) and
[after](ordinal-after.json). Three separately tested real-model cases retained
identical PCM and valid, complete source ranges. The native speech suite
passed 114 tests with 48 ignored; the real-model ordinal test passed separately.

On a silent Android 15 x86-64 emulator with ARM translation, the previous APK
showed the incomplete-highlighting warning in [the baseline](../emulator-leokani-ordinals/baseline/frame-10.png).
The updated APK showed the [ordinal highlighted](../emulator-leokani-ordinals/candidate/frame-09.png)
in the same synthetic passage; both crash buffers were empty. The normal ARM64
build, no-default-feature check, packaged assets and v2 signature passed.
The updated APK SHA-256 is
`35111f84c4e2f6be4e62b2224c259f85df3441d9d079ba1bac6aa9a6258f389a`.

The web frontend uses the same conservative rule. Three real Chromium WASM
voice comparisons gained five mapped words each, up from three, with identical
before/after PCM hashes; see [before](web-before.json) and [after](web-after.json).
Frontend, timing, chunking, offline-shell, reader and v10 fallback checks
passed. The shell cache is v102. The rebuilt desktop suite passed 212 tests
with 12 ignored.

These tests establish mapping coverage and unchanged audio for the fixtures,
not independently measured word-boundary accuracy, naturalness, physical
touch, or device performance. The Moto was not connected. `raw.json` is an
exploratory 30-sentence run using an older probe executable and is not the
current-source before/after evidence.

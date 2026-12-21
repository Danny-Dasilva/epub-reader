# Contextual “to” and stress-only source mapping

The Leokani eSpeak fallback previously lost all word mappings for phrases
such as `We walk to 2.5 beaches.`: isolated `to` is `tu`, while the phrase
uses `tə`. It also rejected cases such as `went` and `go` when eSpeak changed
only a stress marker. The native and web mappers now recognize the observed
`tu` → `tə` and `tʊ` forms under their following-speech checks, and accept
stress-marker-only differences. Every other phoneme group must still match;
the source's original contextual phoneme stream is never changed.

The saved [frontend probe](final.jsonl) covers controls and mixed-number
sentences. Three host real-model comparisons changed mapped word counts from
none → 5, 2 → 7, and none → 4, respectively; their phoneme strings and WAV
SHA-256 values are identical before and after. See [before](speech-before.json)
and [after](speech-after.json). The ordinary speech suite passed 110 tests;
a separate [real-model test](real-model-test.log) passed for four sentences,
checking complete source ranges and sample-identical synthesis. The log also
contains ONNX schema-registration warnings from the host runtime.

In a silent Android 15 x86-64 emulator with ARM translation, the previous
APK `a7006600de2c94e2db9e8556d01aef263922acbaea48c871fc1dd830d92192b4`
showed the [incomplete-highlighting warning](../emulator-contextual-to/baseline/frame-20.png)
for the fixture. The updated APK `21644c85044a2d8fc7fde68037d688fcc12bad4dc5d45b33ecf280a8be50ab99`
showed separate marks on [to](../emulator-contextual-to/candidate/frame-10.png)
and [2.5](../emulator-contextual-to/candidate/frame-20.png); sampled crash
buffers were empty. The final APK passed staged-asset and v2 signature checks.

The web frontend uses version 6 and shell cache v92. Provenance, timing,
chunking and service-worker unit checks passed, as did a real-model Chromium
test with a fake output device, a simulated v6 failure falling back to the
prior v5 frontend, and an offline shell test. The earlier frontend retains its
previous mapping behavior until the new version is available. The staged v5
frontend hash was `4f81ba0d337161c3d4ccb48545c8a97231e577379cda333ed6755ed48b504997`;
v6 is `f3dc4edd782ebdaf8fb4f6e8d6b9cbf0afddd56d0bbf3fd8f2ce5e85ccaa13a3`.

These are structural mapping and sampled visual checks, not independently
annotated acoustic boundaries, a listening test, animation-smoothness proof,
or a physical-device result. Other mismatches still fall back conservatively;
the Moto was not connected. Reproduce the Android capture with
`NARRATOR_TO_VARIANT=baseline` or `candidate` using the APK paths in
`../emulator-contextual-to/run.py`. Web tests require staged local assets and
the Chromium path used by `apps/web/test-leokani-reader.mjs`.

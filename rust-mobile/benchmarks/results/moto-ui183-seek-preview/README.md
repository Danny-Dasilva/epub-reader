# Sentence-state timeline preview on Moto

On 2026-11-11, an instrumented Android build played a synthetic 122-sentence chapter on a Moto G 5G 2025. During a drag over the gray unprepared region, the preview read `Seek 58 of 122 · Waiting` ([screenshot](waiting-preview.png)). Releasing the drag sought to sentence 105. After returning to the beginning and allowing preparation, a drag over the green region read `Seek 15 of 122 · Word timed` ([screenshot](timed-preview.png)). The synthetic book was closed after testing.

The label is derived from the same prioritized, coalesced state runs used to paint the track. Four standalone tests cover exact sparse positions, state precedence, run coverage and label lookup. This is a single-device interaction check; it does not validate every state on the phone, screen size, accessibility service, live cache eviction, or acoustic alignment.

The normal APK (SHA-256 `2369f6e744f7d15e176aafbc34ef5d25d94245269f1db942129aefd1ac7836a9`) passed ZIP, signature and 16 KiB ELF alignment checks, was installed without clearing app data, and launched. The drag states were exercised on the instrumented build, not independently on this APK.

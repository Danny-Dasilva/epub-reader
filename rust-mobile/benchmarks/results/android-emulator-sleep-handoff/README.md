# Android emulator smoke checks

These are functional checks on an isolated Android 15 x86_64 emulator with KVM and ARM64 translation, with audio output disabled. They are not physical-device performance measurements or listening tests. The model result JSONs include emulator timing and graphics numbers that should not be used as device benchmarks.

## Interim build

APK SHA-256: `e89d3c919c8829cd987bff13814e818aacba26530a955c02a84d59492f289c2d`. This build predates a subsequent timer race and failure-handling fix.

- `interim-leokani.json` and `interim-phonon.json`: the benchmark harness completed one native synthesis run per model, with alignment output where applicable.
- With `timer-long.epub`, selecting the 15-minute timer and rapidly navigating next then back left playback active, a word highlighted, and the timer selected (`interim-long-rapid.png`). This does not prove the precise remaining time or cutoff.
- With `timer-fixture.epub`, selecting end-of-chapter while playing Alpha and tapping next twice selected Beta, stopped playback, and displayed `Sleep timer finished` (`interim-chapter-armed.png`, `interim-chapter-step2.png`).

## Final revision

APK SHA-256: `d6db80c15b872e4c511638aeb3bc0660eb38d6dd87b38303ead7edf500f0e7b5`.

Both native synthesis harness runs completed (`leokani-revision.json`, `phonon-revision.json`). After selecting the 15-minute timer and navigating next/back on the long fixture, playback was active and the timer remained selected (`final-timed.png`); this does not verify the exact remaining duration. On the short fixture, arming end-of-chapter and navigating from Alpha to Beta stopped playback, switched the timer off, and displayed `Sleep timer finished` (`final-chapter-armed.png`, `final-chapter-crossed.png`).

# Adaptive highlight polling at different speeds

The diagnostic-only adaptive watcher now converts the remaining frames to wall
time using the presented segment's sample rate and the reader's last accepted
playback speed. An unknown segment/rate or speed falls back to 33 ms. The
policy still samples the actual platform clock; it does not predict a displayed
word. The accepted setting can lag an in-flight speed change, and the Android
platform may not apply a requested speed at the exact instant reflected in UI.

The idealized simulation reuses the two eleven-word model-timing samples from
`android-highlight-poll-2026-11-09-84`, 33 initial phases, 15 ms assumed clock
lag and 3 ms constant polling overhead. At 2× it compares fixed 33 ms,
adaptive scheduling that incorrectly assumes 1×, and rate-aware adaptive
scheduling. Aggregate results across 363 modeled word occurrences:

| Fixture | Policy | Samples | Missed words | Mean / max edge delay |
| --- | --- | ---: | ---: | ---: |
| Leokani | Fixed | 1,688 | 31 | 32.2 / 50 ms |
| Leokani | Adaptive, 1× assumption | 1,842 | 0 | 26.5 / 34 ms |
| Leokani | Adaptive, rate-aware | 1,926 | 0 | 17.4 / 25 ms |
| Phonon | Fixed | 1,218 | 46 | 32.3 / 50 ms |
| Phonon | Adaptive, 1× assumption | 1,355 | 33 | 27.4 / 34 ms |
| Phonon | Adaptive, rate-aware | 1,468 | 0 | 18.5 / 25 ms |

The 1× run reproduced the earlier simulation's displayed values. Four host
policy tests passed, and offline Android ARM64 `cargo check` passed with the
adaptive diagnostic and experimental Sky features. No APK was built or
installed for this change; the production watcher remains fixed at 33 ms.
The simulation assumes a linear clock and instant UI updates. These are model
intervals, not independently labeled acoustic boundaries, and the results do
not measure Android scheduling, UI paint, power, thermal cost, audio routes or
physical-device performance. Runtime and acoustic evaluation are required
before considering any production change.

Reproduce with the recorded input and source hashes:

```sh
rustc --edition=2021 -O rust-mobile/benchmarks/highlight-poll-sim.rs -o /tmp/narrator-highlight-poll-sim
/tmp/narrator-highlight-poll-sim rust-mobile/benchmarks/results/android-highlight-poll-2026-11-09-84/phonon.txt 15 3 200
```

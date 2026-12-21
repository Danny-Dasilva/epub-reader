# Adaptive highlight-poll scheduling experiment

`benchmark-adaptive-highlight-poll` is an assertion-enabled Android diagnostic
feature. The normal build retains the existing 33 ms timer. After a successful
unpaused nonzero frame sample, the diagnostic schedules the next **real**
clock sample near the next known word start or end, clamped to 8–33 ms. It
does not extrapolate, advance, or otherwise change the playback clock, word
ranges, or highlight selection. Failed samples, pause, zero frame, and missing
future boundaries restore the 33 ms cadence. This may increase polling and
AudioTrack timestamp calls; its power, CPU and frame costs are unmeasured.

The [simulation](../../highlight-poll-sim.rs) compares schedules using the
11 model-estimated word intervals in each previously saved Leokani and Phonon
capture, at 24 kHz. It runs 33 integer-millisecond initial timer phases. The
simulated clock is linear with a fixed artificial lag, each poll has constant
overhead, and a sample updates the UI instantaneously. It counts the delay from
each estimated start/end edge to the first sample that sees it, and word
intervals that contain no sample. These are *not* audible word boundaries,
actual UI timings, or Android device measurements.

| Voice | Assumed clock lag / poll overhead | Fixed mean / max edge delay | Adaptive mean / max | Fixed / adaptive total samples | Fixed / adaptive missed word occurrences |
| --- | --- | ---: | ---: | ---: | ---: |
| Leokani | 0 / 0 ms | 16.0 / 32 ms | 0.2 / 7 ms | 3551 / 3848 | 8 / 0 |
| Leokani | 15 / 3 ms | 32.3 / 50 ms | 18.1 / 25 ms | 3269 / 3506 | 8 / 0 |
| Leokani | 40 / 12 ms | 62.4 / 84 ms | 51.1 / 59 ms | 2640 / 2835 | 8 / 0 |
| Phonon | 0 / 0 ms | 16.0 / 32 ms | 0.5 / 7 ms | 2521 / 2833 | 13 / 0 |
| Phonon | 15 / 3 ms | 32.8 / 50 ms | 19.3 / 25 ms | 2326 / 2639 | 16 / 0 |
| Phonon | 40 / 12 ms | 63.0 / 84 ms | 51.7 / 59 ms | 1881 / 2099 | 23 / 0 |

Each row aggregates 363 word occurrences (11 words × 33 phases). Samples include
100 ms of extra observation after the last interval. Model-derived timings are
not independently labeled and the two recordings are one short English passage;
the simulation cannot establish acoustic accuracy or actual smoothness. Fixed
lag and constant overhead omit scheduler jitter, JNI stalls, timestamp
quantization, AudioTrack underruns, UI rendering, display scanout, Bluetooth,
and dynamic timeline insertion. A smaller modeled edge delay may not survive
any of those effects. No recommendation to enable the diagnostic in production
follows from these numbers.

The policy's three pure tests passed, and offline Android ARM64 `cargo check`
passed for the opt-in benchmark profile and for the normal release profile.
Enabling the feature with the release profile correctly failed the existing
assertion-only benchmark guard. No Android runtime run was made. Selected
source and input hashes are in [source-hashes.sha256](source-hashes.sha256),
recorded after the run; they are not a hermetic build record. The [saved exact
audio and timing provenance](../word-reference-2026-11-09-68/README.md) also
describe the original captures. Each raw output is retained here.

Reproduce from the repository root with a working Rust toolchain:

```sh
rustc +1.97.1 --edition=2021 -O rust-mobile/benchmarks/highlight-poll-sim.rs -o /tmp/highlight-poll-sim
/tmp/highlight-poll-sim rust-mobile/benchmarks/results/android-highlight-poll-2026-11-09-84/leokani.txt 15 3
```

Before considering a production change, compare fixed and adaptive diagnostic
builds on representative phones with the same PCM, real AudioTrack samples,
frame timestamps, UI presentation traces, device temperature and power.
Independently label spoken word boundaries and test speaker and Bluetooth
routes, pause/resume, session replacement and failures. Report missing or
skipped words as well as sample rate and energy; do not infer them from this
simulation.

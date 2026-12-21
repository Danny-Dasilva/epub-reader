# Phonon first-write pipeline experiment

This opt-in candidate waits for the first PCM write to complete before
synthesizing sentence two. It then overlaps later synthesis with alignment as
in the previous experimental pipeline. The aim is to avoid competing with
first-sentence alignment at startup; this is not enabled in the normal app.

Four fresh-process trials used the same source snapshot, model files, and
five-segment fixture on Android 15 emulator-5580 with ARM translation and
audio disabled. Order was serial, gated pipeline, gated pipeline, serial.
Device caches were not cleared; host load and temperature were uncontrolled.

| Trial | Mode | Model-load start to first write | Pre-drain underruns | Later boundary snapshots with zero estimated headroom |
| ---: | --- | ---: | ---: | ---: |
| 1 | Serial | 10,418.9 ms | 4 | 4 / 4 |
| 2 | Gated pipeline | 10,177.5 ms | 3 | 3 / 4 |
| 3 | Gated pipeline | 10,149.6 ms | 3 | 3 / 4 |
| 4 | Serial | 9,926.4 ms | 4 | 4 / 4 |

Medians were 10,172.7 ms serial and 10,163.6 ms gated pipeline. These four
measurements are too few and uncontrolled to establish a startup or continuity
improvement. Snapshot counts do not measure audible gap duration, and JNI
sampling and logging perturb both modes. The experiment did not evaluate
speech quality, acoustic word-boundary accuracy, cancellation latency, power,
memory peaks, thermal behavior or physical devices.

Both APKs used the optimized assertion-enabled `benchmark` profile with
`benchmark-sentence-trace,benchmark-output-trace`; the candidate added
`benchmark-pipeline-first-write`. Its serial and gated APK SHA-256 values were
`c18552f20d893126e1116d757fdbcc0d80376ea31c7cc3280ff47690d143c8b2` and
`454151ef15d3ea665582433eebb580e2915150f191cc98d36385c8ab28e7aee2`.
The fixture SHA-256 was
`a66dce62a7445b084e1a7cf825e8f596b84a838addc2e80f0ace156179f6c6eb`.
The installed models were not rehashed for this trial. Selected source hashes
at build time are in [build-source-hashes.txt](build-source-hashes.txt); the
workspace was not independently frozen. The run IDs and event validation can
be reproduced with `python3 rust-mobile/benchmarks/results/android-firstwrite-pipeline-2026-11-08/summarize.py`.
It checks both mode flags, five matching segment/text sequences, completed
sentence traces, expected structural alignment flags, and live pre-drain
snapshots. Structural validity does not establish correct audible word timing.
The original APK was reinstalled, normal Gradle staging restored, and library
JSON retained its original SHA-256.

After these APKs were built and measured, the candidate gained a guard that
releases the first-write wait if its alignment worker exits unexpectedly.
**The guard's behavioral and performance effects are not measured by the four
trials above.** A later test also sends 20 seconds plus one frame through the
bounded PCM transport without word metadata. The candidate removes the older
pipeline's hard 20-second rejection, but an actual long Phonon request has not
been exercised end to end in this variant. The existing aligner still declines
long audio, so such audio has no word highlights. Two whole sentences can be
in memory concurrently; peak memory has not been measured. The gated candidate
must not be treated as production-ready.

Focused checks after the guard passed 26 host worker/queue tests and an Android
`cargo check` with all three experiment and trace features. The guard releases
the waiting producer on cancellation or worker exit; it does not claim to
recover the entire process from a panic in a scoped worker thread.

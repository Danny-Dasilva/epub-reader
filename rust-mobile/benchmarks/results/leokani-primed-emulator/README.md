# Benchmark-only Leokani grouping smoke

This is one **functional emulator** run, not an Android phone benchmark or a
listening/word-accuracy result. The debug-signed benchmark APK used the
`benchmark-leokani-primed` feature and SHA-256
`b11d4f7b9bee7138745ee119de3bfcd3fe94e3b16f5ed278bb8feeecc2fbea2f`.
The ARM64 library ran under translation on the isolated Android 15 x86-64
`reader-test` emulator, using the host renderer and no audio output.
`SHA256SUMS` records the fixture, source and lockfile snapshots. The temporary
APK itself is outside the repository at `/tmp/narrator-leokani-primed-benchmark.apk`.

The synthetic [EPUB fixture](../../fixtures/leokani-primed-android.epub)
contains four ordinary sentences inside the same paragraph. The first spoken
item was the independently synthesized heading `Chapter One`. The grouped
event then identifies chapter 0, sentence indices 2 and 3 and the exact model
input `The old lighthouse stood beside the sea. Every evening the keeper climbed the stairs.`
It reports a 129,000-sample waveform at 24 kHz with a model-derived transition
at sample 68,400. The screenshot captured after the run shows `Playback
finished.` The benchmark reports one AudioTrack underrun before final drain;
the translated emulator and disabled audio output make that unsuitable as a
phone-performance or audibility conclusion.

[`group-events.json`](group-events.json) contains the matched start and
success events with their run ID; [`run.json`](run.json) is the fail-closed
benchmark output. These logs establish that the **grouping branch ran**, but
they do not independently observe the displayed sentence index at the
transition, verify cancellation/seek behavior in the app, or establish acoustic
word boundaries. Host tests cover the group eligibility rules, initial/chapter
priming, deferred fallback, lossless PCM partition and local word offsets; the
separate real-model host test exercises a grouped Leokani inference. The
grouping remains an opt-in experiment; no listener has judged the result.

The earlier APK installed on this emulator was reinstalled and verified
byte-for-byte afterward (SHA-256 `2996c83600a3fec32371cef0aee42ab243dba4e04109525c5adaa1eaec00ac2c`).
The pre/post library tar streams compared equal and the benchmark's private
temporary EPUB was removed. The app process was force-stopped and replaced,
so its previous in-memory UI state was not preserved. The host's normal staged
native library and `app-debug.apk` were also restored.

The reproducible benchmark build uses the normal Android NDK environment and
`cargo +1.97.1 build --profile benchmark --target aarch64-linux-android --features benchmark-leokani-primed`,
followed by the debug Gradle packaging flow in the Android README. Install the
result only on an isolated test device, then run the fail-closed runner with
`--mode native --model leokani --fixture rust-mobile/benchmarks/fixtures/leokani-primed-android.epub --trials 1 --wait-for-underruns`.
The runner requires an explicit ADB serial and provisioned model assets; find
the `experimental_leokani_primed_*` events in logcat using the returned run ID.
The opt-in feature cannot be combined with `benchmark-sentence-trace`; its
existing trace assumes one synthesis request per sentence.

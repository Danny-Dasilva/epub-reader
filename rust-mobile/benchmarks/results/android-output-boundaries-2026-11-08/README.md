# Phonon output segment snapshots

An opt-in Android diagnostic sampled the playback head and cumulative
AudioTrack underruns as the consumer received each successive PCM segment,
after accepting the preceding segment and before writing the new segment. It
was run once on the existing Android 15 x86-64 emulator with ARM translation
and audio disabled. The three-chapter [fixture](../android-underrun-smoke-2026-11-08/fixture.epub)
has SHA-256 `03d42463f078892838381f1e64710cee7608fff31c52a56ba4554b4e80a2193f`.
The diagnostic APK SHA-256 was
`8d69008244ba1f5de6192935aa2496b9565e0fada836ea8f0a7e6db5f7672b8b`.
The APK was built while the EPUB parser was changing, so these results are not
an EPUB parsing performance comparison. Host load, cache state and emulator
scheduling were not controlled.

There were six segments. Before each of the five segments after the first, the
sampled head equaled the preceding segment's end frame, yielding zero estimated
unpresented frames. Cumulative underrun readings at those five snapshots were
1, 2, 3, 4 and 5; pre-drain baseline and final counts were 0 and 5. The final
snapshot had 571.875 ms estimated unpresented and reported a live session, no
output failure and no producer error. Snapshots are not atomic, JNI reads and
logging can perturb playback, and the pre-drain snapshot does not prove final
playback completed. Counts between snapshots do not pinpoint when starvation
occurred; they cannot measure its duration or prove an audible gap. They do
not establish phone performance or acoustic quality. The result supports
investigating generation and alignment throughput; it does not show that an
intervention sounds better.

[Raw events](trace.jsonl), [benchmark result](benchmark.json), and [analyzed
snapshots](summary.json) are retained. The benchmark used `--mode native
--model phonon --trials 1 --wait-for-underruns --timeout 180` and the fixture
above. The diagnostic build used the assertion-enabled `benchmark` Cargo
profile and `benchmark-output-trace,benchmark-sentence-trace` features; normal
builds do not include the output tracing. Re-analyze with:

```sh
python3 rust-mobile/benchmarks/analyze_output_trace.py \
  e83dd055-b76b-4ba0-8ae0-5065e7b7a313 \
  rust-mobile/benchmarks/results/android-output-boundaries-2026-11-08/trace.jsonl
```

The original app was reinstalled and its library JSON had identical SHA-256
before and after the test. Output tracing is capped at 64 segments. Missing
readings remain null, and head values past the boundary are flagged instead of
being converted to a zero buffer. Tests:
`cd rust-mobile/benchmarks && python3 -m unittest test_output_trace.py`.

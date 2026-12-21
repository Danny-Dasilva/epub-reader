# Sky tensor handoff: host A/B

Two isolated Rust executables used the same local Sky model, native ONNX
Runtime 1.23, two intra-op threads, fixed seed 0 and the same pre-phonemized
synthetic lighthouse sentence. The baseline reconstructed the former tensor
copies; the current variant passed the three validated outputs directly. Both
used the same Rust release settings. Distinct package names and different
binary hashes ensured that Cargo did not reuse the baseline executable.

Three alternating process pairs ran seven inferences each; the first inference
in each process was excluded from the warm timing summary. Across the 18 warm
samples per variant, median synthesis times were 746.25 ms baseline and
717.82 ms current. Per-process medians were 710.31, 768.92, 774.29 ms for
the baseline and 709.89, 696.97, 743.77 ms for current. Peak process RSS
ranged from 237,420–243,872 KiB baseline and 240,260–243,832 KiB current.
All 42 PCM hashes matched:
`755915f13e0286386cc79abf8374ca9f972fb6ee9cc0be71a185f7cec2dbb917`.
Raw measurements are in [results.json](results.json); source snapshots and
the harness are in `baseline/` and `current/`. The exact phonemes were:

```text
ðə lˈaɪthaʊs ʃˈaɪnz bɹˈaɪtli ˌoʊvɚ ðə sˈiː wˌaɪl ðə dʒˈɛntəl bɹˈiːz pˈæsᵻz ˌoʊvɚ ðə wˈɔːɾɚ.
```

This small, unpinned host experiment has substantial process-to-process
variation and overlapping RSS ranges. It does not establish a reliable speed
or memory improvement, Android performance, acoustic timing or playback
continuity. Each source snapshot requires the current `sky_math.rs`,
`sky_stream.rs` and `sky_frontend.rs` beside it to rebuild the harness.

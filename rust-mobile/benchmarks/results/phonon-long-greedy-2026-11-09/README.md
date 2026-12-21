# Long Phonon: greedy CTC transcript diagnostic

This is a host-only exploratory check, not an audio-quality or alignment-accuracy result. The same pinned Wav2Vec2 CTC network's output logits were greedily decoded without forcing a transcript, then compared with the normalized spoken-word sequence already supplied to forced alignment. The two paths share the same acoustic model and input, and the expected sequence comes from the TTS frontend, not a human listener. Neither output establishes what was spoken or where words begin and end. Spelling variants, number homophones, word merges and ASR recognition errors count as edits.

| Synthetic retained audio | Expected spoken words | Full CTC greedy word edits | Windowed CTC greedy word edits |
| --- | ---: | ---: | ---: |
| Numeric prose 0, 29.28 s | 89 | 24 | 15 |
| Numeric prose 1, 24.80 s | 70 | 21 | 18 |
| Repeated-number stress, 39.2 s | 156 | 149 | 116 |

The counts are Levenshtein word-edit distances between model-derived sequences, not word error rates against ground truth. The numeric-prose cases differ, for example, around decoded variants of “zero,” “two” and “four”; the stress output contains merged or altered number words. These observations do not establish that the voice mispronounced them: greedy CTC may be wrong. The result does show that automatic forced-alignment structural success alone does not confirm the assumed transcript, and the disagreement on these synthetic cases is another reason not to treat a greedy match or forced alignment as an acoustic guarantee. No gate, window geometry, audio PCM or Android playback behavior was changed.

One Linux x86-64 host run used the local ONNX Runtime and retained f32 PCM, with a 6 GiB virtual-address limit per process. Full and 10 s / 2 s context windowed logits were generated sequentially per case. The three inputs are intentionally numeric-heavy and include an extreme repetitive stress case; they are not representative books. There was no human listening, labeled reference, phone or latency measurement. Matching hashes from the earlier resource comparison verified the two prose PCM files, model, vocabulary and input result before this run; the repeated PCM matched its earlier recorded hash. The model, inputs, source and executable hashes in `hashes-before.txt` all still matched after the run. Prior aligner source and benchmark executable hashes differ because later cancellation/preprocessing changes were present; no claim is made that this reproduces earlier boundary outputs.

Raw synthetic data: `prose-0.json`, `prose-1.json`, `repeated.json`. Each contains decoded and expected words, so avoid using the tool on private text unless those outputs can be safely stored. Host unit tests cover CTC duplicate/blank collapse and insertion/deletion/substitution edit distance. The retained f32 input files are under `/tmp` and may disappear; regenerate them following the prior fixture reports before reproducing.

From `rust-mobile`, build with `cargo +1.97.1 build --locked --offline --release --manifest-path benchmarks/context-chunks/Cargo.toml --bin phonon-long-greedy`, set `ORT_DYLIB_PATH` to a compatible local ONNX Runtime, then run under `ulimit -v 6291456`:

```sh
benchmarks/context-chunks/target/release/phonon-long-greedy \
  models/wav2vec2-ctc/model_uint8.onnx models/wav2vec2-ctc/vocab.json \
  /tmp/narrator-long-prose23/case-0.f32le \
  benchmarks/results/phonon-long-numeric-prose-2026-11-09/result.json 0
```

Use case 1 and `case-1.f32le` for the second prose case. For the repeated case, use `/tmp/longalign13/case-0.f32le`, `benchmarks/results/phonon-alignable-long-2026-11-09/full-comparison.json`, and the last argument `repeated`. Record fresh input, binary, runtime and source hashes. Results can change with runtime or model versions.

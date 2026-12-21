# Contextual G2P holdout

This deterministic 60-phrase exploratory set covers ordinary narration, punctuation, numbers, money, titles, non-ASCII names, invented names, and heteronyms. Its original fixture is `benchmarks/fixtures/g2p-holdout.json` (SHA-256 `17afa32b9f8e852281f7442a0deec08b3ace87d0798e013784f410462e5df415`). It was chosen before running these comparisons, but after fixes informed by these examples it is no longer an independent final evaluation. It is not representative of all books.

The reference is the Python Leokani G2P repository revision `df8bc119c0b45bc8bf885b1f5f8a6c19f3dee82c`, `leokani_g2p.load(threads=1).phonemize(text)`. Native outputs use the staged pinned context model with host ONNX Runtime 1.31.1. JSON preserves source byte ranges and per-word phonemes for native successes; range slicing checks that boundaries are valid UTF-8. The comparison checks exact phoneme text, not actual rendered audio or acoustic word boundary accuracy.

| State | Exact upstream phonemes | Explicit fallback | Different phonemes or punctuation |
|---|---:|---:|---:|
| Before holdout-driven gates | 26 | 25 | 9 |
| After gates | 26 | 32 | 2 |

The two remaining differences are ASCII three dots versus the upstream ellipsis and the native pronunciation of the name Niamh. Gates now send decimal numbers, clock times, initialisms, Prof., and the unported context-sensitive words wound, bass and tear to the pre-existing eSpeak fallback. Fallback is counted as explicit unsupported contextual G2P, not as proof that eSpeak pronounces the phrase correctly or supplies accurate highlights. Cases like curly quotes, apostrophes, dashes, many numbers, titles and non-ASCII text remain unsupported in the contextual path. Other proper names and heteronyms may still silently diverge; this small set cannot establish their coverage.

To regenerate native output, set `ORT_DYLIB_PATH` to a compatible host ONNX Runtime shared library and run:

```sh
cargo +1.97.1 run --release --manifest-path rust-mobile/benchmarks/context-chunks/Cargo.toml --bin g2p-holdout -- \
  /absolute/path/to/models/leokani-tts-7m/g2p \
  rust-mobile/benchmarks/fixtures/g2p-holdout.json > native.json
```

For the upstream JSON, install dependencies for the pinned upstream revision, set `PYTHONPATH` to its `src`, and call `g = leokani_g2p.load(threads=1)` followed by `g.phonemize(text)` for each fixture pair. No audio was listened to or manually aligned in this test.

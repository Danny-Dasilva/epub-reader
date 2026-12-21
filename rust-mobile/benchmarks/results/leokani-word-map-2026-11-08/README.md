# Leokani word-map scan, 2026-11-08

`map_words_partial` previously rescanned every token for each source word. The
new implementation advances through validated, ordered token and word ranges.
It preserves the full-scan handling of boundary-crossing tokens, incomplete
pronunciations, and shared source ranges. No PCM, model duration, or word
boundary is deliberately changed.

One x86-64 shared-host release run synthesized the phrase embedded in the test
using the local instrumented Leokani 7M model and contextual G2P. Both mapping
implementations received the **same** in-memory PCM length, token durations,
phonemes, and source mappings from that single synthesis. Their outputs were
exactly equal: 164 tokens, 28 mapped words, zero omissions, 248,400 PCM samples.
After checking equality, the test called each mapping implementation 10,000
times in sequence, with inputs and outputs passed through `black_box`. The
observed averages were 2.005 microseconds for the old full scan and 0.522
microseconds for the cursor. This is a small isolated saving on a shared,
non-thermally-controlled host. It does not measure Android, model inference,
end-to-end latency, audio quality, or acoustic word-boundary correctness.
Output equality is not independent evidence that the boundaries are accurate.
A separate deterministic differential test covers omitted tokens, zero-length
token durations, and tokens crossing word boundaries.

The model SHA-256 was
`de0646aade03b80a60d0d78a8d948ba03f0d975b17e8fe73331a955fe3d9fdec`;
config `9457d15f82bb7f183b56ae96c62daa4635d03e7122a11d623f06a7681a387cff`;
G2P context model `b525b8e290004d33f5996c4954bcf289654806133b32289b7842c49da5ac1d20`;
`leokani.rs` `652195e9d01f6c4ea8abcbc28dc589f000b00a460ab282bcb7bf06a516c0e28a`.

To reproduce with staged models and a compatible ONNX Runtime shared library,
from the repository root:

```sh
ORT_DYLIB_PATH=/absolute/path/to/libonnxruntime.so \
READER_LEOKANI_DIR="$PWD/rust-mobile/assets/android/models/leokani-tts-7m" \
cargo +1.97.1 test --release --offline --manifest-path rust-mobile/Cargo.toml \
  -p reader-tts real_model_partial_mapping_matches_full_scan -- --ignored --nocapture
```

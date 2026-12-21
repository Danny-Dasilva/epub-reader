# Experimental Leokani long-phrase fallback

This experiment adds an opt-in `synthesize_phonemes_chunked` API. It is not
used by the Android reader. The unchanged normal API still rejects inputs over
400 model tokens. The candidate preserves all input bytes, selects whitespace
boundaries outside supplied word mappings, favors punctuation in the latter
half of each chunk, and offsets token times onto the concatenated PCM timeline.
It fails if no safe boundary exists. It does not infer missing timing data.
The experimental API accumulates the complete output PCM in memory, so very
long input can exhaust memory. Cuts protect supplied phoneme-word mappings,
but cannot protect a word missing from partial provenance. Source byte ranges
are validated by the later word mapper, not by this chunker. These limits
must be addressed before using it as a general mobile fallback.

## Experimental streaming alternative

`stream_phonemes_chunked` emits one chunk at a time through a callback, with
its original phoneme range and starting sample offset. It stops generating
further chunks if the consumer cancels. It does not itself retain the prior
chunks, although the callback could choose to retain them. Model-internal
allocations and input/chunk metadata are not bounded by this interface.

Before emitting any audio for an input requiring multiple chunks, it checks
ordered UTF-8 source/phoneme ranges and requires every grapheme other than a
conservative set of whitespace and punctuation to be covered by a supplied
word mapping. This checks structure, not whether mappings are linguistically
correct. Valid input with unusual unmapped punctuation or symbols can fail
closed. The original collecting API remains experimental and does not have
these safeguards. Android's normal build does not use either API; the
benchmark-only `benchmark-long-leokani` feature exercises the streaming API
when the exact vocabulary token count exceeds 400. It queues each chunk with
the original chapter/sentence and maps local token times to original source
word ranges. A chunk cannot split members of the same displayed source group.
Cancellation is checked before and between chunks; inference already in
progress cannot be preempted. Partial output can already have played if a
later chunk fails. No listener has evaluated the resulting seams.

The artificial `benchmarks/fixtures/leokani-long-phrase.epub` contains 99
space-separated `w` words (198 source characters); the standard parser keeps
it in one sentence and the host contextual frontend maps it to 990 model
tokens. Its SHA-256 is
`033d4ecd4ed80d8590d10feeea8fe676f7d248797e609525f1b1aaef20db5df0`.
An independent real-model test maps the first chunk and cancels without
generating the remainder. This contrived fixture exercises the limit; it is
not representative narration or evidence of natural sound.

The 495-token real-model case also passed the streaming path on Linux using
ONNX Runtime 1.31.1: the callback received both chunks in order with contiguous
sample offsets, and reconstructed local token offsets mapped all 84 words.
Deterministic tests cover partial provenance, invalid source
ranges, Unicode combining characters, ordered delivery, and cancellation.
`reader-tts` release tests passed 28 with two model-dependent tests ignored;
the long-model test was run separately. This establishes neither bounded peak
RSS nor sound quality, acoustically accurate word marks, or phone performance.
The streaming test used `leokani.rs` SHA-256
`196d4920040d128bb9bb89917b522313222e0a079a465aae1da04fd0f466ee5f`.
The repeated real-model reconstruction test used
`4764a7deb1abd27c53f87eea0022a799c6d3610438a8d315ac1c1d75c1ecdddd`;
the intervening changes were an API documentation comment and test code.

The real-model test on Linux x86-64 synthesized the same contextual G2P output
repeated three times: 495 model tokens, two chunks, 84 source words and 729,000
PCM samples. The returned timing mapper produced 84 mapped words with zero
omissions and non-overlapping ranges. This verifies structure and provenance,
not acoustic timing accuracy, prosody, or Android performance.

For a paired listening comparison, the same test synthesized two repetitions
of the same phrase (330 tokens) in a single model call and as two calls split
at the repetition boundary. Temporary files are at
`/tmp/leokani-long-chunk-eval/{continuous.wav,split.wav,source.txt,phonemes.txt}`.
Both files are mono 24 kHz 16-bit PCM. Continuous duration is 20.025 seconds;
split duration is 20.8 seconds. They have **not been listened to**. The forced
split is a controlled comparison, not necessarily the candidate's chosen cut.
Model context and prosody differ across the seam, so do not enable the fallback
in the reader based only on this test.

Hashes: continuous WAV `c38d64b2cd7418abdb9d5acb7ef06746a5ecfb1beac118731b13b2d72790731b`;
split WAV `f0fe5e3c7ebe9c2d7f52c8df0013c2903ade2de1c98a38408ce077238d167a5d`;
input phonemes `850e0b84349ef1c567a73819368c5d1d1867f2cc6355306a4d5ccf70b46895d4`;
input source `aa939c48e5ec91b5fe1a7868b9d1db22573c8673542b9524417290650b10ff9f`;
instrumented model `de0646aade03b80a60d0d78a8d948ba03f0d975b17e8fe73331a955fe3d9fdec`;
config `9457d15f82bb7f183b56ae96c62daa4635d03e7122a11d623f06a7681a387cff`;
`leokani.rs` `cc6ead0f2e3dc393975eb6972bc51a77211833af396d955f692d77a603aff909`.

With staged assets and a compatible host ONNX Runtime library, reproduce from
the repository root:

```sh
ORT_DYLIB_PATH=/absolute/path/to/libonnxruntime.so \
READER_LEOKANI_DIR="$PWD/rust-mobile/assets/android/models/leokani-tts-7m" \
LEOKANI_CHUNK_EVAL_DIR=/tmp/leokani-long-chunk-eval \
cargo +1.97.1 test --release --offline --manifest-path rust-mobile/Cargo.toml \
  -p reader-tts --lib real_model_long_chunks_preserve_mapped_words -- --ignored --nocapture
```

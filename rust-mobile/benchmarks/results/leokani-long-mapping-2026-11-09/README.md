# Leokani chunk mapping: long-sentence cost

The Android `leokani_chunk_mapping::map_chunk` path rescans the sentence's
source grapheme boundaries for every phoneme chunk. The ordinary EPUB parser
calls `split_long`, which targets at most 200 Unicode scalar values per
sentence and can exceed that soft limit for a single grapheme. Web-backup
imports preserve their original sentence lengths, so they do not inherit this
parser limit. Leokani's model chunks are limited to 400 recognized tokens.

A release host microbenchmark using the production `map_chunk` and existing
`reader-tts` release library constructed synthetic repeated `é ` words, seven
single-byte phoneme tokens per word, and 40 words per chunk (280 tokens).
It includes constructing synthetic timing/PCM vectors and processing every
chunk; it excludes phonemization, model inference, audio output, and UI.

| Synthetic source | Chunks | Repetitions | Mean per whole source |
| --- | ---: | ---: | ---: |
| 66 words, 132 Unicode scalar values | 2 | 10,000 | 9.566 µs |
| 1,000 words, 2,000 Unicode scalar values | 25 | 500 | 844.002 µs |
| 10,000 words, 20,000 Unicode scalar values | 250 | 5 | 81,782.202 µs |

The timing used `Instant` on the current host without controlled CPU state;
these synthetic values are not mobile benchmarks or end-to-end latency.
The 10,000-word unbroken legacy sentence is a stress case, not a representative
paragraph. The observed quadratic tendency may matter for extremely large
legacy imports, but the 132-scalar case gives no evidence of a consequential
cost for normally parsed EPUBs. No production code was changed based on this
host result. Accurate grapheme boundaries, including long combining sequences
and ZWJ clusters, must be preserved if this path is optimized later.

The [source](mapping-bench.rs) links an existing release `reader-tts` rlib
and imports the production Android mapping file. The measured rlib was newer
than `leokani.rs`. Rebuild the release library for the target machine and update
the path to its `libreader_tts-*.rlib` before running `rustc`; the linked
library hash for this run is recorded below.
77ad695871dcaa0d927917e414ddf4108371ab87f20f002283093f6c66a47106  rust-mobile/target/release/deps/libreader_tts-b6c5a2dda3c86c0f.rlib
6a29846daa0d489e909476b8674c1833095a23dbfa10182fd9bdaf1014ace029  rust-mobile/apps/android/src/leokani_chunk_mapping.rs

The host was x86-64, AMD Ryzen Threadripper 7970X. The source's absolute
`#[path]` must also be adjusted when checking out elsewhere. No device-specific
latency can be inferred from these measurements.

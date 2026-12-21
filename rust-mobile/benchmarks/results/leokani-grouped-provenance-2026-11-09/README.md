# Leokani grouped-number provenance

Canonical ASCII thousands groups such as `1,000`, `12,345,678` and
`2,000.50` are now candidates for one whole displayed source range. They are
accepted only when the existing exact mapper can reconcile every standalone
word's eSpeak phonemes with the complete contextual synthesis input in order.
Every spoken group for the number retains that same source range; the existing
Leokani token-timing mapper merges the groups into one displayed interval.
Malformed grouping, more than four groups, excessive fractional precision,
signs and currency prefixes remain unsupported. Context can still defeat
exact matching: pinned eSpeak coarticulates `There are 1,000`, so that sentence
remains incomplete rather than receiving guessed provenance. Mapping uses
English eSpeak's existing `en-us` voice and is not locale detection.

From `rust-mobile`, the following passed with Rust 1.97.1. The full library
suite had 57 passed and 29 ignored; the two separately selected ignored tests
passed against the pinned eSpeak bundle and aligned Leokani model:

```sh
CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 \
  cargo +1.97.1 test --locked --offline -p reader-tts --lib
export ESPEAK_TEST_LIBRARY=/path/to/pinned/libespeak-ng.so
export ESPEAK_TEST_DATA=/path/to/pinned/data-parent
export READER_LEOKANI_DIR=/path/to/leokani-tts-7m
export ORT_DYLIB_PATH=/path/to/libonnxruntime.so
CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 \
  cargo +1.97.1 test --locked --offline -p reader-tts --lib real_espeak_receives_grouped_numbers_in_context -- --ignored --test-threads=1
CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 \
  cargo +1.97.1 test --locked --offline -p reader-tts --lib real_leokani_synthesizes_grouped_number_fallback -- --ignored --test-threads=1
```

The pinned frontend test checks full contextual equality, complete source
ranges, Unicode grapheme boundaries and mixed punctuation; the real-model test
checks nonempty finite PCM and one bounded merged interval for each number.
The aligned model's duration output is an estimate, not an independently
labeled acoustic boundary. No Android APK, physical device, speed or listening
result was tested for this change.

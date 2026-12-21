# Leokani numeric-colon source provenance

Common bounded two-part ASCII forms such as `2:1` and `10:30` are now
candidates for a single displayed source span in the eSpeak fallback. Each side
must contain one or two ASCII digits; signs, currency, mixed alphanumeric
suffixes, decimals, three-part times, and longer forms remain unsupported.
This rule does not decide whether a form is a time or a ratio. eSpeak still
processes the original phrase; a complete mapping is returned only if each
standalone pronunciation exactly matches the full contextual phoneme sequence.
Repeated spoken groups map to the complete original number, and the existing
Leokani timing mapper merges them into one displayed interval. Where full
mapping fails, the existing exact independent-clause fallback can retain other
verified clauses; it does not invent a mapping for the failing clause.

With the pinned eSpeak library, `the ratio is 2:1` and `meet at 10:30 today`
matched full contextual output and yielded complete source ranges on grapheme
boundaries. `There are 2:1` and `I am at 10:30` did not match and remained
unmapped. In `At 2:1, there are 1,000.` the first independently verified
clause mapped while the second did not. A real aligned Leokani host model
produced finite PCM and exactly one bounded interval for each of the two
positive forms. Model durations are estimates, not independently labeled
acoustic boundaries; this does not establish what was heard or its timing.

From `rust-mobile/`, the following passed with local pinned assets:

```sh
CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 \
  cargo +1.97.1 test --locked --offline -p reader-tts --lib
ESPEAK_TEST_LIBRARY=/path/to/pinned/libespeak-ng.so \
ESPEAK_TEST_DATA=/path/to/pinned/data-parent \
READER_LEOKANI_DIR=/path/to/leokani-tts-7m \
ORT_DYLIB_PATH=/path/to/libonnxruntime.so \
CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 \
  cargo +1.97.1 test --locked --offline -p reader-tts --lib numeric_colon -- --include-ignored --test-threads=1
```

The full suite passed 57 tests with 30 ignored; the focused command passed four
tests, including the pinned eSpeak and real-model tests. APK, Android runtime,
physical devices, audio naturalness and word-boundary accuracy were not tested.
The locally tested eSpeak library SHA-256 was
`fbf2c8ceb0e954b3c55b5651d003069ee3d3dedae53fddb0bc4c4ac9ee6f6277`;
the aligned model SHA-256 was
`de0646aade03b80a60d0d78a8d948ba03f0d975b17e8fe73331a955fe3d9fdec`.

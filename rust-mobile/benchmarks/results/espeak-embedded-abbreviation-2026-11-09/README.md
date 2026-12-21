# eSpeak embedded example abbreviations

The pinned eSpeak frontend expands `e.g. apples` to phonemes for “for example
apples”. The Leokani eSpeak fallback previously split at both periods and sent
`e` and `g` separately, so that expansion was lost. A direct C API probe
compared the whole phrase with the two previous split calls; this establishes a
phoneme-input difference, not audible quality.

The fallback now keeps `e.g.` and `i.e.` in the eSpeak call only when bounded
by a recognized opening delimiter and followed by whitespace and a lowercase
ASCII word in the same clause. Uppercase-following, sentence-final, embedded
and unsupported spellings retain the previous handling. A terminal period on
the full sentence remains a model punctuation token. These rules are
conservative; they do not cover all abbreviation or sentence contexts.

The shared EPUB sentence splitter keeps `e.g. apples` and `i.e. oranges`
within their narration sentences, as a targeted sentence-range test confirms.
It also continues after these abbreviations when the next word is uppercase;
that context is ambiguous and can merge sentences if the abbreviation was
sentence-final. This frontend change does not resolve that ambiguity.

The pinned-library test compares fallback phonemes to independent direct C API
output, confirms uncertain abbreviation-clause mappings are withheld, checks
that later independently mappable clauses are not incorrectly attached to the
abbreviation, and exercises final punctuation. A real aligned Leokani model
also produced nonempty finite PCM for the candidate forms. These tests do not
verify human pronunciation, sentence-transition naturalness, acoustic timing,
or Android behavior. They do not establish word-level highlighting for the
abbreviation.

From the repository root with the separately provisioned pinned assets:

```sh
CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 \
  cargo +1.97.1 test --offline --manifest-path rust-mobile/Cargo.toml -p reader-tts --lib
cargo +1.97.1 test --offline --manifest-path rust-mobile/Cargo.toml -p reader-epub --lib \
  embedded_example_abbreviations_stay_in_narration_sentences
ESPEAK_TEST_LIBRARY=/tmp/narrator-espeak-bundle31/libespeak-ng.so \
ESPEAK_TEST_DATA=/tmp/narrator-espeak-bundle31 \
  cargo +1.97.1 test --offline --manifest-path rust-mobile/Cargo.toml -p reader-tts --lib \
  real_espeak_expands_embedded_example_abbreviations -- --ignored --test-threads=1
ESPEAK_TEST_LIBRARY=/tmp/narrator-espeak-bundle31/libespeak-ng.so \
ESPEAK_TEST_DATA=/tmp/narrator-espeak-bundle31 READER_LEOKANI_DIR=/path/to/leokani-tts-7m \
ORT_DYLIB_PATH=/path/to/libonnxruntime.so cargo +1.97.1 test --offline \
  --manifest-path rust-mobile/Cargo.toml -p reader-tts --lib \
  real_leokani_synthesizes_embedded_example_abbreviations -- --ignored --test-threads=1
```

The full suite passed 58 tests, with 32 ignored; both targeted ignored tests
passed separately. The source paths and local model/bundle dependencies may
not persist outside this workspace.

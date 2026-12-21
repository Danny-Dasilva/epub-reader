# eSpeak grouped-number fallback

The pinned eSpeak NG frontend processes `1,000` as a single grouped number;
its raw phonemes contain “one thousand”. The Leokani fallback previously
split every comma before invoking eSpeak, converting `1` and `000` separately.
The resulting model input therefore differed from the full numeric expression.
The same issue applies to grouped decimal and multi-group forms.

The fallback now keeps a comma in the eSpeak clause when it immediately follows
an ASCII digit and precedes exactly three ASCII digits (without a fourth digit).
For example, `1,000`, `12,345,678`, and `2,000.50` remain intact, while `1,2`,
`1,2345`, commas followed by whitespace, and prose punctuation keep the old
clause split. This is a syntactic interpretation; ambiguous comma usages and
non-ASCII grouping styles are not resolved. Mappings for grouped numeric
expressions still fail closed, so no guessed word-level timings are introduced.

On the Linux host the current reader-tts library suite passed 57 tests with
29 ignored. The separately invoked pinned eSpeak test compared the full
frontend output directly with the library's raw clause conversion for all
three grouped examples, checked that provenance is incomplete, and showed
that the old split grouped-number output differed. A separately invoked real aligned Leokani
model test generated nonempty finite PCM for the same three examples. This
establishes neither audible pronunciation/prosody nor phone performance or
word-boundary accuracy; it is not a listening test. Previously generated APKs do not include this source change; see the isolated build below.

```sh
# From rust-mobile/, with the separately provisioned pinned eSpeak and model:
CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 \
  cargo +1.97.1 test --offline -p reader-tts --lib
export ESPEAK_TEST_LIBRARY=/tmp/narrator-espeak-bundle31/libespeak-ng.so
export ESPEAK_TEST_DATA=/tmp/narrator-espeak-bundle31
export READER_LEOKANI_DIR=/home/danny/Documents/personal/epub-reader/rust-mobile/models/leokani-tts-7m
export ORT_DYLIB_PATH=/tmp/epub-onnx-venv/lib/python3.14/site-packages/onnxruntime/capi/libonnxruntime.so.1.31.1
CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 \
  cargo +1.97.1 test --offline -p reader-tts --lib real_espeak_receives_grouped_numbers_in_context -- --ignored --test-threads=1
CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 \
  cargo +1.97.1 test --offline -p reader-tts --lib real_leokani_synthesizes_grouped_number_fallback -- --ignored --test-threads=1
```

## Isolated current-source Android build

The normal-feature Rust release library built offline with Rust 1.97.1 and
Android NDK 27.1.12297006, and an isolated Gradle project packaged it in a
debug APK at `/tmp/narrator-comma44-build/gradle/app/build/outputs/apk/debug/app-debug.apk`.
The APK SHA-256 is `4737443ce980000f0365fe0c6d4d9725d7d4560b00a25d4e28c54ac8c49da7f7`;
the packaged narrator library matches the freshly built stripped file, SHA-256
`0557faabd392a815f677ad049791d8a075a79cc389e95d634c4cefe6d3d65210`.
The staged asset verifier passed. The 396 selected Rust, Cargo and Android
source-file hashes in [source-before.sha256](source-before.sha256) matched
after packaging; the isolated Android source tree matched the workspace other
than the intentionally replaced narrator library. This is not exhaustive
dependency provenance. The workspace staged APK and JNI library hashes stayed
unchanged. The APK has not been installed or run, and `/tmp` may not persist.

## Later grouped-number provenance

The incomplete-provenance statement above describes the earlier implementation
and tests. A subsequent change added conservative [grouped-number provenance](../leokani-grouped-provenance-2026-11-09/)
when contextual and standalone eSpeak phonemes match exactly. One later
[silent Android emulator sample](../android-grouped-number-highlight-2026-11-09/)
showed the full `1,000` range highlighted. These later checks do not establish
acoustic word-boundary accuracy or physical-device behavior.

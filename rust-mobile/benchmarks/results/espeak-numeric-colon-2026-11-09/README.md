# eSpeak numeric-colon fallback

The contextual frontend deliberately declines numeric-colon text such as
`the ratio is 2:1`, sending the whole phrase to the eSpeak fallback. The
fallback's clause splitter previously divided at every colon: it called eSpeak
separately for `the ratio is 2` and `1`, and inserted a punctuation colon into
the resulting model input. On the pinned eSpeak library and data, the direct
whole-phrase conversion contains phonemes for the spoken word “colon”; the
separate calls do not. For `meet at 10:30 today`, the pinned library's direct
and separately converted phoneme words matched, but the old fallback inserted
an additional punctuation boundary. This does not establish whether either
version sounds more natural, nor does it test a physical device.

The splitter now retains a colon only when both adjacent characters are ASCII
digits, leaving interpretation of that expression to eSpeak. Ordinary prose
colons, decimals, titles and other punctuation keep their existing split
rules. Numeric-colon source mapping remains unsupported and therefore does
not claim precise word highlighting for that expression. Other clauses may
retain independently verified mappings under the existing partial fallback.

From `rust-mobile/`, with the pinned shared library/data and model provisioned,
the following completed on a Linux host:

```sh
CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 \
  cargo +1.97.1 test --offline -p reader-tts --lib --quiet
ESPEAK_TEST_LIBRARY=/tmp/narrator-espeak-bundle31/libespeak-ng.so \
ESPEAK_TEST_DATA=/tmp/narrator-espeak-bundle31 \
CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 \
  cargo +1.97.1 test --offline -p reader-tts --lib real_espeak_receives_numeric_colons_in_context -- --ignored --test-threads=1
ESPEAK_TEST_LIBRARY=/tmp/narrator-espeak-bundle31/libespeak-ng.so \
ESPEAK_TEST_DATA=/tmp/narrator-espeak-bundle31 \
READER_LEOKANI_DIR=/path/to/leokani-tts-7m ORT_DYLIB_PATH=/path/to/libonnxruntime.so \
CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 \
  cargo +1.97.1 test --offline -p reader-tts --lib real_leokani_synthesizes_numeric_colon_fallback -- --ignored --test-threads=1
```

The full library suite passed 56 tests with 27 ignored. The two separately
invoked ignored tests passed: one compares pinned eSpeak output to an
independent direct C API call for a ratio and time, checks the ratio differs
from the former split, and verifies mapping stays incomplete; the other runs
both phrases through the real aligned Leokani model and checks nonempty finite
PCM. These are synthetic texts and structural checks. They do not measure
listening quality, pronunciation intelligibility, word boundaries, Android
performance, or physical audio output.

The pinned shared library SHA-256 was
`fbf2c8ceb0e954b3c55b5651d003069ee3d3dedae53fddb0bc4c4ac9ee6f6277`;
the model SHA-256 was
`de0646aade03b80a60d0d78a8d948ba03f0d975b17e8fe73331a955fe3d9fdec`.
The [direct ctypes probe](probe.py) is tied to the local pinned bundle path;
its ratio observations and other controls are reproducible when that bundle
is provisioned. Neither APK nor user data was modified.

## Isolated Android build

The normal-feature ARM64 Rust library was rebuilt from the current workspace
using Rust 1.97.1, NDK 27.1.12297006, `--locked --offline --release --target
aarch64-linux-android`, then stripped and packaged in a separate offline debug
Gradle project. The temporary APK is
`/tmp/narrator-colon43-build/gradle/app/build/outputs/apk/debug/app-debug.apk`
with SHA-256
`2776323af8a26592e63fd553b00974cce87216ef9d5577ebfd328aa154853e1d`.
The packaged narrator library hash
`dbb9e117c08e65f59f3d58ba13f037ebfe7203e60be0f1a6df3df9155f5941a9`
matched the freshly stripped build, and the asset verifier passed. The
[389 selected source hashes](source-before.sha256) matched after packaging;
the copied Java source tree matched the workspace. This is not an exhaustive
dependency provenance record. The workspace staged APK and JNI library remained
unchanged. This APK has not been installed or run, and its temporary path may
not persist. Build validation does not establish physical-device sound or
word-level timing accuracy.

## Later provenance update

At the time of this fallback-speech test, numeric-colon source provenance was
unsupported. A later conservative mapper accepts bounded two-part forms only
when contextual phonemes exactly reconcile; other cases still fail closed. See
[the later provenance report](../leokani-numeric-colon-provenance-2026-11-09/).

A later change added conservative provenance for some numeric-colon expressions
when the full contextual phonemes match independently verified pieces. See the
[numeric-colon provenance report](../leokani-numeric-colon-provenance-2026-11-09/)
and [Android visual smoke](../android-numeric-colon-highlight-2026-11-09/).
Contextual mismatches remain unmapped, and acoustic timing is unverified.

# EPUB percent-encoded colon filenames

A synthetic EPUB containing a chapter named `chapter:1.xhtml` and an image
named `images/red:1.png`, referenced as `chapter%3A1.xhtml` and
`images/red%3A1.png`, previously failed with `external or absolute EPUB
resource URL`. The resolver decoded the URI before checking for a colon. A
percent-encoded colon in a path component denotes filename data, so the
chapter and image were inaccessible.

The resolver now rejects literal colons before percent decoding. It still
rejects decoded leading slashes, backslashes, archive traversal, and decoded
scheme-plus-slash forms. All resolved paths are looked up inside the already
opened ZIP; this change adds no network or external-file access. A decoded
colon without a slash may be part of a ZIP filename, even if its text resembles
a scheme. The scheme-plus-slash check is deliberately conservative and can
reject a valid encoded-colon first directory such as `part%3A/chapter.xhtml`.
Query strings and fragments are still stripped before decoding.

The end-to-end regression verifies visible chapter text and exact image bytes.
The focused traversal test covers literal `https:` and `file:` schemes,
encoded absolute paths, backslashes, scheme-plus-slash and traversal, plus a
normal encoded slash and query/fragment. All 41 `reader-epub` library tests
passed locally:

```sh
cd rust-mobile
CARGO_TARGET_DIR=/tmp/narrator-desktop-30 CARGO_BUILD_JOBS=2 \
  CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 \
  cargo +1.97.1 test --offline -p reader-epub --lib
```

The test fixture is synthetic; no physical-device, performance, or full EPUB
conformance claim follows from it. The Android app and APK were not rebuilt or
run for this change.

## Isolated Android build

A subsequent normal-feature aarch64 release build was packaged as a debug APK
in a separate Gradle project under `/tmp/narrator-import38-apk/gradle`. It
includes this EPUB change and the then-current Phonon transcript safeguards.
The candidate APK SHA-256 is
`be5f5e6369ea0f762e3260d0df804884902007130cd39fa39e9d35f269734bea`.
The packaged narrator library SHA-256 is
`f4b5cbe5a756b1765e27c27ae10edd4e49200691d25a53cdd69acfd82d296542`
and matches the freshly built, NDK-stripped library. The APK asset verifier
passed. A manifest of 257 selected Rust/Cargo sources and ReaderPreferences.java
matched before and after compilation and packaging; this is not an exhaustive
dependency-provenance check. The workspace APK and staged JNI retained hashes
`5ce0da8b053faa816ff8d85a028609be56bf4976c91fd772fc03236a4d6b6f1d`
and `d5faf045a0b36832ccf945c2a1eae8cd37122d772fd970001f2a77b7f03a8afd`.

The candidate was not installed or run; `/tmp` artifacts may not persist.
The build used Rust 1.97.1, Android NDK 27.1.12297006 and the existing offline
Gradle cache. Its asset verification does not establish runtime behavior,
loading performance, playback, word accuracy or physical-device quality.

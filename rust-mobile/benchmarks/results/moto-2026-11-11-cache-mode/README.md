# Moto cache-mode host-style tests

On 2026-11-11, `sentence_cache.rs` and `cache_timings.rs` were independently
compiled as Rust test executables for `aarch64-linux-android` with Rust 1.97.1
and NDK 27.1's API 26 linker. The executables ran as the Android shell user on
the connected Moto while the phone was locked. All 11 sentence-cache tests and
all 3 timing-validation tests passed, including the aligned, unaligned and
unknown identity cases, and the rule that only an explicitly unaligned cache
entry may contain no word ranges. The temporary device directory and executable
files were removed afterward.

These are standalone unit tests. They did not launch the app, invoke JNI,
synthesize speech, use the actual Android preload worker or prove a cache hit,
exercise the UI or measure audible playback and word alignment.

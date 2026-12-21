# Experimental deferred Phonon aligner

`benchmark-lazy-align` is a default-off, debug-benchmark-only experiment. For
Phonon it postpones acquiring and initializing the acoustic aligner until a
sentence has a supported normalized transcript. It never invents word timing;
unsupported sentences receive no timing and display the existing per-sentence
highlight warning. The model may still be missing or corrupt: that condition is
not diagnosed until the first supported sentence. Until then benchmark events
report `alignment_deferred` and `deferred_unsupported_transcript`, with
`available=false`, rather than claiming an initialized model.

The experiment retains the playback-before-aligner lock order and checks
cancellation before and after acquiring the aligner lock and after model load.
An in-progress model load itself is not preemptible. A failed load is not
retried during the session; a subsequent session starts a new decision state.
Experimental cold-overlap and Phonon pipeline features are deliberately
incompatible with this experiment. Default Android builds retain eager loading.

Three host policy tests passed: unsupported-to-supported transition, failed
model, and canceled session. To reproduce:

```sh
printf '%s\n' '#[path = "/absolute/path/to/rust-mobile/apps/android/src/lazy_align.rs"]' 'mod lazy_align;' > /tmp/lazy-align-test.rs
rustc +1.97.1 --test /tmp/lazy-align-test.rs -o /tmp/lazy-align-test
/tmp/lazy-align-test
```

Android aarch64 checks passed offline for the normal feature set and for
`benchmark-lazy-align`, its combination with
`experimental-phonon-chapter-headings`, and its combination with
`benchmark-sentence-stage,benchmark-sentence-trace`, using Rust 1.97.1,
NDK 27.1.12297006, `--profile benchmark`, and an isolated `/tmp` target.
Explicit incompatible combinations with `benchmark-cold-align-overlap` and
`benchmark-phonon-pipeline` failed with the intended compile error.

These tests verify policy and compile paths, not real runtime behavior. No APK
was built, no session was played, and no first-audio speedup was measured. A
valid evaluation still requires instrumented unsupported-to-supported sequences,
missing and corrupt model behavior, cancellation/replacement during load,
heading rewriting, and paired latency comparisons with identical audio. Hardware
performance and human-labelled acoustic timing remain unverified. Keep the
experiment disabled by default until that evidence exists.

Further Android type-checks passed for `benchmark-lazy-align` combined with
`benchmark-short-stream` and separately with `benchmark-leokani-primed`.

A later emulator experiment built both variants and tested one unsupported then
one supported sentence, including missing and zero-byte aligner models. See the
[paired emulator report](../android-phonon-lazy-emulator-2026-11-09/README.md).
It found same-build PCM hash variability and did not establish a speedup,
acoustic accuracy, warning display, or cancellation/replacement correctness.

# Android paragraph formatting plan

The reader previously sorted formatting/word boundaries and rescanned every
formatting range for every resulting interval on each highlight paint. The
new `FormatPlan` sweeps the formatting endpoints once when a paragraph row is
prepared, preserving every formatting boundary. Word updates then overlay the
active and previous ranges on the precomputed spans. The active word retains
priority when ranges overlap; bold, italic and underline can overlap or nest.
Unknown formatting retains its split boundaries without adding style. No text,
UTF-8 byte offsets, timing, colors, motion policy or audio is changed.

Pure deterministic equivalence tests compare the previous interval logic with
the new plan over 3,000 generated cases, nested/overlapping/duplicate styles,
unknown styles and a mixed UTF-8 sentence. Run from the repository root:

```sh
rustc +1.97.1 --edition=2021 --test rust-mobile/apps/android/src/format_plan.rs -o /tmp/format-plan-tests
/tmp/format-plan-tests
```

One synthetic warm-loop measurement on this shared x86-64 host, with disjoint
format ranges and two word overlays, compared identical output and included
result allocation. The measured plan build happens once per paragraph; the
other values are per overlay. Times are illustrative and uncontrolled:

| Formatting ranges | Plan construction | Previous | New |
| ---: | ---: | ---: | ---: |
| 10 | 0.0058 ms | 0.00053 ms | 0.00020 ms |
| 100 | 0.0156 ms | 0.0180 ms | 0.00146 ms |
| 1,000 | 0.0924 ms | 1.05 ms | 0.00701 ms |
| 5,000 | 0.487 ms | 25.1 ms | 0.0374 ms |

The plan uses O(n) persistent memory. On this 64-bit host, each reserved span
slot is 24 bytes; this implementation requests 2n+2 slots: about 240 KiB
for 5,000 ranges, plus vector/allocator overhead. During construction
an O(n) endpoint vector of comparable slot size is also present. This does not
measure peak chapter memory or GPUI style allocation. Run the synthetic
benchmark with:

```sh
rustc +1.97.1 --edition=2021 -O rust-mobile/benchmarks/results/android-format-plan-2026-11-09/benchmark.rs -o /tmp/format-plan-benchmark
/tmp/format-plan-benchmark
```

This is not the actual GPUI paint path, an Android timing, frame-pacing, memory,
power or audible-quality measurement. No performance claim for a phone follows;
a typical paragraph can have far fewer runs than the stress cases. Device and
visual regression testing are still required.

The current Android workspace type-checked with Rust 1.97.1, NDK
27.1.12297006 and the aarch64 linker for both the default build and the
`benchmark-sentence-tap` feature. Both commands used `--locked --offline
--profile benchmark --target aarch64-linux-android`; the second added
`--features benchmark-sentence-tap`. This is compile evidence, not a painted
or installed app test. The separate cancellation diagnostic APK was built from
its own pre-change source overlay and cannot validate this formatting change.

## Isolated normal-feature build

The current normal-feature ARM64 library was built with Rust 1.97.1 and NDK
27.1.12297006 and packaged offline into a separate debug APK at
`/tmp/narrator-format42-apk/gradle/app/build/outputs/apk/debug/app-debug.apk`.
Its SHA-256 is `60929a43096b9f7deee1866a5a2ec15d921aadae1957414177b45064ce7472b7`;
the packaged narrator library SHA-256
`1cfccf19f5b889fdf51b952781e27d96169b7f558f98e3107beb3cfc856d8b68`
matched the freshly built stripped library. The staged-asset verifier passed.
The [332 selected Rust/Cargo files](source-before.sha256) and
[59 Android project source files](android-before.sha256) matched their hashes
before and after packaging; this is not exhaustive dependency provenance.
The original workspace APK remained SHA-256
`5ce0da8b053faa816ff8d85a028609be56bf4976c91fd772fc03236a4d6b6f1d`
and its staged narrator JNI remained
`d5faf045a0b36832ccf945c2a1eae8cd37122d772fd970001f2a77b7f03a8afd`.
The temporary APK path may not persist; the later emulator sample is described below.

## Disposable-emulator visual sample

A new, uniquely named API 35 x86-64 AVD with ARM64 translation, software host
graphics and disabled audio installed the exact isolated normal APK above. A
[synthetic EPUB](smoke/fixture.epub), SHA-256
`c012ab0a94c07c4e9fcecb98d2df33780f55c1119181ec0b6737455de6302fb2`,
was staged along with local Leokani assets. A host parser check over the exact
fixture reported bold source bytes 0..22 (`Amber lanterns sparkle`), nested
italic bytes 6..22 (`lanterns sparkle`), and underline bytes 29..45 (`gentle
raindrops`). The [loaded paragraph](smoke/before.png) displayed the synthetic
text and underline. During Leokani playback, a [sampled frame](smoke/highlight.png)
showed `raindrops` highlighted within the underlined phrase. This is one visual
sample, not an exhaustive formatting comparison, frame-rate measurement,
acoustic timing check or physical-device result. The APK, fixture and aligned
Leokani model were hash-verified; fixture and model hashes still matched after
playback. The model SHA-256 was
`de0646aade03b80a60d0d78a8d948ba03f0d975b17e8fe73331a955fe3d9fdec`.

The app was force-stopped; the disposable AVD and its Xvfb display were
stopped, and only `/tmp/narrator-format42-avd` was removed. Prior AVDs and
recovery backups were not used or touched. The app and voice seed in this
experiment were synthetic or separately staged. The saved screenshots contain
synthetic book text only.

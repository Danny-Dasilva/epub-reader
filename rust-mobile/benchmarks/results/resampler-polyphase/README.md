# CTC resampler microbenchmark

The aligner's centered 24 kHz to 16 kHz windowed-sinc filter has only two
fractional phases. The implementation now caches their 49-tap `f64`
coefficients instead of recomputing trigonometric functions for every sample.
It keeps the same filter, accumulation order and edge normalization. It does
not change the CTC model or its timing policy.

On the x86-64 Linux AMD Ryzen Threadripper 7970X host, Rust 1.94.1 release
build, five sequential 5-second synthetic PCM trials gave the following wall
times in milliseconds:

| Implementation | Individual runs (ms) |
| --- | --- |
| Direct windowed sinc | 170.29, 99.94, 70.26, 83.18, 82.49 |
| Cached polyphase | 5.46, 3.66, 2.95, 3.65, 3.64 |

These are **resampler-only** numbers on a shared, busy machine (load average
roughly 52–65 around the run), with fixed trial order. They do not measure
Android, ONNX inference, first audible audio, memory or word-boundary accuracy.
The included benchmark compares the resulting `f32` samples exactly for that
synthetic signal. The ordinary unit test also compares against an independent
direct filter for several short inputs, boundary cases and both phases. This is
not proof of bit-exact behavior on every compiler, CPU, or input waveform.

Reproduce from `rust-mobile/`:

```sh
cargo test --release --offline -p reader-align benchmark_resampling_against_direct_filter -- --ignored --nocapture
```

The separately supplied Kokoro reference PCM and signed host ONNX model passed
the existing `reference_audio` test after the change. That test uses
another-aligner proxy labels rather than hand-annotated acoustic ground truth;
it is not an Android, uint8-model, or end-to-end timing accuracy result. The
test's paths and command are documented in `crates/reader-align/README.md`.

Source SHA-256 at test time:
`ea2eb934309da9525cc8468b21ea9b5ec8927ff132701e2c68a83de3d222813d`
(`crates/reader-align/src/lib.rs`).

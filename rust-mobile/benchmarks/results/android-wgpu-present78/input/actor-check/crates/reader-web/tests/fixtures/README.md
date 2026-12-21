# CTC preprocessing references

These fixed reference outputs were generated on 2026-11-08 by compiling the
`downsample_24_to_16` function copied verbatim from
`reader-align/src/lib.rs`, then applying that file's f32 mean, variance and
normalization operations. The native reference source SHA-256 was
`f9c8a135c8e60310b931287628b4b29b6054135b7ed766475123799b40c0f8b7`.
The source copy was used only to create these reference files, not at runtime.

`native-preprocess.f32` contains concatenated little-endian outputs for
synthetic inputs of 600, 601 and 1,537 samples, where sample `i` is
`((i * 37 % 101) - 50) / 64`. Its SHA-256 is
`61a28afdfb0acdafb5715dfa628fe5cd6573fff8e9b40c9a5ebb788a90fb2c6a`.
`recorded-preprocess.f32.gz` is the native output for the 53,760-sample
Phonon-derived input at `benchmarks/results/align-thread-study/input.f32.gz`;
the decompressed input SHA-256 is
`58e03283eb75dcbac2105ad2d9d3186b0f685b4914e2392093dab5c1cfd2fd56`.
This reference is from 16-bit-quantized saved audio converted to f32, not the
original model's float PCM.

Host `reader-web` tests compare synthetic outputs within 2e-6. The browser
test `node rust-mobile/crates/reader-web/tests/browser-preprocess.mjs`, after
building `apps/web`, checks both synthetic and recorded inputs against these
references and checks error rejection. These tests establish preprocessing
parity for these inputs, not model-inference parity or acoustic word accuracy.
Native and web now call `reader-audio/src/ctc_preprocess.rs`; when changing
that shared filter or normalization, independently regenerate and review the
references and test both targets.

`phonon-24khz.f32` is that same 53,760-sample input, retained uncompressed for
the real-model browser pipeline test. `phonon-native-alignment.json` records
the native ONNX Runtime 1.23.2 CPU alignment of that exact input. The browser
comparison is a structural regression on one phrase, not an acoustic label.
`phonon-transcript-reference.json` records eight native Phonon normalizer and
source-mapping outputs, including an ambiguous-number failure and Unicode
text; `apps/web/test-transcript.mjs` checks the compiled browser mapping.

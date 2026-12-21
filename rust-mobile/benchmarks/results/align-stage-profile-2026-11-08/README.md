# Wav2Vec CTC stage profile: one fixed host waveform

This profiles the production resampler/normalization, ONNX inference, CTC
Viterbi alignment, and diagnostic probability calculation separately, using
one 2.24-second retained Phonon waveform and the phrase `The lighthouse
shines brightly.` The PCM and transcript are identical in all seven calls;
every run returned exactly the same token spans. The default two-thread
aligner, unsigned model, ONNX Runtime 1.31.1 and Rust release build were used.

On one shared, uncontrolled Linux x86-64 Threadripper 7970X host, preparation
was 1.06–1.23 ms, inference 93.38–132.67 ms, Viterbi 0.013–0.014 ms, and
probability calculation 0.004–0.005 ms. The first iteration is retained; the
fixture and session were already in memory. Full results are in `runs.txt`.
The measured stages omit session/model loading and various small checks and
allocations, and these host timings do not establish Android or audible
performance. They do not verify that the model's word timing is accurate.

In this specific host run, confidence and Viterbi together account for only
a small part of alignment time; optimizing them would not materially change
the observed host total. This does **not** establish which stage dominates
the Android emulator's multi-second delay or rule out different device-specific
bottlenecks. ONNX Runtime already enables graph optimizations by default;
different execution providers or changing the model require Android tests,
output equivalence checks, memory measurements, and acoustic validation.
No production inference setting was changed based on this profile.

Artifacts and hashes:

- Existing compressed fixed PCM: `../align-thread-study/input.f32.gz`,
  SHA-256 `19bd5d92a1555ff6a795d991451015021831eec0df076038a7492f99509da6a2`.
- Uncompressed mono 24 kHz f32 little-endian PCM SHA-256
  `58e03283eb75dcbac2105ad2d9d3186b0f685b4914e2392093dab5c1cfd2fd56`.
- Unsigned model SHA-256 `cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3`;
  vocabulary `4178db26b3c7570f6a47f14ac6a1c7b32950b8c2800fb097287e53776934f1c5`.
- Reader-align source `f9c8a135c8e60310b931287628b4b29b6054135b7ed766475123799b40c0f8b7`;
  ONNX Runtime shared library `fc44112fbe06d7d689c57e11d3862031f64711007e4ee020f8eed5185fd2c1d3`.

Reproduce from the repository root, with staged model files and a compatible
ONNX Runtime shared library:

```sh
gzip -dc rust-mobile/benchmarks/results/align-thread-study/input.f32.gz > /tmp/narrator-align-profile.f32
ORT_DYLIB_PATH=/absolute/path/to/libonnxruntime.so \
ALIGN_PROFILE_MODEL="$PWD/rust-mobile/models/wav2vec2-ctc/model_uint8.onnx" \
ALIGN_PROFILE_VOCAB="$PWD/rust-mobile/models/wav2vec2-ctc/vocab.json" \
ALIGN_PROFILE_PCM=/tmp/narrator-align-profile.f32 \
cargo +1.97.1 test --release --offline --manifest-path rust-mobile/Cargo.toml \
  -p reader-align --lib profile_alignment_stages_on_fixed_audio -- --ignored --nocapture
```

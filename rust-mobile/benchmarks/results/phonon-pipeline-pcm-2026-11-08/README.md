# Overlapping complete-sentence synthesis and alignment

This isolated prototype retains the existing whole-sentence synthesis and CTC
alignment: a producer generates the next sentence while the consumer aligns
the previous one. It returns each unchanged PCM buffer with its own metadata,
in order. It does not play audio and is not integrated in the Android reader.
It does not improve the first sentence's dependency on full CTC. The first
generated PCM and first audible sound are not measured here.

On 2026-11-08, six independent release processes ran on a shared, uncontrolled
Linux x86-64 AMD Threadripper 7970X host using ONNX Runtime 1.31.1. Both
models loaded and performed one warm-up sentence before the timed interval;
OS caches and thermal state were not controlled. Run order was serial-1,
overlap-1, overlap-2, serial-2, serial-3, overlap-3. Four identical source
sentences were submitted per run. The listed times end when the complete CTC
result and PCM for the indicated sentence have reached the consumer; they are
not AudioTrack timing or a measure of acoustic word accuracy.

| Mode | All four ready, ms | First ready, ms | Process max RSS, KiB |
| --- | --- | --- | --- |
| Serial | 2884, 2934, 3509 | 637, 629, 737 | 548376, 579052, 537356 |
| Overlap | 2430, 2464, 3218 | 625, 636, 793 | 569936, 588020, 556720 |

The median all-four time decreased from 2934 to 2464 ms in these three
samples; first-sentence medians were 637 and 636 ms. This is exploratory,
not a phone speedup or an accuracy result. Per-process user CPU time was
82.9–85.1 seconds with elapsed times of 4.19–5.78 seconds, indicating heavy
parallel CPU use on this 64-logical-CPU host. Time/RSS figures include loading
and warm-up and are recorded independently in the `.time` files; `total_ms`
in the JSON excludes them. Android CPU, contention, memory, thermal/battery
behavior, playback underruns, and inter-sentence audio must be measured before
considering integration.

Each of the six runs produced frame counts 53760, 76800, 59520 and 57600,
and 4, 8, 9 and 6 structurally valid word ranges in order. The recorded ranges
matched across these runs. The PCM bytes were not retained or hashed, so equal
ranges and lengths do not prove the waveforms were identical. The code passes
the actual PCM vector through unchanged. The instrumented output consumer drops
it immediately; memory use with real AudioTrack buffering can be higher.

The channel has capacity one. At most one sentence is being aligned, one is
queued, and one is being generated; each individual PCM vector is limited to
480,000 frames (20 seconds). This bound excludes allocation capacity, model
internals, ONNX tensors, and any future playback buffer. Cooperative cancel is
checked between model chunks; an in-progress model or CTC operation is not
preempted. Unit tests use deterministic fake producers and consumers for
ordering, cancellation, producer errors and alignment errors; they do not test
Android service lifecycle or output devices.

The prior `../phonon-pipeline-2026-11-08/` trial had the same computation but
did not carry the PCM through the output handoff. Its results are retained as
earlier exploratory evidence and should not be combined with this set.

Binary SHA-256 `b8adf56266ff08e617e0a26e8efb5f14ce0dee704bb490df8718f0a73415e07d`;
source `lib.rs` `044c0e8b2ffece3cb31a13d98f184424fbded2fd04427604488a08d173e8ed4a`,
`main.rs` `567272dc199381d2de2348511509025a5811e23d6e96944f1197ebab24a1fa23`;
fixture `f2ac48ef3b1232f545ca8c49d7fb8dcd10f2b6fe502475597b06ae992bfcd160`;
Phonon Q8 weights `a7d9aad2cd6dc66473f24a08bc6d2939030ef4d751ef82349361fbef3272dbae`;
CTC model `cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3`;
vocabulary `4178db26b3c7570f6a47f14ac6a1c7b32950b8c2800fb097287e53776934f1c5`.

Reproduce from the repository root, using a compatible host ONNX Runtime:

```sh
export CARGO_TARGET_DIR="$PWD/rust-mobile/benchmarks/context-chunks/target"
cargo +1.97.1 test --offline --release --manifest-path rust-mobile/benchmarks/phonon-pipeline/Cargo.toml
cargo +1.97.1 build --offline --release --manifest-path rust-mobile/benchmarks/phonon-pipeline/Cargo.toml
export ORT_DYLIB_PATH=/absolute/path/to/libonnxruntime.so
/usr/bin/time -v "$CARGO_TARGET_DIR/release/phonon-pipeline-study" overlap \
  rust-mobile/assets/android/models/phonon-31m-en \
  rust-mobile/models/wav2vec2-ctc/model_uint8.onnx \
  rust-mobile/models/wav2vec2-ctc/vocab.json \
  rust-mobile/benchmarks/phonon-pipeline/sentences.txt
```

Run `serial` with the same inputs, repeat in rotating order, and retain the
model/voice/configuration hashes and actual raw results for any comparison.

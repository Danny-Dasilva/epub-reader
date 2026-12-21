# Fixed-audio CTC model comparison on a desktop host

This exploratory comparison used the same 53,760-frame 24 kHz PCM and text
`The lighthouse shines brightly.` with the existing `align-threads` program.
Two fresh processes ran in order: the Android-staged `model_int8.onnx` first,
then `model_uint8.onnx`. Each loaded four model sessions with 1–4 intra-op
threads and executed four rotating rounds. The two JSON files retain all runs,
including the first. ONNX Runtime was 1.31.1 on an x86-64 Threadripper 7970X
host; this is **not an Android test**. The host was shared with emulator work;
CPU load, scheduling, temperature, and filesystem/model caches were not
controlled. The order was not counterbalanced and there is one process per
model. The values are only a reason to test on target hardware.

| Intra-op threads | int8 range, ms | uint8 range, ms |
| --- | ---: | ---: |
| 1 | 332.0–343.3 | 170.9–181.7 |
| 2 | 183.9–211.2 | 93.9–124.0 |
| 3 | 129.2–153.8 | 68.6–75.8 |
| 4 | 97.7–133.0 | 88.5–103.0 |

Each model returned internally consistent ranges across all 16 calls, but the
two models returned different boundaries for the same PCM. At 24 kHz, int8
returned `[4320,5760]` for the first word and `[26880,36480]` for the last;
uint8 returned `[3840,6240]` and `[26880,36000]` respectively. Three endpoints
therefore differ by 480 samples, or 20 ms. This is not an acoustic truth
comparison and does not establish which model is more accurate. Raw logits,
memory, thermal use, energy, first output and sound were not measured. Model
bytes and execution providers may behave differently on ARM devices; do not
switch production models or claim a mobile speedup on this evidence.

Artifacts (SHA-256; hashes captured after the run):

- Int8 model, also identical to the staged Android file:
  `a4249bb7b7bcbe391be19980922b0523c0907e976a9e5d5aabfadb40fcea5058`.
- Uint8 model: `cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3`.
- Vocabulary: `4178db26b3c7570f6a47f14ac6a1c7b32950b8c2800fb097287e53776934f1c5`.
- Uncompressed f32 PCM: `58e03283eb75dcbac2105ad2d9d3186b0f685b4914e2392093dab5c1cfd2fd56`.
- Host ONNX Runtime shared library: `fc44112fbe06d7d689c57e11d3862031f64711007e4ee020f8eed5185fd2c1d3`.
- Benchmark binary: `9f297de29d3b134b6378b111f3f69b92e995290fe91fe5425fea68cf56bba5ea`;
  source: `b1824e74a6a138cd0aee13eabda39b51d0ac066c9beb9a3dbbcc9f74b0fb3ea7`.

Reproduce from the repository root with a compatible ONNX Runtime library:

```sh
gzip -dc rust-mobile/benchmarks/results/align-thread-study/input.f32.gz > /tmp/align-model-format.f32
export ORT_DYLIB_PATH=/absolute/path/to/libonnxruntime.so
for model in model_int8.onnx model_uint8.onnx; do
  rust-mobile/benchmarks/context-chunks/target/release/align-threads \
    "rust-mobile/models/wav2vec2-ctc/$model" \
    rust-mobile/models/wav2vec2-ctc/vocab.json /tmp/align-model-format.f32 \
    'The lighthouse shines brightly.'
done
```

For a meaningful mobile comparison, retain exact PCM and logits and compare
word boundaries against independent human annotation across a diverse corpus;
record target-device first audible output, concurrent TTS/CTC, power, thermal
state and memory, and counterbalance fresh-process order. No app code changed.

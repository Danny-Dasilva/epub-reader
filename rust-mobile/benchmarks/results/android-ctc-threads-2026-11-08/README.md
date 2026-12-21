# CTC CPU thread study on Android emulator

On 2026-11-08, six fresh ARM64 processes aligned the same fixed Phonon PCM and
transcript using the Android ONNX Runtime CPU library, with one, two, or four
intra-op threads. This is an Android 15 x86-64 emulator running ARM64 native
translation, **not a physical phone**. The existing app's default remains two
threads. The process order was 1-a, 2-a, 4-a, 4-b, 2-b, 1-b. Each process
created a fresh session and performed three alignments; its first is included.
The sample was 53,760 float32 frames at 24 kHz (2.24 seconds), and the supplied
spoken text was `The lighthouse shines brightly.`

| Threads | Session load A/B (ms) | Three alignments A (ms) | Three alignments B (ms) |
| --- | --- | --- | --- |
| 1 | 630 / 616 | 6744, 6771, 6747 | 6746, 6726, 6797 |
| 2 | 605 / 630 | 3686, 3651, 3572 | 3687, 3617, 3602 |
| 4 | 612 / 634 | 5725, 5696, 5639 | 2167, 2118, 2115 |

All 18 runs returned identical source and decoded sample ranges, included in
the six raw JSON files. This does **not** show raw logits are identical or
validate acoustic word boundaries. Four-thread runs varied substantially across
processes; host load, CPU scheduling, frequency, OS page cache, and thermal
state were uncontrolled. Only one fixed input was tested. The standalone test
has no concurrent TTS or AudioTrack playback and does not measure end-to-end
latency, speaker output, energy, memory, or sentence continuity. No phone thread
setting or production speedup can be selected from these numbers.

Stderr for each run contains an ONNX Runtime unknown-CPU-vendor warning on
this emulator. Emulator fingerprint was
`google/sdk_gphone64_x86_64/emu64xa:15/AE3A.240806.043/12960925:userdebug/dev-keys`.
The following hashes were recorded on the emulator after the runs and matched
the host inputs; they do not establish the files remained unchanged during them.

```text
bd42dc24e4ce02e5b789ded7fb81298c1849d38d422625fc83a679f3135cb502  ARM64 benchmark executable
58e03283eb75dcbac2105ad2d9d3186b0f685b4914e2392093dab5c1cfd2fd56  input.f32
cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3  model_uint8.onnx
4178db26b3c7570f6a47f14ac6a1c7b32950b8c2800fb097287e53776934f1c5  vocab.json
e40f09d07dc53726b8bfbf48a7907673b8f86718a057655a62790a39874a7302  Android libonnxruntime.so
```

The executable is built from `../../android-ctc-threads/` using the Android NDK
linker and `cargo +1.97.1 build --offline --release --target
aarch64-linux-android`. For replay, decompress `../align-thread-study/input.f32.gz`,
stage the executable and the four inputs in a fresh private test directory, and
run the executable in a fresh process for each trial with arguments `MODEL
VOCAB PCM_F32_LE THREADS`. Set `ORT_DYLIB_PATH` to the staged Android runtime.
Record raw JSON, device/build, model/runtime/input hashes, run order, and
conditions. Before changing the default, compare a representative corpus and
exact generated audio, independent timing labels, sustained playback, power,
thermal behavior and inference contention on physical phones.

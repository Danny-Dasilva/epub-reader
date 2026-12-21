# Phonon thread width and CTC overlap: exploratory host study

On 2026-11-08, eight fresh processes ran the existing four-sentence host
pipeline on an AMD Ryzen Threadripper 7970X (32 cores, 64 logical CPUs), Linux
x86-64, using Phonon Q8 and unsigned-int8 CTC via ONNX Runtime 1.31.1. This is
**not an Android measurement**. Run order was serial-default-a,
overlap-default-a, serial-8-a, overlap-8-a, overlap-8-b, serial-8-b,
overlap-default-b, serial-default-b. Each process loaded both models and
warmed up on the same sentence before measuring four sentences. `default`
means `RAYON_NUM_THREADS` was unset; `8` sets it before process startup.

| Mode | All four aligned PCM buffers ready, A/B (ms) | First ready, A/B (ms) | Process user CPU, A/B (s) | Peak RSS A/B (MiB) |
| --- | --- | --- | --- | --- |
| Serial, default | 2605 / 2674 | 580 / 620 | 86.47 / 86.02 | 539 / 563 |
| Overlap, default | 2235 / 2217 | 634 / 631 | 85.90 / 85.63 | 561 / 565 |
| Serial, 8 | 1345 / 1453 | 311 / 317 | 10.39 / 10.58 | 682 / 681 |
| Overlap, 8 | 1029 / 1040 | 343 / 314 | 10.81 / 10.81 | 705 / 700 |

Total and first-ready times exclude model loading and warm-up. Process CPU
and maximum RSS include them; `time` reports KiB converted above to MiB.
The host was shared with an active Android emulator and concurrent build
activity. CPU load, clocks, thermal state and OS/model page caches were not
controlled. Only two runs per condition and four short sentences were used.
The additional observed peak RSS at eight threads needs investigation; it is
not proof of a causal increase. No speaker output, underrun, battery use or
phone result was measured. Unsigned CTC differs from Android's staged model.

All runs reported 53,760, 76,800, 59,520 and 57,600 frames respectively.
Within this sample, CTC source/sample ranges matched between serial and
overlap at the same width. Between default and eight threads, four word-boundary
endpoints on the second sentence moved by 480 samples (20 ms at 24 kHz).
PCM bytes were not retained or hashed, and matching frame counts do not imply
identical sound. These ranges are not independent acoustic labels. Align the
exact generated PCM and perform listening and ground-truth timing checks on
phones before adopting any width or overlap policy. No production configuration
was changed.

Raw JSON, process timing and stderr are retained alongside this report.
To reproduce, build the benchmark described in
`../phonon-pipeline-pcm-2026-11-08/README.md`, then run fresh processes in a
counterbalanced order with `RAYON_NUM_THREADS` unset or set to 8:

```sh
env RAYON_NUM_THREADS=8 ORT_DYLIB_PATH=/absolute/path/to/libonnxruntime.so \
  /usr/bin/time -f '%e %U %S %M' \
  rust-mobile/benchmarks/context-chunks/target/release/phonon-pipeline-study \
  overlap rust-mobile/assets/android/models/phonon-31m-en \
  rust-mobile/models/wav2vec2-ctc/model_uint8.onnx \
  rust-mobile/models/wav2vec2-ctc/vocab.json \
  rust-mobile/benchmarks/phonon-pipeline/sentences.txt
```

Use `serial` for the comparison and `env -u RAYON_NUM_THREADS` for default.
Post-run SHA-256 identifiers: benchmark binary
`b8adf56266ff08e617e0a26e8efb5f14ce0dee704bb490df8718f0a73415e07d`,
Phonon Q8 weights
`a7d9aad2cd6dc66473f24a08bc6d2939030ef4d751ef82349361fbef3272dbae`,
CTC ONNX `cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3`,
vocabulary `4178db26b3c7570f6a47f14ac6a1c7b32950b8c2800fb097287e53776934f1c5`,
fixture `f2ac48ef3b1232f545ca8c49d7fb8dcd10f2b6fe502475597b06ae992bfcd160`,
and host ORT library
`fc44112fbe06d7d689c57e11d3862031f64711007e4ee020f8eed5185fd2c1d3`.
These were checked after the runs, not verified immutable throughout them.

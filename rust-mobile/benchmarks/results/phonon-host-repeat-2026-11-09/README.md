# Repeated Phonon float output on one host

Four separate processes on one Linux x86-64 host loaded the same Phonon q8
checkpoint through the current `reader_tts::Phonon` wrapper. Each process
synthesized `Chapter 1.` then `The bright lighthouse shines.` and wrote raw
little-endian f32 PCM before any WAV quantization. All samples were finite.
The first sentence had 38,400 samples in every run; the second had 51,840.

The first sentence produced two distinct SHA-256 hashes and the second four.
Across all six pairwise comparisons per sentence, the maximum absolute sample
difference was 1.25e-8 for the first and 7.46e-8 for the second; the largest
pairwise RMS difference was 4.20e-10 and 2.33e-9 respectively. Exact sample
counts, hashes, differences and pairwise RMS values are in [results.json](results.json).
This establishes that exact f32 hashes can differ between runs of this same
host executable without changing frame counts. It does not establish the cause,
perceptual equivalence, timing accuracy, or the magnitude or cause of observed
Android emulator differences. OS caches, CPU scheduling, thread counts and
other host conditions were not controlled. This is not a speed benchmark.

The app uses `ptts` 0.6.0 without changing the builder's default seed. In the
locally installed source the default is `4242424242424242`, and each stream
constructs a seeded RNG using its resolved settings. Thus per-stream random
seed selection is not evidenced as the explanation; no cause was verified.

The capture executable used Rust 1.97.1, the dev profile, and the included
[capture source](capture.rs) and [Cargo.lock](Cargo.lock). Its SHA-256 was
`27ebdfc1cd7f3aa4800de1564ef9bb6f6fd3d3db96cd81a9f3001e16cbeabd28`.
The checkpoint `model.q8.gguf` SHA-256 was
`a7d9aad2cd6dc66473f24a08bc6d2939030ef4d751ef82349361fbef3272dbae`;
`config.json`, `default-voice.safetensors` and `tokenizer.json` were
`7062ea376e6b158543c8abec8e5af67df171c49ad70eb7e2a0fb25c16f265e06`,
`f739e8c4c76ee7f92e7c94a82002748c8cd22e99582ac49f7b9b94cd63786e18`, and
`691a00068fa7b989f2f3e5ae5daa2d1a5bb319f2d5360deafcfb19a8bb6e7936`.
The environment set `ORT_DYLIB_PATH` to a local ONNX Runtime library whose
SHA-256 was `fc44112fbe06d7d689c57e11d3862031f64711007e4ee020f8eed5185fd2c1d3`.

To reproduce with the same model and a provisioned ORT library, create a
scratch Cargo project that depends on `reader-tts` by local path, use the
included capture source and lockfile, and run the following for four separate
processes (replace paths as appropriate):

```sh
for run in 1 2 3 4; do
  ORT_DYLIB_PATH=/path/to/libonnxruntime.so /path/to/capture \
    /path/to/phonon-model "/tmp/phonon-repeat/run${run}"
done
python3 rust-mobile/benchmarks/results/phonon-host-repeat-2026-11-09/compare.py /tmp/phonon-repeat
```

The input is synthetic public text. Raw PCM files are retained only in
`/tmp/narrator-phonon-repeat34` and may be removed by the environment.

`leokani-current-normalization.jsonl` contains three separate processes, each
running three in-process syntheses of `Chapter 1, The Beginning`. This run used
the contextual frontend after adding bounded number normalization. The four
source-word ranges are model-derived, not acoustically validated.

Linux x86-64 Threadripper 7970X; host load and concurrent builds were not
controlled. Release build, ONNX Runtime 1.31.1 from a local Python venv,
system eSpeak NG fallback available, 24 kHz output. This is not an Android
measurement and is not the ONNX Runtime version packaged by the Android APK.
Load times were 1,216–1,260 ms; first inference to complete PCM 60–63 ms;
subsequent complete PCM 54–57 ms. Other model timings in this directory use
different models, voices and audio durations; compare them as product runs,
not a controlled runtime benchmark.

SHA-256 at measurement time:

```text
07e5b8b5aeede6d4f5959f29984cd246cd2ae6d470e579052817a92f76c4c70c  crates/reader-tts/src/g2p_context.rs
5e3925a2807c5a0fb97f1afe4c86a5935488245e2a250442587f1f3266e8c8ad  crates/reader-tts/src/leokani.rs
de0646aade03b80a60d0d78a8d948ba03f0d975b17e8fe73331a955fe3d9fdec  leokani-aligned.onnx
9457d15f82bb7f183b56ae96c62daa4635d03e7122a11d623f06a7681a387cff  config.json
b525b8e290004d33f5996c4954bcf289654806133b32289b7842c49da5ac1d20  context.onnx
```

The complete pinned assets and benchmark command are documented in
`rust-mobile/scripts/ANDROID-ASSETS.md` and `rust-mobile/benchmarks/README.md`.

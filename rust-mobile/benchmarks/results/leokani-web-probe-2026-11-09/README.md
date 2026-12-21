# Leokani browser inference feasibility

The isolated [probe](../../prototypes/leokani-web-probe/run.mjs) loads the
local instrumented Leokani ONNX graph into ONNX Runtime Web's WASM backend,
accepts **pre-supplied model phonemes**, validates the returned spectrum and
duration tensor, and reconstructs 24 kHz PCM. It is not integrated into the
reader, does not play audio, and does not map source words. Its small
JavaScript inverse-STFT decoder is exploratory, not a phone performance
recommendation.

One headless Chromium 145 run on a Linux x86-64 workstation used the phonemes
`həlˈO wˈɜɹld.`. [Raw output](browser.json) includes the resulting token IDs,
128 spectral frames, duration tensor and times. The 38,400 generated samples
had peak absolute amplitude 0.2949. The same phonemes and graph through the
native decoder produced 38,400 samples; comparing browser f32 PCM to the native
16-bit WAV gave mean absolute sample difference 0.000361, RMS difference
0.000699, and maximum difference 0.00773. This is one non-bit-exact numerical
comparison, affected by the native WAV quantization and different ONNX Runtime
versions. It does not establish audio quality, pronunciation, word timing,
mobile performance or equivalence for other inputs. No listener evaluated it.

The local `phonemizer` package runs in the same browser and returned IPA for
three phrases; those results are retained in the JSON. For example, it emits
`həlˈoʊ wˈɜːld` for `Hello world.` and omits the final period. The native
Leokani frontend expects its eSpeak output with explicit ties (e.g. `o^ʊ`)
and preserves punctuation before converting to model-specific symbols. Its
existing replacements cannot simply consume the observed browser output.
The browser package also supplies no source-word provenance. Feeding its output
directly to the model would risk dropping or mistranslating phonemes and cannot
support trustworthy highlighting. The model's durations alone do not establish
audible word boundaries.

The next concrete frontend step was an isolated WASM build of the **same**
eSpeak NG revision used by Android and desktop, `c644946a0f59c7d21a120d220aba475d6916e1f1`.
A clean local checkout at `/tmp/epub-espeak-ng` has that revision and includes
an `emscripten/` build recipe, and matching native data were built locally.
`emcc` and `emcmake` were not on PATH or in the standard locations checked in
this initial probe. A [subsequent isolated experiment](../leokani-espeak-wasm-2026-11-09/README.md)
built the pinned revision and exercised text-to-PCM. The recipe uses older Autotools/Emscripten
glue, so compatibility with a current SDK is unverified. A useful next test
would build in an isolated directory with an explicitly versioned SDK, call
`espeak_TextToPhonemes` with the native voice, IPA/tie settings and clause
handling, and compare whole-phrase output and provenance on the existing
holdout before wiring it to the web player. Measure loading, memory and worker
cancellation separately on a phone; do not assume browser performance from this
probe. eSpeak's GPL terms and the model's non-commercial license need the same
distribution review already required for the native app.

Inputs used for this run:

- `leokani-aligned.onnx`: SHA-256 `de0646aade03b80a60d0d78a8d948ba03f0d975b17e8fe73331a955fe3d9fdec`
- `config.json`: `9457d15f82bb7f183b56ae96c62daa4635d03e7122a11d623f06a7681a387cff`
- ONNX Runtime Web 1.23.2 bundle: `cace3b98bee45c1c40ed04e07b984fb66012acacb702e6aecd9008239bf35e99`; WASM: `45eaee27761ad883742a8d4b8fce1538d60ce43b51adf1726fafccc59b8c1a15`
- `phonemizer` 1.2.1 browser bundle: `193481f474f7c1ea81df3195d18b45df8ef7254dbdccb3f193d60215c4897bec`
- Native ONNX Runtime 1.31.1: `fc44112fbe06d7d689c57e11d3862031f64711007e4ee020f8eed5185fd2c1d3`

Reproduce from the repository root, with the stated model assets, installed
Node dependencies, Playwright Chromium and native ONNX Runtime available:

```sh
node --test rust-mobile/prototypes/leokani-web-probe/test-decoder.mjs
BENCH_CHROMIUM_PATH=/path/to/chromium node rust-mobile/prototypes/leokani-web-probe/run.mjs /tmp/leokani-web-probe.f32le
cargo build --offline --release --manifest-path rust-mobile/Cargo.toml -p reader-tts --bin leokani-benchmark
ORT_DYLIB_PATH=/path/to/libonnxruntime.so rust-mobile/target/release/leokani-benchmark \
  rust-mobile/models/leokani-tts-7m/leokani-aligned.onnx \
  rust-mobile/models/leokani-tts-7m/config.json 'həlˈO wˈɜɹld.' /tmp/leokani-native-probe.wav
python3 rust-mobile/prototypes/leokani-web-probe/compare.py /tmp/leokani-native-probe.wav /tmp/leokani-web-probe.f32le
```

The samples are temporary and are not committed. Build provenance and hashes
should be rechecked if assets or dependencies differ.

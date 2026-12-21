# eSpeak repeated-word investigation

The desktop null-sink test originally repeated a single `w` 99 times. On this host, Ubuntu `libespeak-ng1` and `espeak-ng-data` 1.52.0+dfsg-5build1 produce phonemes for only three repetitions. This is missing speech, not merely missing word-level alignment. The bundled `system-probe.py` exercises the same UTF-8 text-to-phonemes API and IPA separator settings as the Rust fallback. Run it with `python3 system-probe.py` on a comparable host.

For this English voice, ten repetitions of `w`, `I`, `x` and `b` each produce three phoneme groups. Ten repetitions of `a`, `z`, and the multi-letter samples `ha`, `no`, `yes`, `very`, `hello`, `the`, `foo` and `mm` each produce ten groups. These samples do not establish that other words or languages are unaffected. Upstream also reports multi-word dictionary entries such as repeated `I am` can be affected: https://github.com/espeak-ng/espeak-ng/issues/2551. System library SHA-256: `6c74b2fed5524422896fa3e6010ecdc8bf499bf16d21e4690aaf5d880f5dc573`.

The app's Android provisioning pins eSpeak source commit `c644946a0f59c7d21a120d220aba475d6916e1f1`; its `dictionary.c` checks the original `word1` rather than the transposed dictionary key before setting the automatic three-repeat limit. A separately built host executable from that checkout and its matching voice data produced all six repetitions for both `I I I I I I` and `w w w w w w`, while `@ @ @ @ @ @` remained limited to three. Commands:

```sh
ESPEAK_DATA_PATH=/tmp/epub-espeak-host /tmp/epub-espeak-host/src/espeak-ng -q -v en-us --ipa 'I I I I I I'
ESPEAK_DATA_PATH=/tmp/epub-espeak-host /tmp/epub-espeak-host/src/espeak-ng -q -v en-us --ipa 'w w w w w w'
ESPEAK_DATA_PATH=/tmp/epub-espeak-host /tmp/epub-espeak-host/src/espeak-ng -q -v en-us --ipa '@ @ @ @ @ @'
```

The host executable SHA-256 is `724cb08d849a198ef3065afb37e8bb5f9a49b2f800b29acf8b3830503ad3b705`. The Android build directory points to that source checkout, but the existing staged Android library hash does not match a separately stripped copy of that build. That hash difference does not establish provenance. The actual staged library was subsequently tested on the emulator, as described below. No device playback, audible quality, or alignment accuracy was assessed by these probes.

No application-side phoneme duplication or sentence splitting was added: either could alter context-sensitive stress or create unsupported source mappings. Desktop deployments using affected system eSpeak need a fixed, version-controlled build or another validated frontend. The existing `FLAG_MAX3` symbol behavior remains an independent intentional limit and should be evaluated against reading requirements.

The staged library's GNU build ID is `522cfa96db7f8698e4dec6383cf84ce5d0178a1b`; the separately built and stripped copy's is `1c2b1d8cb3c478d16cdefcad26417fbc56a9cd7f`. Their `.text` section hashes also differ (`46ddcaa860f53d52127ddf90ac14309fc9c11b56d77566fccb683c4184fe39be` versus `73752c623b949b71092598fa188c928c39cce80cb8769065dcb24d4a18f64941`). Stripping alone therefore does not establish equivalence. A later isolated runtime check used ADB with escalated permissions on emulator-5580, whose x86_64 Android image supports arm64 native translation. The `android-probe.c` executable dynamically loaded the staged arm64 library (SHA-256 `44b830419470fb817d5f0135b68d02944c87aa6efd06e6eec4855725eb15e5e5`) and staged matching data: six `I` words emitted six phoneme groups, six `w` words emitted six groups, and six `@` symbols emitted three. Only a dedicated temporary directory under `/data/local/tmp` was used, and it was removed afterward. This validates those examples on the emulator, not audible output or physical hardware.

## Fixed Linux shared library and desktop integration

A clean checkout at `c644946a0f59c7d21a120d220aba475d6916e1f1` was built without modifications using:

```sh
cmake -S /tmp/epub-espeak-ng -B /tmp/narrator-espeak-shared30 \
  -DCMAKE_BUILD_TYPE=Release -DBUILD_SHARED_LIBS=ON -DUSE_ASYNC=OFF \
  -DCMAKE_INSTALL_PREFIX=/tmp/narrator-espeak-shared30/install
cmake --build /tmp/narrator-espeak-shared30 --parallel 2
```

The resulting shared library `/tmp/narrator-espeak-shared30/src/libespeak-ng/libespeak-ng.so` has SHA-256 `9e22f8ad07e5232e56183a6857f30d44a0d95f817b695dc721bdccc729347f5d`; its matching data are in `/tmp/narrator-espeak-shared30/espeak-ng-data`. A ctypes phonemization probe using this library and corresponding data returned ten groups for ten `I` and ten `w` words, versus three groups each with the older system library. The full build's matching data and executable independently returned six groups for six `I` and six `w`.

The desktop reader's actual Leokani frontend and native CPAL pipeline were tested with the shared library and matching data by running the following in `rust-mobile/apps/desktop`:

```sh
PKG_CONFIG_PATH=/tmp/narrator-pkgconfig LIBRARY_PATH=/tmp/narrator-desktop-link \
RUST_FONTCONFIG_DLOPEN=on CARGO_TARGET_DIR=/tmp/narrator-desktop-30 \
CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 \
ALSA_CONFIG_PATH=/tmp/narrator-desktop-selector-null.conf \
NARRATOR_DESKTOP_NULL_SMOKE=1 NARRATOR_TTS_VOICE=leokani \
NARRATOR_PHONON_MODEL=/tmp/epub-phonon-pinned \
NARRATOR_LEOKANI_MODEL=/home/danny/Documents/personal/epub-reader/rust-mobile/models/leokani-tts-7m \
NARRATOR_ESPEAK_LIBRARY=/tmp/narrator-espeak-shared30/src/libespeak-ng/libespeak-ng.so \
NARRATOR_ESPEAK_DATA=/tmp/narrator-espeak-shared30 \
ORT_DYLIB_PATH=/tmp/epub-onnx-venv/lib/python3.14/site-packages/onnxruntime/capi/libonnxruntime.so.1.31.1 \
cargo +1.97.1 test --locked --offline leokani_ -- --include-ignored --test-threads=1
```

Both tests passed, including long-phrase streaming, in 7.98 seconds; the ALSA null sink discards output and cannot establish audio quality, physical-device timing, or highlight accuracy. These `/tmp` artifacts are disposable and have not been packaged for distribution. This result is specific to the tested Linux host and examples.

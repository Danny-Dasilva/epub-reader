# Desktop Leokani omitted-phoneme warning

The desktop reader now checks the model vocabulary before each Leokani
sentence. The existing native tokenizer omits unsupported phoneme graphemes;
the reader continues playback but attaches a sentence-scoped speech warning.
If highlighting is also incomplete, the same message reports both concerns.
For chunked sentences the warning applies to every chunk of that sentence.
No pronunciation or tokenization behavior was changed.

The Linux desktop suite passed 40 tests, with five asset-dependent tests
ignored. Two ignored tests were explicitly run with the pinned
Leokani model and eSpeak bundle through a private ALSA null sink. The first
synthetic book contains `A العربية text appears.` followed by `The lighthouse shines
brightly.` The test observed a queued speech warning for the first sentence
and no speech warning for the second. A second fixture repeated `lighthouse`
60 times before the mixed-script phrase; its phonemes exceeded 400 model
tokens, produced multiple queued chunks, and every chunk retained the speech
warning. These tests exercise the real synthesis/CPAL
path and sentence metadata; the null sink discards audio. It does not establish
what was spoken, timing accuracy, visual display, or physical-device behavior.
The Android mixed-script [test](../android-leokani-unsupported-phoneme-2026-11-09/README.md)
records why the first phrase has unsupported phonemes with the pinned frontend.

From `rust-mobile/apps/desktop`, with an explicitly disposable null sink and
the pinned local assets:

```sh
PKG_CONFIG_PATH=/tmp/narrator-pkgconfig LIBRARY_PATH=/tmp/narrator-desktop-link \
  cargo +1.97.1 test --locked --offline
ALSA_CONFIG_PATH=/path/to/null-asound.conf NARRATOR_DESKTOP_NULL_SMOKE=1 \
NARRATOR_LEOKANI_MODEL=/path/to/leokani-tts-7m \
NARRATOR_ESPEAK_BUNDLE=/path/to/pinned-espeak-bundle \
ORT_DYLIB_PATH=/path/to/libonnxruntime.so \
PKG_CONFIG_PATH=/tmp/narrator-pkgconfig LIBRARY_PATH=/tmp/narrator-desktop-link \
  cargo +1.97.1 test --locked --offline \
  audio::tests::leokani_unsupported_phonemes_warn_on_the_presented_sentence -- --ignored --exact
# Repeat with audio::tests::leokani_unsupported_phonemes_warn_on_every_long_sentence_chunk
```

The private null-sink configuration was `pcm.!default { type null }`. The
tested source SHA-256 was `34c645294de2acc0ec67ea1b65fddca2a4c68c56c4ee5dc9be72edb716ddd820`
for `apps/desktop/src/audio.rs` and
`59d002eee951914bb2ec99fe5590c1377e502c78773e668b3b9a2fed86d7c535` for the
shared `leokani_warning.rs`. Model ONNX and config hashes were respectively
`de0646aade03b80a60d0d78a8d948ba03f0d975b17e8fe73331a955fe3d9fdec` and
`9457d15f82bb7f183b56ae96c62daa4635d03e7122a11d623f06a7681a387cff`.

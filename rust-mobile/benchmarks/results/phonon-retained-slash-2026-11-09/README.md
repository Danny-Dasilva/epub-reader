# Phonon retained slash and transcript safety

The local Phonon `ptts` 0.6.0 English normalizer explicitly keeps `/` in
abbreviations and units such as `c/o`, `km/h` and `mg/kg`. The pinned
checkpoint tokenizer encoded and decoded each of those normalized examples
with the slash intact. Before this change the source-to-word mapper silently
omitted that character from its CTC transcript, yielding e.g. `mg` and `kg`
without any spoken separator. Its actual pronunciation was not measured; a
retained model-input symbol has no verified source or timing mapping. The
mapper now rejects retained slashes to avoid presenting a potentially
incomplete transcript as accurate word highlighting. Speech continues with the
existing unavailable-highlighting warning, so this deliberately reduces
coverage for affected sentences.

The rule applies after Phonon's normalizer. Ordinary `and/or` becomes `and or`
before tokenization and remains mapped to both displayed words. Existing
ordinary punctuation and normalized symbol-expansion tests remain controls.
The tokenizer used in the probe was `/tmp/epub-phonon-pinned/tokenizer.json`,
SHA-256 `691a00068fa7b989f2f3e5ae5daa2d1a5bb319f2d5360deafcfb19a8bb6e7936`;
that path is a local scratch prerequisite. Local upstream source:
`ptts-0.6.0/src/preprocess.rs` (`split_slash` and `SLASH_UNITS`), together
with `plan.rs` and `tok.rs`. The [probe](probe.rs) checks normalizer,
tokenizer encode/decode, and source mapping; it requires a scratch Cargo
project with `reader-tts` and pinned `ptts = 0.6.0`. No audio, pronunciation,
acoustic word boundaries, physical device, or UI behavior was measured.

From `rust-mobile/`, the full non-ignored `reader-tts` library suite passed:
53 passed and 22 ignored.

```sh
CARGO_TARGET_DIR=/tmp/narrator-desktop-30 CARGO_BUILD_JOBS=2 \
  CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 \
  cargo +1.97.1 test --offline -p reader-tts --lib
```

The new code has not been packaged into an Android APK or run on a device.

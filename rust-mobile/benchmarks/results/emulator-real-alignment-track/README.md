# Real alignment track and cache-inventory transition

An isolated Android 35 emulator with ARM translation, audio disabled, the
Sky v3 voice and unsigned CTC model opened the synthetic EPUB from
`emulator-sky-live`. APK `06ab6151b406a5ded1ea54c323b726d69c5cb46caa36c8ff0d065cea34d71049`
showed [green aligned retained sentences](prepared.png) and
[matching alignment counts](details.png); after playback and a seek,
[green remained ahead of the current sentence](replay.png). This demonstrates
the retained-alignment path, not an isolated aligned-handoff-only state or
the acoustic accuracy of the timestamps.

The initial playback transition [temporarily reported zero retained and four
awaiting preparation](before-fix-start.png) while the cache identity was not
yet ready. The subsequent candidate holds the inventory in an explicit
checking state until both voice and alignment identity are resolved. On the
same emulator a [partly prepared chapter](fixed-before.png) showed
[checking](fixed-checking.png) immediately after Play, then
[confirmed counts and colors](fixed-after.png). Removing only the emulator's
CTC model and restarting led to the [missing-alignment warning](missing-aligner.png)
and a resolved inventory rather than an indefinite checking state.

The ARM64 release build passed with Rust 1.97.1. APK SHA-256
`610a2e7f33fb59151103bea85c74a9eb40832f379f3e2569e0df4da4d3648fa7`
passed ZIP and v2 signature checks and was installed on the dozing Moto
without clearing data or opening it. These are short, silent emulator checks;
cache eviction races, other voices, audio continuity, word-boundary accuracy,
physical-phone behavior, and complete web parity remain unverified.

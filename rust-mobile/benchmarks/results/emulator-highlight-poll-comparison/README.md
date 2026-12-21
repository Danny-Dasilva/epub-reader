# Android highlight polling comparison

This diagnostic compares the normal fixed 33 ms polling cadence with the existing opt-in 8–33 ms adaptive cadence. The same instrumented source, Leokani voice, eSpeak assets and three-chapter [fixture](../android-phonon-aligned-pipeline-2026-11-08/fixture.epub) were used for three alternating runs of each build on a disposable Android 15 x86-64 emulator running the ARM app through translation. The builds had no default features; the adaptive build added only `benchmark-adaptive-highlight-poll`. Aggregate counters added under `benchmark-highlight-observe` measure successful sample attempts and wall time spent awaiting each background sampling operation. They are not CPU or energy measurements.

| Run | Fixed mean / max word-start sample delay | Adaptive mean / max | Fixed / adaptive polls per second | Reported fixed / adaptive underruns before drain |
| --- | --- | --- | --- | --- |
| 1 | 21.90 / 37.46 ms | 13.58 / 21.42 ms | 28.58 / 30.16 | 0 / 2 |
| 2 | 17.58 / 37.79 ms | 10.48 / 16.12 ms | 28.23 / 30.47 | 0 / 0 |
| 3 | 19.00 / 36.12 ms | 10.47 / 16.12 ms | 28.71 / 30.77 | 0 / 0 |

All six runs observed all 16 expected source ranges, reported five output segments totaling 240,600 frames at 24 kHz, and had empty crash buffers. Word-start delay is the first accepted UI-state sample's audio frame minus that word's **model-provided** start frame. It does not include measured rendering or speaker latency and is not an independent acoustic annotation. The fixed and adaptive runs are separate samples, not a paired hardware experiment. One adaptive run reported two underruns while the others did not; these observations do not establish a causal relationship. Frame timing, CPU, power, heat, Bluetooth, longer books and real-phone behavior were not measured. The fixed cadence remains the normal default; these results do not justify changing it yet.

[comparison.json](comparison.json) contains individual values, and each run retains its log, decoded events, screenshots and digital audio capture. `compare.py` reproduces the table inputs and runs the shared word-range validator. The fixed diagnostic APK SHA-256 is `b2cf719099e38ad4caa817a6f7062ec05fe53f02abebbe194c589f3984dcf663`; adaptive is `2c2099e2173e9ab89d0dbd4898f1c395319f9ecc9db94e4c6c9aae792094e98b`. Repeat directories link to those APKs instead of storing copies.

Build with `--profile benchmark --no-default-features --features benchmark-highlight-observe,benchmark-output-trace` for fixed and add `benchmark-adaptive-highlight-poll` for adaptive. Package the appropriate `diagnostic.apk`, then use `NARRATOR_POLL_VARIANT=<directory> python3 run.py`. The normal Android APK was restored and asset-verified with SHA-256 `864cac17d54c54095c9607184a732f5fec5e3b16bc037e461a58262c0f4ab041`; normal release `cargo check` passed. Temporary benchmark compilation directories were removed, returning the shared Rust target to 3.8 GiB. No Moto was connected.

Subsequent update: the adaptive scheduler is now enabled in the normal
pre-alpha build; see [the normal-build smoke test](../emulator-adaptive-highlight-default/README.md).
The physical-device and acoustic limitations above remain unresolved.

# Matched longer sentence, host only

On 2026-11-09 UTC the existing production web snapshot, Leokani and Phonon
each synthesized the same 30-word sentence in three fresh processes; each
loaded instance synthesized it three times. The first synthesis in each trial
is shown below, alongside generated audio duration. The speech text is in
`input.txt`; raw per-trial JSON, trial order, host metadata and checked input
hashes are in this directory.

| Path and boundary | First-run values (ms) | Output duration |
| --- | --- | --- |
| Existing web worker, model initialization | 575.0, 584.8, 939.1 | — |
| Existing web worker, complete PCM delivery | 3865.6, 3803.5, 4377.8 | 10.24 s |
| Leokani, model and frontend initialization | 1088.1, 1040.0, 1119.4 | — |
| Leokani, complete PCM including text frontend | 213.8, 216.9, 229.8 | 10.025 s |
| Phonon q8, model initialization | 98.2, 95.6, 110.1 | — |
| Phonon q8, first PCM chunk | 1150.6, 1122.9, 1141.4 | 9.04 s total |
| Phonon q8, complete PCM | 2863.1, 2744.6, 2814.0 | 9.04 s |

This is a product-path comparison on a shared AMD Threadripper 7970X Linux
workstation with headless Chromium 145 and the web worker's WASM backend. The
models, voices, runtimes, frontend work, audio durations and timing boundaries
differ; the web measurement includes worker message delivery, while native
measurements do not. Phonon had no CTC alignment. Leokani emitted 30
model-duration word ranges in each run, but this does not validate the ranges.
None of these measurements include audible output, sentence transitions,
sound quality, highlighting accuracy, battery use or Android performance.
Host thermal conditions were uncontrolled, load was high and variable, and
OS and browser caches may have been warm. Three trials do not establish a
performance distribution.

The fresh Rust release binaries, specified models, benchmark inputs, browser,
runtime and source files selected by the script have identical before/after
hashes. The web snapshot's `src` matched the workspace during and after the
run. The snapshot's installed dependencies and symlinked public assets were
not independently pinned; source-at-build and identity with a deployed build
are not established. `BUILD_ID` was checked, but the entire served build tree
was not hashed in this run.

To reproduce, serve a verified current-app production snapshot on localhost,
build the two release benchmark binaries, and set `BENCH_URL`,
`BENCH_CHROMIUM_PATH`, `BENCH_BUILD_ID_PATH`, `ORT_DYLIB_PATH`, and
`BENCH_TTS_TEXT` before invoking `rust-mobile/benchmarks/run-matched-host.sh`
with a new output directory. See the [benchmark guide](../../README.md) for
measurement boundaries and prerequisites.

# Matched-text host TTS comparison with validated outputs

On 2026-11-09 UTC, the current web application's isolated production build and
the two Rust TTS backends synthesized the same [30-word sentence](input.txt).
Each backend ran in three fresh processes, with three syntheses per loaded
instance. The [hardened validator](../../validate-matched-host.mjs) passed for
all nine results: it checked input and model identity, sample counts, sample
rates, duration consistency and timing boundaries. The table shows each
instance's first synthesis; all warm runs are retained in the raw JSON.

| Path and boundary | Trial values (ms) | Generated duration |
| --- | --- | --- |
| Existing web worker, model initialization | 565.9, 597.4, 591.6 | — |
| Existing web worker, complete PCM delivery | 3626.7, 3621.2, 3656.3 | 10.24 s |
| Leokani, model and frontend initialization | 1030.0, 1013.6, 977.2 | — |
| Leokani, complete PCM including text frontend | 218.0, 213.3, 215.2 | 10.025 s |
| Phonon Q8, model initialization | 98.2, 97.3, 102.0 | — |
| Phonon Q8, first PCM chunk | 979.4, 1030.5, 1259.9 | 9.04 s total |
| Phonon Q8, complete PCM | 2427.2, 2580.6, 2804.3 | 9.04 s |

These are different product paths and models on one shared Linux x86-64 AMD
Threadripper 7970X workstation using headless Chromium 145 and the web
worker's WASM backend. They are not a quality-matched or runtime-only
comparison: voices, model architectures, output duration and timing boundaries
differ. Web complete-PCM time includes worker delivery; native synthesis does
not. Phonon had no CTC alignment. Leokani supplied 30 model-derived word
ranges per run, which were not independently checked for accuracy. No metric
measures audible output, sentence transitions, quality, highlighting accuracy,
Android performance, memory, battery or heat. Three trials are not a
distribution; the shared host load varied, temperature was uncontrolled, and
OS/browser caches could be warm. See [trial order](order.txt) and [load
samples](load-before.txt).

The production web build was made from a private copy of the workspace `src`,
root configuration, installed `node_modules`, and `public` assets. Source and
public file hashes matched the workspace before building and still matched
after the run; manifests are in this directory. The listed native benchmark
inputs, binaries, browser, model files, selected source files and build ID
also matched before and after the run. The entire web build was hashed only
after the run ([manifest](build-after.sha256)); copied dependency files and
downloaded Google font bytes were not independently pinned before the build.
The source and asset manifests do not establish identity with any deployed
site, a hermetic dependency build, or that every dependency remained unchanged
during measurement. System eSpeak data was not individually hashed. Web's
regular reader trial also imported `e2e/fixtures/sample.epub`; its input and
UI timings appear in each web JSON, but no native end-to-end EPUB workflow was
measured here.

Raw per-trial JSON, stderr, inputs, order, timestamps, host data and hashes are
retained in this directory. The localhost server and private build snapshot
were used only for this run. To reproduce, build a current production web
snapshot and the two release binaries, then follow
[`run-matched-host.sh`](../../run-matched-host.sh) and the
[benchmark guide](../../README.md). The runner refuses to overwrite an existing
output directory.

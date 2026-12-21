# Matched-text host comparison with a fresh current-app build

This is an exploratory desktop product comparison, not an Android benchmark or a quality-matched model comparison. On 2026-11-08, an isolated snapshot of the current `src` and root configuration was built using the app's normal `npm run build` (Next.js 16.0.10/Turbopack), served locally, and tested with headless Chromium 145 on an AMD Threadripper 7970X, Linux x86-64. The snapshot's `src` file hashes matched the workspace before the successful build and again after the measurements; configuration hashes also matched after the run. `source-snapshot-sha256.txt` and `root-config-sha256.txt` preserve those hashes. The workspace was dirty; the recorded Git HEAD alone does not identify its sources. The temporary snapshot used a copy of the installed `node_modules` and a symlink to the workspace `public` directory; the individual dependency files and remote font download were not independently hashed. Post-run web build and selected model asset hashes are retained, but do not prove those files stayed unchanged throughout the run.

Each of three trials started a fresh browser context and fresh native processes, in rotating product order. Operating-system/model caches were not cleared. System load and thermal state were not controlled; `/proc/loadavg` at each start appears in `load-before.txt`. All isolated workers received the exact text `The lighthouse shines brightly.` The models, voices, frontends, threading, runtimes and audio durations differ. Native timings exclude Android playback and Phonon CTC alignment; web PCM includes worker message delivery. None measures speaker output or sound quality.

| Measurement | Results, milliseconds |
| --- | --- |
| Web EPUB upload to first visible sentence | 138.8, 126.7, 127.6 |
| Web isolated worker initialization | 596.4, 573.5, 592.7 |
| Web first complete PCM | 834.4, 801.8, 811.8 |
| Web later complete PCM | 782.3–852.5 |
| Leokani model/frontend load | 1037.3, 1005.9, 971.8 |
| Leokani first complete PCM with G2P | 58.7, 56.4, 57.8 |
| Leokani later complete PCM with G2P | 50.1–51.8 |
| Phonon model load | 96.8, 101.5, 101.9 |
| Phonon first generated PCM | 800.9, 786.5, 754.9 |
| Phonon first complete PCM | 1185.5, 1137.1, 1125.2 |
| Phonon later complete PCM | 443.1–464.9 |

The web import includes file-input transfer, parse, storage, navigation and a visible DOM sentence. The native CLI parser does not cover the same work, so these numbers provide no native-versus-web EPUB speedup. Web and Phonon outputs were 2.24 seconds; Leokani was 2.45 seconds. Leokani returned four model-derived word ranges; they were not independently checked against audio. The actual reader's initial web speech request was a chapter heading; the matched text was sent to a separate worker. Three trials are insufficient for distribution or phone conclusions.

Raw JSON, stderr, run order, system information and pre/post hashes of the harness's listed native files are retained. See `../corrected-matched-host-2026-11-08/README.md` for prior results and qualifications. To repeat against a separately built server, set `BENCH_URL`, `BENCH_BUILD_ID_PATH`, `BENCH_CHROMIUM_PATH` and `ORT_DYLIB_PATH` and run `bash rust-mobile/benchmarks/run-matched-host.sh NEW_OUTPUT_DIRECTORY`. Ensure the build ID path belongs to the server actually tested; the script records the file but cannot verify that relationship. Record source, dependencies, web assets and build provenance separately.

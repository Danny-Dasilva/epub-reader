# Matched-text host measurements, 2026-11-09 UTC

These are exploratory measurements on an AMD Threadripper 7970X Linux host, not Android results or audio-quality evaluations. Three fresh-process trials per implementation were rotated; each initialized instance synthesized the same sentence three times: “The lighthouse shines brightly.” Raw JSON, process order, environment, and hashes are in this directory. OS caches could be warm and host CPU/thermal conditions were not controlled.

| Measurement | Three first-run values |
| --- | --- |
| Current web, isolated worker model load | 611.7, 1033.8, 599.9 ms |
| Current web, first complete PCM | 836.2, 920.9, 884.5 ms |
| Leokani 7M, model and frontend load | 1043.5, 1009.6, 1021.6 ms |
| Leokani 7M, first complete PCM including frontend | 59.1, 60.2, 56.9 ms |
| Phonon 31M q8, model load | 101.3, 96.7, 103.8 ms |
| Phonon 31M q8, first PCM chunk | 792.0, 807.7, 802.0 ms |
| Phonon 31M q8, first complete PCM | 1183.5, 1206.0, 1182.6 ms |

The implementations use different models, voices, frontends, execution environments and generated durations; these are product-path timings, not a controlled model comparison. PCM delivery is not audible playback. They do not include device audio output or establish highlight accuracy, sentence transitions, power use or subjective speech quality. The Leokani path generated four model-duration-based word ranges and selected the contextual frontend on all trials, so these results do not exercise the new eSpeak clause-level fallback. Phonon was measured without CTC alignment.

The current web app's sample EPUB import to first visible sentence took 139.6, 133.2 and 131.3 ms. This includes transfer, parsing, storage and navigation. The separate [browser parser comparison](../browser-parser-comparison-2026-11-09/) did not produce equivalent extracted text and therefore cannot support an equivalent-output speedup claim.

The snapshot's `src` matched the workspace before and after this run; the recorded root configuration hashes and benchmark inputs/binaries matched as well. The snapshot's installed dependencies and symlinked public assets were not independently pinned for this run, so the results do not establish identity with a deployed build. See `hashes-before.txt` and `hashes-after.txt` for exactly what was checked. Source hashes in `source-hashes-after.txt` were recorded after the run only.

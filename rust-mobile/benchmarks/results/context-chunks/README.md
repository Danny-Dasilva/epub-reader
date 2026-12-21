# Sentence grouping experiment

Two four-sentence English fixtures were generated with the actual models, grouped as one, two, or three sentences per utterance. Leokani uses the contextual G2P and the experimental planner with an actual 400-token limit. Each run validates that duration-derived word sample ranges and their document byte ranges fit the generated audio and input; this is not acoustic validation. Currency expansion can map several spoken words to one source range. Phonon simply joins sentences; it does not use that planner, expose word alignment, or guarantee the same model-internal token limit. First PCM means generated data was returned to the caller, not that the device played it.

These results use an x86-64 AMD Threadripper 7970X Linux host, Rust 1.97.1, ONNX Runtime 1.31.1, Leokani int8 and Phonon Q8. Each recorded run starts a new process, loads a model, and synthesizes chunks in sequence. Load time is separate. Three runs per grouping were taken, but CPU load and temperature were not controlled. Values are medians over three processes. They are not Android measurements.

| Passage | Leokani sentences per chunk | First PCM, including full passage planning (ms) | Model load (ms) | Synthesis RTF |
|---|---:|---:|---:|---:|
| lighthouse | 1 | 87 | 1435 | 0.025 |
| lighthouse | 2 | 179 | 1627 | 0.026 |
| lighthouse | 3 | 260 | 1579 | 0.026 |
| numbers | 1 | 44 | 1481 | 0.026 |
| numbers | 2 | 89 | 1591 | 0.027 |
| numbers | 3 | 148 | 1576 | 0.025 |

Full planning took 1–7 ms in these runs. The stored JSON contains each run and the edge analysis. The original run validated ranges but recorded words only; the reproduction program now also emits source-byte and chunk-relative sample ranges. WAVs are not checked in; regenerate them with the script below.

The diagnostic reports contiguous waveform-edge samples under 0.001 absolute amplitude. The Leokani separate-sentence boundaries ranged 663–734 ms for lighthouse and 397–675 ms for numbers; the single inter-chunk boundary after grouping two sentences was 782 and 712 ms respectively. These numbers do not measure the gaps within multi-sentence generated audio and cannot establish perceptual quality or safe trimming boundaries. There is no subjective listening result. Until listening and Android measurement, retain one-sentence production behavior and use two-sentence grouping only as an experiment.

The separate, opt-in `reader_tts::chunking::plan_primed` candidate keeps the
first sentence independent, then groups subsequent sentences up to a supplied
limit. This avoids intentionally increasing the first inference request as
the earlier two-sentence test did, but has not itself been benchmarked on
Android or integrated into playback. `sentence_playback_ranges` assigns a
progress transition at the first mapped word onset of each following sentence,
leaving preceding silence with the prior sentence. It requires valid timings
for every frontend-provided source group and fails if a sentence has no mapped
word; callers must fall back to independent sentences on any error. These are
model-derived progress positions, not validated acoustic boundaries, and the
frontend can still fail to represent speech correctly. Do not group across
chapter, seek, voice or settings changes. The real-model integration test
`cargo test --release -p reader-tts --test context_chunk_reference -- --ignored`
requires the pinned G2P, model and ONNX Runtime environment described by that
test. A fresh listening comparison is required before deciding whether the
candidate sounds better; the prior one/two/three results above do not measure
this primed policy.

To reproduce, provision the assets using `scripts/provision-android-assets.sh`, set `ORT_DYLIB_PATH` to a compatible host ONNX Runtime library, then run `benchmarks/context-chunks/run.sh /absolute/output/directory`. Set `MODEL_DIR` to override the provisioned model location. The script runs the models sequentially, three times per setting; it can take several minutes. Runtime, thermal conditions, library version and scheduling can materially affect numbers. The two fixtures use one sentence per line without blank lines; this experimental harness is not a general document parser. The reproduction script alternates model executions and may differ from the original run order, so results are not identical benchmark conditions.

Phonon was also generated three times per setting, but the run is confounded by concurrent compilation and highly variable CPU load, and is retained only as exploratory evidence. First-PCM ranges were 1.44–18.54 s for lighthouse one-sentence and 1.92–11.52 s for two-sentence; numbers first-PCM ranges were 5.19–5.54 s and 1.19–3.22 s respectively. Across all cases RTF varied 0.41–3.0. This variability prevents a meaningful model or chunk-size performance ranking. Lighthouse edge-quiet ranged 477–496 ms on one-sentence chunks and was 508 ms for the two-sentence chunk boundary; numbers ranged 567–679 ms and was 416 ms respectively. The same waveform-edge interpretation limitations apply. Results are JSON beside this document; regenerate WAVs using the script.

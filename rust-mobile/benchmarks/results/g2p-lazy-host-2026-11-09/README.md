# Leokani lazy OOV startup experiment — 2026-11-09

**Conclusion:** Do not change the app default based on this experiment. An isolated prototype preserved all output for the existing 60-phrase host fixture but changes the missing/corrupt-model fallback. Host timing was highly variable, and neither Android latency nor audible quality was tested.

## Method

The production `ContextG2p::load` eagerly loads the contextual, OOV encoder and OOV decoder ONNX sessions. The attached [prototype patch](lazy-prototype.patch) was applied only to a copy of `reader-tts` in `/tmp`. It instead opens the two OOV models on the first `decode_oov` call, retaining them afterward; both models must open before either session is installed. There were no production source or default changes. Baseline `g2p_context.rs` SHA-256: `11cab3b68ee619926f587897103e1354e4be6393402426362e8fe81153acdc27`.

Builds used x86-64 Linux, rustc 1.94.1 release, `ort` 2.0.0-rc.11 and Python-wheel ONNX Runtime 1.31.1 through `ORT_DYLIB_PATH`. Both variants used the same local Leokani model files and one ONNX intra-op thread, with filesystem cache uncontrolled. Each observation started a new process; all trials shared a busy machine and ordering was not randomized. The 60-phrase [existing fixture](../../fixtures/g2p-holdout.json) SHA-256 was `17afa32b9f8e852281f7442a0deec08b3ace87d0798e013784f410462e5df415`; it is exploratory, not an independent representative book sample.

To reproduce, copy `crates/reader-tts` to a temporary directory, apply the patch there (`patch -p1 < lazy-prototype.patch` from the copied `src` directory), and build a temporary Cargo binary depending on the copied crate plus `serde_json = "1"`; build the identical binary against the original crate for the baseline. Use the supplied [G2P harness](g2p-harness.rs.txt) with arguments `G2P_MODEL_DIR benchmarks/fixtures/g2p-holdout.json`; its JSON contains load time, per-phrase timing, phonemes, original source byte ranges and per-word phonemes, or errors. Use the supplied [PCM harness](pcm-harness.rs.txt) with arguments `G2P_MODEL_DIR LEOKANI_MODEL_DIR` for load-to-first-sentence-PCM. Capture each run in a separate process. The exact dependency graph was selected offline by Cargo from the host cache; binary hashes and raw results below identify these particular builds.

## Results

Five runs each, order eager/lazy/lazy/eager/eager/lazy/lazy/eager/eager/lazy. Milliseconds below are G2P load plus the first phrase's G2P inference; they exclude TTS, Android, eSpeak, device audio and rendering:

| Run | Eager | Lazy |
|---|---:|---:|
| 1 | 411.47 | 412.07 |
| 2 | 672.58 | 517.25 |
| 3 | 671.83 | 602.05 |
| 4 | 1787.90 | 597.42 |
| 5 | 5414.36 | 3297.66 |
| Median | 672.58 | 597.42 |

The observed range dwarfs the median difference; it is not a reliable estimate of speedup. Each variant processed the entire fixture. Comparing the first eager and lazy `result` records yielded 60/60 equal: same errors where present, exact phoneme strings, source ranges and word phoneme slices. This says nothing about acoustic boundaries or untested input.

The second harness loaded the TTS model, loaded the G2P model, phonemized “The moon rose above the quiet valley.” and synthesized its complete first sentence to PCM. Four separate process runs in eager/lazy/lazy/eager order produced:

| Run | Variant | TTS load ms | G2P load ms | G2P inference ms | TTS inference ms | Total ms |
|---|---|---:|---:|---:|---:|---:|
| 1 | Eager | 1029.76 | 517.48 | 0.57 | 83.28 | 1631.09 |
| 2 | Lazy | 988.51 | 490.09 | 0.54 | 77.66 | 1556.80 |
| 3 | Lazy | 1017.24 | 466.13 | 0.55 | 86.19 | 1570.11 |
| 4 | Eager | 1118.61 | 542.03 | 0.66 | 82.37 | 1743.66 |

The four PCM buffers had 66,600 samples and the same FNV-1a-style hash over `f32::to_bits`: `8373090b47e30fca`. This is one sentence on one host, without resampling, queueing, playback, word timing, or listening. It cannot establish Android time to sound, audible equivalence, or performance. Eager PCM binary SHA-256 `89d65c6730ca962a308b501b13aae52f6b88833cf6a529cb0ed6b7825c213c65`; lazy `cb348e22921d520a55a1b0f1c03ac4d37a38e787942e6bc746d10fa5034917fc`.

## Failure and fallback

Using temporary model directories with either missing `oov-decoder.onnx` or a decoder containing `invalid model`, the eager model failed during `ContextG2p::load`. The lazy prototype loaded successfully, converted a known-word sentence, failed when the next sentence required an OOV word, and converted the following known-word sentence. The Android caller currently treats an unavailable contextual frontend and per-sentence frontend errors as fallback opportunities; therefore this prototype can change which sentences use the contextual frontend and where pronunciation changes occur. It also delays diagnosis. This experiment calls the frontend directly; it does not test an Android session, cancellation, or the audible fallback transition.

[Raw process results](raw/) include every load and phrase timing, the four PCM runs, and both failure scenarios using [this fixture](failure-fixture.json). Before reconsidering promotion, define the desired model-failure semantics and run controlled, repeated on-device time-to-first-audible-sample and first-OOV latency measurements, including eSpeak/fallback, seek/cancel, word mapping and listening across sentence transitions.

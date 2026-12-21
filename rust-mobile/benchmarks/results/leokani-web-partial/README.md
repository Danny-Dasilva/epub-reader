# Web Leokani partial provenance

The web frontend can recover verified word ranges on both sides of one unsupported token, while keeping its incomplete-highlighting warning. Both independent splits must reconstruct the complete phoneme stream; each side and the combined ranges must pass source and phoneme boundary validation. Bounded single-side recovery remains the fallback. Audio generation is unchanged.

A real eSpeak and Leokani WASM browser comparison against the saved v14 frontend produced byte-identical PCM for all three fixtures. `Bad −5°C then good words.` gained one range (3 to 4); a 32-word stress sentence with the expression in the middle gained 16 (16 to 32); and the trailing-expression fixture stayed at 3. Incomplete warnings remained visible. Details are in `before.json` and `after.json`.

A real-voice reader test at 390 × 844 CSS pixels verified the first and last recovered highlights, the warning, and playback through the reader UI. See `first-word.png` and `last-word.png`; the audio clock was simulated, so this is not an acoustic timing test.

A local host Chromium microbenchmark measured 100 warmed frontend conversions per case, without model inference. Median for the 32-word middle fixture fell from 16.7 ms to 1.3 ms; p95 was 50.5 ms and 1.5 ms respectively, with maxima of 70.2 ms and 32.2 ms. The complete fixture was 0.2 ms median for both versions. See `perf.json`. These are host measurements, subject to browser scheduling and timer resolution; they are not Android device results.

Provenance tests, real-worker comparisons, reader, timeline, recovery, highlight-clock, long-passage, offline, service-worker migration, chunking, timing and client tests passed. The long-passage incomplete fixture was updated because its earlier contextual sentence is now fully mappable. Shell cache version is v107; the worker falls back to earlier frontend versions when the new version is unavailable.

No physical-device listening, independently labeled word-boundary assessment, or Moto performance measurement was performed here. Full application parity remains under development.

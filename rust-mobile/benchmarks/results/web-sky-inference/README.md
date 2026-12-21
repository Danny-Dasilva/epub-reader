# Sky voice in the Rust-backed web reader

The web reader now offers the original app's Sky v3 voice as an experimental selection. It uses the original phonemizer and text-splitting behavior, the same duration and decoder graphs, seeded noise and edge fades, with bounded chunks and a separately cancellable worker. A separate TTS-speed control offers 0.9×, 1×, 1.05×, 1.1×, 1.25× and 1.5×, defaulting to 1.05×. Like the original app, changing it stops the current session and clears generated speech; Sky cache keys also include the speed. The normal playback queue and stopped chapter-preparation cache accept Sky audio. Optional word highlighting uses the existing CTC alignment path rather than estimated word durations. The web voice and Sky TTS speed persist. Voice assets are locally staged and can be cached separately from the shell for offline use; the shell cache is v99.

`compare.mjs` transpiles the actual original `tts.worker.ts` into a temporary module and compares its `inferChunk` output with `sky-inference.js` using the same graphs, phonemizer, tokens and ONNX Runtime WASM. Four cases at 1×, 1.05× and 1.5× produced byte-identical float PCM; see [comparison.json](comparison.json). For “The ocean rolls gently.”, the 1.05× and 1.5× cases produced 51,456 and 37,632 samples respectively. The temporary module is deleted on exit. A separate frontend comparison checked four punctuation and Unicode examples and verifies the port is exactly the transpiled original source apart from its import path. These are compatibility checks, not acoustic validation.

A Chromium worker test used the real staged Sky models and phonemizer, reproduced the phrase's PCM hashes at 1.05× and 1.5×, checked the original 220 ms pause between two chunks, and exercised an older client's default-speed request. A browser reader test used a simulated audio output clock with real Sky inference: it prepared retained audio, played, paused and resumed, changed TTS speed during playback, generated again, checked that a stopped session did not schedule late audio, synthesized offline from cached assets, and restored voice and TTS speed on offline reload. At 1.5×, a separate real Chromium Web Audio and CTC model run produced 37,632 samples and four observed word callbacks for “The ocean rolls gently.” The callback times are model estimates; they are not independently labeled spoken boundaries. The browser's physical audio was not listened to.

An older open client that does not send a speed is treated as 1.05×. A newer client requesting a different speed refuses a response from an older worker that cannot confirm the speed, instead of silently playing default-speed audio. The cache test verifies that late output from an invalidated preparation epoch cannot repopulate the old entry.

The Sky inference/client, existing Leokani client, prepared audio, alignment, speech-control, service-worker, chapter-timeline, stopped-preparation and offline-shell regressions passed. These tests do not establish long-book coverage, all languages, actual mobile CPU or memory use, acoustic word timing, pitch-preserving playback-rate changes, sentence-transition quality, or visual parity. Model generation is constrained to 20 seconds per chunk and 64 chunks per sentence; a limit failure is reported rather than silently truncating speech. The Moto was not connected.

With the local pinned source and models present, reproduce with:

```sh
bash rust-mobile/apps/web/stage-sky.sh  # only if vendor/sky does not already exist
node --experimental-strip-types rust-mobile/benchmarks/results/web-sky-inference/compare.mjs
node --experimental-strip-types rust-mobile/apps/web/test-sky-frontend-parity.mjs
node --test rust-mobile/apps/web/test-sky-client.mjs rust-mobile/apps/web/test-sky-inference.mjs
BENCH_CHROMIUM_PATH=/path/to/chromium node rust-mobile/apps/web/test-sky-worker-real.mjs
BENCH_CHROMIUM_PATH=/path/to/chromium node rust-mobile/apps/web/test-sky-reader.mjs
BENCH_CHROMIUM_PATH=/path/to/chromium node rust-mobile/apps/web/test-sky-aligned-real.mjs
```

The real-alignment test also needs the separately staged CTC assets. The browser tests bind a local loopback server. Staging verifies model, phonemizer and runtime hashes and refuses to replace an existing directory.

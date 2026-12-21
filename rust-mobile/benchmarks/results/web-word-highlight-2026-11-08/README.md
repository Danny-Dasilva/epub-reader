# Experimental browser word highlighting: functional checks

On 2026-11-08, headless Chromium on Linux x86-64 ran the opt-in
sentence-alignment playback path with the real Phonon Q8 voice and unsigned
CTC model for `The lighthouse shines brightly.`. The test observed 55,680
scheduled PCM samples and four nonempty, in-range word callbacks driven by
the Web Audio clock. A main-thread heartbeat advanced while the alignment
worker ran. The recorded output is in `real-model.log`; post-run source,
WASM and model hashes are in `hashes.txt`.

This checks one generated phrase and browser configuration. It does not listen
to audio, measure speaker latency, validate acoustic word boundaries or show
phone performance. A separate Chromium UI test uses mock speech/alignment to
exercise rendered text, formatting, Unicode boundaries, stop and errors.
The offline-shell test does not establish offline availability of the optional
CTC model. The mode is off by default; sentence-level requests may alter
prosody and require the complete sentence plus alignment before playback.

After building and staging CTC assets as described in `apps/web/README.md`,
reproduce from `apps/web` with
`BENCH_CHROMIUM_PATH=/path/to/chromium node test-speech-aligned-real.mjs`.

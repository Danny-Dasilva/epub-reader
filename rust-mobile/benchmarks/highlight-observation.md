# Experimental reader highlight observation

`benchmark-highlight-observe` is an opt-in debug benchmark feature; it can be combined with `benchmark-phonon-lookahead-align` and `benchmark-output-trace` without enabling Leokani priming. For each playback session it emits `ui_highlight_session` start/end and up to 128 `ui_highlight_observation` changes. Observations contain the accepted UI chapter, sentence, chapter-relative UTF-8 word range, sampled output frame, the word's model-derived frame range and pause state. They contain no book text. Session numbers are process-local, non-repeating until exhaustion; if they cannot advance, no session trace is emitted.

The observation is made after the existing session and command fences accept a sample. It uses the same background timeline sample used by the UI, without reacquiring the timeline lock on the foreground thread. It reports state before a GPUI paint, not proof of displayed pixels. The Java event bridge and JSON/logging execute in the UI update path, so these diagnostic builds must not be used for frame-performance claims. A roughly 33 ms poll can skip short words. Output-frame estimates and model timings are not independent acoustic references.

`fixtures/phonon-highlight-expected-v2.json` describes the exact synthetic `results/android-phonon-aligned-pipeline-2026-11-08/fixture.epub`, identified by its SHA-256. An independent current-reader parser probe is retained in `../prototypes/epub102-fixture-check/parser-output.json`: the first real heading is sentence 1 at chapter-relative byte offset 30 because its duplicate synthetic title remains in the source offsets; the later prose is sentence 1 at offset 11, after the synthetic chapter title. The original `phonon-highlight-expected.json` is retained for provenance but is **incorrect**: it used sentence-relative offsets and omitted synthetic title sentences. These ranges express expected source identity, not speech timing. `validate-highlight-observations.py` accepts a decoded JSON event list, verifies the selected run's fixture and session lifecycle, rejects stale UI observations, mismatched source ranges, malformed word bounds and regressing sampled frames, and requires at least one active word. For example:

```sh
python3 rust-mobile/benchmarks/validate-highlight-observations.py \
  /path/to/events.json rust-mobile/benchmarks/fixtures/phonon-highlight-expected-v2.json \
  --run-id RUN_ID
```

Add `--require-all` to require that every expected range was sampled; this can fail legitimately when polling skips a short word. An expectation file for any other EPUB must be independently prepared for its exact parsed chapter text and fixture hash. Do not silently reuse these ranges for another book.

For runs that speak the synthetic chapter titles as well, use
`fixtures/highlight-expected-with-titles-v3.json`. It adds the independently
parsed `Chapter 2.` and `Chapter 3.` source ranges omitted from v2. The v2
file is retained for earlier evidence and is not exhaustive for this fixture.

For a disposable emulator and a fresh benchmark run, start the following **before** the import broadcast, using its private ADB server and explicit serial. The collector binds to the first matching `reader_ready` fixture event; supply `--run-id` when the exact ID is known. The logcat stream should be fresh, because an old matching readiness event could otherwise bind the wrong run. Capture stops after 12 unique observed words by default, at the 11 GiB free-space guard, after 180 seconds, or when its session ends. SIGTERM requests a graceful stop; allow up to 15 seconds for an in-progress screenshot. The new output directory contains decoded `events.json`, PNGs, and `captures.json` with SHA-256 hashes, Android event timestamps and host-side request/return times.

```sh
python3 rust-mobile/benchmarks/capture-highlight-observations.py \
  --adb /path/to/adb --port PRIVATE_ADB_PORT --serial PRIVATE_SERIAL \
  --expected rust-mobile/benchmarks/fixtures/phonon-highlight-expected-v2.json \
  --output /path/to/new/capture-directory
```

Each screenshot is requested **after** an event arrives and may show a later word, another state, or no highlight. Android and host clocks are not calibrated. Review screenshots manually against the synthetic fixture; neither a color threshold nor the associated event proves that a particular word was visible at the event time. Audio-disabled emulator captures cannot validate naturalness, word-boundary accuracy, or physical output latency. Screenshots contain displayed content and should be retained only for the intended private test.

Run host checks with `python3 -m unittest rust-mobile/benchmarks/test_highlight_observations.py rust-mobile/benchmarks/test_highlight_capture.py`. The screenshot helper test uses a fake ADB executable and does not run Android. The Android metadata-only check `python3 rust-mobile/prototypes/android-phonon96-metadata/check-highlight102-output.py lookahead --actual` relies on existing machine-specific cached dependency metadata; it does not link or run an APK.

The current reader treats `frame` as a count of presented frames: an active word must satisfy `word_start_frame < frame <= word_end_frame`. The validator defaults to this rule and records `frame_semantics` in its result. For traces captured from builds that selected intervals using the earlier `word_start_frame <= frame < word_end_frame` rule, pass `--frame-semantics legacy-next-frame` to either `validate-highlight-observations.py` or `postprocess-highlight-live.py`. Select this from the captured build's source, not from whichever rule makes a trace pass. Neither rule proves that the model's word boundaries match the sound.

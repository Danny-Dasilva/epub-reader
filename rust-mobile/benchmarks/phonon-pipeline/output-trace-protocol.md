# Output-boundary comparison protocol

This is an exploratory experiment for the benchmark-only Phonon alignment
pipeline. The serial and pipeline paths both eventually deliver sentence PCM
to the same bounded queue and AudioTrack consumer. The
`benchmark-output-trace` feature samples the same consumer in each build.
Neither this protocol nor an underrun count measures an audible gap or word
timing quality.

Before collecting data:

1. Use one unchanged source tree and lockfile. Build two optimized,
   assertion-enabled `benchmark` profile APKs. Give both
   `benchmark-output-trace,benchmark-sentence-trace`; add
   `benchmark-phonon-pipeline` only to the pipeline build. Do not enable the
   separate cold-alignment or sentence-stage experiments. Record both APK
   hashes, source revision or snapshot hashes, model file hashes and device
   build. Verify the pipeline flag in each `model_ready` event rather than
   inferring it from a filename.
2. Use the same fixture, TTS and alignment model files, Android audio route,
   playback state, and settings. The previous five-sentence alphabetic fixture
   `../results/android-phonon-aligned-pipeline-2026-11-08/fixture.epub`
   has SHA-256 `a66dce62a7445b084e1a7cf825e8f596b84a838addc2e80f0ace156179f6c6eb`;
   verify it locally before use. Pipeline PCM over 20 seconds, source over
   64 KiB or metadata over 512 KiB is deliberately rejected, unlike the
   baseline. Use this known-short fixture for the controlled experiment and
   separately test those limits before considering any deployment.
3. Interleave at least four fresh-process trials in serial/pipeline/pipeline/
   serial order; counterbalance the order in a second block. Record actual
   order, cache handling, thermal and power state and any concurrent host
   workloads. Do not clear user data. Save each run ID, APK hash, fixture hash,
   `android-device.py --wait-for-underruns` JSON and raw NarratorBench log.
   Follow the benchmark harness lifecycle and restore the original APK,
   staged library and device data after the run.
4. Require a live session and no producer/output failure in the pre-drain
   snapshot; verify complete trace sequences, matching chapter/sentence and
   input-text hashes, and structurally valid alignment on the same eligible
   sentences. Reject or clearly label incomplete or mismatched runs. The trace
   is capped at 64 segments. Exact generated PCM may differ across runs;
   retain its available hashes and never treat matching durations or source
   ranges as proof of identical sound.
5. Analyze each run with `analyze_sentence_trace.py` and
   `analyze_output_trace.py`. Report per-run first-write latency, cumulative
   underruns, sampled headroom at each segment, and synthesis/alignment
   intervals separately. Preserve missing readings and partial sessions;
   don't average an unavailable value as zero. A sampled head at a boundary
   cannot establish the duration or audibility of silence, and non-atomic
   snapshots cannot assign an underrun to an exact seam. Report all trials,
   not only favorable pairs.

The pipeline can overlap two compute-intensive models and raise contention,
memory use and first-speech latency; cancellation cannot interrupt an ongoing
model call. Its metadata and PCM limits also differ from normal playback.
Before a production decision, evaluate these tradeoffs on representative
physical phones, including peak memory, thermals and battery, real audio routes,
interruption and seeking, long sentences, independently annotated word timing,
and blind listening. The existing emulator results and trace instrumentation
are not sufficient for a production recommendation.

# Phonon pipeline experiment

The pipeline overlaps full-sentence synthesis with full-sentence CTC alignment.
It is an experiment and is not used by Android. The measured baseline and its
original source hashes are in
[`../results/phonon-pipeline-pcm-2026-11-08/`](../results/phonon-pipeline-pcm-2026-11-08/README.md).

`overlap_until` accepts a session-owned cancellation flag. It checks that flag
before alignment and again before submitting aligned output, and releases a
blocked producer when the consumer stops. A separate session/epoch check is
still needed at the actual Android output and UI boundaries: cancellation can
arrive after the last check or while a consumer callback is running. Neither
an in-progress model inference nor an in-progress CTC operation is preempted,
so cancellation latency is unbounded by this API. The original `overlap`
convenience wrapper preserves its success/error behavior.

The capacity-one channel does not by itself bound total process memory: at up
to three 20-second f32 PCM buffers it can hold approximately 5.76 MB of sample
data, excluding Vec allocation capacity, model and runtime tensors, and
playback buffering. This experiment's 20-second cap is not present in the
current Android producer. Moving this design into the app requires device
measurements of CPU contention, memory, underruns, first audible output,
sentence transitions, and independently annotated word timing. The host
results are insufficient to establish a mobile speedup or acoustic accuracy.

For the Android candidate, combine `benchmark-phonon-pipeline` and
`benchmark-sentence-trace` in an assertion-enabled benchmark build. The
baseline uses `benchmark-sentence-trace` alone. Capture fresh-run NarratorBench
JSON and analyze each run with `python3 rust-mobile/benchmarks/analyze_sentence_trace.py
RUN_ID LOGFILE`. The report distinguishes post-synthesis preparation and handoff
from the time between alignment start and completion, and measures intersection
with the following sentence's synthesis. Missing events remain missing. Trace
logging and hashing perturb timing, and these intervals do not measure audible
gaps, underrun duration, acoustic alignment quality, or phone performance.
Use matching builds and fixtures, interleaved repeated device trials, output
and thermal measurements, and listening before drawing a performance conclusion.

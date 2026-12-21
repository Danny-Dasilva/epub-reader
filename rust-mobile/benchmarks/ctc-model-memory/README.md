# CTC model buffer experiment

On 2026-11-08, six fresh desktop Chromium processes compared the existing CTC
worker with a candidate that detaches the verified model byte buffer immediately
after ONNX Runtime Web creates the WASM session. The benchmark samples summed
Chromium process PSS every 100 ms while preparing the real model and running two
inferences on the same input. Trial order was baseline, candidate, candidate,
baseline, baseline, candidate. Full measurements and file hashes are in
`../results/ctc-model-memory-2026-11-08-run2/`.

Baseline sampled peaks were 986,161, 986,893, and 949,515 KiB; candidate
peaks were 1,003,873, 988,733, and 1,002,710 KiB. All runs produced identical
logit hashes and zero difference between the repeated inferences. This small host
experiment does not show a peak-memory benefit from detaching the buffer, so the
production worker retains its existing behavior and model integrity check.

The sampling can miss short peaks, process accounting and memory reclamation vary,
and this is not an Android measurement. The result does not establish whether a
different device or browser could benefit, nor does matching logits for one input
prove equivalence for all inputs. To reproduce with the staged runtime, model, and
fixture, run `node rust-mobile/benchmarks/ctc-model-memory/bench.mjs NEW_DIR`;
set `BENCH_CHROMIUM_PATH` if Playwright's default Chromium is unavailable.

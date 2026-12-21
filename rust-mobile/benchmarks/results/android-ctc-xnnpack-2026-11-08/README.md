# CTC XNNPACK provider on the Android emulator

On 2026-11-08, two fresh ARM64 shell processes on an Android 15 x86-64
emulator with native translation ran the independent `ctc-ep-probe`. This is
not app playback or a physical-phone result. Both used the app's Android
ONNX Runtime 1.23.2 (`e40f09d07dc53726b8bfbf48a7907673b8f86718a057655a62790a39874a7302`),
the same 2.24-second fixed PCM (`58e03283eb75dcbac2105ad2d9d3186b0f685b4914e2392093dab5c1cfd2fd56`),
and the unsigned-int8 CTC model
(`cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3`).
That unsigned file is the payload explicitly specified by the app's model
installer and provisioning script, although its installed filename is
`model_int8.onnx`.

The CPU baseline used two ORT intra-op threads. The XNNPACK configuration
required successful provider registration, configured two XNNPACK threads,
and used one ORT CPU fallback thread with spinning disabled. ORT's verbose
node placement reported **all 576 graph nodes on CPU for both runs**; see
[provider-placement.log](provider-placement.log). Thus successful XNNPACK
registration did not accelerate this graph in this translated environment.
The three CPU inferences took 4,150, 3,801 and 3,683 ms; the three XNNPACK
session inferences took 6,748, 6,681 and 6,668 ms. CPU fallback thread counts
differ, so these times do not compare equivalent settings or establish a
provider speedup. OS caches, host scheduling and thermal state were not
controlled; verbose logging was enabled.

Every inference returned the same float32 logits SHA-256 and four identical
forced word-frame ranges. The first full logits from each session and their
[comparison](logit-comparison.json) are retained, as are [CPU](cpu-uint8.json)
and [XNNPACK](xnnpack-uint8.json) observations. Matching model output for one
input does not establish acoustic word-boundary accuracy or speech quality.

The workspace also contained a **stale local staging file** at the Android
asset path with the historical `model_int8.onnx` name, but its hash
`a4249bb7b7bcbe391be19980922b0523c0907e976a9e5d5aabfadb40fcea5058` identifies
the signed-int8 variant, not the unsigned installer payload. As an exploratory
compatibility check, both CPU and XNNPACK sessions failed to load that signed
file on this translated emulator with `ConvInteger` not implemented; see
[CPU failure](signed-cpu-failed.log) and [XNNPACK failure](signed-xnnpack-failed.log).
This does not establish compatibility on a physical ARM device. The app's
existing installed emulator model hash was checked and matched the unsigned
installer payload. No production model or reader setting was changed by this
experiment.

Reproduce with `benchmarks/ctc-ep-probe/`, the pinned offline Cargo lockfile,
the Android NDK linker, and a compatible `ORT_DYLIB_PATH`. The program accepts
`MODEL VOCAB PCM_F32LE cpu|xnnpack OUTPUT_LOGITS`; the PCM is reproduced by
decompressing `results/align-thread-study/input.f32.gz`. Capture ORT verbose
node-placement logs, not just provider-registration success. The test does not
measure full sentence playback, audible gaps, power, memory, or acoustic timing;
physical-device evaluation remains necessary before changing the runtime.

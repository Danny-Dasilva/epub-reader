# CTC XNNPACK provider: host smoke

This is a functional smoke of the independent `ctc-ep-probe`, not Android or
a benchmark conclusion. On 2026-11-08 the x86-64 host ONNX Runtime 1.23.2
loaded the unsigned-int8 CTC model with the same fixed 2.24-second PCM as the
earlier alignment study. XNNPACK registration succeeded with failure reporting
enabled, but ORT verbose placement stated that **all 576 nodes ran on CPU**
for both sessions; see [provider-placement.log](provider-placement.log).
Registration alone must not be interpreted as acceleration.

The three outputs per session had the same SHA-256 logits digest, and the
saved first logits were byte-identical ([logit-comparison.json](logit-comparison.json));
decoded word-frame ranges also matched in [cpu.json](cpu.json) and
[xnnpack.json](xnnpack.json). This is consistent with the identical CPU
placement, not an independent validation of word accuracy. Each configuration
was measured only once, with differing fallback thread settings, verbose
logging, uncontrolled load, and warm file caches, so timings are not a speed
comparison.

The signed-int8 model staged for Android could not run on this host runtime:
ORT reported no `ConvInteger` implementation. Android uses a separate ARM
runtime, so this host result does not determine Android operator support,
provider assignment, latency, acoustic accuracy, battery, or thermal behavior.
The probe source, lockfile and a comparison utility live in
`benchmarks/ctc-ep-probe/`; input and executable hashes are in [hashes.txt](hashes.txt).
No reader code or runtime configuration was changed.

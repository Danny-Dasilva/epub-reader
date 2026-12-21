# Raw Leokani sentence edges

The earlier emulator capture was a low-level PCM16 mix, while Android sends
floating-point PCM to AudioTrack. This host probe regenerated the five exact
contextual-first sentences from the earlier capture at 1.05×, and measured
the raw finite `f32` samples before WAV conversion. Their text, phoneme strings
and frame counts match the saved host-reference metadata. The [raw data](raw.json)
includes the SHA-256 of each little-endian float buffer, model token and mapped
word boundaries, and leading and trailing runs below several fixed magnitudes.

None of the five buffers begins or ends with an exact floating-point zero.
Consequently the existing exact-zero seam policy cannot remove samples from
these joins. Each buffer does have a low-level edge run under `1/32768` of
full scale; that threshold is one PCM16 quantization step, not evidence that
the original samples are silent or inaudible.

For scale only, [the analysis](report.json) asks how much of those low-level
edge runs lies outside *all* model-token intervals while keeping at least
180 ms of such samples across the join. The hypothetical maximum is 35–48 ms
on these four joins. The 180 ms value is an illustrative constraint, not a
measured desirable pause, and even that calculation would discard nonzero
samples. Model-token intervals are not independent acoustic boundaries.
No playback, trimming, or highlighting behavior changed, and the result does
not show that a threshold cut would sound natural or be safe on a phone.

The voice graph SHA-256 is `de0646aade03b80a60d0d78a8d948ba03f0d975b17e8fe73331a955fe3d9fdec`,
config `9457d15f82bb7f183b56ae96c62daa4635d03e7122a11d623f06a7681a387cff`,
G2P data `b25d3baf82efc5da668b47bf34a86e7900378b2236d56bcf75cfd4a167d61a1b`
and `fa88a96b7e42c61b8e7b9acaf9787e8537d3d1e8dd4e06764e05e75537fc2aa2`,
and host eSpeak library `fbf2c8ceb0e954b3c55b5651d003069ee3d3dedae53fddb0bc4c4ac9ee6f6277`.
The other G2P graphs, eSpeak data and ONNX Runtime are also inputs. Reproduce
using `reader-tts/examples/context_edge_probe.rs` with those staged assets,
`sentences.txt`, and a compatible `ORT_DYLIB_PATH`, then run `python3 analyze.py`.
This is a small host fixture, not a listening test or a Moto measurement.

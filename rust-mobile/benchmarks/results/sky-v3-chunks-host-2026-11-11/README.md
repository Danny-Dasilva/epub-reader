# Sky v3 multi-chunk host comparison

On 2026-11-11, the isolated Rust probe and the web-reference script ran the
same fixed texts on the host using the local Sky model, 1× speed, web chunk
splitting, per-chunk seeded noise, edge fades and punctuation-dependent
silence. The web side used Node 24.14.1 and onnxruntime-web 1.23.2 WASM. The
Rust side used native ONNX Runtime 1.23 and native eSpeak NG. Host native ORT
emitted duplicate operator-schema registration warnings; inference completed,
but the cause needs investigation.

| Fixed text | Chunks | Samples per side | Maximum absolute difference | RMS difference | Correlation |
| --- | ---: | ---: | ---: | ---: | ---: |
| The bright lighthouse shines. A gentle breeze crosses the harbor. | 2 | 126,368 | 2.601e-5 | 6.459e-7 | 0.999999999874 |
| Dr. Smith paid $12.50, then left! | 3 | 139,072 | 8.933e-6 | 3.048e-7 | 0.999999999969 |

The two-sentence pair has 5,280 zero samples (220 ms) between its chunks on
both sides. The numeric fixture has two such pauses. The web splitter treats
the period in `Dr.` and the decimal point as chunk boundaries; the probe
reproduces that existing behavior for this comparison. Eight additional fixed
chunk-splitting fixtures matched the web implementation, and five Rust unit
tests passed. The Rust probe intentionally avoids splitting a UTF-16 surrogate
pair, so pathological long Unicode inputs can differ from the web's slicing.

PCM SHA-256 values:

- `rust.f32`: `bd45bbc17e3d48989f3fa0ca093025ac5609c90c6bd2ef11d3eb0c03d060d471`
- `web.f32`: `363e936d74b14fb456b28451751903b2cc0d249288d8ffd13c13eea88be7d2e8`
- `rust-numeric.f32`: `64a9775d76b6432d29f9ac650b159f14c722a9116df999d012b381730ff206d6`
- `web-numeric.f32`: `b31cb246635d3cfdb2b6b7c688a297bec9bda8dd21a6f4d46b9a476ab7a31db8`

The model hashes are in `../sky-v3-graph-smoke-2026-11-11/README.md`.
The native eSpeak and ORT library hashes were respectively
`6c74b2fed5524422896fa3e6010ecdc8bf499bf16d21e4690aaf5d880f5dc573` and
`9c8f6112e9dcf09ed4e621a1d0a7b6ba49575c7d09f27a652d24a22c8564b13c`.

This is an isolated host comparison, not Android reader playback. It does not
validate acoustic transitions, highlighting, cancellation, broad multilingual
text, actual mobile throughput or memory, and it does not establish UX parity.

# Sky v3 isolated Rust / web graph comparison

On 2026-11-11, the standalone Rust probe in `benchmarks/sky-v3-rust` ran on the
locked Moto G 5G 2025 as the Android shell user using the installed app's ONNX
Runtime library. It did not launch the app or play audio. The matching web
reference ran on the host with Node 24.14.1 and onnxruntime-web 1.23.2 WASM.
Both received the fixed pre-phonemized `həloʊ` input, 1× speed and seed 0, used
the same local model files, and applied clipping and the five-millisecond fade.

Both produced 11 tokens, 41 frames and 10,496 samples at 24 kHz. Across the
retained little-endian float PCM files, maximum absolute difference was
`3.0212104320526123e-6`, RMS difference `2.741434987197647e-7`, and Pearson
correlation `0.9999999999702821`. The Moto run reported 4.42 ms for the
duration graph and 262.05 ms for the decoder after loading both graphs; this
single short fixture is not a sustained-throughput or startup measurement.

- Rust Android executable SHA-256: `082e740f4154faef2961aa429661fcd2d41835e93b73dad21651c18e2ccb6ff3`
- `moto.f32` SHA-256: `680fac7c61c40e4c422030758925a6bf2a148c20cb916b693cbaea4a0df57334`
- `web.f32` SHA-256: `617c9b47d629834d7838e03fa5020c2a94250498cb14fdf42709252fba86515b`
- Model hashes are in `../sky-v3-graph-smoke-2026-11-11/README.md`.

This probe bypasses the web eSpeak normalization and tokenization pipeline,
does not support multiple chunks or cancellation, and does not compute word
timings. It is not connected to the Android reader. It does not establish
audible quality, actual word-boundary accuracy, sentence-to-sentence continuity,
or performance and memory under normal reading workloads. Temporary files on
the device were removed after the comparison.

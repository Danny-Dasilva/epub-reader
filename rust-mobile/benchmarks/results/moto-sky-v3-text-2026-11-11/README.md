# Sky v3 fixed-text frontend and graph comparison

On 2026-11-11, the standalone Rust probe ran under the app UID on the locked
Moto G 5G 2025, reading its installed eSpeak data and native libraries. It did
not launch the app or play audio. The web reference used the actual
`inflectFrontend.ts` phonemizer and onnxruntime-web 1.23.2 WASM on Node
24.14.1. Each side used the same local Sky model, seed 0, 1× speed, clipping
and five-millisecond edge fade. PCM artifacts are mono little-endian float32
at 24 kHz.

| Fixed text | Exact phoneme match | Samples per side | Max absolute difference | RMS difference | Correlation |
| --- | --- | ---: | ---: | ---: | ---: |
| The bright lighthouse shines. | Yes | 51,456 | 8.896e-6 | 5.177e-7 | 0.999999999924 |
| Hello, world! | Yes | 39,168 | 3.062e-6 | 1.670e-7 | 0.999999999988 |
| Dr. Smith paid $12.50, then left! | Yes | 118,016 | 1.691e-5 | 6.775e-7 | 0.999999999880 |

Each pair is a single duration/decoder graph call. The first two fixtures each
form one web chunk. The numeric fixture exercises punctuation and decimal
phonemization but **does not represent the complete web worker**, which splits
at the period and inserts a boundary pause. No word timings are generated.
One Moto run reported duration/decoder times of 13.50/1304.75 ms,
9.11/1021.35 ms and 25.64/2883.18 ms respectively, after model load. These
uncontrolled single runs do not establish startup time, sustained throughput,
battery use or audio continuity.

The Rust executable SHA-256 was
`6cd768e1633da11c039b472ad9b609cad261477bb836a21186b542049db17baa`.
Installed eSpeak and ONNX library SHA-256 values were respectively
`cbc64e1d72fadf3c91d6424832f28e8c01aab00fbeaac323460cc4cc150e681c`
and `e40f09d07dc53726b8bfbf48a7907673b8f86718a057655a62790a39874a7302`.
Model hashes are in `../sky-v3-graph-smoke-2026-11-11/README.md`.

This experimental frontend is single-threaded and is not connected to the
reader. It has not been validated across languages, Unicode or broad text,
missing symbols, long text, multi-chunk pauses, cancellation, word alignment,
audio output or listening. Temporary model and executable copies on the device
were removed after the run.

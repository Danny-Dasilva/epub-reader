# Sky thread-count probe on host

The updated `benchmarks/sky-v3-rust` probe ran a fixed pre-phonemized
lighthouse sentence using the local Sky model and native ONNX Runtime 1.23
on an AMD Ryzen Threadripper 7970X. Two process runs per thread count were
ordered 1, 2, 4, 4, 2, 1; each ran six inferences at seed 0, excluding the
first from the warm summary. The probe executable SHA-256 was
`50680596d0cd1c181a31bec0cd6d2a6e6cdb26c3922735942362e1816adfdc97`.

| Intra-op threads | Warm median | Warm range |
| ---: | ---: | ---: |
| 1 | 1315.47 ms | 1272.67–1537.44 ms |
| 2 | 717.29 ms | 683.97–812.89 ms |
| 4 | 424.08 ms | 405.98–445.70 ms |

All produced 136,192 samples. The 1-thread and 4-thread PCM differed: max
absolute difference was `1.0017305612564087e-5` and RMS difference was
`2.53667500461983e-7`. No listening test was performed. The raw per-iteration
results are in [results.json](results.json). Host ONNX Runtime emitted its
previously observed duplicate-schema warnings.

This small unpinned desktop experiment does not establish the best thread
count for the Moto, sustained mobile throughput, energy, thermal behavior,
word timing or audio quality. The app still uses two threads. The probe accepts
`SKY_PROBE_THREADS=1..8` and `--repeat-phonemes PHONEMES COUNT`; the first
inference should be analyzed separately from warm inferences.

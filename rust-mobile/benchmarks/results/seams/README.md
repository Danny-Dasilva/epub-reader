# Sentence transition experiment: Linux host, 2026-11-08

The four-sentence fixture is `benchmarks/fixtures/sentence-transitions.txt`, SHA-256 `de4ded874b4eca7af4c7277b00a50c687d1c6f6c10261bd38a0a37235903880d`. Host: AMD Ryzen Threadripper 7970X, x86-64 Linux 7.0.0, glibc 2.43; power and thermal state uncontrolled. This is not an Android benchmark. Each model ran once, one loaded instance per model, separate sentences first followed by the contextual paragraph. There is no randomized order or warm-up control, so contextual vs first-sentence latency is confounded by warm state.

| Model | Load | First separate PCM | Separate total RTF | Context first PCM | Context RTF |
| --- | ---: | ---: | ---: | ---: | ---: |
| Leokani 7M int8 + native eSpeak NG | 485 ms | 79 ms | 0.025 | 311 ms | 0.024 |
| Phonon 31M q8 | 136 ms | 1564 ms | 0.496 | 513 ms | 0.444 |

RTF is wall seconds divided by generated audio seconds. Leokani's first PCM is full-phrase output and includes G2P; Phonon first PCM is its first streamed chunk. They are therefore not like-for-like latency measurements. Model/voice and quality differ. Leokani assets are from pinned revision `ba0beb24f7b124dc1eb297ffc28d01db892462bd` and the graph-instrumentation script; Phonon uses the local existing 31m Q8 assets. Exact baseline model revision/voice metadata must be confirmed independently before publication.

The edge diagnostic found zero near-edge clipped samples. At threshold 0.001, it counted 685–731 ms of combined edge-quiet on Leokani and 344–423 ms on Phonon; the diagnostic's sample-wise threshold is crude and does not distinguish intentional pauses, breaths, and speech. Step sizes were approximately 0 for Leokani and 0.0009 for Phonon. These numbers do not prove an audible click or establish naturalness. Model context, pacing and audio quality require blind listening and acoustic labeling.

`separate-raw.wav` concatenates independently synthesized sentences with no processing. `separate-conservative.wav` uses optional exact-zero-only assembly, with 180 ms minimum existing gap, 10 ms minimum zero run, 250 ms maximum trim per seam, and all model-token intervals protected; Phonon protects full segments because it lacks verified alignment. In this test it removed **zero** samples on both models: its outputs are byte-identical to the raw files. Do not trim nonzero samples without a validated speech-boundary method. `context.wav` is one multi-sentence request. WAVs are intentionally ignored by git and can be regenerated using `benchmarks/run-seam-comparison.sh` with model files, ORT 1.23 and native eSpeak NG installed. Raw measurement JSON and seam diagnostics are saved alongside this file.

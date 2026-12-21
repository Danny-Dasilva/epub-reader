# Background image handoff: single versus bounded batches

On 2026-11-08, the same Android 15 x86-64 emulator running translated ARM64 binaries loaded the deterministic four-image fixture (SHA-256 `617e2beac67eabeeda96848ffb9787f177cfd38fa50f358a71c6b67345157c1b`, 9,444,584 image data-URL bytes). Both APKs were built from the same source, with the single-image worker or the `benchmark-background-image-batches` feature respectively. Six fresh-process trials alternated single, batch, single, batch, single, batch. The host and emulator caches were warm; load and thermals were not controlled. These are three trials per variant on a synthetic input, not a physical phone or a population-level estimate.

| Order | Worker | UI preparation ms | First image UI handoff after preparation ms | All-image handoff elapsed ms | Summed base64 conversion ms | Import to reader callback ms |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| 1 | Single | 0.65 | 60.10 | 121.69 | 23.80 | 540.47 |
| 2 | Batch | 0.53 | 62.21 | 83.83 | 20.41 | 542.94 |
| 3 | Single | 0.50 | 63.65 | 131.02 | 20.04 | 555.07 |
| 4 | Batch | 0.49 | 71.55 | 93.58 | 19.74 | 550.38 |
| 5 | Single | 0.73 | 61.02 | 115.85 | 22.63 | 543.51 |
| 6 | Batch | 0.57 | 62.35 | 84.39 | 20.38 | 540.83 |

Every run reported four image handoffs and zero failures. The all-image elapsed interval begins at worker scheduling, while first-image is measured from the end of UI preparation. Batched handoff completed earlier in this small sample; the first image and reader callback did not show an improvement. State handoff is not bitmap decoding, GPU upload, pixel paint, visible pop-in, frame smoothness, or image quality. Base64 conversion merely produces encoded bytes. No actual-device, power, memory-peak, audio or user-experience claim follows.

The batched variant emits `chapter_image_batch_handoff`, but the benchmark dispatcher deduplicates event names per run. Therefore only the first (single-image) batch diagnostic is recorded; later individual batch timing diagnostics are missing. First/all handoff and summed conversion events are recorded and used in this comparison. This diagnostic limitation prevents attributing the observed difference to a particular scheduler or batch stage.

The diagnostic code was subsequently changed to allow repeated, run-ID-fenced
batch events. That change was not present in the APKs used for this report;
future runs still need to verify that every batch appears in the log.

The single and batch APK SHA-256 values were `2e16a83292a4066b8eb1f244c379107c1338c327f17f4365a58366fdcb6e1908` and `6e425e30dd47470e1d5bffe67a424b6e7ba9891b9a2ac9488b13e03ff15a1652`. Individual numbered JSON files retain the full controller result, and `all-events.log` retains benchmark events and run IDs. The normal APK was restored, pulled from the emulator and verified SHA-256 `24263f8c6a63e1e1ef9482a61bee4417c3d5009da7e631b6f58a49b5b133ffcc`; the staged normal library was restored and verified `994fdc5d9e1f19df5076d70a7437f7a81245e866c5945553edbf3d6506e7a6d8`.

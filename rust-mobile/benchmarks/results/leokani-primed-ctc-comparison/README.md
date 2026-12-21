# Grouped-sentence timing comparison

This compares the existing [four-sentence listening pair](../primed-listening/README.md) against a separate Wav2Vec2 forced aligner. Both files use the same text and voice; the primed file combines sentences 2 and 3. The [script](compare.py) aligns each complete PCM recording against the known transcript, checks the returned word sequence and reconstructs the voice model's word intervals from its original chunk metadata. Hashes and all intervals are in [comparison.json](comparison.json).

| Measure | Separate | Primed |
| --- | ---: | ---: |
| Duration | 14.425 s | 13.875 s |
| Model–CTC median absolute start difference | 37.5 ms | 35 ms |
| Model–CTC 90th percentile absolute end difference | 349.5 ms | 299.5 ms |
| Model–CTC maximum absolute end difference | 445 ms | 470 ms |
| Estimated gap between sentences 2 and 3, CTC | 1,020 ms | 720 ms |
| Estimated gap between sentences 2 and 3, voice model | 575 ms | 200 ms |

The CTC aligner assumes the transcript and is not an independent human annotation; its word gaps are not measurements of silence. In this fixture several words before punctuation have model ends later than the CTC ends, including `lamp` by 405 ms separate and 470 ms primed. This suggests a useful target for acoustic investigation but does not establish that either estimate is correct or justify an automatic timing offset. One passage and one generation per variant cannot establish a preference, generalizable accuracy, device performance, or the naturalness of a sentence transition. Grouping remains disabled in normal playback pending listening, independently annotated boundaries, and device testing.

To reproduce, retain the files and pinned model described by the listening-pair report, build `reader-align`'s `align-benchmark` into the shared release target, and run:

```sh
ORT_DYLIB_PATH=/path/to/compatible/libonnxruntime.so \
  python3 rust-mobile/benchmarks/results/leokani-primed-ctc-comparison/compare.py
```

This run used ONNX Runtime 1.24.4; the locally installed 1.23.2 runtime could not execute this quantized CTC model (`ConvInteger` unsupported). The script records the binary, runtime, model, vocabulary, fixture, WAV and metadata hashes. It does not modify speech or application behavior.

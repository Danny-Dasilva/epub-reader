# Leokani final-word interval: waveform energy control

The [preceding cross-check](../leokani-ctc-crosscheck-2026-11-09/README.md)
found that the model-duration final-word ends were later than a separate CTC
estimate on five retained Leokani utterances. This control measures the actual
retained PCM16 WAV signal in the interval from the CTC end to the model end;
it does not choose either estimate as correct.

RMS is normalized to 16-bit full scale. The last column is the percentage of
frames in 20 ms windows with RMS below 0.001; a final partial window is
weighted by its frame count. [Raw results](energy.json) also include 0.003 and
0.01 thresholds, full-interval RMS, and peak amplitude.

| Final word | Interval | RMS in 100 ms before CTC end | RMS in last 100 ms of interval | Frames in windows below 0.001 RMS |
| --- | ---: | ---: | ---: | ---: |
| brightly | 350 ms | 0.020204 | 0.000156 | 88.6% |
| morning | 500 ms | 0.013846 | 0.000050 | 80.0% |
| began | 385 ms | 0.016886 | 0.000067 | 74.0% |
| garden | 320 ms | 0.019282 | 0.000177 | 87.5% |
| home | 440 ms | 0.028677 | 0.000000 | 72.7% |

Most of each measured interval has low signal energy at this arbitrary
threshold. **Low energy is not a phonetic boundary**: quiet consonants,
reverberation, synthetic artifacts, clipping and noise all complicate this
comparison. The CTC and model end positions are estimates, and the waveform
was quantized to PCM16. These five selected English examples cannot establish
accuracy, justify automatic tail trimming or recalibrate highlighting. Human
blind annotation and listening on representative speech remain necessary.

From the repository root, reproduce the measurements against the unchanged
WAVs and captured estimates. The script validates each WAV's SHA-256, format,
sample rate, frame count and interval bounds before measuring.

```sh
python3 rust-mobile/benchmarks/inspect-word-tail-energy.py \
  rust-mobile/benchmarks/results/leokani-ctc-crosscheck-2026-11-09/report.json \
  rust-mobile/benchmarks/results/leokani-ctc-crosscheck-2026-11-09
python3 -m unittest discover -s rust-mobile/benchmarks -p test_word_tail_energy.py
```

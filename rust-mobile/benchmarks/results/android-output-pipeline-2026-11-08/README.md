# Phonon serial versus pipelined output snapshots

Eight fresh-process trials ran on Android 15 emulator-5580, x86-64 with ARM64
translation and audio disabled, using the same five-segment EPUB and installed
Phonon and CTC files. Order was serial, pipeline, pipeline, serial, pipeline,
serial, serial, pipeline. App processes restarted; OS and model caches were
not cleared. Host load, thermals, and scheduling were not controlled. This is
not a physical-phone, audible-output, power or quality test.

| Trial | Mode | Model load to first write (ms) | First write to pre-drain snapshot (ms) | Underruns | Later boundary samples with zero estimated headroom |
| ---: | --- | ---: | ---: | ---: | ---: |
| 1 | Serial | 10,342 | 27,566 | 4 | 4 / 4 |
| 2 | Pipeline | 11,642 | 23,471 | 2 | 2 / 4 |
| 3 | Pipeline | 12,150 | 24,637 | 2 | 2 / 4 |
| 4 | Serial | 10,225 | 28,680 | 4 | 4 / 4 |
| 5 | Pipeline | 10,913 | 23,302 | 2 | 2 / 4 |
| 6 | Serial | 9,806 | 28,384 | 4 | 4 / 4 |
| 7 | Serial | 10,014 | 28,088 | 4 | 4 / 4 |
| 8 | Pipeline | 11,315 | 23,047 | 2 | 2 / 4 |

The medians in this small sample were 10,120 ms to first write in serial and
11,479 ms in pipeline, a 1,359 ms increase. The pre-drain-window median was
28,236 ms in serial and 23,387 ms in pipeline. The pipeline's two other
boundary snapshots each showed approximately 573–575 ms of estimated
unpresented PCM. These observations warrant phone testing of the throughput
and first-speech tradeoff; they do not establish a causal speedup, audible
gap duration, perceptual improvement or safe production behavior.

Each trial's output trace had five segments, matching chapter/sentence order
and input text hashes, and a live pre-drain session without producer or output
failure. All three alphabetic sentences returned structurally valid ranges;
both numeric headings returned no valid words. Structural validity is not
acoustic timing accuracy. First-sentence PCM hashes varied across trials, so
the sound is not known to be identical. Head and underrun samples are
non-atomic, tracing adds JNI and logging work, and a pre-drain event does not
prove playback completion. Underruns can include startup and cannot be
assigned to exact seams from these samples.

The fixture SHA-256 was
`a66dce62a7445b084e1a7cf825e8f596b84a838addc2e80f0ace156179f6c6eb`.
Both builds used the assertion-enabled `benchmark` profile and the same
`benchmark-output-trace,benchmark-sentence-trace` features. The pipeline
build additionally enabled `benchmark-phonon-pipeline`. Their APK SHA-256s
were `3291a0af518515661f9e67cdceb2e1fc16b63c2ce6fe4638711f1bc1cef67b92`
(serial) and `98332b189f70cb7aa0af1e6835519e0c1299a464e520ca476868aca592be8785`
(pipeline). [Selected source and lockfile hashes](source-hashes.txt) matched
before and after; [voice and aligner hashes](model-hashes.txt) were captured
before the trial block. Each trial's `model_ready` confirmed the intended
pipeline flag. The original staged APK and JNI hashes matched their backups,
the original APK was reinstalled, and the library JSON hash was unchanged.

[Summary](summary.json), raw trial JSON and run logs, and per-run output and
sentence analyses are included. Recreate the analyses and verify the expected
fixture, model flags, event completeness, source hashes, segment order and
session flags with:

```sh
python3 rust-mobile/benchmarks/results/android-output-pipeline-2026-11-08/summarize.py
```

The experiment follows the [comparison protocol](../../phonon-pipeline/output-trace-protocol.md).
The pipeline still rejects PCM exceeding 20 seconds and has different memory,
cancellation and concurrency behavior from the baseline. It remains gated.

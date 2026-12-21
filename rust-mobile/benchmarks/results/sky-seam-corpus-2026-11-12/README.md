# Sky seam and transcript probe

This is a targeted host experiment, not an app build or a representative
quality score. Sixteen synthetic English sentences exercise short words,
punctuation, a title, a number, an acronym, a clock time, an accented word and
a dash. The [fixture list](../../sky-seam-corpus.json) and full
[results](results.json) are included.

Sky synthesized all 16. Its current conservative transcript path and the CTC
probe returned ordered intervals for 11; five returned no alignment:

| Fixture | Input feature | Reported reason |
| --- | --- | --- |
| `title` | Dr. | unsupported Sky word |
| `number` | 12 | unsupported Sky transcript punctuation |
| `acronym` | NASA | unsupported Sky word |
| `clock` | 3:30 | unsupported Sky transcript punctuation |
| `accent` | Café | unsupported Sky transcript punctuation |

These rejections are deliberate fail-closed behavior in the current path; in
the app they can leave sentence-level highlighting instead of word marks.
Among the 11 accepted cases, the model assigned 20 ms intervals to the word
“A” in `fricative` and “I” in `single_letter`. That is a flag for independent
annotation, not proof those intervals are wrong.

The [original](original.wav) and [offline candidate](candidate.wav) concatenate
the same synthesized sentences at the same gain. The candidate removes up to
250 ms from a low-level tail only when both adjacent sentences have valid CTC
intervals, a 120 ms guard after the outgoing last word remains, and the
quantized join jump is at most eight PCM16 units. Eight boundaries met those
rules and each lost 250 ms; other boundaries remained intact. The output is
exactly the original PCM with those selected tails removed. The two WAV hashes
matched on a second run. No independent listening or word-boundary annotation
was performed; quiet speech and breathing can be below the threshold, so this
does not justify enabling trimming in the app.

Run `sky-seam-corpus.py --help` for the required local Sky, eSpeak, ONNX Runtime
and CTC paths. The probe used the same model and runtime assets recorded in
[`../sky-seam-listening-experiment`](../sky-seam-listening-experiment/README.md);
the host probe SHA-256 was
`50680596d0cd1c181a31bec0cd6d2a6e6cdb26c3922735942362e1816adfdc97`.
The original and candidate WAV SHA-256 values were respectively
`18800812265d5065798aa95b13cc5f2df59de9aec49d85e90a587076e9e4a744` and
`d58e07aeea0706a7f1e07067bfbb5c1e6afabae9d64a9a4c07eb4a5a9ff104c9`.
No emulator or phone playback, live highlighting, varied voices, languages,
thermal conditions or cache behavior was tested in this corpus run.

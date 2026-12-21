# Sentence-seam diagnostic sensitivity

This re-analyzes the existing 16-bit WAV captures from the four-sentence host
experiment in [the original report](../seams/README.md); it does not generate
new audio, measure Android playback, or score perceptual quality. Each model
has only three joins from one fixture, and the voices and generation methods
differ. WAVs were already present before this analysis; [sha256.txt](sha256.txt)
records their hashes and the diagnostic script hash after the run.

The edge-quiet measure counts contiguous samples at or below a chosen absolute
amplitude on each side of a join. It is highly threshold-sensitive:

| Model | Threshold, normalized amplitude | Combined edge-quiet across three joins |
| --- | ---: | ---: |
| Leokani | 1/32768 | 396.7–398.1 ms |
| Leokani | 0.001 | 685.2–731.5 ms |
| Leokani | 0.01 | 761.4–823.5 ms |
| Phonon | 1/32768 | 0 ms |
| Phonon | 0.001 | 344.5–422.7 ms |
| Phonon | 0.01 | 611.0–739.0 ms |

This quantity is not a speech-boundary estimate: quiet speech, tails, breaths,
noise, and playback underruns are not distinguished. It cannot establish a
natural pause duration or a safe amount to trim. In particular, the threshold
alone changes the Phonon reading from zero to hundreds of milliseconds.

The diagnostic also compares the one-sample boundary step with within-chunk
sample-to-sample steps from the last/first 100 ms, excluding the seam itself.
All Leokani joins had a zero 16-bit step. The Phonon joins had a step of
0.0009155 normalized amplitude; their local within-chunk 99th-percentile
steps were 0.000458–0.000488. This is a local waveform comparison, not a click
detector: it does not model hearing, audio hardware, neighboring speech, or
real-time underruns. A step or percentile does not establish that a click is
audible, and a zero step does not establish the absence of an artifact.

Raw diagnostic output: [Leokani](leokani.json), [Phonon](phonon.json). The
field `fraction_local_steps_strictly_smaller_than_seam` uses a strict tie rule,
so an all-zero edge does not misleadingly rank as the largest step. Short
chunks with no within-chunk step return null for local comparison. Reproduce
the output with `python3 rust-mobile/benchmarks/analyze_seams.py` followed by
the four sentence WAV paths in order. The selected threshold remains available
as `--silence-threshold`; all outputs also include the sensitivity sweep.
Tests: `cd rust-mobile/benchmarks && python3 -m unittest test_analyze_seams.py`.

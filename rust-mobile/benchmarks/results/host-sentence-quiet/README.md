# Exploratory sentence-edge levels

`analyze.py` measures 10 ms RMS windows in the existing host-generated
sentence clips and writes `results.json`; each input is identified by its
SHA-256. With the arbitrary 0.005 threshold, the four separate Leokani clips
show 310–330 ms below threshold at their beginnings and 440–500 ms at their
ends. The first two Phonon clips show 100–120 ms at the beginning and 580–620 ms
at the end. These are threshold crossings, not annotated speech boundaries.

This finding suggests a candidate for a future listening and alignment study,
but low-level signal exists in the regions, and the clips were generated on a
host rather than captured from Android. The threshold cannot distinguish quiet
speech, breaths, room tone or intentional pause. Trimming or overlapping these
samples without source-to-output timing adjustments could degrade pronunciation
and word highlighting. No playback processing was changed as a result.

Run from the repository root:

```sh
python3 rust-mobile/benchmarks/results/host-sentence-quiet/analyze.py
```

# Sentence-edge signal observations

The existing [host listening captures](../listening-comparison-2026-11-09-67/README.md)
contain four separately synthesized sentences per voice. The exact 24 kHz,
16-bit WAV chunks were measured with `analyze_seams.py`; no audio was modified.
At an absolute sample threshold of 0.001 of full scale, contiguous quiet
samples at the combined end/start of each seam measured:

| Voice | Seam 1 | Seam 2 | Seam 3 |
| --- | ---: | ---: | ---: |
| Leokani | 662.6 ms | 731.6 ms | 733.8 ms |
| Phonon | 496.0 ms | 477.3 ms | 481.0 ms |

These are threshold-dependent signal measurements, not spoken pause lengths,
click detection, or a judgment of naturalness. For example, the raw JSON
records different quiet-edge lengths at 1/32768 and 0.01 of full scale.
Sentence-final speech, quiet consonants and model noise may fall below a chosen
threshold. No silence was trimmed; doing so without listening and independent
word labels could clip speech. The WAVs were generated on a workstation and
do not include Android scheduling gaps, output buffering, hardware or route
latency. The passage is a single synthetic example, not a representative corpus.

[Leokani data](leokani.json), [Phonon data](phonon.json), and [input/output
hashes](sha256.txt) retain the measurements. The source capture report
documents model, frontend, and runtime provenance. A human listening comparison
and separately marked word boundaries remain necessary before choosing a seam
policy.

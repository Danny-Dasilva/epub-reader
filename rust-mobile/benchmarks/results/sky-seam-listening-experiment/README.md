# Offline Sky sentence-seam listening experiment

This experiment does **not** change the app. It makes a reviewable candidate
from the synthetic emulator recording in
[`../emulator-sky-audio-capture`](../emulator-sky-audio-capture/README.md).
Both recordings use the same fixed 16× listening gain:

- [Original recording](../emulator-sky-audio-capture/listening-normalized.wav)
- [Candidate recording](candidate-normalized.wav)

The captured prose matched three independently generated 24 kHz Sky references.
The host CTC model was then run independently on each reference using the
existing `sky-v3-rust-probe --align-text` path. Its reported source-byte and
time intervals are in `one-alignment.txt`, `two-alignment.txt`, and
`three-alignment.txt`. These are model estimates, **not** independently
annotated word boundaries.

For each of the first two prose boundaries, `make_candidate.py` removes only
a trailing span of the matched sentence, limited to 250 ms. The removed
reference samples must all have absolute amplitude at most 0.001, the cut
must leave at least 120 ms after the last CTC-reported word, and the 16-bit
capture's join must differ by at most eight sample units. Both cuts reached
250 ms. The retained guards after the last reported word were about 321 ms
and 430 ms, and both measured capture join jumps were zero. The script checks
that no reported word interval overlaps a cut and records original and shifted
intervals in [candidate.json](candidate.json).

An independent comparison of the retained candidate portions to their host
references gave correlations of 0.99993, 0.99972 and 0.99970 respectively.
That checks this particular digital edit and offset accounting; it does not
establish that the removed material was inaudible, that the CTC marks are
correct, or that the candidate sounds better. Quiet consonants, breaths,
expressive pauses and other languages need independent annotation and
listening. The previous capture was preloaded and did not measure stalls.

To regenerate, run `python make_candidate.py` with NumPy after generating the
three alignment text files and the neighboring capture/reference artifacts.
The CTC model and vocabulary SHA-256 values were respectively
`a4249bb7b7bcbe391be19980922b0523c0907e976a9e5d5aabfadb40fcea5058` and
`4178db26b3c7570f6a47f14ac6a1c7b32950b8c2800fb097287e53776934f1c5`.
No phone output, real-time highlight rendering, seek, cancellation or app
cache behavior was tested for this offline candidate.

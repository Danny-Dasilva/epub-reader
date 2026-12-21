# Sky accented-word transcript probe

This repeats the same 16-sentence synthetic host corpus as the
[earlier run](../sky-seam-corpus-2026-11-12/README.md), with the updated
transcript mapping and the same Sky, eSpeak, and CTC assets. All 16 generated
PCM hashes match the earlier run. Twelve sentences produced word intervals,
up from eleven: `Café doors closed.` now aligns, with the first word mapped
to UTF-8 bytes 0..5 of the original text. The other alignment outcomes did
not change. The full inputs, model intervals, and errors are in
[results.json](results.json).

The ASCII CTC spelling is accepted only when eSpeak's isolated pronunciation
matches the original after the existing stress and punctuation normalization,
and the utterance passes the existing context check. For example, the host
frontend pronounced `Café` and `cafe` alike under that normalization but
`résumé` and `resume` differently. The latter remains rejected. Unit tests
also cover decomposed accents and preserving the full original byte range.
This does not establish acoustic accuracy of the resulting intervals; human
word-boundary annotation, live highlights and Android device validation are
still needed.

The generated [original](original.wav) and [candidate](candidate.wav) are
offline listening experiments described in the earlier run; no trimming was
enabled in the app. The corpus is small and is not a coverage or quality score.

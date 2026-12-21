# Sky single-word number transcript probe

This repeats the 16-sentence synthetic host corpus from the
[title follow-up](../sky-seam-corpus-titles-2026-11-12/README.md), with the
same model assets and the updated transcript mapper. All generated PCM
hashes match the earlier run. Fourteen sentences now return alignment
intervals, up from thirteen: `She paid 12 dollars.` gained word intervals,
with `12` mapped to original byte range 9..11. See [results.json](results.json).

The mapper considers standalone numerals with single-word expansions (0–20
and multiples of ten through 90), only when isolated and full-utterance
pronunciation checks agree. A host frontend probe also accepted `2` and `30`
in simple sentences and rejected the tested clock time, decimal and year.
Seven focused unit tests passed, including rejection of grouped, ordinal,
embedded and unsupported numeric forms. This is not proof of accurate word
boundaries; human annotation, audible playback and Android runtime checks
remain necessary.

The [original](original.wav) and [candidate](candidate.wav) remain offline
seam experiments; the app does not use this trimming. The corpus is small and
is not a representative coverage or quality measurement.

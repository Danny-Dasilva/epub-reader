# Sky title transcript probe

This repeats the same 16-sentence synthetic host corpus as the
[accent follow-up](../sky-seam-corpus-accent-2026-11-12/README.md), using
the updated Sky transcript mapper and the same model assets. All 16 generated
PCM hashes matched the earlier run. Thirteen sentences produced word intervals,
up from twelve: `Dr. Smith waited.` now has intervals mapped to source byte
ranges 0..3, 4..9 and 10..16. See [results.json](results.json). A separate
real-model probe of `Mr. Jones left.` produced ranges 0..3, 4..9 and 10..14.

The mapper considers only `Dr.` and `Mr.` before another word, and compares
the original abbreviation and the expanded CTC spelling with eSpeak before
checking the full utterance. A mismatch or other unsupported text still
rejects the transcript. Unit tests cover both mappings and rejection cases.
This does not prove that alignment boundaries match the audio; independent
annotation, audible testing and live Android highlighting remain necessary.

The [original](original.wav) and [candidate](candidate.wav) are offline seam
experiments only. The candidate's additional permitted cut does not enable
trimming in the app. The test is small and is not a coverage or quality score.

# Sky uppercase-word transcript probe

This repeats the 16-sentence synthetic host corpus from the
[number follow-up](../sky-seam-corpus-numbers-2026-11-12/README.md) with the
same model assets and updated transcript mapper. All 16 PCM hashes match the
earlier run. Fifteen sentences now return alignment intervals, up from
fourteen: `NASA called.` gained word intervals with `NASA` mapped to source
bytes 0..4. See [results.json](results.json).

For 2–8 ASCII uppercase letters, the mapper compares uppercase and lowercase
eSpeak pronunciations, rejects a full sequence of separately spoken letter
names and conservatively rejects an initial letter-name pronunciation, then
applies the existing full-utterance check. In a 22-item host frontend probe,
`NASA`, `NATO`, `UNESCO`, `RADAR` and `SCUBA` passed; the tested `FBI`, `USA`,
`CPU`, `GPU`, `AI`, `BBC`, `SQL`, `HTML`, `JPEG`, `PDF`, `ASAP`, `UK`, `US`,
`LLM`, `CNN`, `IBM` and `USB` forms were rejected. Eight focused unit tests
passed. These heuristics and samples cannot prove how every acronym is spoken
or that CTC boundaries match the audio; independent annotation, listening and
Android runtime checks are still needed.

The [original](original.wav) and [candidate](candidate.wav) are offline seam
experiments; no trimming was enabled in the app. The corpus is small and is
not a representative quality or coverage score. Earlier emulator records
used `NASA` as an unsupported fixture; that behavior describes their older
builds and no longer applies to this build.

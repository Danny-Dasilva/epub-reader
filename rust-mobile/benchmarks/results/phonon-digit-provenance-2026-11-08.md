# Phonon contextual digits: provenance checks

The source mapper now accepts contextual digit runs only when mapping each
spoken digit exactly reproduces Phonon's normalization of both that run and
the complete sentence. Source ranges refer to original numeric groups;
multiple spoken digits from one group share its range. Numbers that Phonon's
normalizer leaves ambiguous, such as `12` in `I have 12 cats.`, remain
unsupported. Tests also reject currency and mixed ambiguous input.

On 2026-11-08, the host capture workflow synthesized and CTC-aligned the
following inputs using the real Phonon Q8 and unsigned CTC models:

| Input | PCM frames at 24 kHz | Structural ranges | WAV SHA-256 |
| --- | ---: | ---: | --- |
| The code is 1 2 3, please. | 86,400 | 7 | `dc798ecfeef8dbd1cf5a266dab004fc21eab0b682e2d9b1b86919ba741b30c01` |
| Ring +44 20 7946 0958. | 145,920 | 14 | `ad06542feb8ebfdb9a67a9fd0197ccf37993b1300b3b66c1476b743dc4de42e9` |

Temporary exact WAV and manifest pairs are in `/tmp/phonon-digit-run` and
`/tmp/phonon-digit-plus`; reproduce with the capture instructions in the
benchmark README. These checks show that the pipeline accepts and maps the
normalizer output. They do not establish how the audio sounds, that each
predicted boundary is acoustically accurate, or performance on Android.

The Android display now coalesces adjacent aligned words that share exactly
the same source range. This keeps a displayed numeric group highlighted
through the CTC blank gaps between its spoken digits, without merging different
source ranges. A real-model host regression aligned the retained 16-bit WAV
for the phone phrase (converted to normalized float32) and checked that its
14 aligned spoken-word ranges produce six display intervals, each using the
first start and last end of its own source group. This checks grouping and
ordering, not the acoustic accuracy of those boundaries.

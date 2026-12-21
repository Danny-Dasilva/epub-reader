# Clock times with zero minutes

On 2026-11-12 the updated Sky transcript mapper was exercised with the host
eSpeak frontend and unsigned CTC model (SHA-256
`cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3`).
The frontend pronounced `3:05` as “three zero five” and `12:00` as “twelve
zero zero”. The mapper selected those candidates only after matching their
isolated and full-context phonemes, and the host aligner returned merged
source ranges for [3:05](zero-five.txt) and [12:00](zero-zero.txt). The
[3:30](thirty.txt) fixture also continued to align. These model-derived
intervals are not independent speech annotations.

The previous clock test rejected the zero examples because the only candidates
were “three oh five” and “twelve o'clock”. Those candidates remain available
when a frontend actually produces those phonemes. Twenty focused Sky unit
tests passed, including context and isolated-pronunciation mismatch rejection.
This mapper change does not rewrite the text fed to speech synthesis; the
observed zero readings are not a claim of natural pronunciation or timing
accuracy. Real-device playback and broader examples remain unverified.

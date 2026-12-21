# Sky two-word number alignment probe

The Sky transcript mapper now considers standalone integers from 0 through
99, including two-word expansions such as `21` → `twenty one`. Both spoken
words map to the same original digit range. The isolated expansion and full
utterance must pass the existing eSpeak pronunciation checks; clock times,
decimals, ordinals and larger or embedded forms remain unsupported.

On the host, eSpeak accepted the tested 21, 42 and 99 sentences. Real Sky and
CTC model probes produced a single merged display interval for `21` using
both the signed host model and unsigned Android-compatible model, and for
`42` using the unsigned model. The model outputs are in the adjacent text
files; the two 21 intervals differ by 20 ms at the start. The existing merge
test verifies that a repeated source range stays highlighted across internal
CTC blank gaps. Eight focused transcript tests and that merge test passed.

These are synthetic host probes, not human annotations or Android playback
measurements. They do not establish perceptual timing accuracy, broad numeric
coverage, audio quality or physical-device behavior. The Android APK built
after this change has not been exercised for these numbers.

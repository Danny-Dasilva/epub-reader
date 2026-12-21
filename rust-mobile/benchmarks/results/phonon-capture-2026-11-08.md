# Phonon annotation capture checks

The Phonon capture tool was exercised on the Linux host with ONNX Runtime
1.31.1, the Q8 model and unsigned CTC model listed in the capture manifest.
For `The lighthouse shines brightly.` it saved 53,760 mono 24 kHz samples
and four structurally valid model estimates. The saved WAV SHA-256 was
`20a4fd1c1fd93fc0b9e30d518a7dcf0d06ccc36d6d6e17e0bb6233f2c2a4eedf`.
A synthetic reference containing only IDs and source words, with no reference
timings, converted all four predictions through the existing strict converter.
This was a format check, not a human annotation or an accuracy result.

For `There are 17 birds.`, the same tool saved audio and explicitly reported
that numeric normalization is unsupported; it returned no estimated words.
The unsupported case's WAV SHA-256 was
`b82a44f773fdd39214ec2f4199b59d875f2e1564932d09f943fbc142e0b792cc`.
Both temporary capture directories may be removed by the host; use the
instructions in `benchmarks/README.md` to create fresh paired artifacts.

The tests check capture identity, exclusive output, and rejection of invalid
sample ranges. They do not prove the CTC boundaries correspond to speech or
measure audio output on an Android device.

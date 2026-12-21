# Sky sentence-boundary capture

This is one digital-output trial, not a listening or physical-device verdict.
An Android 15 x86-64 emulator with ARM translation ran the normal APK with the
synthetic `../emulator-sky-live/fixture.epub`, bundled Sky voice, and no
word-timing model. All four visible sentences were prepared and retained before
Play. QEMU ran with `-audio none`; its private monitor's `wavcapture` command
recorded the synthetic output without using desktop speakers. The reader
reported playback finished (`finished.png`). No hardware speaker, Bluetooth
route, microphone, or physical phone was involved.
After the capture was stopped and saved, the emulator exited with code 134
when interrupted for cleanup.

The original 24 kHz mono, signed 16-bit [capture](capture.wav) is preserved.
Its peak was 629/32768; the cause of the low capture level was not established.
For listening, [this copy](listening-normalized.wav) applies a fixed 16× gain
without clipping; it is not the original level.

The three prose sentences were independently generated on the host by
`benchmarks/sky-v3-rust` with the same Sky model, 1× generation speed and the
same text. Their float32 24 kHz references are included here. Normalized
cross-correlation against the capture identified each in order, with scores
0.99993, 0.99972 and 0.99970. The matched reference ranges meet at exact
sample boundaries: no additional frames appeared between those two pairs in
this capture. The heading was not included in this measurement.

Contiguous PCM does not mean speech has no pause. In the reference audio, a
5 ms-window RMS proxy found approximately 0.66–0.70 seconds and 0.81–0.86
seconds of low-energy material around the two respective boundaries, over
thresholds 0.0005–0.005 on the original float samples. Those are level-based
measurements, not annotated speech boundaries: quiet speech can fall below a
threshold. They do not establish whether the pauses sound natural or whether
trimming would preserve speech and word highlighting. The complete matching
results and threshold sensitivity are in [measurements.json](measurements.json);
`python compare.py` reproduces them with NumPy.

The normal debug APK SHA-256 was
`7e73cffdfaeb8b7c377a1d4c8cd54d01729d9f5fc0ff042be2e42a86cff1fb52`;
the raw capture SHA-256 was
`35f0a468ed1a4aacbba84f4a880c43365375bf16dd9d47a53e4522255366a3f9`.
The host references used native ONNX Runtime 1.31.1 and native eSpeak. This
preloaded, short fixture does not measure generation stalls, general prosody,
word-highlight timing, background playback, other languages, or load and
thermal behavior. It should not be used to claim a 9/10 experience.

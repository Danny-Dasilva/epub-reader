# Desktop Sky v3 integration check

The desktop voice selector can select and persist Sky v3. Sky uses bounded web-style synthesis chunks and the same conservative transcript-to-source and CTC word-alignment checks used by Android. Longer sentences stream without word marks when they exceed the 20-second alignment limit. Playback continues with an explicit warning when alignment is unavailable. The speech-generation speed control applies to Sky; this is not a playback-rate control.

On the local Linux host, `cargo +1.97.1 test --locked --offline` passed 211 tests with 12 ignored. The ignored `sky_runs_through_native_output_with_word_alignment` test was then run separately using the local Sky v3 and wav2vec2 models, pinned eSpeak bundle, ONNX Runtime and an ALSA null sink. It passed, demonstrating consumed PCM and at least one successfully mapped aligned sentence through the desktop pipeline.

The null sink discards audio. This check does not establish perceived pronunciation, transition quality, alignment accuracy, GUI usability, desktop packaging, or Android performance. Playback-speed controls and shortcuts remain unimplemented on desktop. Real-device Android testing remains pending when the Moto is connected.

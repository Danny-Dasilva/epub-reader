# Android emulator Phonon thread-width study

2026-11-08. Standalone diagnostic, not an app benchmark. Eight fresh processes ran in 1, 2, 4, 8, 8, 4, 2, 1 order, each synthesizing “The lighthouse shines brightly.” three times. The reader app was force-stopped. The emulator fingerprint is in `fingerprint.txt`; it is an x86_64 Android 15 emulator executing an arm64 binary, and host conditions were not controlled. The benchmark initializes and verifies Rayon and XN pools before loading the model, which differs from production initialization. See the benchmark's README for reproduction, source, and limits.

Times below are ranges in milliseconds across two processes per width. First PCM is measured from the start of synthesis; pool initialization and model loading are separate. Warm is runs 2 and 3. The output had 55,680 samples at 24 kHz (2.32 seconds) in every run.

| Threads | Pool init | Model load | Cold first PCM | Warm first PCM | Full PCM, all runs |
|---|---:|---:|---:|---:|---:|
| 1 | 2 | 193–196 | 1,734–1,780 | 573–593 | 13,108–14,402 |
| 2 | 3 | 168–175 | 1,000–1,011 | 319–335 | 7,039–7,823 |
| 4 | 6 | 152–157 | 606–627 | 172–177 | 4,066–5,560 |
| 8 | 25–27 | 184–194 | 896–952 | 234–256 | 4,369–5,736 |

These synthetic emulator timings exclude CTC, application scheduling, output buffering, speaker onset, battery and thermal effects, and subjective audio quality. They do not establish an optimal production setting or physical-device performance. The full generation time exceeds the output duration for this input at every tested width. PCM hashes sometimes varied between repeated generations at the same width; matching sample counts do not establish identical waveforms or perceptual quality. Raw audio was removed from the emulator after hashing; the per-run JSON retains hashes. The benchmark uses a separate Cargo workspace, so its compiled artifact is not identical to the app's production build. Model and binary hashes are captured in `local-hashes.txt` and `device-hashes.txt`.

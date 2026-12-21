# Timeline alignment state

The web timeline uses green for ASR-refined sentences. Android previously
used that color for any completely queued sentence with word times, including
voice-model timing without alignment. The handoff now records alignment
separately, and the green track and its seek label and legend say "Aligned".
Model-timed handoff sentences remain in their orange prepared state; timing
counts remain available in details. Aligned retained audio still uses green.

Twenty-four host queue and track tests passed, including model-timed versus
aligned handoff, absent timing and multiple outstanding chunks. On a silent
Android 35 emulator using Leokani without the forced-alignment model, the
[paused track](paused.png) showed orange ahead. The [details](details.png)
reported one word-timed handoff and zero aligned this session; the
[legend](key.png) showed the aligned label. This does not exercise real
forced-alignment output or prove highlight accuracy.

The ARM64 release check and build passed with Rust 1.97.1. APK SHA-256
`06ab6151b406a5ded1ea54c323b726d69c5cb46caa36c8ff0d065cea34d71049`
passed ZIP and v2 signature checks and was installed on the dozing Moto
without clearing data or launching it. Audio, physical-phone rendering,
other voices, lifecycle changes and complete web parity remain unverified.

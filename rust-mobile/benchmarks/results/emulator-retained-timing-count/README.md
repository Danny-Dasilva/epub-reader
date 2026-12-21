# Retained audio without word timing

An isolated Android 15 x86-64 emulator with ARM translation, a 320 × 640
viewport and silent output ran default-feature APK SHA-256
`9a5e056724e2e5d9b253ae7598e85a58130b4ab5dc83641c89fa1d9dc8ed8f9a`.
Auto selected Sky with local eSpeak and the unsigned Android timing model. The
synthetic parsed [book](book.json) contains one alignable sentence and one
sentence with the unsupported acronym `NASA`.

After stopped preparation, the [collapsed timeline](progress2.png) showed
two prepared and retained sentences and `Retained without word timing: 1`.
The untimed second track segment was orange and the player remained visible.
Starting playback temporarily showed the existing checking-audio state
([capture](playing.png)); playback later reached completion ([capture](later.png)).
The app process remained present and the crash buffer was empty when sampled.

Host inventory tests cover model-timed versus aligned audio, multiple cache
variants, book and voice isolation, filtering and cache clearing. This is a
single silent emulator fixture, not a test of audible timing, all cache races,
accessibility, font sizes or physical-device layout. Retention remains a live
inventory and is not a guarantee of a future cache hit. The emulator and its
private ADB server were shut down afterward.

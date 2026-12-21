# Chapter preparation after a cache-full transition

A disposable, silent Android 15 x86_64 emulator with ARM translation ran a diagnostic build with a 256 KiB sentence-cache limit and Sky word timing disabled. A synthetic two-chapter book used the same three sentences in each chapter. The normal app retains its 8 MiB limit.

In chapter one, the worker logged sentence 1 retained and sentence 2 cache-full; the [reader](first-chapter.png) showed one retained and `2 · cache full`. After tapping Next chapter, the worker logged chapter two's first sentence retained, and the [reader](second-chapter.png) showed chapter two, one retained and the next sentence preparing. The [diagnostic log](second-chapter.log) records the three outcomes. The crash buffer was empty. The emulator was shut down, and the normal APK was rebuilt and passed staged asset and signature checks (SHA-256 `44acd19997b1a05ac4202fe22375ff980bdb8c71ce87f557191083b5aaabbb68`).

This checks a synthetic capacity transition and one chapter switch, not a controlled before/after comparison. It does not establish behavior with the full 8 MiB budget, audio output, word alignment, in-flight cancellation races, memory pressure, or physical-device performance.

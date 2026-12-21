# Experimental chapter-cache full and resume

A disposable, silent Android 15 x86_64 emulator with ARM translation ran the experimental disk-backed chapter cache with diagnostic 256 KiB disk and memory budgets, Sky, and precise word timing off. In a synthetic three-sentence chapter, sentence one was stored on disk, sentence two in memory, and sentence three could not fit. The [full screenshot](full.png) shows two retained, one still to prepare, and `cache full`; the [log](resumed.log) records the corresponding admissions.

Tapping Next sentence while stopped advanced to sentence two. Preparation retried sentence three and retained it on disk after the earlier slot was released. The [resumed screenshot](resumed.png) shows 33% progress, three prepared so far, two currently retained and zero to prepare. The crash buffer was empty. This is one synthetic forward-selection path; it does not establish backward seek behavior, simultaneous playback, real storage pressure, word timing, audio quality or phone performance.

The standard feature-off APK was restored and passed asset and signature verification (SHA-256 `1037b4b19d74e5f671dde988d23a03321e2ba9188d59021979b09a6424e496b0`). The disk-backed chapter cache remains opt-in.

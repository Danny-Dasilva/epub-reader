# Experimental preload disk-full fallback

The experimental chapter cache now falls back to its existing bounded memory cache when disk admission reports full. If neither tier can admit the sentence, the scheduler continues to report capacity rather than a successful retention. The normal 32 MiB disk cap and 8 MiB memory budget have not been increased; the feature remains off by default.

A disposable, silent Android 15 x86_64 emulator with ARM translation used diagnostic 256 KiB disk and memory budgets, Sky, and no precise timing. The [log](playback.log) shows the first synthetic sentence retained on disk and the second retained in memory after a disk-full response; playback subsequently logged cache hits for both. The [prepared screenshot](prepared.png) was taken before the next UI inventory poll and still shows one retained, so it is not evidence of the second count. Play interrupted an in-flight third sentence, which is not a capacity test. The crash buffer was empty.

Twenty spool/prefetch and fifteen cache host tests passed. The standard feature-off Android release and APK were restored and passed asset and signature checks (SHA-256 `1037b4b19d74e5f671dde988d23a03321e2ba9188d59021979b09a6424e496b0`). This check does not validate disk and memory both becoming full, real storage errors, audible output, timing-enabled fallback or device performance.

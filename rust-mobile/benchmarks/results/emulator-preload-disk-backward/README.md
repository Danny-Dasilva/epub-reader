# Backward selection after a full chapter cache

A disposable, silent Android 15 x86_64 emulator with ARM translation used the experimental disk-backed chapter cache with diagnostic 256 KiB disk and memory budgets. A synthetic three-sentence Sky chapter with precise timing off filled both tiers. Advancing to sentence two released the first entry and allowed sentence three to be retained. The test then selected sentence one again while stopped.

The [retry log](retry.log) shows sentence one regenerated and retained, followed by synthesis beginning for the evicted second sentence. The [reader screenshot](retry.png) shows one currently retained, one preparing and one still to prepare, while preserving the separate historical `3 prepared` count. This tests one eviction and requeue sequence; it does not establish audio quality, word timing, every seek race or physical-device performance. The crash buffer was empty.

Seventeen scheduler and fifteen sentence-cache host tests passed. The normal feature-off Android release and APK were rebuilt and passed asset and signature checks (SHA-256 `e2e483daf4744500f459abcfbd0333800fe9e2f2bc8dbd3b0027bc38b4e8130f`). The disk-backed cache remains experimental.

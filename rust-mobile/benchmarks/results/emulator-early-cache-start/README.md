# Experimental cached playback start

This run uses the opt-in `experimental-early-cache-start,diagnostic-preload-timing` Android build on an x86_64 Android 35 emulator running the arm64 app through translation. A synthetic three-sentence book and the Sky voice with precise timing were staged locally. The test pressed Play while the second sentence was already being synthesized and the first sentence was cached.

In `events.log`, Play was requested at 56.309 s and the first output was submitted at 56.660 s, a 351 ms interval. Synthesis and alignment of the second sentence completed at 78.516 s; playback then acquired the voice and found sentence 1 in the cache. This demonstrates ordering and cache reuse in this one emulator scenario, not a representative latency benchmark. The first sentence was short, and the output waited for the second sentence, so this does not demonstrate seamless sentence transitions. The screenshot shows the reader after the second lookup. The crash log was empty.

The experimental feature is disabled in normal builds. The run does not independently validate audible quality or the accuracy and smoothness of word alignment, and it is not a physical-device test.

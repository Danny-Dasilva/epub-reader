# Search and chapter interaction

The Android sentence-tap callback now checks that search is closed before seeking, consistent with the existing timeline and player guards. This also fences a tap callback delivered after search opens.

A disposable Android 15 x86_64 emulator using ARM translation ran the normal APK with a 320 × 640 dp viewport and a synthetic 120-sentence book, with no voice model installed. With search open and its keyboard dismissed, a tap on the visible third sentence and a separate tap on the chapter track both left the display at sentence 1. After closing search, tapping the track moved to sentence 99. See [sentence tap](search-sentence-tap.png), [track tap](search-timeline-tap.png), and [seek after closing](timeline-seek.png). The crash buffer was empty. This visual smoke test does not establish that every stale callback or multi-touch race is handled, and it did not test audible playback, screen-reader speech, other sizes, or physical-device input.

The default Android release cross-check and native build passed. APK assets and v2 signature verified; APK SHA-256 `2698cb89d592939655abb9d8e2e182c85ce78657bf18480a9aadcd988c2f7405`. `run.py` stages only the synthetic book into a disposable emulator. The Moto was not present in ADB. The shared Rust target measured 3.6 GiB after the build.

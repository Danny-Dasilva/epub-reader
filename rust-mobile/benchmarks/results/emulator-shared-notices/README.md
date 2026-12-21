# Compact reader notice area

The reader now gives its status, sleep warning and install notice a single scrollable height budget of one quarter of the visible window. Previously each could independently reserve up to one quarter of the screen. Individual messages and their actions remain in their original order.

On a disposable Android 15 x86_64 emulator using ARM translation at 320 × 640 dp, a synthetic book displayed its [missing-voice message and install action](missing-voice.png) with the book, timeline and player visible. Tapping the action installed Sky and produced the [installation notice while audio was being prepared](install-action.png). The sampled crash buffer was empty. This validates that particular action and layout, not simultaneous long messages, scrolling or dismissal; the sleep-warning combination and a physical phone still need testing. Audio and word timing were not assessed.

The normal Android release check and build, offline Gradle debug build, APK asset verifier, ZIP integrity and signature checks passed. APK SHA-256: `07f3b7d04fe1d473b6728204334c09e2c7ab8a2c9687f4929b74c1749d49d33f`. The existing Cargo target directories were reused. This APK was not installed on the Moto.

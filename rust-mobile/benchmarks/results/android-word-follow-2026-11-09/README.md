# Android word-follow emulator smoke test

On emulator-5580, a [synthetic EPUB](fixture.epub) has 24 sentences in one paragraph taller than the reader viewport. Its saved position was set to the “Violet” sentence near the end. The [initial view](before.png) showed the top of the paragraph; after local Leokani playback began, the [playback view](playing.png) scrolled within the same paragraph and showed a highlighted word near “White.” This demonstrates one actual layout and playback path on an emulator; it is not a measurement of acoustic accuracy or physical-device performance.

In a separate run, a manual swipe while Phonon was loading disabled follow. The [later screenshot](manual.png) shows playback active with “Follow” available; the gesture itself occurred before playback started, so this does not establish a mid-playback gesture result.

The debug APK SHA-256 was `5541aa6bdec6cda50b869a0fba02b7e475464ca187c961096ec68afe1d4a1b92`; fixture SHA-256 was `bf678dd29bcd1878a74038595d7b56ff65f884c1a1008129c4d5afa8c20e7770`. The library JSON and books list were backed up, restored and byte-compared; the temporary book was removed and the original Auto voice selection restored.

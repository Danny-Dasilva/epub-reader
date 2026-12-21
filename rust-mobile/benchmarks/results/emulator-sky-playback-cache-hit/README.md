# Sky playback-generated cache hit

On a disposable Android 15 emulator (720 × 1604, 280 dpi, audio disabled),
the synthetic `../emulator-sky-live/fixture.epub` ran with the bundled Sky
voice and no word-timing model. The last sentence was waiting while an earlier
one was still being prepared. Seeking to the last sentence generated it in
playback; after completion, Play replayed that same sentence.

The diagnostic build's metadata-only [events](events.txt) show a lookup miss
for chapter 0, stored sentence 4 with an unaligned key, a successful insertion
with zero words, then a lookup hit and zero-word cache hit on replay. These
events include no sentence text. This is a single functional test, not a
latency benchmark, audible quality test, acoustic alignment validation or
physical-device test. The model-present-but-failed path was not exercised.

The test used an opt-in `diagnostic-sky-cache` build, APK SHA-256
`dfd1150de4c20a22a7c885b721e8df71d87c8e55b20b029e2c0ce84af152f2ab`.
The default release library was rebuilt afterward, verified to omit the
diagnostic store-log string, and repackaged. Its debug APK SHA-256 is
`7e73cffdfaeb8b7c377a1d4c8cd54d01729d9f5fc0ff042be2e42a86cff1fb52`;
the APK asset verifier passed.

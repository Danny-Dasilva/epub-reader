# Live playback-rate estimate check

A disposable Android emulator with audio disabled ran the release Rust library
with the experimental Android accessibility bridge and a local Leokani model.
The synthetic EPUB fixture is `../emulator-chapter-fence-races/fixture.epub`.
The candidate APK SHA-256 was
`a915c5a801ea3604ef46e770649766d7d196ab13e7c08fbd4294ede63ef3da79`.

- `RateTest.java` changed playback from 1× to 2×, observed the sentence
  position advance from 2 to 3, and confirmed it remained at 3 while paused.
- `WithinSentenceTest.java` resumed playback, sought to visible sentence 2,
  and changed 1× to 2× while the visible sentence remained 2. The screenshots
  show the rough remaining estimate changing from approximately 50s to 24s.
- Both test logs report a pass; the captured Android event buffer contains no
  crash or ANR events.

The screenshots are observations, not a precise timing measurement. Audio
was disabled, so this does not establish audible continuity or word timing
accuracy. This emulator check does not establish physical-device behavior or
full web parity. The accessibility bridge is experimental and off by default.

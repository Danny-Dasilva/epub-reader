# Pinned queue counts with prepared audio

On a disposable Android 15 x86_64 emulator with ARM translation, silent output and a 320 × 640 dp viewport, the three-sentence synthetic Sky chapter was prepared with local Sky and word-timing models. The stopped timeline advanced from [one prepared](prepared-30.png) to [three prepared and retained](prepared-90.png).

Playback was started and paused. The [pinned row](paused.png) showed `2 queued · 0 sent ahead`, and the expanded details, after scrolling, showed [two fully generated and word-timed entries in the playback queue](scrolled.png). The pinned row remained visible while those details scrolled. After resume, the [pinned row showed `0 queued · 1 sent ahead`](resumed.png), while the details showed zero fully generated in the queue and one sentence with audio sent to the player. The sampled crash buffer was empty.

This validates one short, preloaded fixture and two snapshots of the UI; it does not independently inspect the underlying PCM, measure audio or word timing, or cover cancellation, long chapters, screen readers and physical devices. The standard APK used was SHA-256 `bf079d64848d911c232632762d617448d953e10c1cba8b6b52bba09eb00ebae9`; it was not installed on the Moto during this test.

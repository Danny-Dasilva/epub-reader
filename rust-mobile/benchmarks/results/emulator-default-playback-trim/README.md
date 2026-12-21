# Memory trim during playback

A disposable, silent Android 15 x86_64 emulator with ARM translation ran the standard APK (SHA-256 `83337c0acf45986b5e3d45f5ea498e4532d059ed1286dc8581cb5457b7d439e0`) with Sky, precise timing off, 0.5× playback and a synthetic three-sentence chapter. Before playback, the [reader](before.png) showed three sentences retained. The [playing capture](playing.png) showed sentence one and two queued.

The test sent Android `RUNNING_LOW` memory trim during playback. The [next capture](after-trim.png) showed zero retained and two queued; [four seconds later](later.png), playback had advanced to sentence two with one queued. The crash buffer was empty. This is a point-in-time UI and liveness check only; the emulator was silent and it does not prove seamless audio, accurate word timing, cache-read race freedom, other speeds or physical-device performance. The private emulator and ADB server were stopped.

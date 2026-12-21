# Default chapter preparation after a memory trim

A disposable, silent Android 15 x86_64 emulator with ARM translation ran the normal APK (SHA-256 `83337c0acf45986b5e3d45f5ea498e4532d059ed1286dc8581cb5457b7d439e0`), Sky and a synthetic three-sentence chapter with precise timing off. Before the trim, the [reader](before.png) showed all three sentences prepared and retained, and the process held an [unlinked private spool](before-fds.txt).

While playback was stopped, the test sent Android `RUNNING_LOW` memory trim. Four seconds later the [reader](after-trim.png) showed zero retained, two waiting and sentence one preparing. The [descriptor sample](after-fds.txt) showed the original spool gone and a new unlinked spool open. After another 24 seconds, the [reader](repreparing.png) showed one newly retained and the next sentence preparing. The historical prepared count remained three, distinct from the live retained count. The crash buffer was empty. The emulator and private ADB server were shut down.

Two cache-admission, one generation-fence and fifteen sentence-cache host tests passed. This is one synthetic trim while stopped. It does not establish behavior during playback, all cancellation races, storage pressure, audible sound, timing accuracy or physical-device performance. No Moto was connected.

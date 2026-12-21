# Compact timeline with live preparation and queue

A disposable, silent Android 15 emulator with ARM translation used the standard APK `ac3fd9760fd068b087df05d49765690c67391c6c42f623f0d134e28fdceb7af3`, a 320×640 dp viewport, a three-sentence fixture and local Sky and word-timing models. During stopped preparation the timeline showed [one retained, one preparing and one waiting](prepared-30.png), then [all three prepared and retained](prepared-90.png).

After starting and pausing playback, the [pinned row](paused.png) showed two queued and zero sent ahead. With Details open, reading text and player remained visible; after scrolling, the [queue details](queue-details.png) showed two fully generated and two word-timed queue entries. Resuming reached [playback completion](resumed.png), with 100% progress. The sampled crash buffer was empty. The emulator and its private ADB server were stopped.

This is one short, preloaded fixture on a silent emulator. It does not independently verify the queue against PCM, audible sentence transitions, word-boundary accuracy, cancellation, TalkBack, longer chapters or physical-device performance.

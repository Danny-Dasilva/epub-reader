# Sky handoff with precise word timing

On 2026-11-12 a disposable Android 15 x86-64 emulator with ARM translation,
silent output and a 320 × 640 viewport ran release-profile diagnostic APK
SHA-256 `bdbedded07ac02609d6f48d43e4d70d8fc503e5dbff0e74ae1c5204c3bcf1384`.
It used the synthetic parsed [book](book.json), local Sky and eSpeak files,
and the unsigned Android CTC model with SHA-256
`cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3`.
Precise word timing was enabled.

The controller requested Play 25 ms after first-sentence preload synthesis
began. The [trace](events.log) shows completed synthesis and alignment, a
cache hit for the selected sentence with three word timings, and first audio
submission 27.062 seconds after the Play marker. The lock marker reported
zero milliseconds after the handoff. The [recording](playback.mp4) and
[capture](highlight.png) show a word highlight during playback. The sampled
crash buffer was empty; the private emulator and ADB server were stopped.

The recording later shows a wait while the next sentence is prepared. This
silent, instrumented emulator run does not establish seamless sentence
transitions, audible output, human-measured word-boundary accuracy, cancellation
or navigation races, or physical-phone performance. Submission time is not
the time sound was heard.

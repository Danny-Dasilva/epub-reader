# Collapsed timeline summary on a narrow emulator

An isolated Android 35 x86-64 emulator with ARM translation, silent output and
a 320 × 640 viewport ran debug-signed APK SHA-256
`dd07dc77eabb15738897dcef6d61721e1701a14b2ea3703a2f4760c411e3dff4`.
The synthetic 24-sentence book and library index were copied from
[`emulator-submitted-prefix`](../emulator-submitted-prefix/README.md); local
Leokani and eSpeak assets were staged in the emulator's app-private directory.

After stopped preparation, the [collapsed row](stopped.png) displayed
`Sentence 1/24 · 24 prepared`. During silent playback it displayed
[`Sentence 8/24 · 15 queued`](playing.png). With details expanded, the row
showed [`Sentence 19/24 · 5 queued`](expanded.png) and the player remained
visible. A tap near the beginning of the track selected sentence 2 and showed
[`0 queued` while checking saved audio](seek.png). None of these summary
labels was visibly clipped in the captured states. The app process was still
present after the seek and the emulator crash buffer was empty.

This checks a few snapshots and one seek, not count correctness under races,
all screen sizes, screen readers, audio quality, physical-device performance,
or complete reader parity. Queued audio can be partial; prepared-so-far is
historical and is not a promise that all audio remains cached. The emulator
and its private ADB server were shut down after the test.

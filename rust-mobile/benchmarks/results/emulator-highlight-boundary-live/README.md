# Normal playback regression after word-boundary scheduling fix

A disposable silent Android 15 x86-64 emulator with ARM translation ran the
normal APK identified in [the boundary report](../emulator-highlight-boundary-fix/README.md)
with local Leokani/eSpeak assets and a 24-sentence synthetic book. The UI test
observed prepared and queued audio, sought to sentence 12 and observed playback
advance. It emitted its explicit pass marker and `OK (1 test)`; the sampled
crash buffer was empty. This is a playback/queue regression check, not a
measurement of acoustic timing, sound quality or phone performance.

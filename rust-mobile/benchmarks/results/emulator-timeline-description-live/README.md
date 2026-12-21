# Android live timeline accessibility description

On a disposable Android 15 x86-64 emulator, the normal APK SHA-256 `dfbccd4f99dcf0f04a3f27bce01b31908ff21acce543b848be61a8bbad023cd6` ran with local Leokani and eSpeak assets and a 24-sentence synthetic book. The [UI Automator test](../../android-timeline-description/TimelineDescriptionTest.java) started playback and observed the slider's state description `Position 0% · Sentence 1/24. 9 queued · 0 sent ahead`; see [the output](test-result.txt). The crash buffer was empty. A separate [seek check](../emulator-timeline-description-current/test.txt) observed the value and position description update from sentence 1 to 2.

These checks inspect Android accessibility node fields on a silent emulator. They do not verify actual spoken TalkBack announcements, queue accuracy against independent audio instrumentation, auditory continuity or physical-device behavior. Both runs used a private ADB server and disposable data.

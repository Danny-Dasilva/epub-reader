# Visible-sentence skip during playback

A silent Android 35 x86-64 emulator with ARM translation ran experimental Sky
and accessibility APK SHA-256
`7c43852ec9bfd438c5c83e7614a315009335c1030508cab70766ea5285ce7833`.
The synthetic duplicate-heading EPUB was
`../emulator-chapter-fence-races/fixture.epub`; local Leokani and eSpeak assets
were staged in the disposable app.

The [UI Automator test](LiveSkipTest.java) started playback, then invoked a
forward skip from visible sentence 2 to 6. It paused, invoked a backward skip
from 6 to 2, and observed the playback control return to the playing state.
The [runner output](test-result.txt) records the checks, and the later
[screen](after.png) shows playing with a word highlight. The sampled
[event buffer](events.txt) contained no crash or ANR.

This is one synthetic run using accessibility actions, with emulator audio
disabled. It does not establish audible continuity, acoustic highlight
accuracy, touch gestures, rapid repeated seeks, other voices or physical-device
behavior. The candidate was not installed on the Moto.

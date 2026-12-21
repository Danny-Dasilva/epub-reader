# Timeline summary accessibility node

An isolated Android 35 x86-64 emulator with ARM translation and silent output
ran the opt-in `experimental-android-a11y` build, APK SHA-256
`b3737aa5277200912e7630fd795b329c49553e644e9ce4c7122c69197bb00d7c`.
The synthetic book and local voice assets match the
[collapsed summary test](../emulator-collapsed-queue/README.md).

Android UI Automator exposed the details button as
`Sentence 1/24 · 4 prepared. Expand chapter statistics` during stopped
preparation ([tree](stopped.xml)). After seeking and pausing it exposed
`Sentence 1/24 · 23 queued. Expand chapter statistics`
([tree](paused2.xml)). The dumper could not reach an idle state while audio
was actively playing, so no live-playback tree was captured. A later completed
state is in [paused.xml](paused.xml).

This validates node labels in the experimental bridge, not spoken TalkBack,
action delivery, live announcements, timing, physical-device behavior or
accessibility of the rest of the app. The bridge remains disabled by default.
The emulator and its private ADB server were shut down after the test.

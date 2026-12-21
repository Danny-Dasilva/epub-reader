# Chapter details expanded state

On 2026-11-12 a silent Android 15 x86-64 emulator with ARM translation and
KVM ran the opt-in `experimental-android-a11y` APK SHA-256
`3325a8b99a2f45577e91291933bd58a55f246fd0023b4da0cb660a8bd341f85d`.
The synthetic EPUB was `../emulator-search-pages/fixture.epub`; no speech
model was installed.

The [UI Automator test](ExpandedTest.java) read the chapter-details node's
Android state description, activated the control, and observed
`Collapsed → Expanded → Collapsed`. The test used the existing
`../emulator-timeline-a11y/RepetitiveTest.java` compatibility shim for the
emulator's legacy runner.

This checks node metadata and activation on Android 15, not spoken TalkBack,
other expandable controls, event delivery, Android 10 or older, lifecycle
races, playback, or physical-device behavior. The bridge remains off by default
and this APK was not installed on the Moto. The standard APK was restored.

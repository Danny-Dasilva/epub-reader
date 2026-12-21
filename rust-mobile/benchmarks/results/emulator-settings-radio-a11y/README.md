# Settings accessibility semantics

On 2026-11-12 a disposable Android 15 x86-64 emulator with ARM translation
ran experimental accessibility APK SHA-256
`58f9107772c48dd1140ff048f71d25994b2df8f6af683b13ac5b6290e5967a1e`.
The [UI Automator test](SettingsRadioTest.java) found the 1× and 1.05×
generation-speed choices as checkable, clickable Android radio buttons. It
selected 1×, verified both checked states, restored 1.05×, and verified that
the text-size buttons exposed click actions. The corrected invocation's
[output](action-test-success.txt) records the result.

Two earlier launcher attempts did not run the test: one lacked Android's test
framework classes and one passed a jar path as a standalone argument. A
subsequent manual invocation before the jar was copied caused the test
launcher process to crash with a class-not-found error; the captured
[crash log](crash-log.txt) is that launcher error, not evidence of an app
crash. The passing invocation supplied the test jar and framework jars on its
classpath. A sampled screen shows the [settings layout](settings-scroll2.png).

The app's normal build still disables the experimental accessibility bridge.
This check does not establish spoken TalkBack use, all newly labelled controls,
screen-reader navigation order, lifecycle safety, or physical-device behavior.
The private emulator and ADB server were stopped afterward.

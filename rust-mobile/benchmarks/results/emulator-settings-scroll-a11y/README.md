# Accessible settings scrolling

On 2026-11-12 a disposable Android 15 x86-64 emulator with ARM translation and
a 320 × 640 viewport ran experimental accessibility APK SHA-256
`dcc94e03c52869926333476fcd8f9ed7a02e5baaf1c11b649634bc799155f71c`.
The [UI Automator test](SettingsScrollTest.java) started with the voice controls
visible, invoked Android's forward scroll action on the Settings options
container, verified that the 1.05× generation-speed control was within the
viewport, then invoked backward scroll and verified the voice control was back
in view. The [output](test-result.txt) records node bounds and the passing
result; the sampled crash buffer was empty.

The test used an opt-in accessibility bridge. The normal Android build still
has that bridge disabled. This test does not establish spoken TalkBack behavior,
focus traversal, multiple screen sizes, repeated boundary actions, lifecycle
safety, audio, or physical-device behavior. The private emulator and ADB
server were stopped afterward.

# Chapter navigation accessibility at boundaries

A silent Android 35 x86-64 emulator with ARM translation ran experimental Sky
and accessibility APK SHA-256
`f9820995001f35ee5def5f94f9a481675fb1df21bfeeb10ae74500b69c746947`.
The synthetic two-chapter EPUB was
`../emulator-chapter-fence-races/fixture.epub`; no voice was installed.

The [UI Automator test](BoundaryTest.java) observed Previous disabled and Next
enabled on the first chapter, activated Next, then observed those states
reversed. It activated Previous and saw the original states return. Disabled
buttons were non-clickable and rejected a click action. The
[test output](test-result.txt) records the checks, and [the final screen](after.png)
shows the first chapter. The sampled [event buffer](events.txt) contained no
crash or ANR events.

This checks Android node metadata and actions for two controls on one synthetic
book. It does not establish spoken TalkBack behavior, other controls, rapid
navigation, playback or physical-device behavior. The accessibility bridge
remains disabled by default, and the candidate was not installed on the Moto.

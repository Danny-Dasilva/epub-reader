# Android accessibility button metadata

An isolated silent Android 35 x86-64 emulator with ARM translation ran
experimental Sky and accessibility APK SHA-256
`f7415de0b653b5465a94bd8f8be323d987cbe9e44cd1829ca46a46df47ab1aca`.
The synthetic EPUB was `../emulator-chapter-fence-races/fixture.epub`; no
voice was installed.

The [UI Automator test](ButtonTest.java) found the skip-forward button with
`clickable=true`, invoked its click action, and observed the chapter slider
move from 1 to 5. The [test output](test-result.txt) records the pass; the
[hierarchy](tree.xml) and [resulting screen](after.png) are also captured.
The sampled [event buffer](events.txt) contained no crash or ANR.

The unavailable Previous chapter button was non-clickable but still reported
`enabled=true`, so disabled-state semantics remain incorrect. This checks one
button and Android accessibility action delivery, not spoken TalkBack, other
controls, lifecycle, playback, sound, or a physical device. The accessibility
bridge remains disabled in the standard build, and this candidate was not
installed on the Moto.

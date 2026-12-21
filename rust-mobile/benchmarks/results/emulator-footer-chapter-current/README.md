# Current Android footer chapter controls

The normal debug APK (`66bf928170854b6a29c8c2f62a2638977919ec860099cbd5ad6598b97a4bcb7a`) ran in a disposable silent Android 15 x86-64 emulator with ARM translation and a synthetic two-chapter book. The [existing UI Automator test](../emulator-player-controls-a11y/PlayerControlsTest.java) used accessibility actions to navigate to the second chapter and back, changed playback speed, and exercised both skip controls. The [test output](test-result.txt) contains its success message and the crash buffer was empty.

The first attempt [aborted](runner-aborted.txt) because its old test JAR lacked `android.test.RepetitiveTest`; despite that, the legacy runner printed `OK (1 test)`. The rerun used a JAR built with the existing shim, and the harness now requires the test's explicit success message and rejects aborted runs.

Eight host chapter-seek tests cover the new book/chapter/panel guard. The emulator test checks ordinary accessibility actions; it does not exercise a retained stale callback, spoken TalkBack, audible output, physical touch, or the disconnected Moto. The [script](run.py) uses the staged SDK and models and `/tmp/narrator-footer-current/PlayerControlsTest.jar`, built from the linked Java source and `../emulator-timeline-a11y/RepetitiveTest.java` with SDK 36 `javac` and `d8`. It uses a private ADB server and disposable AVD.

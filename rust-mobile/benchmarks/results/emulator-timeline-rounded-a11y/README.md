# Timeline progress and toggle check

A disposable Android 35 x86-64 emulator with ARM translation, 1080 × 1920
at 420 dpi, and audio disabled ran the default-feature candidate plus the
experimental Android accessibility bridge. APK SHA-256:
`b8c53548248879ddfb8d08d2aecda490c5feb72b1374e515ddc5bf9b2948eca4`.

The [test](TimelineTest.java) activated the statistics toggle by its expand and
collapse action labels, then used the accessible slider to select sentence 7
of 9 in `../emulator-chapter-fence-races/fixture.epub`. Both actions were
accepted and the test passed. The [seek screenshot](seek.png) shows 67%
chapter progress; the [expanded screenshot](expanded.png) captures the
statistics panel. The Android event buffer contained no crash or ANR entries.

No voice model was installed: the expected missing-model message appeared
after seeking. This check does not validate audio, queue/loading states,
TalkBack speech, the Android expanded property, physical-device behavior or
full web parity. The accessibility bridge remains off in the standard build.

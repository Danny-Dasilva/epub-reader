# Android sentence-navigation lookup

Adjacent sentence navigation, media-command bursts and chapter-sleep resume
previously built a `Vec` containing every chapter's sentence count before
traversing. They now fetch lengths as needed, so a within-chapter move uses
one chapter-length lookup and allocates no chapter-count vector. Cross-chapter
moves still skip empty and non-linear supplementary chapters according to the
existing narration rules.

Ten host navigation tests passed, including comparison with the previous
per-sentence traversal over chapter and heading combinations, stale and empty
positions, a million-sentence supplementary chapter, and a million-chapter
fixture that reads only the current chapter for an in-chapter move. Three
media-command tests and the 56-test timeline suite also passed.

The normal APK `a7006600de2c94e2db9e8556d01aef263922acbaea48c871fc1dd830d92192b4`
passed asset and v2 signature checks. A silent Android 15 x86-64 emulator with
ARM translation passed [next and previous navigation across a 5,000-sentence
supplementary chapter](test-result.txt); a separate [active-playback test](../emulator-lazy-navigation-active/test-result.txt)
used a visible touch to navigate while playback was running. Both crash buffers
were empty. These tests do not measure phone latency, audible playback, every
media-command path, or full app parity. The Moto was not connected.

`run.py` uses the fixture and test JAR from the earlier
`emulator-fast-sentence-navigation` experiment. The separate active test uses
the fixture and JAR identified in `emulator-lazy-navigation-active/run.py`.

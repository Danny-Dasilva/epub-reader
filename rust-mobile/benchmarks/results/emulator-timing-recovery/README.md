# Word-timing recovery from the reader

A disposable Android 35 x86-64 emulator with ARM translation and disabled
audio ran the normal default-feature candidate at 1080 × 1920 / 420 dpi. APK
SHA-256: `cef9efb15bccef6ea88db6889d42ce021363f301f2962c8aef5231e84e6fb026`.
The synthetic EPUB from `../emulator-sky-live/fixture.epub` and local Sky and
eSpeak assets were seeded, while the timing model was absent.

The stopped reader displayed the chapter-preparation warning and a
[Download word timing action](prompt.png). Tapping it downloaded the model;
the reader then [reported it ready](state.png) and
[resumed chapter preparation](preparing.png), showing two prepared and
retained sentences. Installed graph and vocabulary SHA-256 values were
`cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3`
and `4178db26b3c7570f6a47f14ac6a1c7b32950b8c2800fb097287e53776934f1c5`.
A subsequent silent playback reached [sentence 2 of 4](word.png). The
captured event buffer contained no crash or ANR.

The download finished before cancellation could be exercised. This test did
not capture a word highlight or verify timing accuracy, audible output, the
in-playback install/restart path, full playback, or physical-device behavior.

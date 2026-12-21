# Leokani retained-prefix gap

A disposable Android 15 x86_64 translated emulator ran the diagnostic APK from the [retained-prefix handoff test](../emulator-leokani-prefix-handoff/README.md). A synthetic four-sentence chapter put “It has 2.5 meters.” between two longer sentences. The local eSpeak frontend could not safely map all word provenance for that sentence, so stopped preparation left it unavailable for the complete-timing cache.

The controller requested Play after preparation of sentence 3 began. The [trace](gap/events.log) shows no prefix handoff: playback reused sentence 1, and the later sentence missed the cache after the preloader was cancelled. During playback, [sentence 2 displayed the incomplete-highlighting warning](gap/transition-02.png), and the reader then [advanced to sentence 3 with a word highlight](gap/transition-03.png). The crash log was empty. This verifies one real cache-gap fallback and visible warning; it does not independently verify the cache's contents, audible continuity or the acoustic accuracy of the displayed marks.

`run.py` uses `NARRATOR_HANDOFF_VARIANT=gap` and `NARRATOR_HANDOFF_APK=/path/to/diagnostic.apk`; the tested APK SHA-256 was `ec10de4441d24ed9f3367ea761be7fd05a645858d60d07db6eba41faaac7eb89`. The emulator and its private ADB server were removed after the run. This is a silent emulator test, not a physical-device result.

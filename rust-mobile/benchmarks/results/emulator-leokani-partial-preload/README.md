# Retained partial Leokani word timing

A disposable silent Android 15 x86_64 translated emulator used a four-sentence fixture containing “It has 2.5 meters, the lighthouse shines.” The [diagnostic trace](transition/events.log) shows sentence 2 reused from the cache with three word ranges. The reader displayed the [incomplete-highlighting warning](transition/transition-03.png), then highlighted the verified word [“shines”](transition/transition-04.png). The crash buffer was empty. Host model checks identified the three returned words as “the”, “lighthouse” and “shines”, and verified that mapping did not change the PCM for the same phonemes.

This is one partial-mapping case, not independent acoustic alignment, a listening test or proof of all cache races. `run.py` accepts `NARRATOR_HANDOFF_VARIANT=transition` and `NARRATOR_HANDOFF_APK` for the diagnostic APK identified in the [untimed preload report](../emulator-leokani-untimed-preload/README.md).

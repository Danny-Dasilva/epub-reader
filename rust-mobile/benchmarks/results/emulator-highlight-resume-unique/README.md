# Android highlight after pause: distinct sentences

A disposable silent Android 15 x86-64 emulator with ARM translation ran the normal APK SHA-256 `482cb28cb82ab213d12f3940644420208731366a36bb305e0f890127d1019ce2`. It used local Leokani and the [distinct-sentence synthetic book](../emulator-highlight-unique-fixture/generate.py). The [paused capture](paused-1.png) shows sentence 5, “A gentle breeze crosses the harbor,” underlined and “harbor” marked. The [last resumed capture](resumed-15.png) shows sentence 9, “A quiet boat returns to the harbor,” underlined and “quiet” marked. This resolves the earlier ambiguity caused by identical repeated sentences and auto-scroll.

Android's media session reported `PAUSED` at 11,106 ms and later `PLAYING` at 20,241 ms. Reading-area crops `(0, 60, 320, 330)` of `paused-1.png` and `paused-2.png`, captured approximately three seconds apart after settling, were pixel-identical. Sixteen resumed frames were sampled at 0.5-second intervals plus screenshot overhead. The crash buffer was empty.

This is a visual and media-state smoke test. The emulator was silent; it does not establish acoustic word-boundary accuracy, natural sentence transitions, paint timing or physical-device behavior. The Moto was absent from ADB. `run.py` creates and removes an isolated emulator and stages the named fixture and models.

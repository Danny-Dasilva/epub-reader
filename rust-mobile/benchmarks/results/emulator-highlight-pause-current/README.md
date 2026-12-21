# Android word highlight across pause and resume

A disposable, silent Android 15 x86-64 emulator with ARM translation ran the normal APK SHA-256 `482cb28cb82ab213d12f3940644420208731366a36bb305e0f890127d1019ce2`, local Leokani and the existing 16-sentence repeated multiword fixture. Android reported `PAUSED` at 11,718 ms and later `PLAYING` at 17,861 ms. The reading-area crops of [paused-1](paused-1.png) and [paused-2](paused-2.png), captured approximately three seconds apart after the pause settled, were pixel-identical. The purple word mark was visible on “ocean”. The crash buffer was empty.

A [second capture](../emulator-highlight-resume-trace/) sampled multiple frames after resuming and observed the purple underline at different vertical positions. Because the text repeats, scrolling can return different sentences to the same screen position; a [distinct-sentence fixture](../emulator-highlight-unique-fixture/) is used in a follow-up run to disambiguate them.

The emulator had audio output disabled. These snapshots do not establish word-boundary accuracy against sound, transition smoothness, clock calibration or real-phone behavior. The Moto was absent from ADB. `run.py` creates and removes a private emulator and stages the existing fixture and models.

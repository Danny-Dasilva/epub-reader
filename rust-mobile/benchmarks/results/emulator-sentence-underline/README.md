# Android active-sentence underline

The default Android reader uses `#a855f7` for the dark-theme active-sentence underline, matching the original web accent and improving its contrast against the reading surface. Word highlight colors and authored underline priority are unchanged. The other reading palettes retain their previous underline colors. The standalone theme suite passed five tests, including the dark accent and contrast check.

A disposable Android 15 x86_64 emulator with ARM translation used the standard APK and local Leokani model. [candidate/frame-03.png](candidate/frame-03.png) shows the brighter underline, word mark and queued sentences during playback; the crash log was empty. The emulator was silent, and this single viewport does not establish audio timing, other themes, touch behavior or Moto rendering. The Moto was absent from ADB.

The debug-signed APK passed asset checks and v2 signature verification; SHA-256 `269bdc4aef7c4de5c118594a81cea7a7c7eeebffeb4cfacff9da7fccf68c1903`. `run.py` reuses the synthetic fixture from `../emulator-contextual-it/` and creates a disposable emulator.

# Appearance confirmation during Phonon playback

On a uniquely created disposable Android 15/API 35 x86-64 emulator with ARM64
translation, software graphics and disabled audio, the normal-feature debug APK
SHA-256 `5684b4d66319d3bdc0de003b19d6bc9ca68c243644a7c1eda2f527de1000039e`
was installed and its installed bytes were hash-verified. The emulator had its
own AVD and app data; no existing emulator or backup was used.

The app imported an existing [synthetic web backup](../android-import-appearance-open-book-2026-11-09/fixture.json),
which provided a book and Sepia/26 imported appearance. The local Phonon model
was staged into the disposable app, but no CTC aligner was installed. The
sampled [before image](before.png) shows Phonon playback (`Pause`) and the
**global missing-aligner warning**. Tapping the imported-appearance action
changed the synthetic reader to Sepia/26 while playback continued and the same
warning remained visible in the [immediate image](after.png) and [later image](later.png).
The latter shows progress to a subsequent synthetic sentence. The disposable
[settings XML](settings.xml) records the selected appearance.

This is one global-warning sample; it does not exercise a per-sentence warning,
warning arrival after the confirmation, a warning-free two-second expiry, or
physical-device playback. The 320×640 compact screenshots also show the warning
text overlapping the boundary between reader content and settings; their
legibility should not be taken as evidence for other screen sizes. Audio was
disabled, so no speech quality or acoustic-timing inference is possible.

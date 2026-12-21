# Imported appearance on a disposable emulator

On a newly created, empty API 35 x86-64 emulator with ARM64 translation, the
normal-feature debug APK SHA-256
`33f3ac856523fbc159cdb8b14b0791c30253c5b5e52e1dd08982db06d993f47d`
was installed after the Android native-asset verifier passed. The emulator used
software-rendered host graphics and disabled audio. Its AVD and data were
separate from all existing emulators and were removed after the test.

A [synthetic web backup](synthetic-backup.json) with **no books**, theme
`sepia`, and text size 22 (SHA-256
`b6301f6005b96a03a658e341d5fd27d1c2a72481ad2675cbb44a9c50d2a59e25`)
was selected through the Android file picker. The initial screen showed Dark
and text 18 ([initial](initial.png)). After import, the screen still showed
Dark/18 while offering `Apply imported appearance: sepia, text 22`
([after import](after-import.png)); there was no settings XML before the
explicit action. Tapping that action changed the rendered theme and controls
to Sepia/22 ([applied](applied.png)), and the settings XML contained
`reading_theme=sepia` and `reading_text_size=22`. After force-stopping and
relaunching the app, the settings XML and screen still showed Sepia/22
([after restart](restarted.png)). No existing emulator data or backups were
accessed.

This is one synthetic interaction on an emulator, not physical-device,
playback, accessibility, or performance validation. The backup has no books;
this does not test open-book text remeasurement, reading position, missing or
invalid fields at runtime, or legacy real-library migration. Earlier host and
browser checks are described in the [appearance report](../android-import-appearance-2026-11-09/).

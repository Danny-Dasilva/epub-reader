# Timing-model install during playback

A disposable Android 35 x86-64 emulator with ARM translation and audio
disabled ran a default-feature build (APK SHA-256 `36a115a4fa5c835509c0b10ff8ee956bbe5b7f34434764fe2ad6c5c606ebd8dc`), using
`../emulator-chapter-fence-races/fixture.epub` and local Sky and eSpeak files.
The timing model was initially absent.

The reader [showed the missing-model action during playback](started.png).
After activating it, the timing-model files appeared in app-private storage
and the [restart action and completion message](result.png) appeared. Tapping
the action produced the [loading voice state](restart-state.png). The emulator
then shut down and its ADB transport went offline before playback or word
highlighting could be observed. The emulator process exited with code 0; the
available output did not establish why it stopped. No event buffer was
collected after the shutdown.

This is an incomplete silent emulator test. It does not establish that the
new model was used, that highlights aligned with speech, or that any failure
would occur on a physical device. The captured build predates the follow-up
wording correction described in the parity worklist.

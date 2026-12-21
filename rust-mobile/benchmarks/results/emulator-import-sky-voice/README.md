# Imported web voice selection

The web export's `epub-reader-tts.state.currentVoice` is recognized only when
it is `sky-v3`, the matching Android Sky model. Android offers an explicit
settings action to select it through the existing voice-switch path. Unknown,
legacy, missing and malformed voice IDs remain unapplied. Selection does not
download the voice files. A build without the Sky feature does not offer the
action.

The Android release build and no-default-features check passed. The library
suite passed 27 unit tests and six integration tests; a browser-generated
backup integration test remained ignored. This included the restored markup
test, which now checks heading levels alongside the other row properties.
The normal APK passed staged-asset and v2 signature verification (SHA-256
`f76cbbaf8c6ecd26147801c15f4fb5501561772d2aa912afe03b264f41051b49`).

A disposable Android 15 x86-64 emulator using ARM translation and disabled
audio staged a synthetic library with the saved web preferences. The
[accessibility test](ImportedSettingsTest.java) checked that a stale action
after closing settings did not select Sky, then selected it through a fresh
action. It also rechecked the earlier appearance, follow and playback setting
actions. See [output](current/test-result.txt); the crash buffer was empty.
This does not exercise the real backup picker, a downloaded Sky voice, changing
voice during active audio, spoken TalkBack, or a physical device. The Moto was
not connected.

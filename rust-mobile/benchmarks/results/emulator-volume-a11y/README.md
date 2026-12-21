# Volume slider accessibility smoke test

An isolated Android 35 x86-64 software emulator with ARM translation and silent
output ran the experimental accessibility and Sky build, APK SHA-256
`537617fdfff4c911f6a8b6e53049923cac12fe0724b8686bf32a47ad981d2d4f`.
No voice model was installed. In the library settings sheet the
[UI Automator test](VolumeTest.java) found the Volume slider and its range and
actions, set 42% (rounded to 40%), and observed forward and backward actions
move its value 40 → 45 → 40. The [runner output](test-result.txt) records a
successful test; [the final screen](after.png) shows the settings sheet.
The sampled Android event buffer contained no crash or ANR event.

This validates Android node actions in this emulator, not spoken TalkBack,
touch gestures, audible volume changes, playback, lifecycle or a physical
device. The accessibility bridge is still disabled by default. The APK was
not installed on the Moto. The previous generated APK and native library were
restored after packaging, and the emulator and its copied Gradle cache were
temporary shared-memory artifacts.

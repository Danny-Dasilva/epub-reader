# Settings switch accessibility

A silent Android 35 x86-64 emulator with ARM translation ran experimental Sky
and accessibility APK SHA-256
`7c43852ec9bfd438c5c83e7614a315009335c1030508cab70766ea5285ce7833`.
The app had an empty library and no voice model.

The [UI Automator test](SwitchTest.java) found Follow current sentence,
Continue in background and Precise word timing as checkable, clickable
Android toggle controls. It activated each switch, observed its checked state
change, then restored it. The [output](test-result.txt) records the checks;
the [saved settings](settings.xml) match the restored states, and the
[screenshot](after.png) shows the sheet. The sampled [event buffer](events.txt)
contained no crash or ANR.

This checks node state and actions in an idle emulator. It does not test spoken
TalkBack, playback, active voice downloads, lifecycle or a physical device. The
accessibility bridge remains disabled by default, and this APK was not
installed on the Moto.

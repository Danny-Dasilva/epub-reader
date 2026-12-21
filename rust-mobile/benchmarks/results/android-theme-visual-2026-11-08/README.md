# Android reader themes: emulator visual check

On an Android 15 x86-64 emulator running the translated ARM64 debug app, a
manual check cycled Dark, Sepia and Light, changed text size from 18 to 20,
and force-stopped and relaunched the app. Light and size 20 persisted, the
reader text visibly reflowed, and an active word was legible in the captured
[Light screenshot](light-highlight.png). This does not establish highlight
timing or acoustic accuracy. The test book advanced during playback and a
pronunciation-mapping-unavailable warning appeared.

The initial visual check found white system icons hard to see on pale themes.
After the system-bar appearance fix, a second emulator check found light icons
in [Dark](bars-dark.png), dark icons in [Sepia](bars-sepia.png) and
[Light](bars-light.png), and the Light icons remained dark after
[restart](bars-light-restart.png). Dark and text size 18 were restored.

Palette tests also check static text, button and active-highlight contrast,
including the initial animated highlight opacity. These screenshots do not
validate physical devices, OEM system bars, accessibility, rendering during
rapid theme changes, or the sound and timing of narration.

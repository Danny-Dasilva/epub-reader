# Chapter timer at different playback speeds

A silent Android 35 emulator with ARM translation, Leokani and the synthetic
two-chapter EPUB from `emulator-default-chapter-timer` ran the normal APK
`a22f5f5e64ff7b7ac4757fedc79080e68b189b07d9147372be2c2eb7155b53df`.

With the chapter timer armed before playback at [2×](armed-2x.png), the
reader [paused at the end of chapter one](paused-2x.png). With the same timer
armed on the [final chapter at 0.5×](armed-final.png), playback reached
[book completion](final-complete.png), and settings showed the
[timer off](final-off.png). A separate 0.5× first-chapter run also
[paused at its boundary](paused-half.png); the [event log](events.txt)
records the two first-chapter fence expiries.

These are individual audio-disabled emulator runs. They do not establish
audible timing, route or lifecycle behavior, all speeds, late arming, or
physical-device reliability. The APK was not reinstalled on the Moto for this
test; it is the build installed in the preceding validation.

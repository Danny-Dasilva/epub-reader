# Search clear control

An audio-disabled Android 35 emulator at 720 × 1604 and 280 dpi used the
synthetic twelve-chapter EPUB from `emulator-settings-chapters`. A completed
search showed [12 results](results.png); Clear emptied the field and removed
the results while keeping the [keyboard open](cleared.png). A replacement query
could be typed without another field tap and produced [new results](replacement.png).
After Find hid the keyboard, Clear emptied the query and [reopened the keyboard](refocused.png).
A quick-clear attempt also remained [empty](quick-clear.png); it does not prove
that a search was actively running at the exact time of clearing.

The Android build, APK archive and v2 signature checks passed. Experimental Sky
APK SHA-256 `f8e848092b2e745c5e6cd963a291a1e7994940cb415a04f475cf0e709f0f9e91`
was installed on the dozing Moto without clearing data or launching it. Narrow
landscape layouts, screen readers, physical-device keyboard behavior, slow
in-flight searches and audio playback were not tested.

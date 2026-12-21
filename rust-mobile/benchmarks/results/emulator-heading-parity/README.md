# Android chapter heading check

The normal Android APK (SHA-256 `dfbccd4f99dcf0f04a3f27bce01b31908ff21acce543b848be61a8bbad023cd6`) was installed on an Android 35 x86_64 emulator at 360 × 640 and 160 dpi. The test library contains a synthetic title followed by the same real EPUB heading and a body paragraph. `reader.png` shows the chapter count, one centered heading and the paragraph. The title in the navigation bar remains visible as intended.

The `android_reading_layout` test suite also checks that the real heading keeps its original sentence range and offset, and that a leading image or an ambiguous larger heading block prevents the merge. All 20 tests passed. This screenshot does not establish audio synchronization or exercise tapping the heading on a physical device. No Moto phone was connected to ADB during this check.

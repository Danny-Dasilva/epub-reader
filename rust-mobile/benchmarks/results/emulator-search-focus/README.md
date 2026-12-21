# Search focus and Back check

An audio-disabled Android 35 emulator at 720 × 1604 and 280 dpi opened the
synthetic twelve-chapter EPUB from `emulator-settings-chapters`. Opening search
focused the field and displayed the [keyboard](focused.png). Typing without
another field tap produced [12 highlighted results](results.png). Android
Back closed search while the keyboard was visible; [reopening](reopened.png)
showed an empty field. Back also closed search after Find hid the keyboard
([result](back-hidden.png)). Selecting a result closed search and selected the
sentence ([result](selected.png)); no speech model was installed, so playback
could not start.

The Android build, APK archive and v2 signature checks passed. Experimental Sky
APK SHA-256 `32bbae904f31649b7943a53746ffaf99a5fc497966c96e11f0e8c23e250b800d`
was installed on the dozing Moto without clearing data or launching it. The
first Back closes search rather than only hiding the IME. Predictive Back,
landscape, accessibility, physical-device keyboard behavior and playback from
the selected result were not tested.

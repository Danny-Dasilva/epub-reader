# Settings switch check

An audio-disabled Android 35 emulator at 720 × 1604 and 280 dpi displayed the
new switches for precise word timing, background playback and auto-scroll in
[dark](before.png). The switches were toggled, with an incidental theme change
to sepia; the resulting [states](after.png) remained visible after a
[force-stop and restart](restarted.png). This validates the displayed values in
the library settings, not the effects on audio playback or scrolling.

Four host theme tests include switch-thumb contrast checks. The Android build,
APK archive and v2 signature checks passed. Experimental Sky APK SHA-256
`3e5c9ce320997aa18d1fd4c856a4669f8388813c74972b2506ba2d227f3a374e`
was installed on the dozing Moto without clearing data or launching it.
Light-theme rendering, accessibility semantics, playback, device gestures and
screen-reader operation were not tested.

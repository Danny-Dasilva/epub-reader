# Settings web-order check

A disposable audio-disabled Android 35 emulator at 720 × 1604 and 280 dpi
opened library settings. The first build showed that switches sat between the
section title and label ([top](top.png)). Its three switches were toggled
([states](toggled-before-fix.png)). The layout was corrected so switches align
with their labels. After an app update, the corrected experimental-Sky build
retained the three displayed states ([revised](revised-persisted.png)); turning
follow back on exposed the position controls ([follow on](revised-follow-on.png)).

The final build's ARM64 release build, APK archive and v2 signature checks
passed. APK SHA-256 `1cf756d617e6d2fb0fca3da5b84c2ee9b079b8a08680cec490c82ef08afd7eb5`
was installed on the dozing Moto with data retained, without opening the app.
The emulator used no book and no audio. Playback effects, chapter navigation,
scrolling through every setting, other themes, large text, screen readers,
physical-device interaction and full web parity remain unverified.

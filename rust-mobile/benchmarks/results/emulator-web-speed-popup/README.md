# Web-style speed popup

The Android speed selector now uses a vertical, descending popup above the player, like the web control. It has outside-tap and Back dismissal, and guards timeline and sentence handlers while open.

A silent software Android 35 emulator showed all six options in descending order ([open](open.png)). Tapping the timeline outside the popup dismissed it while the chapter remained at sentence 1 of 4 ([dismiss](dismiss.png)). Selecting 1.5× closed the popup and updated the player and rough time estimate ([selected](selected.png)). At 320 dp all options remained visible ([narrow](narrow.png)), and Android Back closed the visibly open popup without leaving the reader ([back](back.png)). The synthetic EPUB was staged in the empty app-private library because shared storage was unavailable in this fresh emulator; import was not tested here. Android system apps displayed not-responding dialogs during first boot and later recovered.

Android release build, APK ZIP and signature checks passed. APK SHA-256 `9514c5ce1e5356a36daba10edf6185a88947b80b7ec8fa87173f18d34b5977a1` was installed on the dozing Moto without clearing data or opening the app. Physical-device interaction, playback while changing speed, accessibility, landscape and other themes remain unverified. This does not establish complete parity.

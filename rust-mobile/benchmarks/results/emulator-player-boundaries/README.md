# Player chapter boundary states

The previous and next chapter controls now use the theme's muted text color
and have no click handler at their respective book boundaries. Player controls
also have GPUI roles and descriptive labels; these are not yet sufficient to
provide Android screen-reader access.

On a silent Android 35 emulator with ARM translation and the two-chapter EPUB
from `emulator-default-chapter-timer`, the [first chapter](first.png) showed a
muted previous control and a [tap on it](first-tap.png) stayed on that chapter.
Next opened the [last chapter](last.png), whose [next control did nothing](last-tap.png);
previous returned to [chapter one](back.png). A [320 dp width](narrow.png)
still displayed the player. No voice model was staged.

Android's [UIAutomator hierarchy](android-tree.xml) exposed the app's root
view but no GPUI control nodes or labels. This is a substantive accessibility
gap: the GPUI semantics added here are not evidence that TalkBack can find or
activate these controls. Screen-reader support, physical-device rendering,
other themes and complete web parity remain unverified.

The Android release check and build passed with Rust 1.97.1. APK SHA-256
`31807f619019f539748b903caa57bd9c82d7867cd91f530a866e2b1181dbcab7`
passed ZIP and v2 signature checks and was installed on the dozing Moto
without clearing data or opening it.

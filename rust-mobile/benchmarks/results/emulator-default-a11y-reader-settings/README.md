# Default Android reader and settings accessibility actions

A disposable, silent Android 15 x86_64 emulator with ARM translation ran the standard APK (SHA-256 `571da8fd188c1d332d55138311b7850cd7cdc5444782e551d66651562c07a713`) and a synthetic ten-paragraph book without a voice model. Android UI Automator found the Books and Search header controls clickable, scrolled the book forward to the third paragraph and back to its initial position. Its [test output](ReadingScrollTest.txt) records the observed bounds.

After opening Settings, a second accessibility test scrolled from the voice control to the generation-speed control and back. Its [output](SettingsScrollTest.txt) records bounds and a passing result. The sampled crash buffer was empty. The emulator and private ADB server were stopped.

These checks exercise Android accessibility node actions in one small emulator viewport. They do not establish spoken TalkBack traversal, all controls, playback or follow behavior, lifecycle, performance, audio or physical-device behavior. The test programs are `../emulator-reading-scroll-a11y/ReadingScrollTest.java` and `../emulator-settings-scroll-a11y/SettingsScrollTest.java`.

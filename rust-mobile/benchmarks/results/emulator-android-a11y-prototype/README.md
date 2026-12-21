# Android accessibility adapter prototype

The opt-in `experimental-android-a11y` feature connects GPUI's existing AccessKit tree to Android through AccessKit's injecting adapter. It is not enabled in the normal app. This is an experiment, not a claim of TalkBack support or web parity.

On a disposable 720 × 1604 emulator with TalkBack enabled, a synthetic book produced the attached UI Automator hierarchy. Reader text and the seven footer control labels were present, with footer bounds at y=1485–1569. Earlier the tree was empty with the standard build. A first prototype crashed when an accessibility service disconnected while an event was being sent; the vendored adapter contains a narrow defensive patch. The patched process survived the observed service transitions and hierarchy dumps, but this is not a comprehensive lifecycle test.

The tested APK SHA-256 was `82c84bf7d67986bbab19d0e015bc2eb8ccaca94a1bfe0c7d09cc86f0fee8c924`. It was installed only on the disposable emulator. UI Automator reports the footer buttons as `clickable=false`; the adapter may expose actions separately, but action delivery has not been validated. Disabled chapter controls were reported as enabled. TalkBack navigation and activation, all other screens, lifecycle races, screen rotation, and physical devices remain unverified. Do not enable or deploy this feature until these are resolved.

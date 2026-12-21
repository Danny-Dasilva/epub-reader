# Generation-speed default on a narrow emulator

On 2026-11-12, a disposable Android 15 x86-64 emulator with ARM translation,
silent output and a 320 × 640 viewport ran debug-signed APK SHA-256
`00e3e93d2c9ced2fe45335a2bc0e716035e8d89bd3236a599211b231833ff86b`.
A synthetic parsed book was staged in a fresh app installation. The settings
sheet showed 1.05× selected and all six generation-speed buttons visible
([capture](settings-scroll2.png)); the crash buffer was empty when sampled.

The original web app defaults to a 1.05× generation speed. Android now accepts
and shows that value, and uses it when no valid preference exists. Previously
saved valid values remain accepted; an installation that never saved a speed
will adopt the new default. The Rust preset test, native release build, APK
signature, archive and staged-asset checks passed. This smoke did not install
a voice or test changes to the control, persistence, acoustic quality, word
timing, other screen sizes or physical devices. The emulator and private ADB
server were stopped afterward.

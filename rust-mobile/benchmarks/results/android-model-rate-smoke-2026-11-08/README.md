# Loaded model rate: Android emulator smoke

On 2026-11-08 the standard instrumented Android APK (SHA-256
`caf053078b506b47b5d319ca46ff13fc331439ecab09d2a78eaadb8e6f8ccabc`)
was run on an Android 15 x86-64 emulator with ARM64 translation and audio
disabled. The existing `phonon-alphabetic.epub` fixture was imported once for
each installed voice. Leokani and Phonon both completed the first synthesis
and reached the first output-write attempt at 24 kHz; Phonon also reported
four structurally valid word ranges. Raw observations are in [leokani.json](leokani.json)
and [phonon.json](phonon.json). This confirms the provisioned models remain
usable with the new rate guard, not sound or acoustic timing quality.

A standalone unit test rejects representative non-24 kHz rates. No incompatible
real model was loaded on the emulator. The normal debug APK SHA-256 was
`b4e762bc3ec97b67dacdd50438d82b44614947982dc79c410dafa62499f05ee0`.

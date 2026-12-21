# Android EPUB header and footer smoke test

The [synthetic fixture](fixture.epub) contains a chapter whose visible text is entirely inside a `header` and a `footer`. On emulator-5580, the [screenshot](screenshot.png) shows both “Header Visible” and “Footer Visible.” The APK SHA-256 was `82d3b5bb376794a80b5f59aa24c502b197d8b0a88746be48395a20425d096a7a`; the fixture SHA-256 was `40c0401f86f0255cf0627f4840c8edea13a0da057f576ab3c75673c5b8ae6cd8`.

The emulator library was backed up, the fixture was temporarily inserted, and the original JSON was restored and verified byte-for-byte. The temporary book was removed. This is a synthetic emulator display check, not validation of every EPUB layout or a physical-device test.

# Android EPUB table smoke

The normal Android debug APK opened a temporary synthetic table EPUB on an
Android 15 ARM-translated emulator. The [screen](screen.png) shows its caption,
header cells `Name Score`, and first data row `Álice 42` as separate text rather
than joined words. This is a visual smoke, not full CSS table rendering, a
narration or highlight test, an accessibility test, or a phone measurement.

Fixture SHA-256:
`c660fc3734fe1d806aebe63b7788e08d1ba141f62d25de6595896350b2845bb5`.
The fixture was removed and original emulator library JSON was restored with a
matching SHA-256; no device data was cleared. Unit tests separately cover
additional rows, hidden cells, formatting and UTF-8 offsets.

# Android system emoji experiment

An experimental build explicitly registered `/system/fonts/NotoColorEmoji.ttf`
as a reader fallback on the API 35 ARM-translated emulator. The 2,779,576-byte
system font had SHA-256 `e98e9e1f19ceada5ade4dce5d25c2b0e4d14e5df4b3d06f6f3ea6735b5e8b658`.
In the [mixed-script fixture](system-colrv1.png), emoji sequences became blank
rather than appearing as the missing-glyph boxes in the previous build. The
platform log reports that this system font is COLR v1 without CBDT and that it
requires a compatible bundled fallback. The trial bypassed that platform guard;
it does not establish the exact failing rendering stage.

The experimental registration was removed. This is not a production fix or a
test of other OEM font formats, emoji combinations, accessibility, or startup
cost. The temporary book was removed, the original library JSON was restored
with a matching SHA-256, and the normal APK was reinstalled.

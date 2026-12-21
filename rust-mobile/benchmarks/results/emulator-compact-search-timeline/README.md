# Compact search and timeline smoke test

On 2026-11-12 a silent Android 15 x86-64 emulator with ARM translation, KVM,
and a 640×1280 / 320 dpi viewport ran APK SHA-256
`7fc7b1e949fa80cff108c4a90c5784d6d70dece67b9baf0c57e89a05b814fa1e`.
The synthetic EPUB was `../emulator-search-pages/fixture.epub`. No speech
model was installed.

At 320 dp width, opening search displayed Done while the keyboard was visible
([before](done-before.png)). Done dismissed the keyboard without closing search
and restored the chapter timeline ([after](done-after.png)). The same check
with `za` entered preserved the query and its no-match status
([keyboard open](query-controls.png), [dismissed](query-done.png)).
The preceding build's keyboard Enter key did not dismiss the keyboard on this
emulator, which prompted the explicit control. This test does not establish
landscape, results scrolling, physical-device input, accessibility, or audio.

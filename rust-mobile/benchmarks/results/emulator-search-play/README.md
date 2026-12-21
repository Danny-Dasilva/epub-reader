# Search-result playback smoke test

On 2026-11-11, an audio-disabled Android 15 x86-64 emulator with ARM translation
ran APK SHA-256 `863942c1c6fbc3c03c96ac2507d2250a89db045a21e9544423e5c497bcbbf59b`
at 720×1604 and 280 dpi. Leokani and eSpeak assets were staged from the
workspace's `prototypes/android-binder99-trace` assets; the synthetic EPUB is
`../emulator-background-completion/fixture.epub`.

Searching for `lighthouse` in the first chapter ([result](search-first.png))
and selecting it showed the selected sentence and playback startup
([selected](first-selected.png)); playback subsequently reached the second
chapter ([playing](first-playing.png)). After navigating back to the first
chapter ([starting state](before-cross.png)), searching for `breeze` found a
result in chapter two ([result](search-cross.png)); selecting it opened that
chapter and started playback ([selected](cross-selected.png)), which then
reached completion ([finished](cross-playing.png)).

The emulator had no audible output. This does not validate acoustic quality,
precise word timing, paused or live playback interruption, timer expiry,
accessibility, the physical Moto, or complete web parity.

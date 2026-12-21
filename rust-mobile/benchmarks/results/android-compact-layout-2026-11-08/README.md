# Android compact reader layout smoke

On 2026-11-08, an Android 15 x86-64 emulator with ARM64 translation and
audio disabled was rotated to landscape. The previous build left almost no
reading space ([old-landscape.png](old-landscape.png)) and search pushed the
playback bar off-screen ([old-landscape-search.png](old-landscape-search.png)).
The final normal debug APK SHA-256 was
`ab9c269e2b9bce93fa440d4c0541911363c56bde6b21931f6a2f6ccb50fe3976`.

With the final build, the [landscape reader](landscape-reader.png) shows text,
sentence navigation and playback controls. [More controls](landscape-tools.png),
captured on the immediately preceding compact build (APK SHA-256
`3942b582f992599c8010ba3194f33a6bbd61a3306433e8a1dbf0f3498dda5883`),
revealed voice, timer and model actions in a bounded scroll panel. The final
build changed the compact search layout after that capture. The status and
gesture bars no longer cover labels in this emulator configuration.

The on-screen keyboard entered `the`; search returned 23 matches. Pagination
advanced from [1–8](landscape-page1.png) to [9–16](landscape-page2.png), while
the playback bar stayed visible. Selecting a second-page result closed search
and restored [sentence navigation](landscape-selected.png). While the Android
keyboard is open, [it overlays the lower controls](landscape-keyboard.png);
the input and Find action remain available. The pinned Android GPUI platform
does not currently expose dynamic keyboard/system insets through the GPUI
window interface, so compact system-bar padding is conservative and static.

The emulator was then temporarily set to 720×1280 at 320 dpi (360×640 dp).
The [reader](small-portrait-reader.png) and [search](small-portrait-search.png)
showed text, pagination and playback controls. The original physical size,
density, user rotation and automatic-rotation settings were restored afterward.
These are functional observations for two emulator viewports, not an
accessibility, all-device, audio, or physical-phone performance validation.

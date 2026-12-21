# Android bitmap emoji fallback experiment

On the API 35 ARM-translated emulator, adding the host distribution's Noto
Color Emoji bitmap font as `assets/fonts/NotoColorEmoji.ttf` let the existing
Android bridge load it. The [common emoji fixture](common.png) rendered a smile,
globe, heart and cat in color; [mixed text](mixed.png) rendered sampled family
sequences rather than missing-glyph boxes. Family symbols appeared monochrome.
This is a small visual smoke test, not coverage of all emoji, shaping, touch,
accessibility, memory or physical devices.

The unmodified font was 11,020,136 bytes, SHA-256
`9fd0a3d0ce84d77e3185dfbae77bd1abf3926aa49a032e354d076c4f17151f10`,
from the host `fonts-noto-color-emoji` package. Its Debian copyright/OFL notice
was packaged for the experiment. The debug APK increased from 38,908,380 to
49,206,214 bytes. Three sequential `am start -S -W` total times were 311, 308,
316 ms with the font and 329, 276, 273 ms without it. This is an uncontrolled
emulator smoke, not a reliable startup or first-frame benchmark. The platform
loads a compatible packaged font only when its system font is unsuitable;
device-specific behavior needs verification.

Because the user prioritizes mobile performance and the package, memory and
startup tradeoffs have not been measured on phones, this 11 MB asset was not
enabled in the normal build. The temporary fixtures were removed; the original
library JSON was restored with matching SHA-256 and the normal APK reinstalled.

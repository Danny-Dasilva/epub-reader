# Bundled reader fonts

The Android reader bundles regular, italic, bold, and bold italic text cuts
from [Literata 3.103](https://github.com/googlefonts/literata/tree/3.103/fonts/ttf).
DM Sans is the interface font. The Android package includes the SIL Open Font
License 1.1 notices under `licenses/Literata-OFL.txt` and `licenses/DMSans-OFL.txt`.

SHA-256 checksums

- `Literata-Bold.ttf` · `b6af95b3b443cdbce964aa06741596987f2f5c3ede46a2bc846e5addd99d061f`
- `Literata-BoldItalic.ttf` · `1dade59381ad02f4679d7e993a7a406472e587ac332af7a6168d3ad9214a99dc`
- `Literata-Italic.ttf` · `198f70cc9a17bab578553fa274b81984d58c440efe26bc06f1d841c194b6691a`
- `Literata-Regular.ttf` · `0390890de9bb9d5862a6ba4125b82c61792ccc3d66b63e73eee75c1a16fcd208`
- `DMSans.ttf` · `8cd08d97e89c24d0aa92edd2f0f4c8ee6195eee9b7c9f154865a58b02f0c1c0d`

`NotoNaskhArabic-Regular.ttf` is an unmodified Noto Naskh Arabic font from
Debian `fonts-noto-core` version `20201225-2build1`, 175,792 bytes, SHA-256
`8c67eaa2f0086872628fc3f7f760386f83c8be5c5e9a1ba3a38891237b2ac7cb`.
Upstream: <https://github.com/notofonts/NotoNaskhArabic>. The font is licensed
under SIL Open Font License 1.1; `DEBIAN-COPYRIGHT` preserves the package's
copyright and full license text. A copy of the applicable notice is packaged in
the Android assets. Noto provides glyphs when Literata lacks coverage.

Run `bash rust-mobile/prototypes/highlight/test-android-font.sh` from the
repository root for the patched backend's real-font tests. They require
Liberation Sans and DejaVu Sans on the host; `NARRATOR_TEST_LATIN_FONT` and
`NARRATOR_TEST_COVERING_FONT` can override their paths with files from the same
families. The tests check an Arabic-only cmap, fallback selection, retaining
the primary font when it already covers a character, and continued Latin
rendering if an optional fallback is absent.

The `load_family` fast path does not enumerate a cmap when Latin `m` exists.
For other faces it enumerates printable Unicode mappings once while resolving
that family. A debug-build Linux x86-64 host observation over ten fresh text
systems took 0.106–0.142 ms for first Noto Arabic resolution and 0.152–0.577 ms
for Liberation Sans. These totals include font loading and matching; they are
not isolated enumeration timings or Android startup measurements. Reproduce
the host observation with:

```sh
FONT_TEST_FILTER=benchmark_first_font_resolution FONT_TEST_IGNORED=1 \
  bash rust-mobile/prototypes/highlight/test-android-font.sh
```

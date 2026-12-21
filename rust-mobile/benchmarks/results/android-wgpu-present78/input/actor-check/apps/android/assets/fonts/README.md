# Bundled Arabic reading fallback

`NotoNaskhArabic-Regular.ttf` is an unmodified Noto Naskh Arabic font from
Debian `fonts-noto-core` version `20201225-2build1`, 175,792 bytes, SHA-256
`8c67eaa2f0086872628fc3f7f760386f83c8be5c5e9a1ba3a38891237b2ac7cb`.
Upstream: <https://github.com/notofonts/NotoNaskhArabic>. The font is licensed
under SIL Open Font License 1.1; `DEBIAN-COPYRIGHT` preserves the package's
copyright and full license text. A copy of the applicable notice is packaged in
the Android assets. Roboto remains the primary reader font; Noto is used only
when its glyphs are needed. The text does not assert that all scripts are
covered, or that right-to-left highlighting is fixed.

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

# Search close and selection smoke test

On 2026-11-11, an audio-disabled Android 15 x86-64 emulator with ARM translation
ran APK SHA-256 `0443cfe01509e6d893a62bd4f90fcaa6b6077380c5a7e235c0665ecde452e356`
at 720×1604 and 280 dpi, without a speech model. The synthetic EPUB from
`../emulator-search-pages/fixture.epub` was imported through the file picker.

Searching for `zebra` produced a result ([result](result.png)). Closing search
and reopening it showed an empty field ([reopened](reopened.png)). Repeating
the query and selecting the result navigated to its sentence ([selected](selected.png));
reopening search again showed an empty field ([reopened after selection](reopened-after-select.png)).
The keyboard was dismissed on close and selection.

This covers one query and stopped navigation at one screen size. It does not
exercise rapid edits, in-flight search completion, accessibility, landscape,
playback or the physical phone. At the time of this test Android result
navigation stopped playback. A later update changes this behavior; see
`../emulator-search-play/README.md`.

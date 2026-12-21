# Moto chapter playback clock

On 2026-11-11, APK SHA-256 `7eeb670dec534bb9ae45af674b1ae3993dc5b7dc63de505f6bf2444f46ce773c` was installed on a Moto G 5G 2025 without clearing app data. ZIP integrity, signature and 16 KiB ELF alignment passed; the phone uses 4 KiB pages. The optimized Android native build and four focused pace/clock host tests passed.

A synthetic long-sentence EPUB was played at 1.25×. `corrected-a.png` and `corrected-b.png` show sentence 3 and chapter time advancing from approximately 0:05 to 0:08. `corrected-paused-a.png` and `corrected-paused-b.png` show 0:09 across a three-second pause. A timeline tap started a new session at sentence 7, with its position re-estimated (`corrected-seek.png`). These are coarse UI checks, not exact timing or audio-quality measurements. An earlier attempt is retained in `playing-a.png` and `playing-b.png`: its changing pace estimate masked live progress and prompted the sentence-boundary anchor.

Earlier sentences are estimated using the generated-audio average, while the active sentence uses presented source frames and current playback rate. The chapter duration is an estimate and can be exceeded; changing rate mid-sentence approximates the whole sentence at the latest rate. Regression or stale clocks, multiple rates, chunk boundaries, chapter transitions, background/service lifecycle and broader hardware still require device validation. The test does not establish acoustic word-boundary accuracy, chapter-wide preload parity, or a UX rating.

The app was returned to the library and restarted after testing. Saved preferences remained Auto voice, dark theme, 1.25× playback and 1.00× generation speed.

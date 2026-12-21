# Auto voice with only Sky installed

On 2026-11-12 a silent Android 15 x86-64 emulator with ARM translation, KVM,
and a 720×1604 / 280 dpi viewport ran APK SHA-256
`775f566efcd040efb1dccc9ed7a4f63facde84d0c67e33b8c89df240175b6204`.
The synthetic EPUB was `../emulator-sky-live/fixture.epub`. Sky was installed
through the app with no Leokani, Phonon, or alignment model installed.

Auto remained selected ([settings](auto-selected.png)). Stopped chapter
preparation recognized the missing word-timing model rather than reporting no
voice ([reader](reader.png)); starting playback prepared Sky speech
([playback](playback.png)) and advanced from sentence 1 to 2 of 4
([advanced](advanced.png)). The latter also showed the waiting-for-audio
indicator. A revised installation message was made after this APK was tested;
that text is covered by a host test but not by this emulator run.

This checks one fallback and visible playback progression without sound. It
does not establish audible continuity, word timing, full-chapter playback,
model preference when other voices are installed, or physical-phone behavior.

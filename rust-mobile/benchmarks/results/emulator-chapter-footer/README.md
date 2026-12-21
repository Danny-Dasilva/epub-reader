# Chapter-ending navigation smoke test

On 2026-11-11 an audio-disabled Android 15 x86-64 emulator with ARM translation
ran APK SHA-256 `c196c29336b729b16bc6df925ba723ab18c68c3cc922eb78a2af7c841517f1ac`
at 720×1604 and 280 dpi. No speech models were installed. A synthetic
two-chapter EPUB showed the first chapter ending and its action
([chapter one](chapter-one.png)); tapping it showed the final chapter and its
end-of-book message ([chapter two](chapter-two.png)). A second synthetic EPUB
with a longer first chapter reached the same action after scrolling
([scrolled](long-scrolled.png)), and a tap opened its second chapter
([result](long-after-tap.png)). The timeline and player were visible in these
screenshots. The emulator used a private ADB server and temporary shared-memory
storage.

This checks stopped navigation and layout at one size only. It does not test
live playback interruption, audible output, accessibility, other themes,
large font settings, or the physical Moto. It does not establish full web
parity or a UX score.

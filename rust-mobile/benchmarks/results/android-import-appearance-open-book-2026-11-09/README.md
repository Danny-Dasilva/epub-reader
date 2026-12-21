# Imported appearance with an open synthetic book

A newly created, empty Android 15 x86-64 emulator with ARM64 translation,
software-rendered host graphics and audio disabled installed the isolated
normal-feature APK (SHA-256
`e244632c6dd94e87a0026e51cb3504aad808b60431d6919596a76594f10ea37e`)
after staged-asset verification. This emulator used a unique AVD, data
directory and virtual display. It did not use an earlier AVD or user data.

The Android file picker imported a [synthetic web backup](fixture.json)
(SHA-256 `ba319fa08bfe303b3c5782681efcb4970ef19982d428825a91340995299d274b`)
containing one book with saved sentence index 5 and imported Sepia/26
appearance. Import left the UI dark; opening the book showed sentence 6 and
settings showed text size 18 and Dark ([before](open.png), [controls](controls.png)).
The [explicit action](controls-mid.png) was tapped while the book was open.
The screen changed to Sepia, the sentence visibly reflowed at the larger text
size, and the same sentence remained at the top ([applied](applied.png)).
The app's synthetic library JSON before and after the action matched byte for
byte, with progress at chapter `c1`, sentence index 5. The settings XML
contained `reading_theme=sepia` and `reading_text_size=26`.

After force-stop and relaunch, reopening the synthetic book showed Sepia and
sentence 6 at the larger size ([reopened](restart-open2.png)). This was one
sample on one emulator; it does not establish preservation of arbitrary scroll
offsets, all book layouts, screen sizes, accessibility or physical-device
behavior. It does not test audio, highlighting accuracy or performance.

The disposable emulator and virtual display were stopped. Only their uniquely
created AVD data directory was removed. The fixture and captured records contain
synthetic text only.

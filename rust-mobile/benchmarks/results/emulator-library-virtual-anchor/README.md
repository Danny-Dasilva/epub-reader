# Virtualized Android library

On 2026-11-12 a disposable, silent Android 15 x86-64 emulator with ARM
translation and a 320 × 640 dp viewport ran the default APK (SHA-256
`4fab1cf26a3a66bf0f7f39ceb26863ceda0cf50a2092d7fd5b645bacc509f070`).
It used 100 synthetic parsed books with distinct locally staged cover images.

The [initial screen](top.png) showed the full-width upload control and two
cover columns. Opening removal confirmation kept the [same top position](confirmation-top.png);
after scrolling to the confirmation, removing synthetic book 000 produced
the [reflowed next books](after-delete.png). Later [scrolling](scrolled.png)
showed books 025 and 026 with their corresponding covers. Tapping a later
book opened the reader, and the Books control returned to the
[library](back.png). The sampled crash buffer was empty. The private emulator
and ADB server were stopped after the check.

Earlier candidates showed a narrow upload control, clipped columns, and a
scroll jump when confirmation changed row height; this build addresses the
observed cases. This is a functional smoke test, not a frame-time, memory or
battery benchmark. It does not cover cancellation of removal, very large or
changing libraries, rotation, font scaling, accessibility, real covers,
device performance or every scroll position.

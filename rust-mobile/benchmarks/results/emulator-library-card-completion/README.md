# Library card and completed-chapter preparation

On 2026-11-12 a silent Android 15 x86-64 emulator with ARM translation, KVM,
and a 720×1604 / 280 dpi viewport used the synthetic
`../emulator-sky-live/fixture.epub` (SHA-256
`6ec4872e119e7a9411127345ce6076a3a8a740f97fe720647fe6c867e3fd90ee`).
Sky was installed through the app, without a word-timing model.

After seeking, the Continue Reading card showed author, chapter and 40% without
the internal sentence index ([in progress](in-progress.png)). The fixture then
reached 100%, and its card likewise showed the author and chapter without the
incorrect sentence number ([completed](completed-card.png)). These captures
used the card fix before the additional preload fix; that APK's hash was not
recorded.

The updated APK SHA-256
`0217ecb09ae85b88a3fa6e2ba4c6c6a16a93d075e6cc2047d01e48dbb5ab7b12` was
installed over the first build without clearing the emulator's data. Reopening
the completed book displayed 100% without starting chapter preparation
([capture](reopened-fixed-settled.png)); pressing Play started the final
sentence on request ([capture](replay.png)). Six host progress tests also
cover the guard's confirmed, unconfirmed and out-of-range cases. The
reader-library completion persistence test passed.

This does not measure CPU or battery savings, audible output, word timing,
other books, or behavior on the physical Moto. The card's book percentage
and the chapter timeline use different scopes and can differ for books with a
hidden duplicate heading.

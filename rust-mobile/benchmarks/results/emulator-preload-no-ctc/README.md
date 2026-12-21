# Chapter preparation without the timing model

On 2026-11-12 a disposable Android 15 x86-64 emulator with ARM translation,
KVM and a 720×1604 / 280 dpi viewport ran a default-feature build, with audio
disabled. Sky was installed through the app; no timing model, Leokani or
Phonon was installed. The test EPUB was `../emulator-sky-live/fixture.epub`
(SHA-256 `6ec4872e119e7a9411127345ce6076a3a8a740f97fe720647fe6c867e3fd90ee`).

While stopped, the reader reported one retained sentence, ongoing preparation,
the lack of word timing and an action to download it ([capture](preparing.png)).
Playback advanced to sentence 2 and retained the word-timing warning
([capture](advanced.png)). The standard test APK was overwritten by the
subsequent diagnostic packaging before its hash was recorded.

A second run used an opt-in `benchmark-sentence-cache` build, APK SHA-256
`62a88f5b2dd0e5d04992991292dadec606a7de829ba2e5e756f4287e66a1a1f0`,
with the same installed voice and a reimported fixture. After preparation
reported retained audio ([capture](diagnostic-retained.png)), playback logged
two Sky cache hits with zero word ranges ([log](cache-hits.txt)) and displayed
the missing-timing warning ([capture](diagnostic-warning.png)). The first
diagnostic launch crashed the emulator's SwiftShader backend; the same isolated
AVD was restarted with the host graphics backend. The standard APK was restored
afterward and passed the asset checks.

This is one silent fixture. It does not prove audible continuity or latency,
word alignment, Phonon behavior, timing-model installation races, corrupt-model
fallback, or physical-device performance. Cache-key host tests check that a
loaded alignment identity does not match an unaligned entry.

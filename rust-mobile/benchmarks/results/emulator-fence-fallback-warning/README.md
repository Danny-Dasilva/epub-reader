# Experimental chapter-fence fallback warning

The opt-in chapter fence can fall back to the normal best-effort timer when a
platform clock or gate state is unavailable or stalled. It now records a
separate reader warning when that happens. A pause request that is not
acknowledged within the existing timeout is also treated as a fallback. The
warning is sampled with the session queue rather than requiring a valid
AudioTrack position, remains separate from word-timing warnings, and can be
dismissed for the session. The final session snapshot also carries it so a
short session does not rely solely on the next queue poll.

The diagnostic-only `benchmark-chapter-fence-fallback` feature forces the
fallback after an armed chapter timer reaches a boundary. An audio-disabled
Android 35 x86-64 emulator with ARM translation at 720 × 1604 / 280 dpi ran
probe APK `8d18b7f10c181f7df500763630d892e8a5ee081a90a91b4d19755cd8f7e6ee78`
with local Leokani/eSpeak assets and the synthetic
[fixture](../emulator-default-chapter-timer/fixture.epub). The [log](log.txt)
records the forced fallback and next-chapter Begin. The app displayed the
[warning](warning.png); after tapping it, it stayed [dismissed](dismissed.png)
through [completion](finished.png). A second run left the warning undismissed:
it appeared [while paused](second-warning.png) and remained visible after
[completion](undismissed-finished.png).

The diagnostic build passed, and the normal and non-diagnostic experimental
Android configurations passed target checks. An initial check using the
ordinary release profile was rejected by the benchmark feature's assertion
requirement; the probe was then built with the assertion-enabled benchmark
profile. The diagnostic APK was not installed on the Moto, and prior normal
APK artifacts were restored. These two forced cases do not reproduce real
platform failures or prove warning delivery during every lock, cancellation,
short-session or lifecycle race. Concurrent word-warning display, screen
readers, audible behavior and physical devices remain untested. The fence
remains disabled by default and the normal chapter-end overshoot remains open.

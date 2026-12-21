# Moto sleep countdown

On 2026-11-11, the Moto G 5G 2025 ran a diagnostic APK (SHA-256 `dda1cf6e102ac2b536410b821895781717805901772cdf608c865b7298907c48`) with a ten-second test preset and a synthetic long chapter. The display remained at 0:10 while stopped for four seconds, showed 0:08 during playback, stayed at 0:07 across a four-second pause, and showed Off after resumed playback reached expiry. These are screenshots of coarse UI state, not precise timer measurements. The active timer adapter's 15 host tests and the countdown formatting test passed.

The normal-duration APK (SHA-256 `4fcd963956524d20624efd63b0486b815ca25b776a0ddd7d9e8b0887a1a06e8b`) was then installed without clearing data. `default-armed.png` shows the five-minute timer at 5:00 while stopped and `default-playing.png` shows 4:57 during playback. The timer was cancelled and the app returned to the library. Voice Auto, dark theme, 1.25× playback and 1.00× generation speed remained unchanged. Both APKs passed ZIP, signature and 16 KiB ELF-alignment checks; the phone uses 4 KiB pages.

Only a synthetic book was used. The checks do not establish full-duration expiry, background/service lifecycle behavior, audible quality, word-boundary accuracy or parity across devices.

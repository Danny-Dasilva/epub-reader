# Moto live voice change check

On 2026-11-11, APK SHA-256 `80e02b8c1496681950ad175d3c654c83b46366cd3ed40814919b35f0e0bf1711` was installed on the Moto G 5G 2025 without clearing data. It includes the default spool/cache and `benchmark-sentence-cache` diagnostics. The APK passed archive, signature and 16 KiB ELF-alignment checks; the phone uses 4 KiB pages. The non-diagnostic Android configuration also passed `cargo check`.

The long synthetic paragraph began with Leokani. While playing, the voice setting was changed to Phonon; `change-playing.png` shows the selected voice and a new loading session, and `events.jsonl` records Phonon cache lookups and successful alignment output for the synthetic text. Playback was then paused and the voice changed to Auto; `change-paused.png` shows the same sentence selected and the Play control, without automatically resuming. The prior effective voice was Auto (the key had been absent); the test saved the equivalent explicit Auto preference. Dark theme, 1.25× playback and 1.00× generation speed were unchanged.

This is a single device smoke test. It does not establish audible continuity, timing accuracy, all rapid changes, missing or partially installed models, lifecycle behavior, sleep-timer races, or screen-reader accessibility. No user book was used.

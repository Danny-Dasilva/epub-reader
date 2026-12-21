# Playback notification metadata on Moto

On 2026-11-11, an instrumented Android APK played a synthetic EPUB on a Moto G 5G 2025 with background playback temporarily enabled. Android's media session reported `Chapter 1: The Beginning, Test Author, Test Book for Playwright`, then `Chapter 2: The Middle, Test Author, Test Book for Playwright` while the app was hidden. The observations are in `metadata-observations.txt`; the audio fixture benchmark completed. The chapter metadata is driven by the last presented audio segment, and updates are guarded by the current service job so delayed work cannot replace a newer job's metadata. The standalone playback-job gate test passed. The fixture was closed and background playback restored to Off.

This was a short single-device smoke test. It does not establish cover-art parity, media next/previous or seek controls, all chapter transitions, TalkBack behavior, acoustic quality, or notification layout on other Android versions.

The non-instrumented APK (SHA-256 `b6edbd3780d69cf8ff28a0b3e6ff227d1fe825e7b7f9d2a39980f5cc0d0279c2`) passed ZIP, signature and 16 KiB ELF alignment checks, was installed without clearing data, and launched successfully. The background metadata transition was tested on the instrumented build, not independently on this APK.

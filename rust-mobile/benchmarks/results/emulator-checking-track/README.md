# Track state while checking retained audio

Before this change, the startup cache check displayed unknown sentences using
the same track state and seek label as sentences known to be unprepared. The
track now has a distinct checking state, color, seek label and legend entry.
Known playing, handoff and preparation states still take priority.

Twenty-nine host queue, track and palette tests passed, including state
priority, checking-to-pending transition, the seek label and contrast in all
three themes. A silent Android 35 emulator with Sky and the unsigned CTC model
showed the [checking track](checking.png), its [expanded key](key.png), and a
later [resolved track](after.png). An attempted on-screen drag preview was
captured after checking had completed, so the checking preview is covered only
by the host test. This does not establish accessibility, other screen sizes,
audio quality, word-timing accuracy or physical-device rendering.

The ARM64 release build passed with Rust 1.97.1. APK SHA-256
`1a7866804f12ae9803efc64feb256b50cc410371bb041944580eee165f195b5a`
passed ZIP and v2 signature checks and was installed on the dozing Moto
without clearing data or opening it.

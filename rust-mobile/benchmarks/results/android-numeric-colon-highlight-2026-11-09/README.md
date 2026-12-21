# Numeric-colon Android visual smoke

2026-11-09. A fresh disposable Android 35 x86_64 emulator ran the debug APK with SHA-256 `3740870f1af56e53b2f55999ccc4e8e444c6162e034e6d5346f7b847f15b7b21`. The synthetic EPUB (SHA-256 `8bf962efb6f3be77f471b2212f2a392cc3e2460e5e7ff4a64e8325c292a9bcd0`) contained “The ratio is 2:1. Meet at 10:30 today.” Leokani was selected explicitly; see `voice.png`.

During playback, `ratio.png` captures the whole `2:1` expression highlighted and `time.png` captures the whole `10:30` expression highlighted. These are visual examples, not measurements of audio timing or sound quality; the emulator ran with audio disabled.

The complete seeded model manifests matched on host and guest before and after playback; the synthetic EPUB matched on host and guest after playback. A 1.5 GiB temporary quota reservation succeeded after emulator boot and again after staging.

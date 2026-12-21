# Verified cached-start cancellation during initialization

The opt-in Leokani verified early-cache producer now checks job liveness before opening its independent eSpeak frontend and again before opening the additional contextual G2P sessions. A stop or replacement during the first load can therefore avoid the second load. A G2P load already in progress is not interrupted; the existing cancellation checks still fence cache use and output afterward. The feature remains disabled in the standard build.

A diagnostic-only build with `diagnostic-early-verifier-pause` inserted a two-second pause between the two loads. On a silent Android 15 x86-64 translated emulator with a 120-sentence fixture, the test requested playback while sentence 3 was preloading, waited for the [before-G2P marker](exit/events.log), and left the reader. The verifier observed cancellation, skipped G2P initialization, and submitted no first output in the following ten-second observation window. The crash buffer was empty. This is one controlled interleaving, not a general race or memory-performance proof.

An [initial attempt](cancel/events.log) tapped the player control at the marker. That paused the active job rather than cancelling it; the verifier correctly continued and queued audio. It did not validate cancellation and is retained as an unsuccessful test setup.

The diagnostic APK SHA-256 was `26d0e637dd17bfc97884923fae9d6a31ebc8b2f9dc6f50dfe6a0fd62c0eb5c90`. The ordinary package was rebuilt afterward, with the feature and diagnostic delay disabled; its SHA-256 was `a32b0e73f91e0f0e78bd9313e1a7bb0289f9cdaf90340a2aa58085824cd469e0`. The standard build, APK signature and staged-asset checks, and 53-test Android host timeline suite passed. The shared Cargo target remained approximately 4.3 GiB. The Moto was absent from ADB.

Reproduce with the diagnostic APK and `NARRATOR_HANDOFF_VARIANT=exit NARRATOR_HANDOFF_APK=/path/to/diagnostic.apk python3 rust-mobile/benchmarks/results/emulator-verified-verifier-cancel/run.py`. The timing barrier is test-only and makes no claim about production latency, audible output or physical-device performance.

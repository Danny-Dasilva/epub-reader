# Experimental disk cache with word timing

A disposable, silent Android 15 x86_64 emulator with ARM translation ran `experimental-preload-disk-cache` and a reduced 256 KiB diagnostic memory budget. Sky, eSpeak and the unsigned CTC model were staged locally. A synthetic three-sentence chapter was prepared with precise word timing enabled.

All three sentences were retained; the [prepared screen](prepared.png) shows their aligned track state. After Play, the [log](playback.log) records three aligned-key cache hits, each with three word intervals, and the [playback screen](playback.png) shows the second sentence selected. The crash buffer was empty. This establishes that timing metadata survived these disk-cache lookups; it does not establish acoustic boundary accuracy, visual highlight smoothness, audible continuity or phone performance.

Separately, twenty host spool/prefetch tests passed, including a deterministic cancellation after a partial disk write: the incomplete reservation was released and a new session reused the spool without changing an existing slot. The Android normal-feature release and APK were restored and passed staged asset and signature checks (SHA-256 `be09824db601d357c3675e788531531cb6aded1d03e0d2e07d3b7f67d06aeb74`). The experimental disk cache remains off by default; real-device cancellation, storage pressure and throughput remain unverified.

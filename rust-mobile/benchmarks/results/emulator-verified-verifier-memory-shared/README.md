# Shared contextual G2P tables: memory experiment

The contextual pronunciation frontend now shares immutable parsed tables when
the exact data-file contents match. ONNX sessions and mutable OOV caches remain
independent. A weak reference prevents the registry from keeping tables alive
after all frontends have been dropped. The verified cached-start experiment is
still opt-in.

On a host, three separate runs of `reader-tts/examples/context_memory.rs`
loaded two frontends in one otherwise idle process. Before sharing, the second
load added 103,480–103,544 KiB RSS; after sharing it added 19,644–19,940 KiB.
The raw runs are in the sibling `emulator-verified-verifier-memory-release`
directory. RSS includes allocator and runtime effects and is not an Android
device measurement.

On the Android 15 x86_64 emulator with ARM translation, the diagnostic APK
inserts a two-second pause before loading the second frontend. One prior run
grew from 495,467 to 596,055 KiB PSS across that pause and frontend load; the
shared-table run grew from 495,845 to 515,678 KiB. Playback synthesis also runs
concurrently, so these snapshots cannot isolate the frontend's contribution.
The captured files in `measure/` are process-level snapshots. The APK used for
this run had SHA-256 `4f23231c5f038f91b069e73c3ff472eaf6c993e294eb1eb6107a6cf121919384`.

Ten host reference sentences/speeds produced identical phonemes, frontend
choices, and WAV bytes after the change; see `host-shared-speech-comparison.jsonl`
in the sibling directory. This is a limited regression check, not proof of
natural-sounding transitions or accurate word alignment. The emulator has no
audio output, and a physical Moto was not connected for this test.

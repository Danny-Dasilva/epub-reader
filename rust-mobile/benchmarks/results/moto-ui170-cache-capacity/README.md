# Experimental preload cache capacity

On 2026-11-11, diagnostic APK SHA-256 `c3a2416ee2977a74691a7c3fe32e0197a9950e5b12f81214654d8780d4596d53` was installed on the Moto G 5G 2025 without clearing app data. The Android build, APK ZIP and signature verification and 16 KiB ELF-alignment checks passed; the phone uses 4 KiB pages. Seven cache tests and nine scheduler tests passed, including no-eviction background admission, stale generations, cache-full pause, and replan.

With a synthetic 122-index chapter and a fresh 1.10× Leokani cache, the stopped timeline reported `12 retained · 109 waiting · cache full` (`progress.png`). The duplicate heading is skipped. On Play, diagnostic events in `cache-events.jsonl` show hits for the first 12 speakable sentences; subsequent generated sentences missed as expected. This is a single bounded-cache test on one device, not a proof of full-chapter retention, playback continuity, audible quality or word-boundary accuracy.

Background admission now refuses an entry that would evict already retained audio, and the scheduler pauses at that item instead of processing the rest of the chapter. Its waiting count includes the blocked sentence. A later reader replan can retry; it does not automatically resume on cache trim, and existing entries from another chapter may occupy the budget. Playback retains its existing LRU eviction policy. Transient PCM and model allocations are outside the 8 MiB cache accounting. The preloader remains opt-in.

The test generation speed was restored to 1.00×. Saved voice remained Auto, theme dark and playback 1.25×. The normal UI164 APK (SHA-256 `7eeb670dec534bb9ae45af674b1ae3993dc5b7dc63de505f6bf2444f46ce773c`) was reinstalled with data preserved.

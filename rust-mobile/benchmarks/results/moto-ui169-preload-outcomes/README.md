# Experimental preload outcome counts

On 2026-11-11, diagnostic APK SHA-256 `7d8a17781a6a4602a8c3f5f95c914458ea79d65a6aa49af6a768c40178af99ec` was installed on a Moto G 5G 2025 without clearing data. The Android build, APK ZIP and signature verification, and 16 KiB ELF-alignment checks passed; the phone uses 4 KiB pages. Eight scheduler host tests passed, including skipped items, failed items, retry, replan and stale tickets.

The synthetic lighthouse fixture was extended with a Chinese sentence unsupported by the current Phonon normalizer. After selecting Phonon while stopped, `status.png` shows three retained, zero waiting and one not prepared. The diagnostic recorded the unsupported fifth sentence in `preload-errors.txt`. The duplicate title is skipped by the narration cursor and is not counted as a preparation failure. This is one failure case on one device; it does not establish all error, eviction, retry, model-change or lifecycle behavior.

The experimental scheduler now records unsuccessful attempts separately from cursor-skipped items and clears an unsuccessful count when that sentence is retried or replanned. The count reports attempts that did not yield a retained, validated audio entry; it does not distinguish unsupported text, resource limits or transient errors, and it is not a persistent chapter cache. The preloader remains opt-in.

Auto voice, dark theme, 1.25× playback and 1.00× generation were restored, and the normal UI164 APK (SHA-256 `7eeb670dec534bb9ae45af674b1ae3993dc5b7dc63de505f6bf2444f46ce773c`) was reinstalled with data preserved.

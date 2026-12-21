# Experimental preload activation gate

On 2026-11-11, diagnostic APK SHA-256 `d4c9e4088d8907cca65cecc83e86a2161c3b7df0515f6c9fe903f1674db5afc2` was installed on the Moto G 5G 2025 without clearing data. Its Android build, ZIP and signature verification and 16 KiB ELF-alignment checks passed; the phone uses 4 KiB pages. Four host tests passed, including waiting for acceptance, cancellation or a dropped sender, and release of the installation barrier after a rejected pending worker.

The background startup now creates a worker that waits for reader acceptance before attempting to acquire the speech model. Rejecting or dropping a request wakes it without inference. Once accepted, normal cancellation still cannot preempt an inference that has already begun. The existing cache-admission fence prevents a cancelled inference from inserting a late result.

A synthetic lighthouse chapter with Auto voice showed three retained and zero waiting while stopped (`ready.png`); changing generation speed and immediately pressing Play reached playback (`immediate-play.png`). This is a short device smoke test, not a proof of all races, audible quality, timing accuracy or preload coverage. Installation, navigation, app lifecycle and long chapters still need wider on-device testing; the preloader remains opt-in.

After the test, the normal UI164 APK (SHA-256 `7eeb670dec534bb9ae45af674b1ae3993dc5b7dc63de505f6bf2444f46ce773c`) was reinstalled without clearing data. Saved voice remained Auto, theme dark, playback 1.25× and generation 1.00×.

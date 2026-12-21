# Spoken-word contrast on Moto

On 2026-11-11, an instrumented Android build played a synthetic chapter on a Moto G 5G 2025. A paused [screenshot](paused.png) shows the active word in purple, earlier text in that sentence muted, and surrounding sentences at full text contrast. An [after-seek screenshot](after-seek.png) shows the same relationship in a newly selected sentence. The synthetic book was closed afterward.

The spoken range is tied to the currently presented sentence and active word, with a completed previously observed word retained through an audio timing gap. It resets on sentence changes, clock regression, and reader session resets. The muted color uses the existing readable theme text color; the theme contrast tests pass. Two spoken-progress tests and four formatting-overlay tests passed, including gap, sentence-change, clock-regression, UTF-8 and overlapping-format checks. This is a limited visual and state test, not a measurement of acoustic alignment accuracy, transition frame pacing, every gap or script, or accessibility behavior.

The normal APK (SHA-256 `f83d115ac281cf40d6218ae9f6e2252243c78766fe6a1ad3d6192def247d8a17`) passed ZIP, signature and 16 KiB ELF alignment checks, was installed without clearing app data, and launched. The word styling was inspected on the instrumented build rather than independently on this APK.

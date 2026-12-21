# Moto book-progress smoke — 2026-11-11

The offline benchmark-feature debug APK from `android-ui110` passed native asset verification and was installed as an update without clearing app data. It opened the synthetic two-chapter fixture from `moto-ui109`; `benchmark.json` contains the playback run and its limitations.

After playback, `progress-visible.png` shows chapter 2, sentence 3 of 3, with 66% of that chapter and 83% of the six-sentence book before the current sentence. Selecting chapter 1 produced `first-chapter.png`, showing sentence 1 and 0% before current for both chapter and book. This verifies the rendered values for these two positions on one Moto; the independently tested calculation also covers empty and stale positions. It is a position measure, not proof that the preceding sentences were listened to, and it currently remains below 100% after the final sentence has played. Displaying actual completion requires separate evidence of a fully presented final sentence.

The device again displayed the known native-library 16 KB compatibility warning, dismissed for the session only. This run does not validate all screen sizes, playback speeds, seek and cancellation cases, or full old-app parity.

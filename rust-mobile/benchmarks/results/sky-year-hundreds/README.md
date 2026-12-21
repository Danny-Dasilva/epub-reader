# Sky four-digit hundreds transcript

The Sky mapper now considers readings such as “nineteen hundred ninety” for four-digit numbers. Every candidate is accepted only if its isolated pronunciation matches the source and the complete utterance passes the existing contextual check. All spoken parts map back to the original number's source range; synthesis text and audio generation are unchanged.

The local eSpeak frontend accepted `In 1990 it began.` and `In 1905 it began.` with those readings. The local Sky and unsigned CTC models produced merged source ranges for [1990](1990.txt) and [1905](1905.txt). Existing cardinal readings such as `2024` remain candidates. Seventeen focused transcript tests passed, including isolated and contextual mismatch rejection and source-range checks.

A [silent Android emulator check](../emulator-sky-year-hundreds/README.md) observed the `1990` source range highlighted. These model-derived intervals are not independently annotated acoustic boundaries; no audible listening or physical-device test was performed.

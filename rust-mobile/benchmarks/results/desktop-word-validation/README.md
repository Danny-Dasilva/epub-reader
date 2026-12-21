# Desktop word-timing validation

The desktop producer validates model and forced-alignment marks against the sentence's UTF-8 and grapheme boundaries, ordered source positions, ordered nonempty audio intervals and the generated PCM length. Long Leokani chunks also cannot move the source position backward. Invalid marks are omitted and a sentence warning is shown; audio remains playable. Unicode grapheme boundaries are computed once per validation call rather than rescanning for every word.

The desktop suite passed 127 tests, including injected backward, split-grapheme, nonfinite, overlapping and out-of-range marks. After the final change, real-model Leokani long-chunk and Phonon alignment tests passed using the native pipeline and ALSA null output. These checks establish structural validity, not acoustic word-boundary accuracy, audible quality or Android hardware behavior.

# Sky contextual article pronunciations

The Sky transcript matcher now permits the known eSpeak pronunciations of the article “the” (`ðə`, `ðɪ`, `ði` and `ðiː`) only if the isolated article is also one of those forms and the complete utterance still matches all candidate pronunciations. The original source range remains unchanged. Unrecognized article sounds and mismatches elsewhere in the utterance remain rejected.

The [host probe](results.json) uses the local Sky model, host eSpeak library and local CTC model. It returned word intervals for `The FBI arrived.`, several vowel-initial words, and other controls; `The hour is late.` and `The JPEG arrived.` remained unsupported. Eleven focused transcript tests passed, including positive variants, an unrelated vowel change, and an unexpected isolated pronunciation. These are model-estimated boundaries rather than independent acoustic annotations.

A [silent Android emulator check](../emulator-sky-the-variants/README.md) observed the reader highlight `The` and `FBI` separately. Broader pronunciation contexts, audible timing, physical routes and actual word-boundary accuracy remain unverified.

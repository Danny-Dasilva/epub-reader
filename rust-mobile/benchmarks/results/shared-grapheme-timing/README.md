# Shared grapheme timing validation

Android's word-timing validator now requires source spans to begin and end at complete grapheme boundaries, in addition to its existing UTF-8, source-order and audio-frame checks. This affects fresh and cached timing admission. Invalid marks fall back to the existing warning and unhighlighted audio path. ASCII without CRLF avoids the extra boundary allocation; other text computes boundaries once per validation call. Desktop uses the same validator.

The desktop suite passed 128 tests, including combining-accent, emoji-sequence and CRLF boundary cases. Android release cross-checks passed with default and no-default features. The final shared path also passed real-model desktop tests for long Leokani chunks and Phonon alignment using null output. These are structural and compilation checks; Android runtime behavior, independently annotated alignment accuracy and audible playback remain unverified.

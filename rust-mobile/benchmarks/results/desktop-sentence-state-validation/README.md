# Desktop sentence preparation colors

The desktop reader uses the web-derived theme's ready and preparing tints on upcoming sentences with complete staged or output-queued audio, or currently being synthesized. The selected sentence and active word take precedence; EPUB formatting is retained. A focused test verifies that precedence with bold text, and the full desktop suite passed 110 tests (7 ignored).

`play-4.png` shows a 120-sentence fixture playing with Leokani under Xvfb and ALSA null output: sentence 17 is current, the following prepared sentences are orange, and the timeline reports 16 prepared. `capture.py` records the local procedure and depends on local tools and models. This is a visual smoke check, not a test of audible transitions, word timing, other themes, physical-device behavior, or full web parity.

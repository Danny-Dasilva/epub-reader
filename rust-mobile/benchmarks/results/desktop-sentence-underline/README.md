# Desktop active-sentence styling

The desktop reader now underlines the selected sentence during a playback session using the web-derived theme color, instead of giving the entire sentence the idle selection's purple fill. The active word retains its stronger color, and authored underlines and other formatting take priority. Idle selection retains its previous visual treatment. The shared dark-theme underline now uses the original web accent `#a855f7` rather than the darker word-fill color.

The desktop suite passed 149 tests (11 ignored), including a style test for the active sentence, word highlight, bold and authored underline. The isolated Xvfb capture used a disposable 120-sentence book, local Leokani model and ALSA null output. [play-3.png](play-3.png) shows the purple sentence underline, orange future sentences and chapter progress during playback. The first capture attempt clicked an outdated control position and did not start playback; `capture.py` was corrected and rerun. The screenshot does not verify audio quality, independently measured word timing, all themes or other desktop platforms.

The tested debug binary SHA-256 was `f3a54a794749772fcceb1d8954c0ba772e1570134aab18743954b79a6e052fb6`. After compilation, rebuildable debug dependency and build intermediates were removed; the binary remains, and the shared Rust target returned from 5.8 GiB to 3.8 GiB.

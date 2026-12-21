# Desktop chapter slider keyboard navigation

The chapter slider accepts Right and Up for the next sentence and Left and
Down for the previous sentence while it has keyboard focus. The handlers use
the same book- and chapter-fenced seek path as its accessibility actions,
and leave modified keystrokes alone.

On a disposable Linux Xvfb display, [the test](check.py) focused the slider
through AT-SPI in a synthetic 120-sentence book and sent XTest keys. It
observed 1 → 2 → 3 → 2 → 1, checked the first-sentence boundary, and checked
that Control-Right did not change the slider. See [the output](test-result.txt)
and [capture](slider.png). No voice was supplied; active speech, hardware
keyboard, screen-reader speech and other operating systems were not tested.

The offline desktop test suite passed 212 tests with 12 ignored, and the debug
binary built (SHA-256 `60d20e089f03df1b5d9d6a4a4ed0ee0a216f98fc9f597c7d9395f0f767846e1e`).
This does not implement desktop playback speed or validate word alignment.

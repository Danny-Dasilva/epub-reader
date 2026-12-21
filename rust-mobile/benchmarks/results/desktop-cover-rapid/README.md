# Desktop rapid cover scrolling

The desktop cover loader uses a shared permit so a superseded, non-interruptible decode finishes before another window starts decoding. Waiting requests check their generation without blocking an executor thread. The desktop suite passed 117 tests, including the shared permit test.

A 100-book synthetic Xvfb run alternated scroll directions rapidly, then checked the last cover after scrolling to the bottom and a top cover after returning. This does not measure peak memory, CPU, GPU cache retention, or behavior with real large images.

# Desktop cover window

The desktop library now selects a 64-book window around the visible scroll position, with overscan. Background work is cancelled when a newer window replaces it; retained encoded thumbnails are limited to 8 MiB. Image decoding, GPU allocations and temporary extraction buffers are additional. Oversized or unsupported covers can still use placeholders.

A synthetic 100-book Xvfb run verified that the last cover was not cached initially, was cached after scrolling to the end, and that a top cover appeared again after scrolling back. The screenshots record the top, bottom and return. The desktop suite passed 116 tests. This is a single window-size test; unusually tall viewports, rapid scrolling, resize, memory pressure, large real libraries and GPU memory have not been measured.

A later [rapid-scroll check](../desktop-cover-rapid/README.md) and [resize smoke check](../desktop-cover-resize/README.md) exercise further cases; they do not provide performance measurements.

The Continue Reading card may add one recent cover outside the 64-book window, under the same encoded-byte budget. A [follow-up](../desktop-cover-window-recent/README.md) checked scrolling with that card present.

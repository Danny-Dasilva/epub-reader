# Desktop library cover cards

The desktop library displays a responsive cover-card grid with titles, authors, saved progress where available, and removal confirmation. Cards are sorted by last saved position or import time. Cover extraction runs in the background, reuses stored JPEG thumbnails, limits encoded source size and decode dimensions, and retains at most 64 covers and 8 MiB of encoded thumbnails. Books beyond that retained set currently show title placeholders; viewport-based cover loading for large libraries remains work to do. Oversized or unsupported images also use placeholders.

The desktop suite passed 115 tests, including PNG-to-thumbnail conversion and input-size rejection. An isolated 1024×768 Xvfb/AT-SPI run displayed four synthetic parsed-book covers, cancelled a removal confirmation, opened a book and returned to the library. See `library.png`, `confirm.png`, `result.txt` and `check.py`. The test did not cover EPUB cover extraction end to end, narrow layouts, scrolling large libraries, actual deletion, spoken screen-reader output or physical-device performance.

A later change added a [scrolling cover window](../desktop-cover-window/README.md) and a [synthetic EPUB extraction check](../desktop-epub-cover/README.md), superseding the initial retention limitation above.

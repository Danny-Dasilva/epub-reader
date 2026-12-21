# Desktop navigation accessibility

In an isolated Xvfb and AT-SPI session, the reader exposed Open EPUB, Library, Search and previous/next chapter as buttons. A synthetic two-chapter fixture was used: AT-SPI actions moved to the second chapter and back, and the accessible names reflected unavailable chapter boundaries. Search opened and closed via AT-SPI, and Library returned to the library view. The desktop suite passed 114 tests. See [observed actions](result.txt) and [capture script](check.py).

Open EPUB was observed in the tree but its file picker was not activated. This test does not cover spoken screen-reader output, tab order or other platforms. The desktop GPUI version does not expose a disabled state for these controls; chapter boundaries are described in their labels and activation is guarded. The final screenshot also shows reader-only controls on the library view, which remains a parity gap.

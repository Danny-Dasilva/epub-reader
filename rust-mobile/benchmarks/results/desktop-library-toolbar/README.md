# Desktop library and reader controls

Reader-specific search, chapter and playback controls are rendered only while a book is open. In an isolated Xvfb/AT-SPI run, the initial library tree omitted those controls; activating a saved book exposed the reader controls; returning to Library removed them again. The screenshots show each state. The desktop suite passed 114 tests.

This synthetic test did not exercise the EPUB picker, real playback, keyboard traversal, other window sizes or other platforms. It supersedes the library toolbar observation in the earlier desktop navigation accessibility check.

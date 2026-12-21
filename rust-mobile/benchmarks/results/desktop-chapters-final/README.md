# Desktop chapter selection

The desktop reader provides a virtualized chapter list with a selected-chapter indicator. Selecting a chapter cancels the current playback session, selects its first sentence and closes the list. List actions are bound to the book that rendered them, and reopening the list scrolls to the current chapter.

The offline desktop suite passed 63 tests, with five model/device tests ignored. On an isolated Linux Xvfb display, [this scripted run](chapter-test.py) opened a synthetic [20-chapter book](../desktop-chapters/fixture), scrolled to the bottom, selected chapter 20 by clicking the far side of its row, and reopened the list. The [selected reader](selected.png) and [reopened list](reopened.png) show the result. The test display and temporary library were removed.

This run used a null audio device and selected while stopped. A separate [startup navigation check](../desktop-chapters-playback/README.md) observed the stopped UI after changing chapters while voice loading. Neither establishes audible cancellation, accessibility-client actions, other desktop platforms or complete app parity.

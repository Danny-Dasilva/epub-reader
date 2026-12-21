# Desktop search paging and navigation

Desktop search now starts as the user types, cancels obsolete work, and pages through the whole book instead of truncating at 100 matches. Result rows show the chapter, estimated page and highlighted match context. Search result activation is fenced to the current book and query, selects the matching sentence and starts playback. A direct list jump keeps distant results visible in the virtualized reader.

The offline desktop suite passed 62 tests, with five model/device tests ignored. On an isolated Linux Xvfb display, [this fixture test](search-test.py) searched a synthetic 120-match book. The [results page](page-over-100.png) shows matches 105–112, and the [reader after selecting 105](selected-105.png) shows both sentence 105 in view and the chapter track at sentence 105. The app used a null audio device; the display and temporary library were removed.

An earlier layout pushed the page controls off screen, and an earlier result jump left the viewport near sentence 22 despite selecting 105. Both were corrected before the final screenshots. This check does not establish audible output, keyboard-only or accessibility-client navigation, other desktop platforms, cancellation under large-book load, or complete app parity.

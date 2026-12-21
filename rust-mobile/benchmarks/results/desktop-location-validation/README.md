# Desktop chapter and page location check

A disposable 20-chapter fixture was opened in an Xvfb desktop session. The
screenshots show the header and chapter statistic updating from chapter 1 to 2,
with the estimated page count supplied by the shared search index. Screenshots
were visually inspected; the script does not assert their content. The fixture
fits within one estimated page, so this check does not exercise a page boundary.
The shared search-index tests cover page mapping across a boundary. Pages are
word-count estimates rather than fixed EPUB page markers.

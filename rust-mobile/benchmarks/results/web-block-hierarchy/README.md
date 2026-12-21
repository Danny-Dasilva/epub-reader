# Rust web reader block hierarchy

The web reader retains EPUB heading levels, indents list items, and renders
blockquotes with the original reader's italic, muted treatment and left rule.
Chapter-title styling is separate from body headings. Block type and level
changes also start a new block when imported metadata omits a boundary flag.
The offline shell cache version was advanced for the changed interface.

A headless Chromium test imported the synthetic EPUB and checked h2/h3 tags
and relative sizes, italic quotation styling, a list-item block, and its
selectable sentence. The nested-formatting browser test, chapter timeline and
navigation test, and offline shell and saved-book test also passed. This is a
small synthetic fixture and does not establish full web-layout, acoustic,
accessibility or mobile-browser parity.

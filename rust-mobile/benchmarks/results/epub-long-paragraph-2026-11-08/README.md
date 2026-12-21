# Long-paragraph EPUB import

`reader-epub::split_long` used to count all remaining characters and rescan
the remaining substring for ASCII on every 200-character sentence fragment.
That caused quadratic work for unusually long paragraphs. The new path
checks the 201st character and computes the ASCII flag once per range; Unicode
grapheme boundaries, punctuation preferences and whitespace trimming remain
covered by the EPUB tests.

On a warm-cache Linux x86-64 host, two synthetic single-paragraph EPUBs with
1,000,000 source characters produced 5,001 sentences apiece. Four alternating
before/after trials of three imports each yielded these medians:

| Paragraph | Before | After |
| --- | ---: | ---: |
| ASCII `word ` repeated | 108.059 ms | 13.730 ms |
| Unicode `café ` repeated | 111.521 ms | 29.522 ms |

These inputs are deliberately extreme, and this is a shared, uncontrolled
host, not an Android-phone comparison. The before binary was an existing
release build copied before the change; its complete source tree was not
frozen, so the numbers cannot be attributed solely to the code edit. Raw
samples, sentence counts, fixture hashes and binary hashes are in
[samples.json](samples.json). The focused regression checks that large ASCII
and Unicode inputs retain non-whitespace content and grapheme boundaries; the
full EPUB suite also passed. Two browser-fixture integration tests were ignored.

# EPUB block-boundary host check

The text extractor now treats common block containers such as `div` and
`section` as block boundaries. It also finds synthetic chapter titles using
the same hidden-content rules as the body. CSS display overrides remain
uninterpreted.

Adding these boundaries exposed an existing scaling issue: at each boundary
the parser cloned the entire accumulated chapter text to remove trailing
whitespace. Truncating the same string at `trim_end().len()` yields the same
bytes without the repeated copy. Existing extraction, formatting, and offset
tests pass. The benchmark below checks counts, not full parsed-output equality.

On one shared, uncontrolled x86-64 host, frozen release binaries built just
before and after the truncate change parsed synthetic one-chapter EPUBs with
1,000 paragraphs in alternating batches of five, four batches per binary and
fixture. Median import times were 12.27 ms before and 9.97 ms after for `p`
elements; 9.38 ms and 8.02 ms for the same contents expressed as `div`
elements. Both binaries reported one chapter and 3,002 sentences for each
fixture. These are warm-cache synthetic observations, not Android, cold-load,
statistical, or end-to-end UI measurements. Full samples and SHA-256 values
are in [host.json](host.json). The temporary binaries and fixtures are not
committed.

# EPUB relative paths with colons after the first segment

The EPUB resolver previously rejected every literal `:` in a resource URI.
A colon in a later relative path segment, such as `parts/chapter:1.xhtml` or
`images/red:1.png`, is path data rather than a URI scheme delimiter. The
resolver now rejects literal colons in the first segment before percent
decoding, while accepting them in subsequent segments. Absolute paths,
backslashes, encoded scheme-plus-slash forms, and archive-root traversal remain
rejected. The decoded path is used only for a lookup in the already opened
ZIP; this does not add network or local filesystem resource access.

A synthetic EPUB regression imports a chapter named `parts/chapter:1.xhtml`
and its image `parts/images/red:1.png`, verifying chapter text and exact image
bytes. Path tests also reject `http:relative`, `file:relative.xhtml`, invalid
first-segment colons, absolute/network paths, encoded backslashes, and encoded
`..`/slash escapes. They retain the earlier encoded-colon filename and image
tests. The conservative earlier restriction still rejects some valid encoded
colon directory names such as `part%3A/chapter.xhtml`.

All 42 reader-epub library tests passed:

```sh
cd rust-mobile
CARGO_TARGET_DIR=/tmp/narrator-desktop-30 CARGO_BUILD_JOBS=2 \
  CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 \
  cargo +1.97.1 test --offline -p reader-epub --lib
```

This is a synthetic correctness test, not an Android runtime test, loading
benchmark, or full EPUB conformance test. No APK was built in this check.

# Android session markup release: host observation

The Android reading session uses parsed sentences, formatting, images and
plain text. Once a book has been parsed, it releases the duplicate raw chapter
XHTML in memory; the original EPUB or parsed backup remains in the library on
disk. This applies to EPUB import, existing-book open and benchmark import.
The current Android reader does not provide an export of its in-memory Book;
future features needing raw markup must reload it from stored data.

The normal ARM64 debug build opened an existing synthetic book on an Android 15
x86-64 emulator using translation; [the rendered page](emulator-open.png) was
visible. This is a functional open smoke, not a memory measurement. An ADB
text-injection attempt did not establish a search result, so search and
playback after the release are not independently verified by that screenshot.

Three fresh host processes parsed a synthetic 24-chapter, 160-paragraph-per-
chapter EPUB (11,568 sentences), then released markup. Each returned 1,338,990
bytes of string capacity to the allocator. The process RSS snapshot was
unchanged in all three runs (13,080, 13,136 and 13,104 KiB respectively), so
these results do **not** demonstrate a reduction in resident or peak memory.
The host allocator may retain freed pages. No Android memory or import-time
measurement was made, and this fixture is not representative of all books.
The focused test verifies sentence metadata, formatting, plain text and images
remain intact after the release.
Additional library integration tests cover an image EPUB and legacy backup,
checking row plans, search, narration order, navigation, progress and the
stored original after reopening. They do not render pixels or play audio.

Reproduce from the repository root:

```sh
python3 rust-mobile/benchmarks/generate-large-epub.py /tmp/narrator-book-memory.epub
cargo +1.97.1 run --release --offline --manifest-path rust-mobile/Cargo.toml \
  -p reader-epub --bin android-book-memory -- /tmp/narrator-book-memory.epub
```

The tested input SHA-256 was
`840668bef2a14ef54a4a780cf1fe902b9095724db28e8c059442ffaca9740183`;
the host binary SHA-256 was
`5c4f9e9ddf74b930989e2cce1858ef7eb89132444805373c9a3a92def561f927`.
Results are snapshots, not peaks, and may vary with allocator and tool versions.

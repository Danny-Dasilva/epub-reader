# Search overlay smoke test

On 2026-11-12 a disposable Android 15 x86-64 emulator with ARM translation,
KVM acceleration, no audio and a 720×1604 / 280 dpi override ran APK
SHA-256 `1526736500a6825cd3baa9721d64c5fe56472a93da08111e2b6823a27a798b8f`.
The synthetic EPUB was `../emulator-search-pages/fixture.epub` (SHA-256
`3e576503bfe96124ce9e26d6bf99978c786a3aad978f893ce6e94dffa0b6347d`).
No speech model was installed.

Opening search displayed the field over the reader. Typing `lantern` displayed
50 of 255 matches with highlighted text ([search](search.png)). Clear emptied
the query and kept the input focused ([cleared](cleared.png)); Close dismissed
the overlay and, after the keyboard animation, restored the chapter timeline
([closed](closed-settled.png)). Searching `zebra` returned one result on page 2
([result](zebra.png)). Selecting it closed search and moved the timeline from
sentence 1 to sentence 13 of 13 ([selected](selected.png)); playback did not
start because no voice model was installed.

The first attempt used software CPU emulation and hit Android system ANRs and a
shared-storage failure; it was stopped and the same isolated AVD was restarted
with KVM. This smoke test does not establish landscape, rapid edits, result
scrolling, accessibility, audio, other themes, or physical-phone behavior.

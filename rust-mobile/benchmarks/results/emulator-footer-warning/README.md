# Chapter footer with a timing warning

On 2026-11-12 a private Android 15 x86-64 emulator with ARM translation,
320 × 640 viewport and silent output ran default-feature APK SHA-256
`2e0fef436df560c4cb724511bd448ecd13736159bd72a6fff530b65a979296ef`.
The synthetic two-chapter [book](book.json) was staged as parsed JSON, with
Sky, eSpeak and the unsigned Android timing model. Its first sentence uses an
unsupported letter-name acronym to trigger the timing warning.

After starting and pausing the first sentence, the warning reduced the visible
reading area ([capture](paused-warning.png)). A swipe in that area fully
revealed the [chapter footer and next-chapter button](footer.png) while the
warning and playback controls remained visible. Tapping the button opened the
[second chapter](next-chapter.png) in the stopped state. The earlier partially
clipped text is therefore at a scroll viewport boundary; this test did not show
that the footer was inaccessible or that the warning overlaid it.

The first post-navigation capture showed `1/1` prepared with zero retained;
that may have reflected prior playback lookahead, but this run did not establish
its cause. In a fresh-process repeat using the reset synthetic library and no
playback, the first chapter reached [1/1 prepared](reset-prepared2.png); after
using its [footer](reset-footer.png), the new chapter initially showed
[0/1 prepared](reset-next.png). The app process remained present and the crash
buffer was empty when sampled. No code was changed by this test.

This is one narrow silent emulator fixture, not proof of all warning layouts,
large fonts, screen-reader operation, audio quality, playback races or physical
device UX. The emulator and private ADB server were shut down afterward.

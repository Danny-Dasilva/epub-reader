# Rust web chapter timeline

The Rust web prototype has a chapter track with coalesced sentence-state colors, a draggable preview, keyboard-accessible range control and click/drag seeking. Sentence-level playback reports scheduled future sentences and the current preparation; a scheduled sentence can contain only partial audio. Default Phonon playback now uses sentence segments too, so this information and sentence following are available without enabling alignment. The web shell cache was updated to deliver the change.

The [browser integration test](../../../apps/web/test-timeline-reader.mjs) used a synthetic EPUB, mocked Web Audio, mocked Phonon and mocked alignment. It checked default unaligned playback's queued states and sentence advancement, along with aligned playback, preview, seek, pointer drag, keyboard End, cancellation of the old audio context and accessibility value text. The [queued capture](queued.png) shows one test state. A real-local-Phonon browser test scheduled non-silent PCM for adjacent sentences and a chapter transition online and offline and passed bounded buffering, pause/resume and cancellation checks. The browser reader and auto-scroll tests and the gradient, sentence-iterator and service-worker cache tests passed.

The timeline test also pauses a synthetic stream after its first PCM chunk and verifies that the sentence stays marked as preparing until later chunks finish. Aligned-stream and playback-control unit tests check preparation completion and failure while queued audio drains. These tests use synthetic audio and do not measure real synthesis timing.

The expandable chapter details now show passed sentences, completed synthesis
in the current session, and book position. The browser test checks that a
partially generated sentence is not counted as complete, that counts advance,
and that totals remain scoped to their chapter after navigation. Generated
history does not imply retained audio or a cache hit. The details also show
rough chapter and narration estimates based on complete generated-audio
durations, and a count of sentences with Phonon CTC timing. The estimate
includes the full current sentence and excludes future non-linear chapters;
it is not a measurement of remaining audible time or synthesis latency. The
browser test uses mocked alignment; unit tests cover timing provenance and
estimate bounds.

The mock timeline test does not establish acoustic timing, audible transitions, real mobile-browser performance, screen-reader traversal, or complete parity with the original web UI. Sentence-by-sentence synthesis can change prosody and introduce gaps; the real-model smoke test is not a listening assessment.

The reader was subsequently reorganized into a compact header, settings panel,
reading area and fixed playback footer. `test-responsive-reader.mjs` checks
transport bounds, settings and horizontal overflow at 320×568, 375×667 and 800×800;
[responsive-375.png](responsive-375.png) shows the phone-sized test viewport.
The follow test also checks that the selected sentence stays clear of the fixed
header and footer. Expanded statistics scroll independently while the track
and Play stay visible, including at 320×568. These are headless browser checks, not a physical-device or
screen-reader assessment.

When a synthetic title exactly duplicates the real chapter heading, the web
reader now uses the real source sentence as its displayed heading and excludes
the synthetic copy from the track. The timeline browser test checks the hidden
copy, selection and mapped seek endpoints; the reader, highlighting, sleep,
formatting and supplementary-chapter tests also pass. Cases with leading
images retain a separate heading so the image order is not changed; those
specific layouts and physical devices need further testing.

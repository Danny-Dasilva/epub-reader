# Rust web reader prototype

This small browser client validates EPUB import and search using the shared Rust
core compiled to WebAssembly and run in a Web Worker. EPUB files and manually
selected chapter/sentence positions are stored locally in IndexedDB. The app
shell is cached for offline use after its first successful visit. Fresh
profiles prefer staged Paradee 8M v1.3. Sky v3 and Phonon are available and
cache their models after use. Playback can continue through chapters. When a synthetic chapter title duplicates the
book's first heading, narration skips the synthetic copy and selects the real
heading when chapter audio begins. Phonon now streams one sentence at a time
so progress follows the presented sentence. Full layout is still missing;
the effect of sentence-by-sentence requests on prosody and gaps is unverified.

The optional **Leokani (experimental)** voice runs local Leokani inference in
a dedicated worker, one sentence at a time. Stopping, seeking, or switching
voices terminates that worker, including an inference in progress; a new
session loads the voice again. Optional word highlights use model-predicted
token durations and conservative text provenance; unverified mappings are
omitted and a warning is shown. These timings have not been validated against
speech. Longer sentences are divided at safe phoneme word boundaries. Each
chunk has at most 400 model tokens and 20 seconds of output. Playback pulls
chunks as it can schedule them and can stream sentences beyond 60 seconds.
The single-response diagnostic API keeps its 16-chunk and 60-second limits.
Unsplittable phrases, unknown phonemes and malformed output report an error.
A later synthesis error can occur after earlier audio has played. Splitting
resets the model context.
This path has not been evaluated for audible
sentence transitions, real-book coverage, mobile performance or word timing.

The voice needs locally staged assets; it does not download model files.
Build the full-data eSpeak WASM as described in the
[frontend experiment](../../benchmarks/results/leokani-espeak-wasm-2026-11-09/README.md),
then run from the repository root (the script refuses to replace an existing
destination and verifies the exact tested asset hashes):

```sh
LEOKANI_ESPEAK_DIR=/path/to/full-espeak-wasm-build \
ESPEAK_SRC=/path/to/pinned-espeak-source \
bash rust-mobile/apps/web/stage-leokani.sh
```

The full eSpeak data set is required: the smaller English-only experiment can
silently omit text in other scripts. The local model and ONNX Runtime Web files
must match the script's pinned hashes. The service worker caches those optional
assets on first use when storage permits. Leokani and eSpeak have separate
license terms, including Leokani's non-commercial restriction; check those
terms and eSpeak's source and license obligations before distributing them.
The controls and real local inference were exercised with a fake audio device;
see [the integration evidence](LEOKANI-WEB-EVIDENCE.md).

**Follow current sentence** follows the active word when experimental
word highlighting is enabled and a word range is available; otherwise it
follows the selected sentence when the narration segment changes. Choose
**Top** or **Center** in Settings to place the current sentence. The position
is saved locally. A reading-area wheel, touch-move or page-key gesture skips
follow for one sentence. After a pause, the grace period ends two seconds
after playback resumes, and the next sentence follows automatically.
Native scrollbar and assistive-technology scrolling need further validation.

The chapter track supports pointer dragging, keyboard seeking and sentence
progress. **TTS** shows chapter coverage beside Details in compact layouts and
inline with the other statistics on wide layouts. **Queued** counts fully
scheduled sentences, and **sent ahead** identifies sentences with partial
output. **Ready ahead** also includes retained audio outside the live queue.
Hover and held seek show each sentence’s current state. When paused, the preview
for the current sentence shows whether its audio is ready and keeps the playhead
in place. Sentence-level Phonon streaming exposes these states with or without
the optional word-alignment model. [Timeline validation](../../benchmarks/results/web-timeline/README.md) · [Live queue regression](test-preload-reader.mjs)

In current Chromium and Firefox, Chapter Details scrolls below the pinned
track, chapter position, remaining time and queue. Focus the statistics panel
to scroll it with the keyboard. The Details control stays reachable while
reading the timeline key.

Short landscape windows place the track, live queue and transport beside the
book. A held seek shows its destination on the reading side and leaves the
committed position and queue visible. At heights of 260 CSS pixels or less,
opening Details temporarily uses the reading pane for scrollable statistics.
[Landscape regression](test-landscape-reader.mjs)

Waiting for audio appears after half a second of drained playback or two
seconds of preparation before the first audio. After a confirmed sentence end,
the track advances to the next sentence in the same chapter while it prepares.
Word highlighting resumes with the audio. On compact screens the activity rows
can scroll above the track. At the shortest landscape heights, the notice fits
below the book header and above Details so the queue stays visible beside it.
Time estimates use measured durations whenever available and approximate the
remaining audio from the text. [Timeline regression](test-timeline-reader.mjs)

Stopped preparation protects the selected sentence and the next nine. It rotates
the other entries within the 8 MiB prepared-audio budget to continue through the
chapter ahead. As in the original reader, the working cache keeps at most 50
clips below 4 GB of browser-reported device memory and 100 clips otherwise.
After reopening a saved position, earlier sentences wait for
that forward pass and use spare cache space. The footer counts ready audio
separately from sentences that were prepared and evicted. The track and seek
preview label those sentences
**Prepared earlier**. A seek restores saved audio or generates any missing
speech. [Cache rotation regression](test-preload-reader.mjs)

Completed speech can survive reload in IndexedDB, scoped to the EPUB, voice,
generation speed and sentence text. The disk cache keeps up to 32 MiB of
PCM and timing data across the library, with at most 256 entries and 2 MiB per
entry. Reopened books restore audio into the same 8 MiB working cache. Saved
Leokani audio keeps its model timings. Optional Phonon and Sky alignment is
recomputed when needed. Removing a book removes its saved speech. [Replay regression](test-prepared-audio-reopen.mjs)

A sentence that exceeds the cache on its own is labeled **Too large to cache**.
Preparation continues through the chapter, and Play can stream that sentence.
The remaining time shows a minimum based on the audio measured so far until
the full duration becomes available.
When retained audio fills the cache, the footer shows **Audio cache full**.

With Word highlights enabled for Phonon or Sky, the reader aligns retained
audio after preparing it. Chapter Details reports the STT count and percent,
and the track marks aligned sentences before Play. Playback and seeks reuse
the timings for audio that is still in the bounded cache. [Browser regression](test-preload-reader.mjs) · [Local Phonon and CTC verification](test-speech-aligned-real.mjs)

The reading margin shows the estimated page on windows wider than 900 px. Chapter Details shows the same page at narrow widths. Continue to next chapter stops narration and moves focus to the next chapter. The chapter-end action stays above the fixed player when Details expands. [Browser regression](test-page-navigation-reader.mjs)

EPUB spine items marked `linear="no"` remain available in the chapter
selector, search, and saved positions. Automatic narration skips them unless
the user explicitly starts within one. A newly opened book starts at its first
linear chapter, if any. Older serialized books without this flag default to
linear chapters.

**Your Library** shows recently read EPUBs first with their covers, authors,
and reading progress. Select a card to reopen its saved sentence without
starting narration. **Continue reading** shows the last book and its chapter.
**Resume audio** starts narration at the saved sentence, and **Open book**
opens the same sentence in reading mode. The reader’s **Books** button stops
narration and returns to the library.

Select **Open or drop an EPUB** to browse for a file, or drag a file onto that
control. Both paths open the book with playback stopped and start chapter
preparation. A failed import leaves the library available for retry.

The browser address identifies the local EPUB once it has been saved. Reload,
Back, Forward, and opening that address in another tab use the same browser’s
saved EPUB and reading position, including offline. Append `&chapter=2&sentence=2`
to the book fragment to open the third sentence of the third chapter. Both
indexes start at zero. An incomplete or out-of-range position uses the saved
bookmark. If another tab saves progress while the EPUB opens, the reader uses
that newer bookmark. A valid explicit link still opens its specified sentence.
These navigation actions keep narration stopped.

Earlier library records gain previews from their stored EPUBs in a background
worker. A missing, unreadable, or oversized cover falls back to the book’s title.

Each card’s remove button confirms before deleting the EPUB, cover, and saved
position together. Downloaded voices remain available.

The app volume and mute controls apply to the reader's audio and persist in
browser storage. Unmute restores the last nonzero level. Chapter-end sleep
uses a separate output gate, so changing volume cannot cancel its cutoff.

While a book is open, **Settings** is the last control in the playback row.
The panel opens above the chapter track and scrolls when space is limited.
**Stop playback** is inside the panel and returns focus to Play. In the
library, Settings is in the header.

The reader shows voice loading above the chapter track in portrait and in the
reading pane in short landscape. The track and transport stay in place as setup
finishes. Sky and Leokani report completed setup stages.
Phonon shows file progress when its total is known and an indeterminate bar
otherwise. Chapter position and queue counts stay visible during loading.

The playback speed button opens six rates from 0.5× to 2× above the chapter
track. Use the arrow keys to move between rates, Enter to select one, or Escape
to close the menu. Settings offers the same rates, and the selected rate is
remembered offline. Playback speed changes the tempo of queued speech while
preserving pitch. Word highlights and chapter sleep continue to follow the
player’s source-time clock.
The Chromium validation includes a live rate change and two recordings of the
same Leokani passage. [Playback-rate evidence](../../benchmarks/results/web-pitch-preserved-rate/README.md)

For Phonon, optional **Word highlights (experimental)** mode aligns one synthesized
sentence at a time using the Rust transcript mapper, bounded CTC preprocessing
and decoder, and the local CTC worker described in [CTC-INFERENCE.md](CTC-INFERENCE.md).
It is off by default. It requires the optional local model/runtime assets and
a browser supporting the CSS Highlight API. Phonon sentences are buffered and
aligned before playback; Leokani delivers individually timed chunks. Startup
and gaps can increase; speaking one
sentence per request may also change prosody. Phonon sentences longer than 20
seconds stream without highlights. If alignment fails, generated audio still plays and
the reader reports that word highlighting is unavailable when that sentence
reaches the Web Audio clock; the warning clears on the next aligned sentence.
For Leokani, the voice worker uses the shared Rust timing rule to clear the
final mark sooner when the PCM tail is quiet. Fresh and prepared speech use
the same visual endpoint and original audio samples. [Browser validation](test-leokani-reader.mjs)
Pausing or resuming retains the current sentence's warning. Selecting a
sentence or search result starts playback there; changing the chapter stops it.
The −15/+15 controls and left/right keyboard shortcuts seek four sentences,
clamped to the chapter, matching the original reader's approximate skip.
CTC frames are
estimates and have not been calibrated against human word-boundary labels.
Highlights follow the Web Audio rendering clock with periodic sampling; that
clock does not account for speaker or Bluetooth output latency. Preprocessing
and decoding run in a dedicated worker; this has not been benchmarked on a
phone. The service worker does not install or cache the alignment model.
An exploratory [desktop comparison](../../benchmarks/results/web-mode-performance-2026-11-08/README.md)
found substantially higher startup time and sampled process memory for this
mode on one short phrase; it does not predict phone performance.
An experimental model-load overlap was subsequently measured in a separate
[desktop run](../../benchmarks/results/web-startup-comparison-2026-11-08/README.md);
that small sample also does not establish phone or audible latency.

After building, `node apps/web/test-ctc.mjs`, `node apps/web/test-transcript.mjs`,
and `node apps/web/test-ctc-pipeline.mjs` check the components. With local CTC
and Phonon assets staged, `node apps/web/test-speech-aligned-real.mjs` checks
real synthesis, scheduling and word callbacks. These tests do not validate
audible word boundaries or mobile performance.

Default narration joins one chapter at a time as the previous model stream finishes,
instead of constructing copies of all remaining chapters when Play is pressed.
The default chapter text and model request boundaries are unchanged. A single
very large chapter still requires its complete text as one default request.

Playback enables a local patch to the pinned Phonon runtime that limits the
worker to 64 unconsumed PCM chunks. This prevents a fast worker from buffering
an entire long chapter while the audio clock is paused or ahead of the listener.
The limit is in chunks, not bytes, and model internals and scheduled Web Audio
buffers use additional memory. The patch is applied to the copied runtime by
`build.sh`; an unexpected upstream source causes the build to fail.

Minute-based sleep timers count scheduled speech that reaches the Web Audio
rendering clock, excluding pauses, model loading and gaps between buffers.
Browser background throttling can delay their action. An end-of-chapter timer
schedules a mute at the current chapter's scheduled audio end, including when
next-chapter audio was already queued or its synthesis is delayed. After the
last sentence reaches the rendering clock, the reader saves and displays the
completed chapter. Play starts the next unread chapter, including after reload.
Disarming before the boundary restores output. Choosing a chapter or opening a
search result moves an armed chapter timer to the selected chapter. Opening a
result starts narration at the match. Sentence stepping across the chapter
boundary expires the timer. The mute remains scheduled if JavaScript
callbacks are delayed, although the visible state update can be delayed. If a
timer is armed after the next chapter already began, it cannot undo previously
rendered audio. The rendering clock does not measure speaker or Bluetooth
acoustic output, and actual route latency and background behavior still need
device testing.

**Sky v3** uses the original web reader's graphs and phonemizer in a dedicated
worker. The web build stages the pinned Sky assets from the original reader's
model and dependencies, or verifies an existing staging directory. Existing
profiles keep their saved voice.

**Paradee 8M v1.3** uses the pinned int8 model and English pronunciation assets
shared with Android and desktop. The browser worker uses the shared Rust
normalizer and source ranges, and the optional CTC model supplies word timing.
The chapter track displays voice loading, prepared speech, aligned sentences,
and the live queue. Run `bash stage-paradee.sh` from this directory to
provision the assets. The build also stages them from an existing shared model
directory. The browser caches the voice assets after use when storage permits.
With Paradee and CTC staged, `node test-paradee-reader.mjs` checks the real
models, preparation counts, playback marks, pausing, and held and released seeks.
`node test-paradee-text.mjs` checks quotes, unusual characters and unreadable text.

The separate **TTS speed** control offers 0.9×, 1×, 1.05×, 1.1×, 1.25×
and 1.5× for Paradee, Sky and Leokani. The defaults are 1.05× for Paradee and Sky and 1× for
Leokani. Each voice keeps its own setting. Changing it ends the current
session and clears prepared speech so the next playback uses the new speed.
Sky streams bounded chunks, retains
completed sentences through the existing chapter preparation cache, and can
use the optional CTC model for word highlighting. If alignment fails, the
audio plays with a warning. The selected voice is saved locally. Sky assets
are cached after use when browser storage permits, enabling later offline use.
Actual mobile performance, audible continuity and acoustic word timing remain
unverified. See [validation and limitations](../../benchmarks/results/web-sky-inference/README.md).

Install the `wasm32-unknown-unknown` Rust target and `wasm-bindgen-cli` version
0.2.129. For a fresh Sky stage, install the original reader's dependencies and
model from the repository root. Then run `npm ci` and `./build.sh` here. Serve
this directory over HTTP and open it in a browser. The `pkg/` files are
generated.

`node apps/web/test-web.mjs` from `rust-mobile/` runs a Chromium import/search
smoke test after building, including rapid playback controls and pause during
voice loading. Set `BENCH_CHROMIUM_PATH` when needed.
`node apps/web/test-offline.mjs` exercises offline reload of a saved book.
`node apps/web/test-library-remove.mjs` checks cancellation, transaction
rollback on removal and save, removal of both IndexedDB records, reimport, and removal being
disabled during a delayed open.
`node apps/web/test-linear-storage.mjs` checks first-chapter selection and
restoration of a saved supplementary-chapter position in disposable IndexedDB.
`node apps/web/test-linear-reader.mjs` imports a generated EPUB through the
real WebAssembly reader and checks direct access and saved-position restoration.
`node --test apps/web/test-speech-controls.mjs apps/web/test-audio-clock.mjs
apps/web/test-sleep.mjs apps/web/test-chapter-gate.mjs` checks audio-control
ordering and timer accounting. `node apps/web/test-chapter-gate-browser.mjs`
uses Chromium OfflineAudioContext to check the rendered boundary, and
`node apps/web/test-chapter-sleep-reader.mjs` checks cutoff and restart through
the reader with a deterministic mock clock and model.
`node apps/web/test-alignment-warning-reader.mjs` checks sentence-scoped
alignment warnings with a deterministic render clock and mock model.
`node apps/web/test-auto-scroll-reader.mjs` checks aligned narration following,
manual override, sentence navigation and preference persistence in Chromium
using a deterministic audio clock and mock synthesis/alignment.
`node apps/web/test-speech.mjs` exercises actual local Phonon synthesis when
the pinned checkpoint is present in `assets/android/models/phonon-31m-en` (or
specified by `NARRATOR_PHONON_MODEL`). It captures scheduled samples; it does
not validate audible output or acoustic word timing.
